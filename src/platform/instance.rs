//! Only one YuList per logon session.

use std::path::PathBuf;

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM,
    MAX_PATH,
};
use windows_sys::Win32::System::Threading::{
    CreateMutexW, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SW_RESTORE,
    SetForegroundWindow, ShowWindowAsync,
};
use windows_sys::core::BOOL;

use super::wide;

const WINDOW_TITLE: &str = "YuList";

/// Holds the instance lock until dropped.
pub struct InstanceGuard(HANDLE);

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: the handle came from CreateMutexW and is closed only here.
            unsafe { CloseHandle(self.0) };
        }
    }
}

/// `None` means another instance holds `name`; its window has been brought forward.
pub fn acquire(name: &str) -> Option<InstanceGuard> {
    debug_assert!(!name.contains('\0'), "a NUL would cut the mutex name short");
    let name = wide(format!(r"Local\{name}"));
    // SAFETY: `name` is NUL-terminated and outlives the call; null attributes are allowed.
    let (handle, error) = unsafe {
        let handle = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        (handle, GetLastError())
    };
    // Access is denied when the other instance runs elevated.
    let running = if handle.is_null() {
        error == ERROR_ACCESS_DENIED
    } else {
        error == ERROR_ALREADY_EXISTS
    };
    // Any other failure must not stop the app from starting.
    let guard = InstanceGuard(handle);
    if running {
        focus_existing_window();
        return None;
    }
    Some(guard)
}

fn focus_existing_window() {
    let Some(own_exe) = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_ascii_lowercase()))
    else {
        return;
    };
    let mut search = Search {
        own_exe,
        found: std::ptr::null_mut(),
    };
    // SAFETY: the callback only uses the pointer during this call, while `search` is alive.
    unsafe { EnumWindows(Some(match_window), &raw mut search as LPARAM) };
    if search.found.is_null() {
        return;
    }
    // SAFETY: these calls accept any window handle and fail harmlessly if it is gone.
    unsafe {
        if IsIconic(search.found) != 0 {
            // `ShowWindow` would wait for the other process, forever if that one hangs.
            ShowWindowAsync(search.found, SW_RESTORE);
        }
        SetForegroundWindow(search.found);
    }
}

struct Search {
    own_exe: std::ffi::OsString,
    found: HWND,
}

unsafe extern "system" fn match_window(window: HWND, param: LPARAM) -> BOOL {
    // SAFETY: `param` is the `Search` that `focus_existing_window` passed to EnumWindows.
    let search = unsafe { &mut *(param as *mut Search) };
    let mut title = [0u16; 16];
    let mut process = 0;
    // SAFETY: the buffer length matches the pointer, and `process` is a valid out pointer.
    let length = unsafe {
        GetWindowThreadProcessId(window, &mut process);
        if IsWindowVisible(window) == 0 {
            return 1;
        }
        GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32)
    };
    let titled = String::from_utf16_lossy(&title[..length.max(0) as usize]) == WINDOW_TITLE;
    if titled
        && process != std::process::id()
        && exe_of(process).and_then(|p| p.file_name().map(|n| n.to_ascii_lowercase()))
            == Some(search.own_exe.clone())
    {
        search.found = window;
        return 0;
    }
    1
}

fn exe_of(process: u32) -> Option<PathBuf> {
    let mut buffer = [0u16; MAX_PATH as usize * 2];
    let mut length = buffer.len() as u32;
    // SAFETY: the handle is checked and closed; `length` carries the buffer size in and out.
    let ok = unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process);
        if handle.is_null() {
            return None;
        }
        let ok = QueryFullProcessImageNameW(handle, 0, buffer.as_mut_ptr(), &mut length);
        CloseHandle(handle);
        ok
    };
    (ok != 0).then(|| String::from_utf16_lossy(&buffer[..length as usize]).into())
}
