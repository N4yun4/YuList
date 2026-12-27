//! Handing things over to Windows: opening links and folders, and file dialogs.

use std::io;
use std::path::{Path, PathBuf};

use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use super::wide;

/// Opens an existing folder or an `https://` link. Anything else is `InvalidInput`,
/// so that stored or imported text can never start a program.
pub fn open(target: &str) -> io::Result<()> {
    let link = target
        .strip_prefix("https://")
        .is_some_and(|rest| !rest.is_empty())
        && !target.chars().any(char::is_control);
    let (verb, file) = if link {
        ("open", wide(target))
    } else if Path::new(target).is_dir() {
        // The trailing separator and "explore" stop Windows from running a
        // same-named program that sits next to the folder.
        let mut folder = std::path::absolute(target)?.into_os_string();
        folder.push("\\");
        ("explore", wide(folder))
    } else {
        return Err(io::ErrorKind::InvalidInput.into());
    };
    let verb = wide(verb);
    // SAFETY: both strings are NUL-terminated; the other arguments may be null.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    // ShellExecuteW reports success as a value above 32.
    if result as usize > 32 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

fn json_dialog() -> rfd::FileDialog {
    rfd::FileDialog::new().add_filter("JSON", &["json"])
}

/// Blocks until the user answers: call from a worker thread.
pub fn pick_save(default_name: &str) -> Option<PathBuf> {
    json_dialog().set_file_name(default_name).save_file()
}

/// Blocks until the user answers: call from a worker thread.
pub fn pick_open() -> Option<PathBuf> {
    json_dialog().pick_file()
}
