use std::{io, os::windows::ffi::OsStrExt, path::Path, ptr};
use windows_sys::Win32::{
    Foundation::{ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_SUCCESS},
    System::Registry::*,
};

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const NAME: &str = "CursorFinder";

pub struct Status {
    pub enabled: bool,
    pub different_copy: bool,
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}

fn command(path: &Path, portable: bool) -> Vec<u16> {
    let mut result = vec![b'"' as u16];
    result.extend(path.as_os_str().encode_wide());
    result.push(b'"' as u16);
    result.extend(" --autostart".encode_utf16());
    if portable {
        result.extend(" --portable".encode_utf16());
    }
    result.push(0);
    result
}

fn current_command() -> io::Result<Vec<u16>> {
    Ok(command(
        &std::env::current_exe()?,
        std::env::args_os().any(|arg| arg == "--portable"),
    ))
}

pub fn background_start() -> bool {
    std::env::args_os().any(|arg| arg == "--autostart")
}

pub fn show_settings_on_launch() -> bool {
    !background_start()
        && (std::env::args_os().any(|arg| arg == "--show-settings")
            || crate::updater::installation_dir().is_none())
}

pub fn status() -> io::Result<Status> {
    let run = wide(RUN);
    let name = wide(NAME);
    let mut bytes = 0;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            run.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            ptr::null_mut(),
            ptr::null_mut(),
            &mut bytes,
        )
    };
    if result == ERROR_FILE_NOT_FOUND {
        return Ok(Status {
            enabled: false,
            different_copy: false,
        });
    }
    if result != ERROR_SUCCESS {
        return Err(io::Error::from_raw_os_error(result as i32));
    }
    let mut value = vec![0_u16; (bytes as usize / 2 + 1).max(1)];
    loop {
        let mut capacity = (value.len() * 2) as u32;
        let result = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                run.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_SZ,
                ptr::null_mut(),
                value.as_mut_ptr().cast(),
                &mut capacity,
            )
        };
        if result == ERROR_MORE_DATA {
            value.resize(capacity as usize / 2 + 1, 0);
            continue;
        }
        if result == ERROR_FILE_NOT_FOUND {
            return Ok(Status {
                enabled: false,
                different_copy: false,
            });
        }
        if result != ERROR_SUCCESS {
            return Err(io::Error::from_raw_os_error(result as i32));
        }
        value.truncate(capacity as usize / 2);
        while value.last() == Some(&0) {
            value.pop();
        }
        let mut expected = current_command()?;
        expected.pop();
        return Ok(Status {
            enabled: true,
            different_copy: value != expected,
        });
    }
}

struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            RegCloseKey(self.0);
        }
    }
}

pub fn set(enabled: bool) -> io::Result<Status> {
    let run = wide(RUN);
    let name = wide(NAME);
    let mut handle = ptr::null_mut();
    let result = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            run.as_ptr(),
            0,
            ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            ptr::null(),
            &mut handle,
            ptr::null_mut(),
        )
    };
    if result != ERROR_SUCCESS {
        return Err(io::Error::from_raw_os_error(result as i32));
    }
    let key = Key(handle);
    let result = if enabled {
        let command = current_command()?;
        unsafe {
            RegSetValueExW(
                key.0,
                name.as_ptr(),
                0,
                REG_SZ,
                command.as_ptr().cast(),
                (command.len() * 2) as u32,
            )
        }
    } else {
        unsafe { RegDeleteValueW(key.0, name.as_ptr()) }
    };
    if result != ERROR_SUCCESS && !(result == ERROR_FILE_NOT_FOUND && !enabled) {
        return Err(io::Error::from_raw_os_error(result as i32));
    }
    status()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_command_quotes_paths_and_preserves_portable_mode() {
        for portable in [false, true] {
            let value = command(Path::new("C:\\My Tools\\CursorFinder.exe"), portable);
            assert_eq!(value.last(), Some(&0));
            let text = String::from_utf16(&value[..value.len() - 1]).unwrap();
            assert_eq!(
                text,
                format!(
                    "\"C:\\My Tools\\CursorFinder.exe\" --autostart{}",
                    if portable { " --portable" } else { "" }
                )
            );
        }
    }
}
