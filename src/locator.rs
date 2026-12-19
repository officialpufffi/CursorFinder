use crate::settings::{Effect, Highlight, Shake, Trigger};
mod magnify;
mod shake_effects;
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
    Foundation::{HWND, POINT, RECT, SIZE},
    Graphics::Gdi::*,
    System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
    UI::{Input::KeyboardAndMouse::GetAsyncKeyState, WindowsAndMessaging::*},
};
const HIGHLIGHT: u32 = WM_APP + 47;
const SHAKE: u32 = WM_APP + 51;
const FOLLOW_CURSOR: u32 = WM_APP + 52;

fn cursor_info() -> Option<CURSORINFO> {
    let mut info: CURSORINFO = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<CURSORINFO>() as u32;
    let visible = unsafe { GetCursorInfo(&mut info) != 0 }
        && info.flags & CURSOR_SHOWING != 0
        && info.flags & CURSOR_SUPPRESSED == 0
        && !info.hCursor.is_null();
    visible.then_some(info)
}

fn cursor_visible() -> bool {
    cursor_info().is_some()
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
    shake: Shake,
    recording: bool,
    magnify_active: bool,
    excluded_apps: Vec<String>,
    blocked: bool,
    track_apps: bool,
    observed_apps: Vec<String>,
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
        shake: Shake,
        excluded_apps: Vec<String>,
        track_apps: bool,
        ctx: eframe::egui::Context,
        window: isize,
    ) -> Result<Self, String> {
        let pulse = Arc::new(AtomicU64::new(0));
        let shared = Arc::new(Mutex::new(Control {
            enabled,
            config,
            shake,
            recording: false,
            magnify_active: false,
            excluded_apps,
            blocked: false,
            track_apps,
            observed_apps: Vec::new(),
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
    pub fn configure(
        &self,
        enabled: bool,
        mut config: Highlight,
        mut shake: Shake,
        excluded_apps: Vec<String>,
        track_apps: bool,
    ) {
        config.sanitize();
        shake.sanitize();
        {
            let mut control = self.shared.lock().unwrap();
            control.enabled = enabled;
            control.config = config;
            control.shake = shake;
            control.excluded_apps = excluded_apps;
            control.track_apps = track_apps;
            control.capture_epoch = control.capture_epoch.wrapping_add(1);
        }
        unsafe {
            PostThreadMessageW(self.thread_id, WM_APP + 48, 0, 0);
        }
    }
    pub fn take_observed_apps(&self) -> Vec<String> {
        std::mem::take(&mut self.shared.lock().unwrap().observed_apps)
    }

    pub fn preview(&self) {
        unsafe {
            PostThreadMessageW(self.thread_id, HIGHLIGHT, 0, 0);
        }
    }
    pub fn preview_shake(&self) {
        unsafe {
            PostThreadMessageW(self.thread_id, SHAKE, 0, 0);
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
struct TrackingWorker {
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}

impl TrackingWorker {
    fn start(shared: Shared) -> io::Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop);
        let worker = thread::Builder::new()
            .name("cursor-app-tracking".into())
            .spawn(move || {
                let mut seen = std::collections::BTreeSet::new();
                let mut last_scan: Option<Instant> = None;
                while !worker_stop.load(Ordering::Acquire) {
                    let tracking = shared.lock().unwrap().track_apps;
                    if tracking
                        && last_scan.is_none_or(|tick| tick.elapsed() >= Duration::from_secs(3))
                    {
                        last_scan = Some(Instant::now());
                        let paths = crate::exclusions::running_paths();
                        let running: std::collections::BTreeSet<_> =
                            paths.iter().map(|path| path.to_lowercase()).collect();
                        seen.retain(|path| running.contains(path));
                        let notify = {
                            let mut control = shared.lock().unwrap();
                            let mut changed = false;
                            if control.track_apps {
                                for path in paths {
                                    if seen.insert(path.to_lowercase()) {
                                        control.observed_apps.push(path);
                                        changed = true;
                                    }
                                }
                            }
                            changed.then(|| (control.ctx.clone(), control.window))
                        };
                        if let Some((ctx, window)) = notify {
                            ctx.request_repaint();
                            unsafe {
                                PostMessageW(window as _, WM_PAINT, 0, 0);
                            }
                        }
                    }
                    if !tracking {
                        last_scan = None;
                    }
                    thread::sleep(Duration::from_millis(250));
                }
            })?;
        Ok(Self {
            stop,
            worker: Some(worker),
        })
    }
}

impl Drop for TrackingWorker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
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
                let mut shake = crate::shake::Detector::default();
                let mut epoch = 0;
                let mut previous_point = None;
                let mut foreground = crate::exclusions::Foreground::default();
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
                    let mut fire_shake = false;
                    let mut exclusion_changed = false;
                    let foreground_path = foreground.path();
                    let cursor = cursor_info();
                    let point = cursor
                        .as_ref()
                        .map(|cursor| (cursor.ptScreenPos.x, cursor.ptScreenPos.y));
                    let follow;

                    {
                        let mut control = shared.lock().unwrap();
                        let blocked = foreground_path.is_some_and(|path| {
                            crate::exclusions::matches(path, &control.excluded_apps)
                        });
                        if blocked != control.blocked {
                            control.blocked = blocked;
                            control.capture_epoch = control.capture_epoch.wrapping_add(1);
                            taps = Taps::default();
                            shake.clear();
                            exclusion_changed = true;
                        }
                        follow =
                            control.magnify_active && point.is_some() && point != previous_point;
                        if epoch != control.capture_epoch {
                            shake = crate::shake::Detector::default();
                            epoch = control.capture_epoch;
                        }
                        if control.shake.enabled && !control.recording && !control.blocked {
                            if let Some(cursor) = cursor {
                                fire_shake = shake.sample(
                                    [cursor.ptScreenPos.x as f32, cursor.ptScreenPos.y as f32],
                                    Instant::now(),
                                    &control.shake,
                                );
                            } else {
                                shake.clear();
                            }
                        } else {
                            shake.clear();
                        }
                        for down in [false, true] {
                            for key in 8..=254 {
                                if current[key] != previous[key] && current[key] == down {
                                    let recording = control.recording;
                                    if !control.blocked || recording {
                                        fire |= taps.key(
                                            key as u32,
                                            down,
                                            &mut control,
                                            Instant::now(),
                                        );
                                    }
                                    if recording && !control.recording {
                                        notify = Some(control.window);
                                    }
                                }
                            }
                        }
                    }
                    if exclusion_changed {
                        unsafe {
                            PostThreadMessageW(thread_id, WM_APP + 53, 0, 0);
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
                    if fire_shake {
                        unsafe {
                            PostThreadMessageW(thread_id, SHAKE, 0, 0);
                        }
                    }
                    if follow {
                        unsafe {
                            PostThreadMessageW(thread_id, FOLLOW_CURSOR, 0, 0);
                        }
                    }
                    previous_point = point;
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
    let mut initial = shared.lock().unwrap().config.clone();
    if initial.effect.motion() {
        initial.effect = Effect::Pulse;
    }
    let mut overlay = EffectOverlay::new(&initial)?;
    let mut message: MSG = unsafe { std::mem::zeroed() };
    unsafe {
        PeekMessageW(&mut message, ptr::null_mut(), 0, 0, PM_NOREMOVE);
    }
    let thread_id = unsafe { GetCurrentThreadId() };
    let _input = InputWorker::start(Arc::clone(&shared), thread_id)?;
    let _tracking = TrackingWorker::start(Arc::clone(&shared))?;
    let _ = ready.send(Ok(thread_id));
    let mut started: Option<Instant> = None;
    let mut shake_overlay = shake_effects::ShakeOverlay::default();
    let mut keyboard_extra = shake_effects::ShakeOverlay::default();
    let mut timer = 0;
    let result = loop {
        let status = unsafe { GetMessageW(&mut message, ptr::null_mut(), 0, 0) };
        if status == 0 {
            break Ok(());
        }
        if status == -1 {
            break Err(io::Error::last_os_error());
        }
        let (enabled, recording, config, shake, blocked) = {
            let control = shared.lock().unwrap();
            (
                control.enabled,
                control.recording,
                control.config.clone(),
                control.shake.clone(),
                control.blocked,
            )
        };
        keyboard_extra.configure(config.effect);
        let visible = cursor_visible();
        if !enabled || recording || !visible || blocked {
            started = None;
            overlay.hide();
            keyboard_extra.hide();
        } else if message.message == HIGHLIGHT {
            overlay.hide();
            if config.effect.motion() {
                started = None;
                if config.effect == Effect::Magnify && shake.effect == Effect::Magnify {
                    shake_overlay.hide();
                }
                keyboard_extra.activate(Instant::now());
            } else {
                started = Some(Instant::now());
                keyboard_extra.hide();
            }
            let (ctx, window) = {
                let control = shared.lock().unwrap();
                control.pulse.fetch_add(1, Ordering::Release);
                (control.ctx.clone(), control.window)
            };
            ctx.request_repaint();
            unsafe {
                PostMessageW(window as _, WM_PAINT, 0, 0);
            }
        }
        shake_overlay.configure(shake.effect);
        if !shake.enabled || recording || !visible || blocked {
            shake_overlay.hide();
        } else if message.message == SHAKE {
            if shake.effect == Effect::Magnify && config.effect == Effect::Magnify {
                keyboard_extra.hide();
            }
            shake_overlay.activate(Instant::now());
        }
        if message.message == FOLLOW_CURSOR {
            if keyboard_extra.active() && config.effect == Effect::Magnify {
                if let Err(error) = keyboard_extra.follow() {
                    break Err(error);
                }
            }
            if shake_overlay.active() && shake.effect == Effect::Magnify {
                if let Err(error) = shake_overlay.follow() {
                    break Err(error);
                }
            }
        }
        if matches!(message.message, WM_TIMER | HIGHLIGHT | SHAKE) {
            if config.effect.motion() {
                started = None;
                overlay.hide();
            }
            if let Some(start) = started {
                let progress = start.elapsed().as_secs_f32() * 1000.0 / config.duration_ms as f32;
                if progress >= 1.0 {
                    started = None;
                    overlay.hide();
                } else if let Err(error) = overlay.draw(progress, &config) {
                    break Err(error);
                }
            }
            if keyboard_extra.active() {
                let extra = Shake {
                    style: config.style.clone(),
                    ..Shake::default()
                };
                if let Err(error) = keyboard_extra.draw(Instant::now(), &extra) {
                    break Err(error);
                }
            }
            if shake_overlay.active() {
                if let Err(error) = shake_overlay.draw(Instant::now(), &shake) {
                    break Err(error);
                }
            }
        }
        if started.is_some() || shake_overlay.active() || keyboard_extra.active() {
            if timer == 0 {
                timer = unsafe { SetTimer(ptr::null_mut(), 0, 16, None) };
                if timer == 0 {
                    break Err(io::Error::last_os_error());
                }
            }
        } else if timer != 0 {
            unsafe {
                KillTimer(ptr::null_mut(), timer);
            }
            timer = 0;
        }
        shared.lock().unwrap().magnify_active = (keyboard_extra.active()
            && config.effect == Effect::Magnify)
            || (shake_overlay.active() && shake.effect == Effect::Magnify);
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
    height: i32,
    window: HWND,
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    pixels: *mut u32,
}

impl Overlay {
    fn new(size: i32) -> io::Result<Self> {
        Self::rectangle(size, size)
    }
    fn rectangle(size: i32, height: i32) -> io::Result<Self> {
        let mut overlay = Self {
            size,
            height,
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
                height,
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
            info.bmiHeader.biHeight = -height;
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
        self.draw_with_opacity(progress, config, 255)
    }

    fn draw_with_opacity(
        &mut self,
        progress: f32,
        config: &Highlight,
        opacity: u8,
    ) -> io::Result<()> {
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
            SourceConstantAlpha: opacity,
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
            shake: Shake::default(),
            recording: false,
            magnify_active: false,
            excluded_apps: Vec::new(),
            blocked: false,
            track_apps: false,
            observed_apps: Vec::new(),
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

fn envelope(progress: f32) -> f32 {
    (progress / 0.1).clamp(0.0, 1.0) * ((1.0 - progress) / 0.25).clamp(0.0, 1.0)
}

fn pointer() -> io::Result<POINT> {
    let mut point: POINT = unsafe { std::mem::zeroed() };
    if unsafe { GetCursorPos(&mut point) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(point)
    }
}

impl Overlay {
    fn paint(
        &mut self,
        origin: POINT,
        opacity: u8,
        pixel: impl Fn(i32, i32) -> u32,
    ) -> io::Result<()> {
        let pixels = unsafe {
            std::slice::from_raw_parts_mut(self.pixels, (self.size * self.height) as usize)
        };
        for y in 0..self.height {
            for x in 0..self.size {
                pixels[(y * self.size + x) as usize] = pixel(x, y);
            }
        }
        self.present(
            origin,
            opacity,
            SIZE {
                cx: self.size,
                cy: self.height,
            },
        )
    }

    fn reposition(&self, origin: POINT) -> io::Result<()> {
        if unsafe {
            UpdateLayeredWindow(
                self.window,
                ptr::null_mut(),
                &origin,
                ptr::null(),
                ptr::null_mut(),
                ptr::null(),
                0,
                ptr::null(),
                0,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    fn present(&self, origin: POINT, opacity: u8, size: SIZE) -> io::Result<()> {
        if !cursor_visible() {
            self.hide();
            return Ok(());
        }
        let source = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: opacity,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            if UpdateLayeredWindow(
                self.window,
                ptr::null_mut(),
                &origin,
                &size,
                self.dc,
                &source,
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

fn desktop_rect() -> RECT {
    let left = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) };
    let top = unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) };
    RECT {
        left,
        top,
        right: left + unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) },
        bottom: top + unsafe { GetSystemMetrics(SM_CYVIRTUALSCREEN) },
    }
}

fn spotlight_hole(point: POINT, bounds: RECT, radius: i32) -> RECT {
    RECT {
        left: (point.x - bounds.left - radius).clamp(0, bounds.right - bounds.left),
        top: (point.y - bounds.top - radius).clamp(0, bounds.bottom - bounds.top),
        right: (point.x - bounds.left + radius + 1).clamp(0, bounds.right - bounds.left),
        bottom: (point.y - bounds.top + radius + 1).clamp(0, bounds.bottom - bounds.top),
    }
}

struct Spotlight {
    surface: Overlay,
    bounds: RECT,
    previous: Option<RECT>,
    last_alpha: Option<u8>,
}
impl Spotlight {
    fn new(_config: &Highlight) -> io::Result<Self> {
        let bounds = desktop_rect();
        let width = bounds.right - bounds.left;
        let height = bounds.bottom - bounds.top;
        if width <= 0 || height <= 0 {
            return Err(io::Error::other("The desktop dimensions are unavailable."));
        }
        let surface = Overlay::rectangle(width, height)?;
        unsafe {
            std::slice::from_raw_parts_mut(surface.pixels, width as usize * height as usize)
                .fill(0xff000000);
        }
        Ok(Self {
            surface,
            bounds,
            previous: None,
            last_alpha: None,
        })
    }
    fn hide(&self) {
        self.surface.hide();
    }
    fn draw(&mut self, progress: f32, config: &Highlight) -> io::Result<()> {
        let bounds = desktop_rect();
        if (bounds.left, bounds.top, bounds.right, bounds.bottom)
            != (
                self.bounds.left,
                self.bounds.top,
                self.bounds.right,
                self.bounds.bottom,
            )
        {
            self.hide();
            *self = Self::new(config)?;
        }
        if !cursor_visible() {
            self.hide();
            return Ok(());
        }
        let point = pointer()?;
        let width = self.surface.size as usize;
        let pixels = unsafe {
            std::slice::from_raw_parts_mut(
                self.surface.pixels,
                width * self.surface.height as usize,
            )
        };
        if let Some(previous) = self.previous {
            for y in previous.top..previous.bottom {
                pixels[y as usize * width + previous.left as usize
                    ..y as usize * width + previous.right as usize]
                    .fill(0xff000000);
            }
        }
        let hole = spotlight_hole(
            point,
            self.bounds,
            (config.spotlight_size / 2 + config.softness + 2) as i32,
        );
        let cx = point.x - self.bounds.left;
        let cy = point.y - self.bounds.top;
        for y in hole.top..hole.bottom {
            for x in hole.left..hole.right {
                let distance = ((x - cx) as f32).hypot((y - cy) as f32);
                let edge = ((distance - config.spotlight_size as f32 / 2.0)
                    / config.softness.max(1) as f32)
                    .clamp(0.0, 1.0);
                pixels[y as usize * width + x as usize] = ((edge * 255.0) as u32) << 24;
            }
        }
        let alpha = (config.dimming as f32 * 2.55 * envelope(progress)) as u8;
        let full = RECT {
            left: 0,
            top: 0,
            right: self.surface.size,
            bottom: self.surface.height,
        };
        let dirty = if self.last_alpha != Some(alpha) || self.previous.is_none() {
            full
        } else {
            let previous = self.previous.unwrap();
            RECT {
                left: previous.left.min(hole.left),
                top: previous.top.min(hole.top),
                right: previous.right.max(hole.right),
                bottom: previous.bottom.max(hole.bottom),
            }
        };
        let origin = POINT {
            x: self.bounds.left,
            y: self.bounds.top,
        };
        let source = POINT { x: 0, y: 0 };
        let size = SIZE {
            cx: self.surface.size,
            cy: self.surface.height,
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: alpha,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let update = UPDATELAYEREDWINDOWINFO {
            cbSize: std::mem::size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
            hdcDst: ptr::null_mut(),
            pptDst: &origin,
            psize: &size,
            hdcSrc: self.surface.dc,
            pptSrc: &source,
            crKey: 0,
            pblend: &blend,
            dwFlags: ULW_ALPHA,
            prcDirty: &dirty,
        };
        unsafe {
            if UpdateLayeredWindowIndirect(self.surface.window, &update) == 0 {
                return Err(io::Error::last_os_error());
            }
            SetWindowPos(
                self.surface.window,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
        self.previous = Some(hole);
        self.last_alpha = Some(alpha);
        Ok(())
    }
}
struct Crosshair {
    horizontal: Option<Overlay>,
    vertical: Option<Overlay>,
}
impl Crosshair {
    fn hide(&self) {
        if let Some(window) = &self.horizontal {
            window.hide();
        }
        if let Some(window) = &self.vertical {
            window.hide();
        }
    }
    fn draw(&mut self, progress: f32, config: &Highlight) -> io::Result<()> {
        let point = pointer()?;
        let left = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) };
        let top = unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) };
        let width = if config.crosshair_fullscreen {
            unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) }
        } else {
            config.crosshair_length as i32
        };
        let height = if config.crosshair_fullscreen {
            unsafe { GetSystemMetrics(SM_CYVIRTUALSCREEN) }
        } else {
            config.crosshair_length as i32
        };
        let thickness = config.crosshair_width as i32;
        if width <= 0 || height <= 0 {
            return Ok(());
        }
        if self
            .horizontal
            .as_ref()
            .is_none_or(|window| window.size != width || window.height != thickness)
        {
            self.horizontal = Some(Overlay::rectangle(width, thickness)?);
        }
        if self
            .vertical
            .as_ref()
            .is_none_or(|window| window.size != thickness || window.height != height)
        {
            self.vertical = Some(Overlay::rectangle(thickness, height)?);
        }
        let origin_x = if config.crosshair_fullscreen {
            left
        } else {
            point.x - width / 2
        };
        let origin_y = if config.crosshair_fullscreen {
            top
        } else {
            point.y - height / 2
        };
        let gap = config.crosshair_gap as i32;
        let color = config.crosshair_color;
        let pixel =
            0xff000000 | ((color[0] as u32) << 16) | ((color[1] as u32) << 8) | color[2] as u32;
        let alpha = (config.crosshair_opacity as f32 * 2.55 * envelope(progress)) as u8;
        self.horizontal.as_mut().unwrap().paint(
            POINT {
                x: origin_x,
                y: point.y - thickness / 2,
            },
            alpha,
            |x, _| {
                if (origin_x + x - point.x).abs() <= gap {
                    0
                } else {
                    pixel
                }
            },
        )?;
        self.vertical.as_mut().unwrap().paint(
            POINT {
                x: point.x - thickness / 2,
                y: origin_y,
            },
            alpha,
            |_, y| {
                if (origin_y + y - point.y).abs() <= gap {
                    0
                } else {
                    pixel
                }
            },
        )
    }
}

fn shape_pixels(
    width: i32,
    height: i32,
    offset: [f32; 2],
    segments: &[crate::effect_shapes::Segment],
) -> Vec<u32> {
    let mut pixels = vec![0_u32; (width * height) as usize];
    for shape in segments {
        let padding = shape.radius + 5.0;
        let left = ((shape.a[0].min(shape.b[0]) + offset[0] - padding).floor() as i32).max(0);
        let right = ((shape.a[0].max(shape.b[0]) + offset[0] + padding).ceil() as i32).min(width);
        let top = ((shape.a[1].min(shape.b[1]) + offset[1] - padding).floor() as i32).max(0);
        let bottom = ((shape.a[1].max(shape.b[1]) + offset[1] + padding).ceil() as i32).min(height);
        for y in top..bottom {
            for x in left..right {
                let distance =
                    shape.distance(x as f32 + 0.5 - offset[0], y as f32 + 0.5 - offset[1]);
                let solid = (shape.radius + 0.5 - distance).clamp(0.0, 1.0);
                let glow = (1.0 - (distance - shape.radius).max(0.0) / 4.0)
                    .max(0.0)
                    .powi(2)
                    * 0.18;
                let alpha = (solid + glow).min(1.0) * shape.alpha;
                let pixel = &mut pixels[(y * width + x) as usize];
                let opacity = (alpha * 255.0) as u32;
                if opacity > (*pixel >> 24) {
                    let rgb = shape.color;
                    *pixel = (opacity << 24)
                        | (((rgb[0] as f32 * alpha) as u32) << 16)
                        | (((rgb[1] as f32 * alpha) as u32) << 8)
                        | (rgb[2] as f32 * alpha) as u32;
                }
            }
        }
    }
    pixels
}

struct ShapeOverlay {
    surface: Overlay,
    effect: Effect,
}

impl ShapeOverlay {
    fn size(config: &Highlight) -> i32 {
        (crate::effect_shapes::extent(config).ceil() as i32) * 2 + 1
    }

    fn new(config: &Highlight) -> io::Result<Self> {
        Ok(Self {
            surface: Overlay::new(Self::size(config))?,
            effect: config.effect,
        })
    }

    fn draw(&mut self, progress: f32, config: &Highlight) -> io::Result<()> {
        self.draw_with_opacity(progress, config, 255)
    }

    fn draw_with_opacity(
        &mut self,
        progress: f32,
        config: &Highlight,
        opacity: u8,
    ) -> io::Result<()> {
        self.draw_with_alpha(
            progress,
            config,
            (envelope(progress) * opacity as f32) as u8,
        )
    }

    fn draw_with_alpha(
        &mut self,
        progress: f32,
        config: &Highlight,
        opacity: u8,
    ) -> io::Result<()> {
        let size = self.surface.size;
        let center = size as f32 / 2.0;
        let pixels = shape_pixels(
            size,
            size,
            [center, center],
            &crate::effect_shapes::segments(config, progress),
        );
        let point = pointer()?;
        self.surface.paint(
            POINT {
                x: point.x - size / 2,
                y: point.y - size / 2,
            },
            opacity,
            |x, y| pixels[(y * size + x) as usize],
        )
    }
}

enum EffectOverlay {
    Pulse(Overlay),
    Spotlight(Spotlight),
    Crosshair(Crosshair),
    Shapes(ShapeOverlay),
}
impl EffectOverlay {
    fn new(config: &Highlight) -> io::Result<Self> {
        match config.effect {
            Effect::Pulse => Ok(Self::Pulse(Overlay::new(config.diameter as i32 + 40)?)),
            Effect::Spotlight => Ok(Self::Spotlight(Spotlight::new(config)?)),
            Effect::Crosshair => Ok(Self::Crosshair(Crosshair {
                horizontal: None,
                vertical: None,
            })),
            Effect::Orbit | Effect::FocusBrackets => Ok(Self::Shapes(ShapeOverlay::new(config)?)),
            Effect::Magnify | Effect::Halo | Effect::Trail => Err(io::Error::other(
                "This effect requires the motion renderer.",
            )),
        }
    }
    fn hide(&self) {
        match self {
            Self::Pulse(window) => window.hide(),
            Self::Spotlight(windows) => windows.hide(),
            Self::Crosshair(windows) => windows.hide(),
            Self::Shapes(window) => window.surface.hide(),
        }
    }
    fn draw(&mut self, progress: f32, config: &Highlight) -> io::Result<()> {
        let rebuild = match &*self {
            Self::Pulse(window) => {
                config.effect != Effect::Pulse || window.size != config.diameter as i32 + 40
            }
            Self::Spotlight(_) => config.effect != Effect::Spotlight,
            Self::Crosshair(_) => config.effect != Effect::Crosshair,
            Self::Shapes(window) => {
                window.effect != config.effect || window.surface.size != ShapeOverlay::size(config)
            }
        };
        if rebuild {
            self.hide();
            *self = Self::new(config)?;
        }
        match self {
            Self::Pulse(window) => window.draw(progress, config),
            Self::Spotlight(windows) => windows.draw(progress, config),
            Self::Crosshair(windows) => windows.draw(progress, config),
            Self::Shapes(window) => window.draw(progress, config),
        }
    }
}

#[cfg(test)]
mod effect_animation_tests {
    use super::*;
    #[test]
    fn spotlight_hole_clips_to_desktop_with_negative_origin() {
        let bounds = RECT {
            left: -1920,
            top: -200,
            right: 1920,
            bottom: 1080,
        };
        let hole = spotlight_hole(POINT { x: -1910, y: -190 }, bounds, 100);
        assert_eq!(
            (hole.left, hole.top, hole.right, hole.bottom),
            (0, 0, 111, 111)
        );
        let hole = spotlight_hole(POINT { x: 1919, y: 1079 }, bounds, 100);
        assert_eq!(
            (hole.left, hole.top, hole.right, hole.bottom),
            (3739, 1179, 3840, 1280)
        );
    }
    #[test]
    fn fade_starts_and_ends_transparent_without_overshoot() {
        assert_eq!(envelope(0.0), 0.0);
        assert_eq!(envelope(1.0), 0.0);
        assert_eq!(envelope(0.5), 1.0);
        for step in 0..=100 {
            assert!((0.0..=1.0).contains(&envelope(step as f32 / 100.0)));
        }
    }
}

pub(crate) fn app_icon_image(icon: HICON) -> Option<eframe::egui::ColorImage> {
    let surface = magnify::capture_pixels(icon, 32, 32).ok()?;
    let pixels = unsafe { std::slice::from_raw_parts(surface.pixels, 1024) };
    Some(eframe::egui::ColorImage {
        size: [32, 32],
        pixels: pixels
            .iter()
            .map(|pixel| {
                eframe::egui::Color32::from_rgba_premultiplied(
                    (pixel >> 16) as u8,
                    (pixel >> 8) as u8,
                    *pixel as u8,
                    (pixel >> 24) as u8,
                )
            })
            .collect(),
    })
}
