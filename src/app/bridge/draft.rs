//! The form for a new task with everything about it.

use jiff::{Timestamp, ToSpan};

use super::{Bridge, Notice, TitleIssue, When, issue};
use crate::app::{ActionError, AppState};
use crate::domain::Period;

/// The periods that have a button of their own.
fn period_for(state: &AppState, when: When) -> Option<Period> {
    let today = state.today();
    match when {
        When::Today => Some(Period::Day(today)),
        When::Tomorrow => Some(Period::Day(today.saturating_add(1.day()))),
        When::Week => Some(Period::week_containing(today, state.first_day())),
        When::Month => Some(Period::month_containing(today)),
        When::Other => None,
    }
}

impl Bridge {
    pub(super) fn open_draft(&self) {
        // Someone who typed a note is not done with it. Everything else is chosen again quickly,
        // and starts with what the page is about.
        let unfinished = self.ui(|_, app| !app.get_draft_note().trim().is_empty());
        if !unfinished || self.draft.get().is_none() {
            self.draft.set(self.page_target());
            self.draft_days.take();
            self.ui(|_, app| {
                app.set_draft_important(false);
                app.set_draft_daily(false);
            });
        }
        if self.draft.get().is_some() {
            self.show_draft();
            self.ui(|_, app| {
                app.set_add_issue(TitleIssue::None);
                app.set_draft_open(true);
            });
        }
    }

    pub(super) fn draft_for(&self, when: When) {
        let period = self
            .state
            .borrow()
            .as_ref()
            .and_then(|state| period_for(state, when));
        if let Some(period) = period {
            self.draft_days.take();
            self.set_draft(period);
        }
    }

    pub(super) fn toggle_draft_daily(&self) {
        self.ui(|_, app| app.set_draft_daily(!app.get_draft_daily()));
        self.show_draft();
    }

    pub(super) fn set_draft(&self, period: Period) {
        self.draft.set(Some(period));
        self.show_draft();
    }

    pub(super) fn show_draft(&self) {
        let state = self.state.borrow();
        let (Some(state), Some(period)) = (state.as_ref(), self.draft.get()) else {
            return;
        };
        let buttons = [When::Today, When::Tomorrow, When::Week, When::Month];
        let when = buttons
            .into_iter()
            .find(|&when| period_for(state, when) == Some(period));
        self.ui(|_, app| {
            app.set_draft_when(when.unwrap_or(When::Other));
            let days = self.draft_days.borrow();
            let target = !matches!(period, Period::Day(_));
            let some = target
                && app.get_draft_daily()
                && state.days_in(period, &days) != state.days_in(period, &[]);
            app.set_draft_date(self.name_with(state, period, some, &days));
            app.set_draft_some_days(some);
            app.set_draft_is_target(target);
        });
    }

    pub(super) fn cancel_draft(&self) {
        self.draft.set(None);
        self.draft_days.take();
        self.ui(|_, app| {
            app.set_add_title("".into());
            app.set_draft_note("".into());
            app.set_draft_important(false);
            app.set_draft_daily(false);
        });
    }

    /// Returns the row of the new task, or -1 if it is not on the page or was not added.
    pub(super) fn add_draft(&self) -> i32 {
        let Some(period) = self.draft.get() else {
            return -1;
        };
        let (title, note, marks) = self.ui(|_, app| {
            (
                app.get_add_title(),
                app.get_draft_note(),
                [app.get_draft_important(), app.get_draft_daily()],
            )
        });
        let note = note.trim_end();
        let days = self.draft_days.borrow().clone();
        let add = |state: &mut AppState| {
            state.add_with(&title, note, marks, period, days.clone(), Timestamp::now())
        };
        let id = match self.act(add) {
            Some(Ok(id)) => id,
            Some(Err(ActionError::Title(error))) => {
                self.ui(|_, app| app.set_add_issue(issue(&error)));
                return -1;
            }
            _ => return -1,
        };
        self.cancel_draft();
        self.ui(|_, app| app.set_draft_open(false));
        self.mark_new(id).unwrap_or_else(|| {
            // It is somewhere else, so say where.
            let state = self.state.borrow();
            let date = state.as_ref().map(|state| self.name_of(state, period));
            self.ui(|_, app| app.set_notice_date(date.unwrap_or_default()));
            self.show_notice(Notice::TaskAdded);
            -1
        })
    }
}
