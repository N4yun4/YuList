//! Handing things over to Windows: opening links and folders, and file dialogs.

use std::ffi::OsString;
use std::io;
use std::path::{Component, Path, PathBuf, Prefix};

use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use super::wide;
use super::window::Owner;

/// Opens an existing folder or an `https://` link. Anything else is `InvalidInput`,
/// so that stored or imported text can never start a program.
pub fn open(target: &str) -> io::Result<()> {
    let link = target
        .strip_prefix("https://")
        .is_some_and(|rest| !rest.is_empty())
        && !target.chars().any(char::is_control);
    let (verb, file) = if link {
        ("open", wide(target))
    } else {
        ("explore", wide(folder(target)?))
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

/// The argument that opens `target`, if it is an existing folder on a drive letter.
fn folder(target: &str) -> io::Result<OsString> {
    let refused = || io::Error::from(io::ErrorKind::InvalidInput);
    // `absolute` does no I/O. The order matters: merely asking whether a UNC path
    // is a folder connects to the server and can send it the user's credentials.
    let path = std::path::absolute(target).map_err(|_| refused())?;
    if !is_local_drive(&path) || !path.is_dir() {
        return Err(refused());
    }
    // The trailing separator and "explore" stop Windows from running a
    // same-named program that sits next to the folder.
    let mut folder = path.into_os_string();
    if !folder.as_encoded_bytes().ends_with(b"\\") {
        folder.push("\\");
    }
    Ok(folder)
}

/// With an owner the dialog stays in front of it, even of one that is always on top.
fn json_dialog(owner: Option<Owner>) -> rfd::FileDialog {
    let dialog = rfd::FileDialog::new().add_filter("JSON", &["json"]);
    match owner {
        Some(owner) => dialog.set_parent(&owner),
        None => dialog,
    }
}

/// Blocks until the user answers: call from a worker thread.
pub fn pick_save(default_name: &str, owner: Option<Owner>) -> Option<PathBuf> {
    json_dialog(owner).set_file_name(default_name).save_file()
}

/// Blocks until the user answers: call from a worker thread.
pub fn pick_open(owner: Option<Owner>) -> Option<PathBuf> {
    json_dialog(owner).pick_file()
}

fn is_local_drive(path: &Path) -> bool {
    matches!(
        path.components().next(),
        Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_argument_ends_in_exactly_one_separator() {
        let dir = tempfile::tempdir().unwrap();
        let plain = dir.path().to_str().unwrap();
        let expected = OsString::from(format!(r"{plain}\"));
        assert_eq!(folder(plain).unwrap(), expected);
        assert_eq!(folder(&format!(r"{plain}\")).unwrap(), expected);
        assert_eq!(folder(r"C:\").unwrap(), OsString::from(r"C:\"));
    }

    // Pure path checks: nothing here touches the file system or the network.
    #[test]
    fn only_drive_letter_paths_are_local() {
        for path in [r"C:\", r"C:\Users", r"\\?\C:\Users"] {
            assert!(is_local_drive(Path::new(path)), "{path}");
        }
        for path in [
            r"\\localhost\c$",
            "//localhost/c$",
            r"\\?\UNC\localhost\c$",
            r"\\.\pipe\x",
        ] {
            let absolute = std::path::absolute(path).unwrap();
            assert!(!is_local_drive(&absolute), "{path}");
        }
    }
}
