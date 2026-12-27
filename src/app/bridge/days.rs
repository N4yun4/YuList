//! The days of its week or month that a daily target is ticked on.

use jiff::ToSpan;
use jiff::civil::Date;
use slint::{ModelRc, SharedString};

use super::{Bridge, CalendarDay};
use crate::app::{AppState, locale};
use crate::domain::Period;

/// Like `1–5, 8, 10–12`.
fn ranges(days: &[Date]) -> String {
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

/// Empty if it is every day.
pub(super) fn text(state: &AppState, period: Period, chosen: &[Date]) -> SharedString {
    let days = state.days_in(period, chosen);
    match days == state.days_in(period, &[]) {
        true => SharedString::default(),
        false => ranges(&days).into(),
    }
}

/// Whole weeks around the period, in the order they are shown.
fn grid(state: &AppState, period: Period) -> Vec<Date> {
    let (first, last) = period.range(state.first_day());
    let start = Period::days_of_week(first, state.first_day())[0];
    let end = Period::days_of_week(last, state.first_day())[6];
    (0..=(end - start).get_days())
        .map(|day| start.saturating_add(day.days()))
        .collect()
}

impl Bridge {
    /// The period of the target that is being picked for, and the days stored for it.
    fn picked(&self) -> Option<(Period, Vec<Date>)> {
        let id = self.picker_task.borrow().clone();
        if id.is_empty() {
            return Some((self.draft.get()?, self.draft_days.borrow().clone()));
        }
        let task = self.stored_task(&id).ok()??;
        Some((task.period, task.days))
    }

    pub(super) fn show_picker(&self, id: SharedString) {
        self.picker_task.replace(id);
        self.draw_picker();
    }

    fn draw_picker(&self) {
        let Some((period, chosen)) = self.picked() else {
            return;
        };
        let state = self.state.borrow();
        let Some(state) = state.as_ref() else { return };
        let (first, last) = period.range(state.first_day());
        let days = state.days_in(period, &chosen);
        let cells: Vec<CalendarDay> = grid(state, period)
            .into_iter()
            .map(|date| CalendarDay {
                number: date.day().into(),
                label: locale::day_title(self.lang.get(), date).into(),
                in_month: (first..=last).contains(&date),
                today: date == state.today(),
                selected: days.contains(&date),
            })
            .collect();
        let start = grid(state, period)
            .iter()
            .position(|date| *date == state.today().clamp(first, last));
        self.ui(|_, app| {
            app.set_picker_title(self.name_of(state, period));
            app.set_picker_days(ModelRc::from(cells.as_slice()));
            app.set_picker_all(days == state.days_in(period, &[]));
            app.set_picker_start(start.unwrap_or(0) as i32);
        });
    }

    /// Chooses the days between two places in the picker, or takes them out.
    pub(super) fn pick_days(&self, from: i32, to: i32, on: bool) {
        let Some((period, chosen)) = self.picked() else {
            return;
        };
        let days = {
            let state = self.state.borrow();
            let Some(state) = state.as_ref() else { return };
            let all = state.days_in(period, &[]);
            let mut days = state.days_in(period, &chosen);
            if on && days == all {
                days.clear();
            }
            let places = (0i32..).zip(grid(state, period));
            let picked: Vec<Date> = places
                .filter(|(place, date)| (from..=to).contains(place) && all.contains(date))
                .map(|(_, date)| date)
                .collect();
            days.retain(|day| !picked.contains(day));
            if on {
                days.extend(picked);
                days.sort();
            }
            days
        };
        self.choose_days(days);
    }

    pub(super) fn pick_all_days(&self) {
        self.choose_days(Vec::new());
    }

    fn choose_days(&self, days: Vec<Date>) {
        let id = self.picker_task.borrow().clone();
        if id.is_empty() {
            self.draft_days.replace(days);
            self.show_draft();
        } else {
            self.act_on(&id, |state, id| state.set_days(id, days));
        }
        self.draw_picker();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn days_are_written_as_ranges() {
        let days = |numbers: &[i8]| {
            numbers
                .iter()
                .map(|n| date(2027, 1, *n))
                .collect::<Vec<_>>()
        };
        assert_eq!(ranges(&days(&(1..=19).collect::<Vec<_>>())), "1–19");
        assert_eq!(ranges(&days(&[1, 2, 3, 8, 10, 11])), "1–3, 8, 10–11");
        assert_eq!(ranges(&[date(2027, 1, 31), date(2027, 2, 1)]), "31–1");
        assert_eq!(ranges(&[]), "");
    }
}
