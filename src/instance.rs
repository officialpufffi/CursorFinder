use std::{io, ptr};
use windows_sys::Win32::{
    Foundation::{CloseHandle, GetLastError, BOOL, ERROR_ALREADY_EXISTS, HANDLE, HWND, LPARAM},
    System::Threading::CreateMutexW,
    UI::WindowsAndMessaging::{
        EnumWindows, FindWindowW, GetPropW, PostMessageW, RemovePropW, SetForegroundWindow,
        SetPropW, ShowWindow, SW_RESTORE, WM_PAINT,
    },
};

pub struct Instance(HANDLE);

const WINDOW_MARKER: &str = "CursorFinder.SettingsWindow";
const OPEN_REQUEST: &str = "CursorFinder.ShowSettings";
const QUIT_REQUEST: &str = "CursorFinder.Quit";
const QUIT_SUPPORTED: &str = "CursorFinder.CanQuit";

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

pub struct SettingsWindow(HWND);

impl SettingsWindow {
    pub fn register(window: isize) -> io::Result<Self> {
        let window = window as HWND;
        if unsafe { SetPropW(window, wide(WINDOW_MARKER).as_ptr(), 1_usize as HANDLE) } == 0 {
            return Err(io::Error::last_os_error());
        }
        if unsafe { SetPropW(window, wide(QUIT_SUPPORTED).as_ptr(), 1_usize as HANDLE) } == 0 {
            unsafe {
                RemovePropW(window, wide(WINDOW_MARKER).as_ptr());
            }
            return Err(io::Error::last_os_error());
        }
        Ok(Self(window))
    }

    pub fn take_open_request(&self) -> bool {
        !unsafe { RemovePropW(self.0, wide(OPEN_REQUEST).as_ptr()) }.is_null()
    }

    pub fn take_quit_request(&self) -> bool {
        !unsafe { RemovePropW(self.0, wide(QUIT_REQUEST).as_ptr()) }.is_null()
    }
}

impl Drop for SettingsWindow {
    fn drop(&mut self) {
        unsafe {
            RemovePropW(self.0, wide(OPEN_REQUEST).as_ptr());
            RemovePropW(self.0, wide(QUIT_REQUEST).as_ptr());
            RemovePropW(self.0, wide(QUIT_SUPPORTED).as_ptr());
            RemovePropW(self.0, wide(WINDOW_MARKER).as_ptr());
        }
    }
}

unsafe extern "system" fn find_settings_window(window: HWND, data: LPARAM) -> BOOL {
    if !GetPropW(window, wide(WINDOW_MARKER).as_ptr()).is_null() {
        *(data as *mut HWND) = window;
        return 0;
    }
    1
}

fn show_existing_settings() {
    for _ in 0..20 {
        let mut window: HWND = ptr::null_mut();
        unsafe {
            EnumWindows(
                Some(find_settings_window),
                &mut window as *mut HWND as LPARAM,
            );
        }
        if window.is_null() {
            for title in crate::i18n::text_variants("CursorFinder Settings") {
                window = unsafe { FindWindowW(ptr::null(), wide(&title).as_ptr()) };
                if !window.is_null() {
                    break;
                }
            }
        }
        if !window.is_null() {
            unsafe {
                SetPropW(window, wide(OPEN_REQUEST).as_ptr(), 1_usize as HANDLE);
                ShowWindow(window, SW_RESTORE);
                SetForegroundWindow(window);
                PostMessageW(window, WM_PAINT, 0, 0);
            }
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

impl Instance {
    pub fn acquire() -> io::Result<Option<Self>> {
        let name: Vec<u16> = "Local\\CursorFinder.SingleInstance"
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        let already_running = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        let guard = Self(handle);
        if already_running {
            if !crate::autostart::background_start() {
                show_existing_settings();
            }
            drop(guard);
            return Ok(None);
        }
        Ok(Some(guard))
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
