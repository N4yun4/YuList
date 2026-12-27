//! The task that is open in the panel, and the calendar its date is chosen from.

use jiff::ToSpan;
use jiff::civil::Date;
use slint::{Model, ModelRc, SharedString};

use super::{Bridge, Notice, TitleIssue, issue};
use crate::app::calendar::{Calendar, ranges};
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
        self.finish_calendar();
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
                let some = task.is_daily() && !task.days.is_empty();
                app.set_detail_date(self.name_with(state, task.period, some, &task.days));
                app.set_detail_some_days(some);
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

    /// A period, and the dates in it if a target is only for `some` of them.
    pub(super) fn name_with(
        &self,
        state: &AppState,
        period: Period,
        some: bool,
        days: &[Date],
    ) -> SharedString {
        let name = self.name_of(state, period);
        match some {
            true => format!("{name}: {}", ranges(&state.days_in(period, days))).into(),
            false => name,
        }
    }

    pub(super) fn show_calendar(&self, id: SharedString) {
        let of = match self.stored_task(&id) {
            Ok(Some(task)) => Some((task.period, task.is_daily(), task.days)),
            _ if id.is_empty() => self.draft.get().map(|period| {
                let daily = self.ui(|_, app| app.get_draft_daily());
                (period, daily, self.draft_days.borrow().clone())
            }),
            _ => None,
        };
        let Some((period, daily, days)) = of else {
            return;
        };
        let found = self.state.borrow().as_ref().map(|state| {
            let days = match daily {
                true => state.days_in(period, &days),
                false => Vec::new(),
            };
            (state.today(), state.first_day(), days)
        });
        let Some((today, first_day, days)) = found else {
            return;
        };
        // A target starts at today if that is in its week or month.
        let (chosen, focused, target) = match period {
            Period::Day(date) => (vec![date], date, None),
            _ => {
                let (first, last) = period.range(first_day);
                (days, today.clamp(first, last), Some(period))
            }
        };
        let focused = match chosen.contains(&focused) {
            true => focused,
            false => chosen.first().copied().unwrap_or(focused),
        };
        self.calendar_task.replace(id);
        self.draw_calendar(Calendar {
            chosen,
            focused,
            first_day,
            target,
            changed: false,
        });
    }

    pub(super) fn calendar_step_days(&self, days: i32) {
        self.step_calendar(days.days());
    }

    pub(super) fn calendar_step_months(&self, months: i32) {
        self.step_calendar(months.months());
    }

    fn step_calendar(&self, span: jiff::Span) {
        let calendar = self.calendar.borrow().clone();
        if let Some(mut calendar) = calendar {
            calendar.step(span);
            self.draw_calendar(calendar);
        }
    }

    fn draw_calendar(&self, calendar: Calendar) {
        let lang = self.lang.get();
        self.ui(|_, app| {
            app.set_calendar_title(locale::month_title(lang, calendar.focused).into());
            app.set_calendar_weekdays(ModelRc::from(calendar.weekdays(lang).as_slice()));
            app.set_calendar_current(calendar.focused_index());
        });
        self.mark_dates(&calendar, &calendar.chosen);
        *self.calendar.borrow_mut() = Some(calendar);
    }

    fn mark_dates(&self, calendar: &Calendar, chosen: &[Date]) {
        let Some(today) = self.state.borrow().as_ref().map(AppState::today) else {
            return;
        };
        let days = calendar.days(self.lang.get(), today, chosen);
        // Row by row, as the mouse may be held down on one.
        if self.calendar_days.row_count() != days.len() {
            self.calendar_days.set_vec(days);
            return;
        }
        for (row, day) in days.into_iter().enumerate() {
            if self.calendar_days.row_data(row).as_ref() != Some(&day) {
                self.calendar_days.set_row_data(row, day);
            }
        }
    }

    /// Shows what letting go of the mouse would choose. Without a place, what is chosen.
    pub(super) fn calendar_drag(&self, from: i32, to: i32) {
        if let Some(calendar) = self.calendar.borrow().as_ref() {
            let dates = match from < 0 {
                true => calendar.chosen.clone(),
                false => calendar.picked(calendar.date(from), calendar.date(to), false),
            };
            self.mark_dates(calendar, &dates);
        }
    }

    /// Chooses a day, or several between two places. Returns whether the calendar is done with:
    /// the date of a task is only one, while more can be added to those of a target.
    pub(super) fn pick_days(&self, from: i32, to: i32) -> bool {
        let calendar = self.calendar.borrow().clone();
        let Some(calendar) = calendar else {
            return true;
        };
        let (from, to) = (calendar.date(from), calendar.date(to));
        let single = calendar.target.is_none() && from == to;
        let dates = calendar.picked(from, to, false);
        self.choose_dates(calendar, dates, from);
        single
    }

    /// The Enter key: takes the day it is on, unless dates of a target are chosen already.
    pub(super) fn calendar_enter(&self) -> bool {
        let current = self.calendar.borrow().as_ref().and_then(|calendar| {
            let done = calendar.target.is_some() && !calendar.chosen.is_empty();
            (!done).then(|| calendar.focused_index())
        });
        if let Some(index) = current {
            self.pick_days(index, index);
        }
        true
    }

    /// Goes some days on and chooses all that are on the way.
    pub(super) fn calendar_extend(&self, days: i32) {
        let calendar = self.calendar.borrow().clone();
        let Some(calendar) = calendar else { return };
        let to = calendar.focused.saturating_add(days.days());
        let dates = calendar.picked(calendar.focused, to, true);
        // Further on is another month.
        if dates.contains(&to) {
            self.choose_dates(calendar, dates, to);
        }
    }

    fn choose_dates(&self, mut calendar: Calendar, dates: Vec<Date>, focused: Date) {
        calendar.focused = focused;
        let several = dates.len() > 1;
        let period = calendar.choose(dates);
        if self.calendar_task.borrow().is_empty() {
            self.draft_days.replace(calendar.chosen.clone());
            self.ui(|_, app| app.set_draft_daily(several));
            self.set_draft(period);
        }
        self.draw_calendar(calendar);
    }

    /// The calendar is closed. Only now is a stored task changed, so that it is one step to undo.
    pub(super) fn finish_calendar(&self) {
        let id = self.calendar_task.borrow().clone();
        if id.is_empty() {
            return;
        }
        let chosen = self.calendar.borrow_mut().as_mut().and_then(|calendar| {
            let dates = calendar.chosen.clone();
            let period = calendar.clone().choose(dates.clone());
            std::mem::take(&mut calendar.changed).then_some((period, dates))
        });
        if let Some((period, dates)) = chosen {
            let daily = dates.len() > 1;
            self.act_on(&id, |state, id| state.set_dates(id, period, dates, daily));
        }
    }

    pub(super) fn pick_week(&self) {
        self.pick_whole(|calendar| Period::week_containing(calendar.focused, calendar.first_day));
    }

    pub(super) fn pick_month(&self) {
        self.pick_whole(|calendar| Period::month_containing(calendar.focused));
    }

    /// Moves the task that the calendar was opened for, also if it is still to be added.
    fn pick_whole(&self, period: impl FnOnce(&Calendar) -> Period) {
        let period = self.calendar.borrow_mut().take().as_ref().map(period);
        let id = self.calendar_task.borrow().clone();
        let Some(period) = period else { return };
        if id.is_empty() {
            self.draft_days.take();
            self.set_draft(period);
        } else {
            let daily = matches!(self.stored_task(&id), Ok(Some(task)) if task.daily);
            self.act_on(&id, |state, id| {
                state.set_dates(id, period, Vec::new(), daily)
            });
        }
    }
}
