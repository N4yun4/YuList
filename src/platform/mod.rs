//! Windows integration. The UI calls these and holds no Windows code of its own.

pub mod autostart;
pub mod instance;
pub mod shell;
pub mod system;
pub mod window;

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

/// NUL-terminated UTF-16, as the Windows API expects.
pub(crate) fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain([0]).collect()
}
