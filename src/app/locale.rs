//! App languages, and dates and day names taken from Windows' own locale data.

use jiff::civil::{Date, Time, Weekday};
use windows_sys::Win32::Foundation::SYSTEMTIME;
use windows_sys::Win32::Globalization::{
    DATE_LONGDATE, DATE_SHORTDATE, DATE_YEARMONTH, GetDateFormatEx, GetLocaleInfoEx,
    GetTimeFormatEx, GetUserPreferredUILanguages, LOCALE_NOUSEROVERRIDE, LOCALE_SABBREVDAYNAME1,
    LOCALE_SDAYNAME1, LOCALE_SMONTHDAY, MUI_LANGUAGE_NAME, TIME_NOSECONDS,
};

use crate::domain::Period;
use crate::platform::wide;

pub struct Lang {
    pub code: &'static str,
    pub windows: &'static str,
    pub name: &'static str,
}

pub const LANGS: &[Lang] = &[
    Lang {
        code: "en",
        windows: "en-US",
        name: "English",
    },
    Lang {
        code: "id",
        windows: "id-ID",
        name: "Bahasa Indonesia",
    },
];

/// The saved choice if known, else the first Windows language we have, else English.
pub fn pick(saved: Option<&str>, windows: &[String]) -> &'static Lang {
    let find = |code: &str| LANGS.iter().find(|l| l.code.eq_ignore_ascii_case(code));
    saved
        .and_then(find)
        .or_else(|| {
            windows
                .iter()
                .filter_map(|tag| tag.split('-').next())
                .find_map(find)
        })
        .unwrap_or(&LANGS[0])
}

/// The user's display languages, most preferred first, as names like `id-ID`.
pub fn windows_languages() -> Vec<String> {
    let (mut count, mut length) = (0, 0);
    // SAFETY: a null buffer with zero length asks only for the required length.
    let sized = unsafe {
        GetUserPreferredUILanguages(
            MUI_LANGUAGE_NAME,
            &mut count,
            std::ptr::null_mut(),
            &mut length,
        )
    };
    if sized == 0 {
        return Vec::new();
    }
    let mut buffer = vec![0u16; length as usize];
    // SAFETY: `buffer` holds `length` units.
    let filled = unsafe {
        GetUserPreferredUILanguages(
            MUI_LANGUAGE_NAME,
            &mut count,
            buffer.as_mut_ptr(),
            &mut length,
        )
    };
    if filled == 0 {
        return Vec::new();
    }
    buffer
        .split(|&unit| unit == 0)
        .filter(|name| !name.is_empty())
        .map(String::from_utf16_lossy)
        .collect()
}

pub fn day_title(lang: &Lang, date: Date) -> String {
    format_date(lang, date, DATE_LONGDATE)
}

pub fn short_date(lang: &Lang, date: Date) -> String {
    format_date(lang, date, DATE_SHORTDATE)
}

pub fn month_title(lang: &Lang, date: Date) -> String {
    format_date(lang, date, DATE_YEARMONTH)
}

/// The first and the last day of a week, like `28 Desember – 3 Januari`.
pub fn days_title(lang: &Lang, first: Date, last: Date) -> String {
    let [first, last] = [first, last].map(|date| month_day(lang, date));
    format!("{first} – {last}")
}

/// The name of a day, week or month. A week says its year only if that is not the current one.
pub fn period_title(lang: &Lang, period: Period, first_day: Weekday, today: Date) -> String {
    match period {
        Period::Day(date) => day_title(lang, date),
        Period::Week(monday) => {
            let days = Period::days_of_week(monday, first_day);
            let title = days_title(lang, days[0], days[6]);
            match days.iter().any(|day| day.year() == today.year()) {
                true => title,
                false => format!("{title}, {}", days[6].year()),
            }
        }
        Period::Month { year, month } => month_title(lang, Date::constant(year, month, 1)),
    }
}

/// Like `28 Desember`.
fn month_day(lang: &Lang, date: Date) -> String {
    // The flag for this pattern is refused by GetDateFormatEx, but not the pattern itself.
    let pattern = locale_info(lang, LOCALE_SMONTHDAY);
    format_with(lang, date, 0, Some(&pattern))
}

/// Formats with one of the locale's own patterns, ignoring the user's regional
/// overrides. Dates Windows cannot handle (before 1601) come out as ISO 8601.
fn format_date(lang: &Lang, date: Date, pattern: u32) -> String {
    format_with(lang, date, pattern | LOCALE_NOUSEROVERRIDE, None)
}

/// `pattern` is used instead of the one that `flags` name.
fn format_with(lang: &Lang, date: Date, flags: u32, pattern: Option<&str>) -> String {
    let pattern = pattern.map(wide);
    let locale = wide(lang.windows);
    let time = SYSTEMTIME {
        wYear: date.year() as u16,
        wMonth: date.month() as u16,
        wDay: date.day() as u16,
        ..Default::default()
    };
    let mut buffer = [0u16; 128];
    // SAFETY: `locale` and `pattern` are NUL-terminated and the length matches `buffer`; a null
    // format selects the pattern named by the flags.
    let written = unsafe {
        GetDateFormatEx(
            locale.as_ptr(),
            flags,
            &time,
            pattern
                .as_ref()
                .map_or(std::ptr::null(), |pattern| pattern.as_ptr()),
            buffer.as_mut_ptr(),
            buffer.len() as i32,
            std::ptr::null(),
        )
    };
    from_windows(&buffer, written).unwrap_or_else(|| date.to_string())
}

pub fn hour_of_day(lang: &Lang, hour: i8) -> String {
    time_of_day(lang, Time::constant(hour, 0, 0, 0))
}

/// Hours and minutes, like `14.30` or `2:30 PM`.
pub fn time_of_day(lang: &Lang, time: Time) -> String {
    let locale = wide(lang.windows);
    let clock = SYSTEMTIME {
        wHour: time.hour() as u16,
        wMinute: time.minute() as u16,
        ..Default::default()
    };
    let mut buffer = [0u16; 80];
    // SAFETY: `locale` is NUL-terminated and the length matches `buffer`; a null
    // format selects the pattern of the locale.
    let written = unsafe {
        GetTimeFormatEx(
            locale.as_ptr(),
            TIME_NOSECONDS | LOCALE_NOUSEROVERRIDE,
            &clock,
            std::ptr::null(),
            buffer.as_mut_ptr(),
            buffer.len() as i32,
        )
    };
    from_windows(&buffer, written).unwrap_or_else(|| time.to_string())
}

pub fn weekday(lang: &Lang, day: Weekday) -> String {
    name_of_weekday(lang, day, LOCALE_SDAYNAME1)
}

pub fn weekday_short(lang: &Lang, day: Weekday) -> String {
    name_of_weekday(lang, day, LOCALE_SABBREVDAYNAME1)
}

/// `monday` is the kind of name for Monday.
fn name_of_weekday(lang: &Lang, day: Weekday, monday: u32) -> String {
    // The seven names are consecutive, starting with Monday.
    locale_info(lang, monday + day.to_monday_zero_offset() as u32)
}

fn locale_info(lang: &Lang, kind: u32) -> String {
    let locale = wide(lang.windows);
    let mut buffer = [0u16; 80];
    // SAFETY: `locale` is NUL-terminated and the length matches `buffer`.
    let written = unsafe {
        GetLocaleInfoEx(
            locale.as_ptr(),
            kind | LOCALE_NOUSEROVERRIDE,
            buffer.as_mut_ptr(),
            buffer.len() as i32,
        )
    };
    from_windows(&buffer, written).unwrap_or_default()
}

/// `written` counts the terminating NUL; zero means the call failed.
fn from_windows(buffer: &[u16], written: i32) -> Option<String> {
    let length = usize::try_from(written).ok()?.checked_sub(1)?;
    Some(String::from_utf16_lossy(&buffer[..length]))
}

/// A font that has the characters of `text`. Without this, simplified Chinese falls
/// back to a Japanese font and some characters disappear.
pub fn font_for(text: &str) -> &'static str {
    let has = |from: char, to: char| text.chars().any(|c| (from..=to).contains(&c));
    if has('\u{3040}', '\u{30FF}') {
        "Yu Gothic UI"
    } else if has('\u{AC00}', '\u{D7AF}') || has('\u{3130}', '\u{318F}') {
        "Malgun Gothic"
    } else if has('\u{3400}', '\u{9FFF}') {
        "Microsoft YaHei UI"
    } else {
        "Segoe UI"
    }
}

/// The interface font. Every current language is written in Latin script.
pub fn ui_font(_lang: &Lang) -> &'static str {
    "Segoe UI"
}
