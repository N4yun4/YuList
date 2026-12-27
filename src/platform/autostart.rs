//! "Start with Windows" through the current user's Run key.

use std::ffi::OsString;
use std::io;
use std::path::Path;

use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW,
    RegSetKeyValueW,
};

use super::wide;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

/// Registers `exe` under the value `name`, or removes the value when `exe` is `None`.
pub fn set(name: &str, exe: Option<&Path>) -> io::Result<()> {
    // `wide` strings end at the first NUL, which would silently cut the text.
    let has_nul = |text: &[u8]| text.contains(&0);
    if has_nul(name.as_bytes()) || exe.is_some_and(|e| has_nul(e.as_os_str().as_encoded_bytes())) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let (key, name) = (wide(RUN_KEY), wide(name));
    let status = match exe {
        Some(exe) => {
            let mut command = OsString::from("\"");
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
    if name.contains('\0') {
        return None;
    }
    let (key, name) = (wide(RUN_KEY), wide(name));
    let mut buffer = Vec::<u16>::new();
    let mut bytes = 0u32;
    loop {
        let data = if buffer.is_empty() {
            std::ptr::null_mut()
        } else {
            buffer.as_mut_ptr().cast()
        };
        // SAFETY: the strings are NUL-terminated; `data` is either null, which asks
        // for the size only, or `buffer`, which holds at least `bytes` bytes.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                data,
                &mut bytes,
            )
        };
        match status {
            ERROR_SUCCESS if !data.is_null() => break,
            // `bytes` now holds the size needed; the value may also have just grown.
            ERROR_SUCCESS | ERROR_MORE_DATA => buffer.resize((bytes as usize).div_ceil(2), 0),
            _ => return None,
        }
    }
    let text = &buffer[..bytes as usize / 2];
    let text = text.strip_suffix(&[0]).unwrap_or(text);
    Some(String::from_utf16_lossy(text))
}

/// Whether the user switched the program `name` off in the Windows settings or the Task Manager.
/// Windows then does not start it, whatever the Run key says. That choice is only read here.
pub fn switched_off(name: &str) -> bool {
    if name.contains('\0') {
        return false;
    }
    let (key, name) = (wide(APPROVED_KEY), wide(name));
    // Windows writes 12 bytes. The first one is odd for "off".
    let mut data = [0u8; 64];
    let mut bytes = size_of_val(&data) as u32;
    // SAFETY: the strings are NUL-terminated and `bytes` is the size of `data`.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_BINARY,
            std::ptr::null_mut(),
            data.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    status == ERROR_SUCCESS && bytes > 0 && data[0] % 2 == 1
}
