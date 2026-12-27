//! The calendar in which the date of a task is chosen, or several dates of a target.

use jiff::civil::{Date, Weekday};
use jiff::{Span, ToSpan};

use super::bridge::CalendarDay;
use super::locale::{self, Lang};
use crate::domain::Period;

/// Six weeks hold every month, whatever day it starts on.
const DAYS: i32 = 42;

#[derive(Clone)]
pub struct Calendar {
    /// The dates that are marked: that of a task, or those a daily target is for.
    pub chosen: Vec<Date>,
    /// The day the keyboard is on; its month is the one shown.
    pub focused: Date,
    pub first_day: Weekday,
    /// The week or month that dates are chosen of. Without one, a click is for a single day.
    pub target: Option<Period>,
    /// Something was chosen that is not stored yet.
    pub changed: bool,
}

/// All dates between two, in whatever order those are.
fn between(from: Date, to: Date) -> impl Iterator<Item = Date> {
    let first = from.min(to);
    (0..=(from.max(to) - first).get_days()).map(move |day| first.saturating_add(day.days()))
}

impl Calendar {
    /// The date in the top left corner.
    fn start(&self) -> Date {
        let first = self.focused.first_of_month();
        first.saturating_sub(first.weekday().since(self.first_day).days())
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

    /// The shown days, with `chosen` marked.
    pub fn days(&self, lang: &Lang, today: Date, chosen: &[Date]) -> Vec<CalendarDay> {
        (0..DAYS)
            .map(|index| {
                let date = self.date(index);
                CalendarDay {
                    number: date.day().into(),
                    label: locale::day_title(lang, date).into(),
                    in_month: date.month() == self.focused.month(),
                    today: date == today,
                    selected: chosen.contains(&date),
                }
            })
            .collect()
    }

    pub fn step(&mut self, span: Span) {
        self.focused = self.focused.saturating_add(span);
    }

    /// The week or month that all of these dates are in; the one there is, if possible.
    fn around(&self, dates: &[Date]) -> Option<Period> {
        let &first = dates.first()?;
        let month = Period::month_containing(first);
        let week = Period::week_containing(first, self.first_day);
        self.target.into_iter().chain([month, week]).find(|period| {
            let (first, last) = period.range(self.first_day);
            dates.iter().all(|date| (first..=last).contains(date))
        })
    }

    /// What is chosen after a click on `from`, or after dragging from there to `to`. A chosen date
    /// is taken out again that way, unless `add` is set.
    pub fn picked(&self, from: Date, to: Date, add: bool) -> Vec<Date> {
        let range: Vec<Date> = between(from, to).collect();
        // Of a single day, or of all days, only the newly picked ones are left.
        let all = self.around(&self.chosen).is_some_and(|period| {
            let (first, last) = period.range(self.first_day);
            self.chosen.len() as i32 == (last - first).get_days() + 1
        });
        let mut dates = match self.target.is_none() || all {
            true => Vec::new(),
            false => self.chosen.clone(),
        };
        let on = add || !dates.contains(&from);
        dates.retain(|date| !range.contains(date));
        if on {
            dates.extend(range);
            dates.sort();
        }
        // A target is of one week or month, so that is where the dates have to be.
        if !dates.is_empty() && self.around(&dates).is_none() {
            let month = Period::month_containing(from);
            dates.retain(|date| Period::month_containing(*date) == month);
        }
        dates
    }

    /// Chooses these dates, and says what the task belongs to then.
    pub fn choose(&mut self, dates: Vec<Date>) -> Period {
        let period = match dates.as_slice() {
            [] => self.target,
            [day] => Some(Period::Day(*day)),
            _ => {
                self.target = self.around(&dates);
                self.target
            }
        };
        self.chosen = dates;
        self.changed = true;
        period.unwrap_or(Period::month_containing(self.focused))
    }
}

/// Like `1–5, 8, 10–12`.
pub fn ranges(days: &[Date]) -> String {
    let mut parts: Vec<(Date, Date)> = Vec::new();
    for &day in days {
        match parts.last_mut() {
            Some((_, last)) if last.tomorrow().is_ok_and(|next| next == day) => *last = day,
            _ => parts.push((day, day)),
        }
    }
    let part = |(first, last): (Date, Date)| match first == last {
        true => first.day().to_string(),
        false => format!("{}–{}", first.day(), last.day()),
    };
    parts.into_iter().map(part).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn calendar(focused: Date, first_day: Weekday) -> Calendar {
        Calendar {
            chosen: vec![focused],
            focused,
            first_day,
            target: None,
            changed: false,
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
            let days = calendar.days(locale::pick(None, &[]), edge, &[]);
            assert_eq!(days.len(), 42);
        }
    }

    fn january(numbers: impl IntoIterator<Item = i8>) -> Vec<Date> {
        numbers.into_iter().map(|n| date(2027, 1, n)).collect()
    }

    #[test]
    fn dates_are_written_as_ranges() {
        assert_eq!(ranges(&january(1..=19)), "1–19");
        assert_eq!(ranges(&january([1, 2, 3, 8, 10, 11])), "1–3, 8, 10–11");
        assert_eq!(ranges(&[date(2027, 1, 31), date(2027, 2, 1)]), "31–1");
        assert_eq!(ranges(&[]), "");
    }

    #[test]
    fn several_dates_make_a_target_of_their_month() {
        let day = |n| date(2027, 1, n);
        let mut calendar = calendar(day(20), Weekday::Monday);
        // One date replaces another, and so do several.
        assert_eq!(calendar.picked(day(4), day(4), false), [day(4)]);
        let dates = calendar.picked(day(19), day(1), false);
        assert_eq!(dates, january(1..=19));
        let month = Period::month_containing(day(1));
        assert_eq!(calendar.choose(dates), month);
        // From now on, each click adds a date or takes one out.
        let dates = calendar.picked(day(5), day(5), false);
        assert_eq!(calendar.choose(dates), month);
        let dates = calendar.picked(day(25), day(25), false);
        assert_eq!(dates.len(), 19);
        calendar.choose(dates);
        // Of another month there can only be new ones.
        let other = date(2027, 2, 9);
        assert_eq!(calendar.picked(other, other, false), [other]);
        // One date is a day, and none is the month as a whole.
        assert_eq!(calendar.choose(january([7])), Period::Day(day(7)));
        assert_eq!(calendar.choose(Vec::new()), month);
        // After all dates, the first one picked is the only one left.
        calendar.choose(january(1..=31));
        assert_eq!(calendar.picked(day(3), day(3), false), [day(3)]);
    }

    #[test]
    fn dates_of_one_week_may_be_in_two_months() {
        let mut calendar = calendar(date(2026, 12, 28), Weekday::Monday);
        let (first, last) = (date(2026, 12, 30), date(2027, 1, 2));
        let dates = calendar.picked(first, last, false);
        assert_eq!(dates.len(), 4);
        let week = Period::week_containing(first, Weekday::Monday);
        assert_eq!(calendar.choose(dates), week);
        // Longer than that, the rest of the first month is left.
        calendar.target = None;
        assert_eq!(calendar.picked(first, date(2027, 1, 8), false).len(), 2);
    }
}
