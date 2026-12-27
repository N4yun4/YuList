use jiff::ToSpan;
use jiff::civil::{Date, Weekday, date};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Period {
    Day(Date),
    /// Holds the Monday of the week, whatever day the week starts on.
    Week(Date),
    Month {
        year: i16,
        month: i8,
    },
}

impl Period {
    pub fn week_containing(date: Date, first_day: Weekday) -> Period {
        let start = date.saturating_sub(date.weekday().since(first_day).days());
        Period::Week(start.saturating_add(Weekday::Monday.since(first_day).days()))
    }

    pub fn month_containing(date: Date) -> Period {
        Period::Month {
            year: date.year(),
            month: date.month(),
        }
    }

    /// The seven days of a week, in the order they are shown.
    pub fn days_of_week(date: Date, first_day: Weekday) -> [Date; 7] {
        let start = date.saturating_sub(date.weekday().since(first_day).days());
        std::array::from_fn(|day| start.saturating_add((day as i64).days()))
    }

    /// The first and the last day.
    pub fn range(self, first_day: Weekday) -> (Date, Date) {
        match self {
            Period::Day(day) => (day, day),
            Period::Week(monday) => {
                let days = Period::days_of_week(monday, first_day);
                (days[0], days[6])
            }
            Period::Month { year, month } => {
                let first = date(year, month, 1);
                (first, first.last_of_month())
            }
        }
    }

    /// `(kind, days since 1970-01-01 of the first day)`, kind being 0 day, 1 week, 2 month.
    pub fn key(self) -> (u8, i32) {
        let (kind, start) = match self {
            Period::Day(day) => (0, day),
            Period::Week(monday) => (1, monday),
            Period::Month { year, month } => (2, date(year, month, 1)),
        };
        (kind, (start - date(1970, 1, 1)).get_days())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn week_is_keyed_by_the_monday_inside_it() {
        assert_eq!(
            Period::week_containing(date(2027, 1, 3), Weekday::Monday),
            Period::Week(date(2026, 12, 28))
        );
        assert_eq!(
            Period::week_containing(date(2027, 1, 3), Weekday::Sunday),
            Period::Week(date(2027, 1, 4))
        );
        assert_eq!(
            Period::week_containing(date(2027, 1, 2), Weekday::Saturday),
            Period::Week(date(2027, 1, 4))
        );
    }

    #[test]
    fn days_of_a_week_belong_to_that_week() {
        for first_day in [Weekday::Monday, Weekday::Sunday, Weekday::Saturday] {
            let week = Period::week_containing(date(2027, 1, 3), first_day);
            let days = Period::days_of_week(date(2027, 1, 3), first_day);
            assert_eq!(days[0].weekday(), first_day);
            assert!(days.contains(&date(2027, 1, 3)));
            for day in days {
                assert_eq!(Period::week_containing(day, first_day), week);
            }
        }
    }

    #[test]
    fn key_counts_days_from_the_epoch_to_the_period_start() {
        assert_eq!(Period::Day(date(1970, 1, 2)).key(), (0, 1));
        assert_eq!(Period::Day(date(1969, 12, 31)).key(), (0, -1));
        assert_eq!(Period::Week(date(1970, 1, 5)).key(), (1, 4));
        assert_eq!(
            Period::Month {
                year: 1970,
                month: 2
            }
            .key(),
            (2, 31)
        );
    }
}
