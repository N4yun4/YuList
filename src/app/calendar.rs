//! The month shown when a task's date is chosen.

use jiff::civil::{Date, Weekday};
use jiff::{Span, ToSpan};

use super::bridge::CalendarDay;
use super::locale::{self, Lang};

/// Six weeks hold every month, whatever day it starts on.
const DAYS: i32 = 42;

#[derive(Clone, Copy)]
pub struct Calendar {
    /// The date the task has now, if it is on a day.
    pub chosen: Option<Date>,
    /// The day the keyboard is on; its month is the one shown.
    pub focused: Date,
    pub first_day: Weekday,
}

impl Calendar {
    /// The date in the top left corner.
    fn start(&self) -> Date {
        let first = self.focused.first_of_month();
        first.saturating_sub(first.weekday().since(self.first_day).days())
    }

    pub fn step(&mut self, span: Span) {
        self.focused = self.focused.saturating_add(span);
    }

    pub fn date(&self, index: i32) -> Date {
        self.start().saturating_add(index.clamp(0, DAYS - 1).days())
    }

    pub fn focused_index(&self) -> i32 {
        (self.focused - self.start()).get_days()
    }

    pub fn weekdays(&self, lang: &Lang) -> Vec<slint::SharedString> {
        (0..7)
            .map(|offset| locale::weekday_short(lang, self.first_day.wrapping_add(offset)).into())
            .collect()
    }

    pub fn days(&self, lang: &Lang, today: Date) -> Vec<CalendarDay> {
        (0..DAYS)
            .map(|index| {
                let date = self.date(index);
                CalendarDay {
                    number: date.day().into(),
                    label: locale::day_title(lang, date).into(),
                    in_month: date.month() == self.focused.month(),
                    today: date == today,
                    selected: Some(date) == self.chosen,
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn calendar(focused: Date, first_day: Weekday) -> Calendar {
        Calendar {
            chosen: Some(focused),
            focused,
            first_day,
        }
    }

    #[test]
    fn grid_starts_on_the_first_day_of_the_week_and_holds_the_month() {
        // January 2027 starts on a Friday.
        let monday = calendar(date(2027, 1, 31), Weekday::Monday);
        assert_eq!(monday.date(0), date(2026, 12, 28));
        assert_eq!(monday.focused_index(), 34);
        let friday = calendar(date(2027, 1, 1), Weekday::Friday);
        assert_eq!(friday.date(0), date(2027, 1, 1));
        let saturday = calendar(date(2027, 1, 31), Weekday::Saturday);
        assert_eq!(saturday.date(saturday.focused_index()), date(2027, 1, 31));
        assert_eq!(saturday.focused_index(), 36);
    }

    #[test]
    fn stepping_a_month_stays_in_the_shorter_month() {
        let mut calendar = calendar(date(2027, 1, 31), Weekday::Monday);
        calendar.step(1.month());
        assert_eq!(calendar.focused, date(2027, 2, 28));
        calendar.step(1.day());
        assert_eq!(calendar.focused, date(2027, 3, 1));
    }

    #[test]
    fn the_ends_of_time_do_not_panic() {
        for edge in [Date::MIN, Date::MAX] {
            let mut calendar = calendar(edge, Weekday::Sunday);
            calendar.step(-(1.month()));
            calendar.step(2.months());
            let days = calendar.days(locale::pick(None, &[]), edge);
            assert_eq!(days.len(), 42);
        }
    }
}
