use jiff::Timestamp;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use super::Period;

const TITLE_MAX_CHARS: usize = 200;

/// Gap left between neighbouring tasks so that most moves rewrite a single one.
pub const ORDER_STEP: i64 = 1024;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub id: u64,
    pub title: String,
    pub note: String,
    pub important: bool,
    pub done_at: Option<Timestamp>,
    pub period: Period,
    pub origin: Option<Period>,
    pub order: i64,
    pub created_at: Timestamp,
    /// A target that is ticked anew on every day of its week or month.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub daily: bool,
    /// The days it is for, the earliest first. Without any it is for all of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub days: Vec<Date>,
    /// The days it was ticked on, the earliest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ticks: Vec<Date>,
}

impl Task {
    pub fn is_daily(&self) -> bool {
        self.daily && !matches!(self.period, Period::Day(_))
    }

    /// Adds the day to the ticks, or takes it away.
    pub fn tick(&mut self, day: Date) {
        match self.ticks.binary_search(&day) {
            Ok(index) => {
                self.ticks.remove(index);
            }
            Err(index) => self.ticks.insert(index, day),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum TitleError {
    Empty,
    TooLong,
}

/// The title as it is stored: one line, single spaces, no control characters. A clean title comes
/// back as it is, which the import relies on.
pub fn clean_title(raw: &str) -> Result<String, TitleError> {
    // Line breaks and tabs are control characters too, but they separate words.
    let words = raw
        .split_whitespace()
        .map(|word| word.replace(char::is_control, ""))
        .filter(|word| !word.is_empty());
    let title = words.collect::<Vec<_>>().join(" ");
    if title.chars().all(is_invisible) {
        return Err(TitleError::Empty);
    }
    match title.chars().count() {
        n if n > TITLE_MAX_CHARS => Err(TitleError::TooLong),
        _ => Ok(title),
    }
}

/// Spaces and the characters that Unicode lets a font leave out (Default_Ignorable_Code_Point),
/// along with two that are drawn as nothing. Within a title they stay: emoji and Persian need some.
fn is_invisible(c: char) -> bool {
    c.is_whitespace()
        || matches!(c,
            '\u{AD}' | '\u{34F}' | '\u{61C}' | '\u{115F}'..='\u{1160}' | '\u{17B4}'..='\u{17B5}'
            | '\u{180B}'..='\u{180F}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}' | '\u{3164}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}'
            | '\u{FFA0}' | '\u{FFF0}'..='\u{FFF8}' | '\u{1BCA0}'..='\u{1BCA3}'
            | '\u{1D173}'..='\u{1D17A}' | '\u{E0000}'..='\u{E0FFF}'
            // The empty Braille pattern and the marks around ruby text.
            | '\u{2800}' | '\u{FFF9}'..='\u{FFFB}')
}

/// Order value for a task placed between two neighbours; `None` means renumber first.
pub fn order_between(before: Option<i64>, after: Option<i64>) -> Option<i64> {
    match (before, after) {
        (None, None) => Some(0),
        (Some(before), None) => before.checked_add(ORDER_STEP),
        (None, Some(after)) => after.checked_sub(ORDER_STEP),
        (Some(before), Some(after)) => {
            let middle = (i128::from(before) + i128::from(after)).div_euclid(2) as i64;
            (before < middle && middle < after).then_some(middle)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Period;
    use jiff::civil::date;

    #[test]
    fn title_whitespace_is_collapsed() {
        assert_eq!(clean_title("  beli\r\ngalon\t "), Ok("beli galon".into()));
        assert_eq!(clean_title(" \n "), Err(TitleError::Empty));
    }

    #[test]
    fn title_is_limited_to_200_characters_not_bytes() {
        assert_eq!(clean_title(&"🧹".repeat(200)).unwrap().chars().count(), 200);
        assert_eq!(clean_title(&"🧹".repeat(201)), Err(TitleError::TooLong));
    }

    #[test]
    fn title_control_characters_are_removed() {
        assert_eq!(clean_title("be\u{0}li\u{7}\u{9f}"), Ok("beli".into()));
        assert_eq!(clean_title("a \u{1} b"), Ok("a b".into()));
        // What separates words still does.
        assert_eq!(
            clean_title("a\r\nb\tc\u{b}d\u{85}e"),
            Ok("a b c d e".into())
        );
        let long = format!("{}\u{1}", "a".repeat(200));
        assert_eq!(clean_title(&long), Ok("a".repeat(200)));
    }

    #[test]
    fn title_needs_something_visible() {
        for invisible in [
            "\u{1}\u{7}",
            "\u{200B}",
            "\u{200B} \u{FEFF}",
            "\u{200D}\u{200C}",
            "\u{202E}\u{2066}\u{2069}",
            "\u{AD}\u{2060}\u{FE0F}",
            "\u{3164}\u{115F}\u{FFA0}",
            "\u{2800}",
            "\u{E0020}",
        ] {
            assert_eq!(
                clean_title(invisible),
                Err(TitleError::Empty),
                "{invisible:?}"
            );
        }
    }

    #[test]
    fn title_keeps_joiners_and_is_clean_the_second_time() {
        // A family, and a Persian word that needs its non-joiner.
        for title in [
            "👨\u{200D}👩\u{200D}👧",
            "می\u{200C}خواهم",
            "❤\u{FE0F}",
            "a\u{200B}b",
        ] {
            assert_eq!(clean_title(title), Ok(title.into()));
        }
        let once = clean_title(" a\u{1} \u{2} \u{200B}\tb\u{3}\n").unwrap();
        assert_eq!(clean_title(&once), Ok(once.clone()));
    }

    #[test]
    fn order_leaves_gaps() {
        assert_eq!(order_between(None, None), Some(0));
        assert_eq!(order_between(Some(0), None), Some(1024));
        assert_eq!(order_between(None, Some(0)), Some(-1024));
        assert_eq!(order_between(Some(0), Some(1024)), Some(512));
    }

    #[test]
    fn order_asks_for_renumbering_when_there_is_no_room() {
        assert_eq!(order_between(Some(5), Some(6)), None);
        assert_eq!(order_between(Some(i64::MAX), None), None);
        assert_eq!(order_between(None, Some(i64::MIN)), None);
    }

    #[test]
    fn order_midpoint_does_not_overflow() {
        assert_eq!(order_between(Some(i64::MIN), Some(i64::MAX)), Some(-1));
        assert_eq!(
            order_between(Some(i64::MAX - 2), Some(i64::MAX)),
            Some(i64::MAX - 1)
        );
    }

    #[test]
    fn task_survives_a_json_round_trip() {
        let task = Task {
            id: 7,
            title: "beli galon".into(),
            note: String::new(),
            important: true,
            done_at: Some("2027-01-01T03:00:00Z".parse().unwrap()),
            period: Period::Month {
                year: 2027,
                month: 1,
            },
            origin: Some(Period::Week(date(2026, 12, 28))),
            order: -1024,
            created_at: "2026-12-27T00:00:00Z".parse().unwrap(),
            daily: true,
            days: vec![date(2027, 1, 1), date(2027, 1, 2), date(2027, 1, 3)],
            ticks: vec![date(2027, 1, 1), date(2027, 1, 3)],
        };
        let json = serde_json::to_string(&task).unwrap();
        assert_eq!(serde_json::from_str::<Task>(&json).unwrap(), task);

        // Tasks from before there were daily targets, and all others, do not mention them.
        let plain = Task {
            daily: false,
            days: Vec::new(),
            ticks: Vec::new(),
            ..task
        };
        let json = serde_json::to_string(&plain).unwrap();
        assert!(
            ["daily", "days", "ticks"]
                .iter()
                .all(|field| !json.contains(field))
        );
        assert_eq!(serde_json::from_str::<Task>(&json).unwrap(), plain);
    }
}
