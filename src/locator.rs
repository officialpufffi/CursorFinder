use crate::settings::{Highlight, Trigger};
use std::{
    collections::BTreeSet,
    io, ptr,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc, Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, SIZE},
    Graphics::Gdi::*,
    System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
    UI::{Input::KeyboardAndMouse::GetAsyncKeyState, WindowsAndMessaging::*},
};
const HIGHLIGHT: u32 = WM_APP + 47;

fn cursor_visible() -> bool {
    let mut info: CURSORINFO = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<CURSORINFO>() as u32;
    unsafe {
        GetCursorInfo(&mut info) != 0
            && info.flags & CURSOR_SHOWING != 0
            && info.flags & CURSOR_SUPPRESSED == 0
    }
}

#[derive(Default)]
struct Taps {
    held: BTreeSet<u32>,
    first: Option<Instant>,
    count: u8,
    captured: BTreeSet<u32>,
    capture_epoch: u64,
}

fn normalize(key: u32) -> u32 {
    match key {
        0xA2 | 0xA3 => 0x11,
        0xA4 | 0xA5 => 0x12,
        0xA0 | 0xA1 => 0x10,
        other => other,
    }
}

struct Control {
    enabled: bool,
    config: Highlight,
    recording: bool,
    capture_epoch: u64,
    window: isize,
    recorded: Option<Vec<u32>>,
    ctx: eframe::egui::Context,
    pulse: Arc<AtomicU64>,
}

type Shared = Arc<Mutex<Control>>;
impl Taps {
    fn key(&mut self, key: u32, down: bool, control: &mut Control, now: Instant) -> bool {
        let fresh = if down {
            self.held.insert(key)
        } else {
            self.held.remove(&key);
            false
        };
        let key = normalize(key);
        let held: BTreeSet<_> = self.held.iter().copied().map(normalize).collect();
        if self.capture_epoch != control.capture_epoch {
            self.capture_epoch = control.capture_epoch;
            self.captured = held.clone();
            self.count = 0;
            self.first = None;
        }
        if control.recording {
            self.count = 0;
            if fresh {
                self.captured.insert(key);
            }
            if !down && self.held.is_empty() && !self.captured.is_empty() {
                control.recorded = Some(self.captured.iter().copied().collect());
                control.recording = false;
                self.captured.clear();
            }
            return false;
        }
        self.captured.clear();
        if !control.enabled {
            self.count = 0;
            self.first = None;
            return false;
        }
        if !fresh {
            return false;
        }
        if control.config.trigger == Trigger::Hotkey {
            return held
                .iter()
                .copied()
                .eq(control.config.hotkey.iter().copied());
        }
        if key != control.config.repeat_key || held.len() != 1 {
            self.count = 0;
            self.first = None;
            return false;
        }
        if self.first.is_none_or(|first| {
            now.duration_since(first) > Duration::from_millis(control.config.interval_ms as u64)
        }) {
            self.first = Some(now);
            self.count = 0;
        }
        self.count += 1;
        if self.count >= control.config.presses {
            self.count = 0;
            self.first = None;
            true
        } else {
            false
        }
    }
}

pub struct Locator {
    shared: Shared,
    error: Arc<Mutex<Option<String>>>,
    pulse: Arc<AtomicU64>,
    thread_id: u32,
    worker: Option<thread::JoinHandle<()>>,
}
impl Locator {
    pub fn start(
        enabled: bool,
        config: Highlight,
        ctx: eframe::egui::Context,
        window: isize,
    ) -> Result<Self, String> {
        let pulse = Arc::new(AtomicU64::new(0));
        let shared = Arc::new(Mutex::new(Control {
            enabled,
            config,
            recording: false,
            capture_epoch: 0,
            window,
            recorded: None,
            ctx: ctx.clone(),
            pulse: Arc::clone(&pulse),
        }));
        let error = Arc::new(Mutex::new(None));
        let (ready, receive) = mpsc::sync_channel(1);
        let worker_shared = Arc::clone(&shared);
        let worker_error = Arc::clone(&error);
        let worker = thread::Builder::new()
            .name("cursor-locator".into())
            .spawn(move || {
                if let Err(failure) = run(worker_shared, &ready) {
                    let message = format!("Cursor highlight is unavailable: {failure}");
                    let _ = ready.send(Err(message.clone()));
                    *worker_error.lock().unwrap() = Some(message);
                    ctx.request_repaint();
                }
            })
            .map_err(|error| error.to_string())?;
        match receive.recv().map_err(|error| error.to_string())? {
            Ok(thread_id) => Ok(Self {
                shared,
                error,
                pulse,
                thread_id,
                worker: Some(worker),
            }),
            Err(error) => {
                let _ = worker.join();
                Err(error)
            }
        }
    }
    pub fn configure(&self, enabled: bool, mut config: Highlight) {
        config.sanitize();
        {
            let mut control = self.shared.lock().unwrap();
            control.enabled = enabled;
            control.config = config;
            control.capture_epoch = control.capture_epoch.wrapping_add(1);
        }
        unsafe {
            PostThreadMessageW(self.thread_id, WM_APP + 48, 0, 0);
        }
    }
    pub fn preview(&self) {
        unsafe {
            PostThreadMessageW(self.thread_id, HIGHLIGHT, 0, 0);
        }
    }
    pub fn record(&self, active: bool) {
        let mut control = self.shared.lock().unwrap();
        control.recording = active;
        control.capture_epoch = control.capture_epoch.wrapping_add(1);
        control.recorded = None;
        drop(control);
        unsafe {
            PostThreadMessageW(self.thread_id, WM_APP + 50, 0, 0);
        }
    }
    pub fn recorded(&self) -> Option<Vec<u32>> {
        self.shared.lock().unwrap().recorded.take()
    }
    pub fn pulse(&self) -> u64 {
        self.pulse.load(Ordering::Acquire)
    }
    pub fn take_error(&self) -> Option<String> {
        self.error.lock().unwrap().take()
    }
}
impl Drop for Locator {
    fn drop(&mut self) {
        unsafe {
            PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0);
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
struct InputWorker {
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}
impl InputWorker {
    fn start(shared: Shared, thread_id: u32) -> io::Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop);
        let worker = thread::Builder::new()
            .name("cursor-keyboard".into())
            .spawn(move || {
                let mut taps = Taps::default();
                let mut previous = [false; 256];
                while !worker_stop.load(Ordering::Acquire) {
                    let mut current = [false; 256];
                    for key in 8..=254 {
                        if (0xA0..=0xA5).contains(&key) {
                            continue;
                        }
                        current[key] = unsafe { GetAsyncKeyState(key as i32) } < 0;
                    }
                    let mut notify = None;
                    let mut fire = false;
                    {
                        let mut control = shared.lock().unwrap();
                        for down in [false, true] {
                            for key in 8..=254 {
                                if current[key] != previous[key] && current[key] == down {
                                    let recording = control.recording;
                                    fire |=
                                        taps.key(key as u32, down, &mut control, Instant::now());
                                    if recording && !control.recording {
                                        notify = Some(control.window);
                                    }
                                }
                            }
                        }
                    }
                    if let Some(window) = notify {
                        unsafe {
                            PostMessageW(window as _, WM_PAINT, 0, 0);
                        }
                    }
                    if fire {
                        unsafe {
                            PostThreadMessageW(thread_id, HIGHLIGHT, 0, 0);
                        }
                    }
                    previous = current;
                    thread::sleep(Duration::from_millis(8));
                }
            })?;
        Ok(Self {
            stop,
            worker: Some(worker),
        })
    }
}
impl Drop for InputWorker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
fn run(shared: Shared, ready: &mpsc::SyncSender<Result<u32, String>>) -> io::Result<()> {
    let initial = shared.lock().unwrap().config.clone();
    let mut overlay = Overlay::new(initial.diameter as i32 + 40)?;
    let mut message: MSG = unsafe { std::mem::zeroed() };
    unsafe {
        PeekMessageW(&mut message, ptr::null_mut(), 0, 0, PM_NOREMOVE);
    }
    let thread_id = unsafe { GetCurrentThreadId() };
    let _input = InputWorker::start(Arc::clone(&shared), thread_id)?;
    let _ = ready.send(Ok(thread_id));
    let mut started: Option<Instant> = None;
    let mut timer = 0;
    let result = loop {
        let status = unsafe { GetMessageW(&mut message, ptr::null_mut(), 0, 0) };
        if status == 0 {
            break Ok(());
        }
        if status == -1 {
            break Err(io::Error::last_os_error());
        }
        let (enabled, recording, config) = {
            let control = shared.lock().unwrap();
            (control.enabled, control.recording, control.config.clone())
        };
        if !enabled || recording || !cursor_visible() {
            if timer != 0 {
                unsafe {
                    KillTimer(ptr::null_mut(), timer);
                }
                timer = 0;
            }
            started = None;
            overlay.hide();
        } else if message.message == HIGHLIGHT {
            let desired = config.diameter as i32 + 40;
            if overlay.size != desired {
                overlay = Overlay::new(desired)?;
            }
            started = Some(Instant::now());
            let ctx = {
                let control = shared.lock().unwrap();
                control.pulse.fetch_add(1, Ordering::Release);
                control.ctx.clone()
            };
            ctx.request_repaint();
            let window = shared.lock().unwrap().window;
            unsafe {
                PostMessageW(window as _, WM_PAINT, 0, 0);
            }
            if timer == 0 {
                timer = unsafe { SetTimer(ptr::null_mut(), 0, 16, None) };
                if timer == 0 {
                    break Err(io::Error::last_os_error());
                }
            }
        }
        if (message.message == WM_TIMER || message.message == HIGHLIGHT) && started.is_some() {
            let progress =
                started.unwrap().elapsed().as_secs_f32() / (config.duration_ms as f32 / 1000.0);
            if progress >= 1.0 {
                overlay.hide();
                unsafe {
                    KillTimer(ptr::null_mut(), timer);
                }
                timer = 0;
                started = None;
            } else if let Err(error) = overlay.draw(progress, &config) {
                break Err(error);
            }
        }
        unsafe {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    };
    if timer != 0 {
        unsafe {
            KillTimer(ptr::null_mut(), timer);
        }
    }
    result
}

struct Overlay {
    size: i32,
    window: HWND,
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    pixels: *mut u32,
}

impl Overlay {
    fn new(size: i32) -> io::Result<Self> {
        let mut overlay = Self {
            size,
            window: ptr::null_mut(),
            dc: ptr::null_mut(),
            bitmap: ptr::null_mut(),
            previous: ptr::null_mut(),
            pixels: ptr::null_mut(),
        };
        let class: Vec<u16> = "STATIC".encode_utf16().chain(Some(0)).collect();
        unsafe {
            overlay.window = CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_TOOLWINDOW
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOPMOST,
                class.as_ptr(),
                ptr::null(),
                WS_POPUP,
                0,
                0,
                size,
                size,
                ptr::null_mut(),
                ptr::null_mut(),
                GetModuleHandleW(ptr::null()),
                ptr::null(),
            );
            if overlay.window.is_null() {
                return Err(io::Error::last_os_error());
            }
            overlay.dc = CreateCompatibleDC(ptr::null_mut());
            if overlay.dc.is_null() {
                return Err(io::Error::last_os_error());
            }
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = size;
            info.bmiHeader.biHeight = -size;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            info.bmiHeader.biCompression = BI_RGB;
            let mut pixels = ptr::null_mut();
            overlay.bitmap = CreateDIBSection(
                overlay.dc,
                &info,
                DIB_RGB_COLORS,
                &mut pixels,
                ptr::null_mut(),
                0,
            );
            if overlay.bitmap.is_null() || pixels.is_null() {
                return Err(io::Error::last_os_error());
            }
            overlay.pixels = pixels.cast();
            overlay.previous = SelectObject(overlay.dc, overlay.bitmap);
            if overlay.previous.is_null() || overlay.previous as isize == -1 {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(overlay)
    }

    fn hide(&self) {
        unsafe {
            ShowWindow(self.window, SW_HIDE);
        }
    }

    fn draw(&mut self, progress: f32, config: &Highlight) -> io::Result<()> {
        let radius = 12.0 + (config.diameter as f32 / 2.0 - 12.0) * progress;
        let fade = (1.0 - progress).powf(0.65);
        let center = self.size as f32 / 2.0;
        let pixels = unsafe {
            std::slice::from_raw_parts_mut(self.pixels, (self.size * self.size) as usize)
        };
        let samples = (self.size as f32 * 0.72 * 4.0).ceil() as usize + 2;
        let mut lookup = vec![0_u32; samples];
        for (sample, pixel) in lookup.iter_mut().enumerate() {
            let distance = sample as f32 / 4.0;
            let mut rgb = [0_u32; 3];
            let mut opacity = 0.0_f32;
            for index in 0..config.rings {
                let edge = (distance - config.ring_radius(radius, index)).abs();
                let ring = (1.0 - edge / 2.2).max(0.0);
                let glow = (1.0 - edge / 9.0).max(0.0).powi(2) * 0.30;
                let alpha = ((ring + glow).min(1.0) * fade).clamp(0.0, 1.0);
                let color = config.ring_color(index);
                for channel in 0..3 {
                    rgb[channel] = (rgb[channel] as f32 * (1.0 - alpha)
                        + color[channel] as f32 * alpha) as u32;
                }
                opacity = alpha + opacity * (1.0 - alpha);
            }
            *pixel = (((opacity * 255.0) as u32) << 24) | (rgb[0] << 16) | (rgb[1] << 8) | rgb[2];
        }
        for y in 0..self.size {
            for x in 0..self.size {
                let distance = (x as f32 - center).hypot(y as f32 - center);
                pixels[(y * self.size + x) as usize] =
                    lookup[((distance * 4.0) as usize).min(samples - 1)];
            }
        }
        let mut point: POINT = unsafe { std::mem::zeroed() };
        if unsafe { GetCursorPos(&mut point) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let destination = POINT {
            x: point.x - self.size / 2,
            y: point.y - self.size / 2,
        };
        let size = SIZE {
            cx: self.size,
            cy: self.size,
        };
        let origin = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        if !cursor_visible() {
            self.hide();
            return Ok(());
        }
        unsafe {
            if UpdateLayeredWindow(
                self.window,
                ptr::null_mut(),
                &destination,
                &size,
                self.dc,
                &origin,
                0,
                &blend,
                ULW_ALPHA,
            ) == 0
            {
                return Err(io::Error::last_os_error());
            }
            SetWindowPos(
                self.window,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
        Ok(())
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        unsafe {
            if !self.previous.is_null() && self.previous as isize != -1 {
                SelectObject(self.dc, self.previous);
            }
            if !self.bitmap.is_null() {
                DeleteObject(self.bitmap);
            }
            if !self.dc.is_null() {
                DeleteDC(self.dc);
            }
            if !self.window.is_null() {
                DestroyWindow(self.window);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn control() -> Control {
        let window = 0;
        Control {
            enabled: true,
            config: Highlight::default(),
            recording: false,
            capture_epoch: 0,
            window,
            recorded: None,
            ctx: eframe::egui::Context::default(),
            pulse: Arc::new(AtomicU64::new(0)),
        }
    }

    #[test]
    fn configurable_taps_ignore_repeats_and_reset_after_shortcuts() {
        let mut input = Taps::default();
        let mut state = control();
        state.config.presses = 2;
        let now = Instant::now();
        assert!(!input.key(0xA2, true, &mut state, now));
        assert!(!input.key(0xA2, true, &mut state, now));
        input.key(0x43, true, &mut state, now);
        input.key(0x43, false, &mut state, now);
        input.key(0xA2, false, &mut state, now);
        assert!(!input.key(0xA2, true, &mut state, now));
        input.key(0xA2, false, &mut state, now);
        assert!(input.key(0xA2, true, &mut state, now));
    }

    #[test]
    fn modifier_hotkey_triggers_once_per_distinct_activation() {
        let mut input = Taps::default();
        let mut state = control();
        state.config.trigger = Trigger::Hotkey;
        let now = Instant::now();
        assert!(!input.key(0xA2, true, &mut state, now));
        assert!(input.key(0xA4, true, &mut state, now));
        assert!(!input.key(0xA4, true, &mut state, now));
        input.key(0xA4, false, &mut state, now);
        assert!(input.key(0xA5, true, &mut state, now));
    }

    #[test]
    fn recording_waits_for_release_and_does_not_fire() {
        let mut input = Taps::default();
        let mut state = control();
        state.recording = true;
        let now = Instant::now();
        for key in [0xA2, 0xA4, 0xA0] {
            assert!(!input.key(key, true, &mut state, now));
        }
        input.key(0xA2, false, &mut state, now);
        assert!(state.recorded.is_none());
        input.key(0xA4, false, &mut state, now);
        input.key(0xA0, false, &mut state, now);
        assert_eq!(state.recorded, Some(vec![0x10, 0x11, 0x12]));
        assert!(!state.recording);
    }

    #[test]
    fn timeout_and_disabled_state_do_not_trigger() {
        let mut input = Taps::default();
        let mut state = control();
        state.config.presses = 2;
        let now = Instant::now();
        assert!(!input.key(0xA2, true, &mut state, now));
        input.key(0xA2, false, &mut state, now);
        assert!(!input.key(0xA2, true, &mut state, now + Duration::from_secs(2)));
        input.key(0xA2, false, &mut state, now);
        state.enabled = false;
        assert!(!input.key(0xA2, true, &mut state, now + Duration::from_secs(2)));
    }
    #[test]
    fn repeated_key_can_be_changed_to_f2() {
        let mut input = Taps::default();
        let mut state = control();
        state.config.repeat_key = 0x71;
        state.config.presses = 2;
        let now = Instant::now();
        assert!(!input.key(0x71, true, &mut state, now));
        assert!(!input.key(0x71, true, &mut state, now));
        input.key(0x71, false, &mut state, now);
        assert!(input.key(0x71, true, &mut state, now));
    }

    #[test]
    fn new_recording_discards_previous_capture_and_waits_for_release() {
        let mut input = Taps::default();
        let mut state = control();
        input.captured.insert(0x41);
        state.recording = true;
        state.capture_epoch = 1;
        let now = Instant::now();
        input.key(0xA2, true, &mut state, now);
        input.key(0xA4, true, &mut state, now);
        input.key(0xA2, false, &mut state, now);
        assert!(state.recorded.is_none());
        input.key(0xA4, false, &mut state, now);
        assert_eq!(state.recorded, Some(vec![0x11, 0x12]));
    }
}
