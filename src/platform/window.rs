//! What Slint does not offer for the app window.

use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONULL, MonitorFromRect};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::EnumThreadWindows;
use windows_sys::core::BOOL;

/// Height of the strip a window is dragged by, in physical pixels.
const TITLE_BAR: i32 = 32;

/// Whether the title bar of a window placed there could be reached with the mouse.
pub fn is_reachable(x: i32, y: i32, width: u32) -> bool {
    let Ok(width) = i32::try_from(width) else {
        return false;
    };
    // Half the bar: a few pixels at the edge of a screen are not enough to grab.
    let bar = RECT {
        left: x.saturating_add(width / 4),
        top: y.saturating_add(TITLE_BAR / 2),
        right: x.saturating_add(width / 4 * 3),
        bottom: y.saturating_add(TITLE_BAR),
    };
    // SAFETY: `bar` is a valid rectangle that outlives the call.
    !unsafe { MonitorFromRect(&bar, MONITOR_DEFAULTTONULL) }.is_null()
}

/// Colours the title bars of this thread's windows. Without it they follow Windows,
/// whatever theme the app shows.
pub fn set_dark_title_bar(dark: bool) {
    // SAFETY: the callback has the expected signature and takes the flag by value.
    unsafe {
        EnumThreadWindows(
            GetCurrentThreadId(),
            Some(set_title_bar),
            LPARAM::from(dark),
        )
    };
}

unsafe extern "system" fn set_title_bar(window: HWND, dark: LPARAM) -> BOOL {
    let dark = dark as BOOL;
    // SAFETY: `window` comes from the enumeration, and the attribute is one BOOL.
    unsafe {
        DwmSetWindowAttribute(
            window,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&raw const dark).cast(),
            size_of::<BOOL>() as u32,
        );
    }
    1
}
