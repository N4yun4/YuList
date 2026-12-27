//! Opening the store, and what the user can do when that fails.

use jiff::Timestamp;

use super::{Bridge, StartProblem, now};
use crate::app::{AppState, locale};
use crate::store::{self, Backup, Settings, Store, StoreError};

impl Bridge {
    pub(super) fn open_store(&self) {
        match Store::open(&self.dir).and_then(|store| AppState::open(store, now())) {
            Ok(state) => self.start(state),
            Err(error) => {
                // The user's settings are in the file that cannot be read.
                self.apply_settings(&Settings::default());
                self.show_problem(&error);
            }
        }
    }

    pub(super) fn start(&self, state: AppState) {
        let settings = state.settings().clone();
        *self.state.borrow_mut() = Some(state);
        self.ui(|_, app| app.set_problem(StartProblem::None));
        self.apply_settings(&settings);
    }

    pub(super) fn show_problem(&self, error: &StoreError) {
        let problem = match error {
            StoreError::Corrupt => StartProblem::Damaged,
            StoreError::TooNew(_) => StartProblem::TooNew,
            StoreError::InUse => StartProblem::InUse,
            StoreError::Io(_) => StartProblem::Unreadable,
        };
        let backup = match error {
            StoreError::Corrupt => self.useful_backups().next(),
            _ => None,
        };
        self.ui(|_, app| {
            if let Some(backup) = backup {
                app.set_backup_date(locale::day_title(self.lang.get(), backup.date).into());
                app.set_backup_tasks(backup.tasks.try_into().unwrap_or(i32::MAX));
            }
            app.set_problem(problem);
        });
    }

    /// The copies made before an import or wipe can be empty; those bring nothing back.
    pub(super) fn useful_backups(&self) -> impl Iterator<Item = Backup> {
        store::backups(&self.dir)
            .into_iter()
            .filter(|b| b.tasks > 0)
    }

    pub(super) fn restore_backup(&self) {
        self.recover(|store| {
            self.useful_backups()
                .any(|b| store::import(store, &b.path, &self.dir, Timestamp::now()).is_ok())
        });
    }

    pub(super) fn start_empty(&self) {
        self.recover(|_| true);
    }

    /// Moves the damaged file aside, fills a new store and opens it.
    pub(super) fn recover(&self, fill: impl FnOnce(&Store) -> bool) {
        let store = match Store::open(&self.dir) {
            Err(StoreError::Corrupt) => store::set_aside_corrupt(&self.dir)
                .map_err(StoreError::from)
                .and_then(|_| Store::open(&self.dir)),
            // An earlier attempt got this far: the file is good, so it is not moved away.
            other => other,
        };
        let state = store.and_then(|store| {
            if !fill(&store) {
                return Err(StoreError::Corrupt);
            }
            AppState::open(store, now())
        });
        match state {
            Ok(state) => self.start(state),
            Err(_) => self.ui(|_, app| app.set_recovery_failed(true)),
        }
    }
}
