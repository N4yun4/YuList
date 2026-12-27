use jiff::Timestamp;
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
}

#[derive(Clone, Debug, PartialEq)]
pub enum TitleError {
    Empty,
    TooLong,
}

pub fn clean_title(raw: &str) -> Result<String, TitleError> {
    let title = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    match title.chars().count() {
        0 => Err(TitleError::Empty),
        n if n > TITLE_MAX_CHARS => Err(TitleError::TooLong),
        _ => Ok(title),
    }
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
        };
        let json = serde_json::to_string(&task).unwrap();
        assert_eq!(serde_json::from_str::<Task>(&json).unwrap(), task);
    }
}
