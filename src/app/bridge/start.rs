//! Opening the store, and what the user can do when that fails.

use std::path::Path;

use jiff::Timestamp;

use super::{Bridge, StartProblem, now};
use crate::app::{AppState, locale};
use crate::store::{self, Backup, ImportError, Settings, Store, StoreError};

impl Bridge {
    pub(super) fn open_store(&self) {
        match self.open_state() {
            Ok(state) => self.start(state),
            Err(error) => {
                // The user's settings are in the file that cannot be read.
                self.apply_settings(&Settings::default());
                self.show_problem(&error);
            }
        }
    }

    /// Damage can show in either step: the settings are read only in the second.
    pub(super) fn open_state(&self) -> Result<AppState, StoreError> {
        AppState::open(Store::open(&self.dir)?, now())
    }

    pub(super) fn start(&self, state: AppState) {
        let settings = state.settings().clone();
        *self.state.borrow_mut() = Some(state);
        self.ui(|_, app| {
            app.set_problem(StartProblem::None);
            app.set_recovery_failed(false);
        });
        self.apply_settings(&settings);
        if settings.autostart {
            // The app may have been moved since. If this fails, the old entry stays.
            self.set_autostart(true);
        }
    }

    pub(super) fn show_problem(&self, error: &StoreError) {
        let problem = match error {
            StoreError::Corrupt => StartProblem::Damaged,
            StoreError::TooNew(_) => StartProblem::TooNew,
            StoreError::InUse => StartProblem::InUse,
            StoreError::Io(_) => StartProblem::Unreadable,
        };
        let backup = match error {
            StoreError::Corrupt => self.useful_backup(),
            _ => None,
        };
        self.ui(|_, app| {
            // No tasks means no backup.
            app.set_backup_tasks(0);
            if let Some(backup) = &backup {
                app.set_backup_date(locale::day_title(self.lang.get(), backup.date).into());
                app.set_backup_tasks(backup.tasks.try_into().unwrap_or(i32::MAX));
            }
            app.set_problem(problem);
        });
        self.offered.replace(backup.map(|backup| backup.path));
    }

    /// The newest backup that can really be restored. The copies made before an import or wipe
    /// can be empty; those bring nothing back.
    fn useful_backup(&self) -> Option<Backup> {
        store::backups(&self.dir)
            .into_iter()
            .find(|b| b.tasks > 0 && store::check(&b.path).is_ok())
    }

    pub(super) fn restore_backup(&self) {
        let offered = self.offered.borrow().clone();
        if let Some(backup) = offered {
            self.recover(Some(&backup));
        }
    }

    pub(super) fn start_empty(&self) {
        self.recover(None);
    }

    fn recover(&self, backup: Option<&Path>) {
        match self.replace_damaged(backup) {
            Ok(state) => self.start(state),
            Err(_) => {
                // The backup may be what has changed, so look again for what can be offered.
                self.show_problem(&StoreError::Corrupt);
                self.ui(|_, app| app.set_recovery_failed(true));
            }
        }
    }

    /// Moves the damaged file aside and opens a new one with the tasks of the backup. If any
    /// of that fails, the damaged file is back in its place, so the next start says so again.
    fn replace_damaged(&self, backup: Option<&Path>) -> Result<AppState, ImportError> {
        if let Some(backup) = backup {
            store::check(backup)?;
        }
        let fill = |state: AppState| {
            if let Some(backup) = backup {
                store::import(state.store(), backup, &self.dir, Timestamp::now())?;
            }
            Ok(state)
        };
        match self.open_state() {
            Err(StoreError::Corrupt) => {}
            // The damaged file has gone, or an earlier attempt could not put it back.
            Ok(state) if state.store().all().is_ok_and(|tasks| tasks.is_empty()) => {
                return fill(state);
            }
            // Someone has put a good file there meanwhile. It is not ours to replace.
            other => return Ok(other?),
        }
        let aside = store::set_aside_corrupt(&self.dir).map_err(StoreError::from)?;
        let filled = self.open_state().map_err(ImportError::from).and_then(fill);
        filled.inspect_err(|_| {
            // Nothing more can be done if this fails: both files are still in the folder.
            let _ = store::put_back(&self.dir, &aside);
        })
    }
}
