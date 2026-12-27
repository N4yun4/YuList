//! The task that is open in the panel, and the calendar its date is chosen from.

use jiff::ToSpan;
use jiff::civil::Date;
use slint::{ModelRc, SharedString};

use super::{Bridge, Notice, TitleIssue, issue};
use crate::app::calendar::Calendar;
use crate::app::{AppState, locale};
use crate::domain::{Period, Task, TitleError, clean_title};
use crate::store::StoreError;

impl Bridge {
    /// Returns whether the task is open now.
    pub(super) fn open_detail(&self, id: SharedString) -> bool {
        if !self.leave_detail() {
            return false;
        }
        // Read first: the panel must never have the id of one task and the text of another.
        let Ok(Some(task)) = self.stored_task(&id) else {
            self.refresh();
            return false;
        };
        self.loaded.take();
        self.ui(|_, app| {
            app.set_detail_issue(TitleIssue::None);
            app.set_detail_id(id.clone());
            app.set_detail_open(true);
            if let Some((cell, index)) = self.locate(&id) {
                app.set_cell(cell);
                app.set_current(index);
            }
        });
        self.show_detail(Some(task));
        true
    }

    /// Returns whether the panel is closed now.
    pub(super) fn close_detail(&self) -> bool {
        if !self.leave_detail() {
            return false;
        }
        self.ui(|_, app| {
            app.set_detail_open(false);
            app.set_detail_issue(TitleIssue::None);
        });
        true
    }

    /// Saves the panel before it goes. Returns false if text would be lost with it.
    pub(super) fn leave_detail(&self) -> bool {
        if !self.save_detail() {
            return false;
        }
        self.ui(|window, app| {
            // An empty title is no loss: the stored one stays.
            let stays = app.get_detail_open() && app.get_detail_issue() == TitleIssue::TooLong;
            if stays {
                window.invoke_focus_detail_title();
            }
            !stays
        })
    }

    /// The stored task that is open in the panel.
    pub(super) fn detail_task(&self) -> Result<Option<Task>, StoreError> {
        match self.ui(|_, app| app.get_detail_open().then(|| app.get_detail_id())) {
            Some(id) => self.stored_task(&id),
            None => Ok(None),
        }
    }

    pub(super) fn stored_task(&self, id: &str) -> Result<Option<Task>, StoreError> {
        let state = self.state.borrow();
        match (state.as_ref(), id.parse()) {
            (Some(state), Ok(id)) => state.store().get(id),
            _ => Ok(None),
        }
    }

    /// Fills the panel with the stored task, except where the user has typed something else.
    pub(super) fn show_detail(&self, task: Option<Task>) {
        self.ui(|_, app| {
            let Some(task) = task else {
                app.set_detail_open(false);
                return;
            };
            let title = SharedString::from(&task.title);
            let note = SharedString::from(&task.note);
            let loaded = self.loaded.replace(Some((title.clone(), note.clone())));
            let (old_title, old_note) = loaded.unzip();
            if old_title.is_none_or(|old| old == app.get_detail_title()) {
                app.set_detail_title(title);
            }
            if old_note.is_none_or(|old| old == app.get_detail_note()) {
                app.set_detail_note(note);
            }
            app.set_detail_important(task.important);
            app.set_detail_is_target(!matches!(task.period, Period::Day(_)));
            app.set_detail_daily(task.is_daily());
            if let Some(state) = self.state.borrow().as_ref() {
                let origin = task.origin.map(|origin| self.name_of(state, origin));
                app.set_detail_date(self.name_of(state, task.period));
                app.set_detail_days(super::days::text(state, task.period, &task.days));
                app.set_detail_origin(origin.unwrap_or_default());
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
    /// and the rest is still saved. Returns false if the store could not be written; the text
    /// then stays in the panel.
    pub(super) fn save_detail(&self) -> bool {
        let task = match self.detail_task() {
            Ok(Some(task)) => task,
            Ok(None) => return true,
            Err(error) => {
                self.finish(Some(&error.into()));
                return false;
            }
        };
        let (title, note) = self.ui(|_, app| (app.get_detail_title(), app.get_detail_note()));
        let cleaned = clean_title(&title);
        let found = cleaned.as_ref().err().map_or(TitleIssue::None, issue);
        self.ui(|_, app| app.set_detail_issue(found));
        let new_title = cleaned.unwrap_or_else(|_| task.title.clone());
        if new_title == task.title && note == task.note.as_str() {
            return true;
        }
        let result = self
            .state
            .borrow_mut()
            .as_mut()
            .map(|state| state.edit(task.id, &new_title, &note, task.important));
        let error = result.and_then(Result::err);
        if error.is_none() {
            // Saved, so the panel may show how it was stored. A bad title is still unsaved.
            let title = match found {
                TitleIssue::None => title,
                _ => task.title.into(),
            };
            self.loaded.replace(Some((title, note)));
        }
        self.finish(error.as_ref());
        error.is_none()
    }

    /// Stores a note that is still being typed, in case the app never gets to the end of it.
    /// The panel stays as it is. The title is not touched: half of one is of no use.
    pub(super) fn save_note(&self) {
        let note = self.ui(|_, app| {
            // This edit would take the undo which those messages offer.
            let waits = matches!(app.get_notice(), Notice::TaskDeleted | Notice::TaskAdded);
            (app.get_detail_open() && !waits).then(|| app.get_detail_note())
        });
        let Some(note) = note else { return };
        let loaded = self.loaded.borrow().clone();
        let Some((title, _)) = loaded.filter(|(_, stored)| *stored != note) else {
            return;
        };
        let result = match self.detail_task() {
            Ok(Some(task)) => self
                .state
                .borrow_mut()
                .as_mut()
                .map(|state| state.edit(task.id, &task.title, &note, task.important)),
            Ok(None) => None,
            Err(error) => Some(Err(error.into())),
        };
        match result {
            Some(Ok(())) => {
                self.loaded.replace(Some((title, note)));
                if self.ui(|_, app| app.get_notice() == Notice::SaveFailed) {
                    self.dismiss_notice();
                }
            }
            Some(Err(error)) => self.finish(Some(&error)),
            None => {}
        }
    }

    // The calendar

    pub(super) fn show_calendar(&self, id: SharedString) {
        let period = match self.stored_task(&id) {
            Ok(Some(task)) => Some(task.period),
            _ if id.is_empty() => self.draft.get(),
            _ => None,
        };
        let Some(period) = period else { return };
        let Some((today, first_day)) = self
            .state
            .borrow()
            .as_ref()
            .map(|state| (state.today(), state.first_day()))
        else {
            return;
        };
        // A target starts at today if that is in its week or month.
        let (chosen, focused) = match period {
            Period::Day(date) => (Some(date), date),
            week @ Period::Week(monday) => {
                let current = Period::week_containing(today, first_day) == week;
                (None, if current { today } else { monday })
            }
            month @ Period::Month { year, month: m } => {
                let current = Period::month_containing(today) == month;
                let first = Date::new(year, m, 1).unwrap_or(today);
                (None, if current { today } else { first })
            }
        };
        self.calendar_task.replace(id);
        self.draw_calendar(Calendar {
            chosen,
            focused,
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
        self.pick(|calendar| Period::Day(calendar.date(index)));
    }

    pub(super) fn pick_week(&self) {
        self.pick(|calendar| Period::week_containing(calendar.focused, calendar.first_day));
    }

    pub(super) fn pick_month(&self) {
        self.pick(|calendar| Period::month_containing(calendar.focused));
    }

    /// Moves the task that the calendar was opened for, also if it is still to be added.
    fn pick(&self, period: impl FnOnce(&Calendar) -> Period) {
        let period = self.calendar.borrow().as_ref().map(period);
        let id = self.calendar_task.borrow().clone();
        let Some(period) = period else { return };
        if id.is_empty() {
            self.set_draft(period);
        } else {
            self.act_on(&id, |state, id| state.move_to(id, period));
        }
    }
}
