use jiff::civil::{Date, DateTime};

/// The date a moment belongs to when a new day only begins at `day_start_hour`.
pub fn logical_today(now: DateTime, day_start_hour: i8) -> Date {
    let date = now.date();
    if now.hour() < day_start_hour {
        date.yesterday().unwrap_or(date)
    } else {
        date
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn hours_before_the_day_start_belong_to_yesterday() {
        assert_eq!(
            logical_today(date(2027, 1, 1).at(3, 59, 0, 0), 4),
            date(2026, 12, 31)
        );
        assert_eq!(
            logical_today(date(2027, 1, 1).at(4, 0, 0, 0), 4),
            date(2027, 1, 1)
        );
        assert_eq!(
            logical_today(date(2027, 1, 1).at(0, 0, 0, 0), 0),
            date(2027, 1, 1)
        );
    }
}
