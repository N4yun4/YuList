//! User preferences read from Windows, each with a fallback when unavailable.

use jiff::civil::Weekday;
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::Globalization::{
    GetLocaleInfoEx, LOCALE_IFIRSTDAYOFWEEK, LOCALE_RETURN_NUMBER,
};
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
};
use windows_sys::core::BOOL;

use super::wide;

/// Whether apps should be dark. Light when the setting is missing.
pub fn dark_mode() -> bool {
    let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let name = wide("AppsUseLightTheme");
    let mut light = 1u32;
    let mut bytes = size_of_val(&light) as u32;
    // SAFETY: the strings are NUL-terminated and `bytes` is the size of `light`.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&raw mut light).cast(),
            &mut bytes,
        )
    };
    status == ERROR_SUCCESS && light == 0
}

/// The "animation effects" accessibility setting. On when it cannot be read.
pub fn animations_enabled() -> bool {
    let mut enabled: BOOL = 1;
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL to the pointer.
    let ok = unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut enabled).cast(), 0)
    };
    ok == 0 || enabled != 0
}

/// The user's first day of the week, overrides included. Monday when unknown.
pub fn first_day_of_week() -> Weekday {
    let mut day = 0u32;
    // SAFETY: a null locale name is the user default; with LOCALE_RETURN_NUMBER the
    // buffer receives one u32, which is two UTF-16 units.
    let written = unsafe {
        GetLocaleInfoEx(
            std::ptr::null(),
            LOCALE_IFIRSTDAYOFWEEK | LOCALE_RETURN_NUMBER,
            (&raw mut day).cast(),
            2,
        )
    };
    // Windows counts from Monday = 0.
    if written == 0 {
        return Weekday::Monday;
    }
    Weekday::from_monday_zero_offset(day as i8).unwrap_or(Weekday::Monday)
}
