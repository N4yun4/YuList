//! "Start with Windows" through the current user's Run key.

use std::io;
use std::path::Path;

use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};

use super::wide;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// Registers `exe` under the value `name`, or removes the value when `exe` is `None`.
pub fn set(name: &str, exe: Option<&Path>) -> io::Result<()> {
    let (key, name) = (wide(RUN_KEY), wide(name));
    let status = match exe {
        Some(exe) => {
            let mut command = std::ffi::OsString::from("\"");
            command.push(exe);
            command.push("\"");
            let data = wide(command);
            // SAFETY: all strings are NUL-terminated and the byte count covers `data` exactly.
            unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    key.as_ptr(),
                    name.as_ptr(),
                    REG_SZ,
                    data.as_ptr().cast(),
                    size_of_val(data.as_slice()) as u32,
                )
            }
        }
        // SAFETY: both strings are NUL-terminated.
        None => unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) },
    };
    match status {
        ERROR_SUCCESS => Ok(()),
        ERROR_FILE_NOT_FOUND if exe.is_none() => Ok(()),
        code => Err(io::Error::from_raw_os_error(code as i32)),
    }
}

/// The command registered under `name`, if any.
pub fn get(name: &str) -> Option<String> {
    let (key, name) = (wide(RUN_KEY), wide(name));
    let mut buffer = [0u16; 1024];
    let mut bytes = size_of_val(&buffer) as u32;
    // SAFETY: the strings are NUL-terminated and `bytes` is the size of `buffer`.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let text = &buffer[..bytes as usize / 2];
    let text = text.strip_suffix(&[0]).unwrap_or(text);
    Some(String::from_utf16_lossy(text))
}
