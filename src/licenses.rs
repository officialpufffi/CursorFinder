use std::{fs, os::windows::ffi::OsStrExt, path::PathBuf, ptr, sync::OnceLock};
use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};

const HTML: &str = include_str!("../THIRD_PARTY_LICENSES.html");
static DIRECTORY: OnceLock<PathBuf> = OnceLock::new();

pub fn open() -> Result<(), String> {
    let directory = DIRECTORY.get_or_init(|| {
        let time = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "CursorFinder-licenses-{}-{time}",
            std::process::id()
        ))
    });
    fs::create_dir_all(directory).map_err(|_| "Could not open the license overview.")?;
    let path = directory.join("CursorFinder-Licenses.html");
    fs::write(&path, HTML).map_err(|_| "Could not open the license overview.")?;
    let file: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let action: Vec<u16> = "open".encode_utf16().chain(Some(0)).collect();
    let result = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            action.as_ptr(),
            file.as_ptr(),
            ptr::null(),
            ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if result as isize <= 32 {
        return Err("Could not open the license overview.".into());
    }
    Ok(())
}
