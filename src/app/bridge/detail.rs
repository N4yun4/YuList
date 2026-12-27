//! The task that is open in the panel, and the calendar its date is chosen from.

use jiff::ToSpan;
use jiff::civil::Weekday;
use slint::{ModelRc, SharedString};

use super::{Bridge, TitleIssue, date_of, issue};
use crate::app::calendar::Calendar;
use crate::app::{ActionError, AppState, locale};
use crate::domain::{Period, Task, TitleError, clean_title};
use crate::platform::system;
use crate::store::FirstDay;

impl Bridge {
    pub(super) fn open_detail(&self, id: SharedString) {
        self.save_detail();
        self.ui(|_, app| {
            app.set_detail_issue(TitleIssue::None);
            app.set_detail_id(id.clone());
            app.set_detail_open(true);
            if let Some(index) = self.index_of(&id) {
                app.set_current(index);
            }
        });
        self.refresh_detail();
    }

    pub(super) fn close_detail(&self) {
        self.save_detail();
        self.ui(|_, app| {
            app.set_detail_open(false);
            app.set_detail_issue(TitleIssue::None);
        });
    }

    /// The stored task that is open in the panel.
    pub(super) fn detail_task(&self) -> Option<Task> {
        let id = self.ui(|_, app| app.get_detail_open().then(|| app.get_detail_id()))?;
        let state = self.state.borrow();
        state.as_ref()?.store().get(id.parse().ok()?).ok()?
    }

    pub(super) fn refresh_detail(&self) {
        let task = self.detail_task();
        self.ui(|_, app| {
            let Some(task) = task else {
                app.set_detail_open(false);
                return;
            };
            // A title that could not be saved stays there to be corrected.
            if app.get_detail_issue() == TitleIssue::None {
                app.set_detail_title(task.title.as_str().into());
            }
            app.set_detail_note(task.note.as_str().into());
            app.set_detail_important(task.important);
            if let Period::Day(date) = task.period {
                app.set_detail_date(locale::day_title(self.lang.get(), date).into());
            }
        });
    }

    pub(super) fn check_title(&self) {
        self.ui(|_, app| {
            // An empty field is normal while a title is being replaced.
            let too_long = clean_title(&app.get_detail_title()) == Err(TitleError::TooLong);
            app.set_detail_issue(match too_long {
                true => TitleIssue::TooLong,
                false => TitleIssue::None,
            });
        });
    }

    pub(super) fn leave_field(&self) {
        self.save_detail();
    }

    /// Stores what the panel holds, if it differs. A title that is not allowed is reported,
    /// and the rest is still saved. Returns false if the store could not be written.
    pub(super) fn save_detail(&self) -> bool {
        let Some(task) = self.detail_task() else {
            return true;
        };
        let (title, note) = self.ui(|_, app| (app.get_detail_title(), app.get_detail_note()));
        let cleaned = clean_title(&title);
        let found = cleaned.as_ref().err().map_or(TitleIssue::None, issue);
        self.ui(|_, app| app.set_detail_issue(found));
        let title = cleaned.unwrap_or_else(|_| task.title.clone());
        if title == task.title && note == task.note.as_str() {
            return true;
        }
        let result = self.state.borrow_mut().as_mut().map(|state| {
            let date = date_of(&task, state);
            state.edit(task.id, &title, &note, task.important, date)
        });
        let error = result.and_then(Result::err);
        self.finish(error.as_ref());
        error.is_none()
    }

    // The calendar

    pub(super) fn show_calendar(&self) {
        let Some(Period::Day(date)) = self.detail_task().map(|task| task.period) else {
            return;
        };
        let first_day = match self.state.borrow().as_ref().map(|s| s.settings().first_day) {
            Some(FirstDay::Monday) => Weekday::Monday,
            Some(FirstDay::Sunday) => Weekday::Sunday,
            Some(FirstDay::Saturday) => Weekday::Saturday,
            Some(FirstDay::System) | None => system::first_day_of_week(),
        };
        self.draw_calendar(Calendar {
            chosen: date,
            focused: date,
            first_day,
        });
    }

    pub(super) fn calendar_step_days(&self, days: i32) {
        self.step_calendar(days.days());
    }

    pub(super) fn calendar_step_months(&self, months: i32) {
        self.step_calendar(months.months());
    }

    pub(super) fn step_calendar(&self, span: jiff::Span) {
        let calendar = *self.calendar.borrow();
        if let Some(mut calendar) = calendar {
            calendar.step(span);
            self.draw_calendar(calendar);
        }
    }

    pub(super) fn draw_calendar(&self, calendar: Calendar) {
        let lang = self.lang.get();
        let Some(today) = self.state.borrow().as_ref().map(AppState::today) else {
            return;
        };
        self.ui(|_, app| {
            app.set_calendar_title(locale::month_title(lang, calendar.focused).into());
            app.set_calendar_weekdays(ModelRc::from(calendar.weekdays(lang).as_slice()));
            app.set_calendar_days(ModelRc::from(calendar.days(lang, today).as_slice()));
            app.set_calendar_current(calendar.focused_index());
        });
        *self.calendar.borrow_mut() = Some(calendar);
    }

    pub(super) fn pick_day(&self, index: i32) {
        let Some(date) = self.calendar.borrow().as_ref().map(|c| c.date(index)) else {
            return;
        };
        let id = self.ui(|_, app| app.get_detail_id());
        self.act_on(&id, |state, id| {
            let task = state.store().get(id)?.ok_or(ActionError::Missing)?;
            state.edit(id, &task.title, &task.note, task.important, date)
        });
    }
}
