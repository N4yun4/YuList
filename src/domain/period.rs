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
