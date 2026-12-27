//! What Slint does not offer for the app window.

use std::num::NonZeroIsize;

use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawWindowHandle,
    Win32WindowHandle, WindowHandle,
};
use windows_sys::Win32::Foundation::{HANDLE, HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DwmSetWindowAttribute,
};
use windows_sys::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONULL, MonitorFromRect};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumThreadWindows, GWL_STYLE, GetWindowLongW, IsWindowVisible, PostMessageW, SC_MINIMIZE,
    SetPropW, WM_SYSCOMMAND, WS_CAPTION,
};
use windows_sys::core::BOOL;

/// Height of the strip a window is dragged by, in physical pixels. It is higher on a scaled
/// screen, but this much of it is always there.
const TITLE_BAR: i32 = 48;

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

/// The app window, for a dialog that belongs to it. A handle is only a number, so it can go to
/// the thread that shows the dialog.
#[derive(Clone, Copy)]
pub struct Owner(NonZeroIsize);

impl HasWindowHandle for Owner {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let handle = RawWindowHandle::Win32(Win32WindowHandle::new(self.0));
        // SAFETY: Windows checks the handle whenever it is used, and refuses one that is gone.
        Ok(unsafe { WindowHandle::borrow_raw(handle) })
    }
}

impl HasDisplayHandle for Owner {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Ok(DisplayHandle::windows())
    }
}

/// The window of this thread with a title bar. The event loop has one more that counts as visible.
pub fn main_window() -> Option<Owner> {
    let mut found: HWND = std::ptr::null_mut();
    // SAFETY: the callback only uses the pointer during this call, while `found` is alive.
    unsafe {
        EnumThreadWindows(
            GetCurrentThreadId(),
            Some(first_with_title_bar),
            &raw mut found as LPARAM,
        )
    };
    NonZeroIsize::new(found as isize).map(Owner)
}

unsafe extern "system" fn first_with_title_bar(window: HWND, found: LPARAM) -> BOOL {
    // SAFETY: `found` is the variable that `main_window` passed to EnumThreadWindows.
    unsafe {
        let style = GetWindowLongW(window, GWL_STYLE) as u32;
        if IsWindowVisible(window) == 0 || style & WS_CAPTION != WS_CAPTION {
            return 1;
        }
        *(found as *mut HWND) = window;
    }
    0
}

/// Slint takes back its own `minimized` when it is set while anything is animated, such as the
/// button that was clicked for it.
pub fn minimize() {
    if let Some(Owner(window)) = main_window() {
        // SAFETY: a message without pointers; Windows checks the handle.
        unsafe { PostMessageW(window.get() as HWND, WM_SYSCOMMAND, SC_MINIMIZE as usize, 0) };
    }
}

/// Gives this thread's windows a border in the theme of the app, which would follow Windows
/// otherwise. In Windows 11 the window also gets the round corners and the shadow that it lost
/// together with its title bar; Windows 10 does not know of them and refuses.
pub fn dress(dark: bool) {
    // SAFETY: the callback has the expected signature and takes the flag by value.
    unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(dress_one), LPARAM::from(dark)) };
}

unsafe extern "system" fn dress_one(window: HWND, dark: LPARAM) -> BOOL {
    let dark = dark as BOOL;
    let corners = DWMWCP_ROUND;
    // SAFETY: `window` comes from the enumeration, and the attributes are of these types.
    unsafe {
        DwmSetWindowAttribute(
            window,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&raw const dark).cast(),
            size_of::<BOOL>() as u32,
        );
        DwmSetWindowAttribute(
            window,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&raw const corners).cast(),
            size_of_val(&corners) as u32,
        );
        // Without a title bar, Windows takes a maximized window for a full screen one, and a
        // taskbar that hides itself would not come back.
        SetPropW(window, windows_sys::w!("NonRudeHWND"), 1 as HANDLE);
    }
    1
}
