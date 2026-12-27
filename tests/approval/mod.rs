//! Plays the part of the Task Manager, which writes here when the user switches a program that
//! starts with Windows on or off. Only for the made-up names of tests.

use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_BINARY, RegDeleteKeyValueW, RegSetKeyValueW,
};

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// The user's choice for one program, removed even when an assertion fails.
pub struct Approval(String);

impl Approval {
    pub fn new(name: &str) -> Approval {
        assert!(name.starts_with("YuList-test-"));
        Approval(name.to_owned())
    }

    pub fn write(&self, data: &[u8]) {
        let (key, name) = (wide(KEY), wide(&self.0));
        // SAFETY: both strings are NUL-terminated and the length is that of `data`.
        let status = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                REG_BINARY,
                data.as_ptr().cast(),
                data.len() as u32,
            )
        };
        assert_eq!(status, ERROR_SUCCESS);
    }

    pub fn switch(&self, on: bool) {
        // The rest is the time of switching off.
        self.write(&[if on { 2 } else { 3 }, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8]);
    }
}

impl Drop for Approval {
    fn drop(&mut self) {
        let (key, name) = (wide(KEY), wide(&self.0));
        // SAFETY: both strings are NUL-terminated.
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) };
    }
}
