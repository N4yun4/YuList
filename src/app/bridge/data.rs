//! What the settings do with all tasks at once: export, import, backups and deleting them.

use std::path::{Path, PathBuf};
use std::sync::PoisonError;

use jiff::Timestamp;
use slint::{ComponentHandle, Model, SharedString};

use super::{BackupReason, BackupRow, Bridge, Link, Notice, Prefs, Question, Section, View};
use crate::app::{locale, rows};
use crate::platform::{shell, window as platform_window};
use crate::store::{self, Backup, BackupKind, ImportError, Store, StoreError};

const SOURCE: &str = "https://github.com/N4yun4/YuList";
const RELEASES: &str = "https://github.com/N4yun4/YuList/releases";
const SLINT: &str = "https://slint.dev/";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Purpose {
    Export,
    Import,
}

impl Bridge {
    // The file dialogs

    pub(super) fn pick_export(&self) {
        self.pick_file(Purpose::Export);
    }

    pub(super) fn pick_import(&self) {
        self.pick_file(Purpose::Import);
    }

    /// Shows the dialog from another thread, so that the app goes on.
    fn pick_file(&self, purpose: Purpose) {
        if self.picking.get().is_some() {
            return;
        }
        let today = self.state.borrow().as_ref().map(|state| state.today());
        let Some(today) = today else { return };
        let owner = platform_window::main_window();
        let picked = self.picked.clone();
        let window = self.window.clone();
        let started = std::thread::Builder::new().spawn(move || {
            let path = match purpose {
                // Not named like a daily backup, in case it is put next to them.
                Purpose::Export => shell::pick_save(&format!("YuList {today}.json"), owner),
                Purpose::Import => shell::pick_open(owner),
            };
            *picked.lock().unwrap_or_else(PoisonError::into_inner) = path;
            // Fails only when the app is already closing.
            let _ = window.upgrade_in_event_loop(|window| {
                window.global::<Prefs>().invoke_file_picked();
            });
        });
        self.picking.set(started.is_ok().then_some(purpose));
    }

    pub(super) fn file_picked(&self) {
        let picked = self
            .picked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        match (self.picking.take(), picked) {
            (Some(Purpose::Export), Some(path)) => self.export_to(&path),
            (Some(Purpose::Import), Some(path)) => self.offer_import(&path),
            _ => {}
        }
    }

    pub(super) fn export_to(&self, path: &Path) {
        let tasks = self.state.borrow().as_ref().map(|s| s.store().all());
        match tasks {
            Some(Ok(tasks)) => match store::export(path, &tasks) {
                Ok(()) => self.report(Notice::TasksExported, tasks.len()),
                Err(_) => self.show_notice(Notice::ExportFailed),
            },
            // Not the fault of the chosen file.
            Some(Err(error)) => {
                if matches!(error, StoreError::Io(_)) && !self.reopen() {
                    return;
                }
                self.show_notice(Notice::TasksUnreadable);
                self.refresh();
            }
            None => {}
        }
    }

    // The questions

    pub(super) fn offer_import(&self, path: &Path) {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        self.offer(Question::Import, path, &name);
    }

    pub(super) fn offer_restore(&self, index: i32) {
        let backup = usize::try_from(index)
            .ok()
            .and_then(|index| self.backups.borrow().get(index).cloned());
        if let Some(backup) = backup {
            let row = self.backup_row(&backup);
            self.ui(|window, _| window.global::<Prefs>().set_question_backup(row));
            self.offer(Question::Restore, &backup.path, "");
        }
    }

    /// Asks only about a file that can really be used.
    fn offer(&self, question: Question, path: &Path, source: &str) {
        match store::check(path) {
            Ok(count) => {
                self.dismiss_notice();
                self.ask(question, source, count, Some(path.to_owned()));
            }
            Err(error) => self.show_file_error(&error),
        }
    }

    pub(super) fn ask_delete_all(&self) {
        let count = self.state.borrow().as_ref().map(|s| s.store().all());
        match count {
            Some(Ok(tasks)) => self.ask(Question::DeleteAll, "", tasks.len(), None),
            // Without a backup of all of them, none is deleted.
            Some(Err(error)) => self.finish(Some(&error.into())),
            None => {}
        }
    }

    pub(super) fn ask(
        &self,
        question: Question,
        source: &str,
        tasks: usize,
        file: Option<PathBuf>,
    ) {
        self.asked.replace(file);
        self.ui(|window, _| {
            let prefs = window.global::<Prefs>();
            prefs.set_question_source(source.into());
            prefs.set_question_tasks(tasks.try_into().unwrap_or(i32::MAX));
            prefs.set_question(question);
        });
    }

    pub(super) fn answer(&self, yes: bool) {
        let question = self.ui(|window, _| {
            let prefs = window.global::<Prefs>();
            let question = prefs.get_question();
            prefs.set_question(Question::None);
            question
        });
        let file = self.asked.take();
        if !yes {
            return;
        }
        let import = |store: &Store, dir: &Path| match &file {
            Some(file) => store::import(store, file, dir, Timestamp::now()),
            None => Err(ImportError::Invalid),
        };
        match question {
            Question::None => {}
            Question::Import => self.replace_tasks(Notice::TasksImported, import),
            Question::Restore => self.replace_tasks(Notice::TasksRestored, import),
            Question::DeleteAll => self.replace_tasks(Notice::AllDeleted, |store, dir| {
                let count = store.all()?.len();
                store::wipe(store, dir, Timestamp::now())?;
                Ok(count)
            }),
            Question::Reset => self.reset_settings(),
        }
    }

    /// Runs what puts other tasks in the place of all current ones and returns how many it was
    /// about.
    fn replace_tasks(
        &self,
        done: Notice,
        replace: impl FnOnce(&Store, &Path) -> Result<usize, ImportError>,
    ) {
        // Text that cannot be saved would be missing from the backup, too.
        if !self.close_detail() {
            self.ui(|_, app| app.set_view(View::Day));
            return;
        }
        let Some(result) = self.state.borrow_mut().as_mut().map(|state| {
            let result = replace(state.store(), &self.dir);
            // Even what is reported as failed may have been stored, and then the undo would
            // mix tasks from before into the new ones.
            if matches!(result, Ok(_) | Err(ImportError::Store(_))) {
                state.data_replaced();
            }
            result
        }) else {
            return;
        };
        match result {
            Ok(count) => {
                self.finish(None);
                self.report(done, count);
            }
            Err(ImportError::Store(error)) => self.finish(Some(&error.into())),
            Err(error) => self.show_file_error(&error),
        }
        self.list_backups();
    }

    fn show_file_error(&self, error: &ImportError) {
        self.show_notice(match error {
            ImportError::NotYuList | ImportError::Invalid => Notice::FileDamaged,
            ImportError::TooNew(_) => Notice::FileTooNew,
            ImportError::Io(_) => Notice::FileUnreadable,
            ImportError::Store(_) => Notice::SaveFailed,
        });
    }

    fn report(&self, notice: Notice, tasks: usize) {
        self.ui(|_, app| app.set_notice_tasks(tasks.try_into().unwrap_or(i32::MAX)));
        self.show_notice(notice);
    }

    // The backups

    /// Reads the backups again, but only while they can be seen: it opens every file.
    pub(super) fn list_backups(&self) {
        if self.section_shown() != Some(Section::Data) {
            return;
        }
        let backups = store::backups(&self.dir);
        let new: Vec<_> = backups.iter().map(|b| self.backup_row(b)).collect();
        self.backups.replace(backups);
        rows::sync(&self.backup_rows, new);
        self.ui(|window, _| {
            let prefs = window.global::<Prefs>();
            let focused = prefs.get_focused_backup();
            if !focused.is_empty() && self.backup_rows.iter().all(|row| row.id != focused) {
                prefs.set_focused_backup(SharedString::new());
                window.invoke_take_focus();
            }
        });
    }

    fn backup_row(&self, backup: &Backup) -> BackupRow {
        let lang = self.lang.get();
        let name = backup.path.file_name().unwrap_or_default();
        BackupRow {
            id: name.to_string_lossy().as_ref().into(),
            date: locale::day_title(lang, backup.date).into(),
            time: backup.time.map_or(SharedString::new(), |time| {
                locale::time_of_day(lang, time).into()
            }),
            reason: match backup.kind {
                BackupKind::Daily => BackupReason::Daily,
                BackupKind::BeforeImport => BackupReason::BeforeImport,
                BackupKind::BeforeWipe => BackupReason::BeforeWipe,
            },
            tasks: backup.tasks.try_into().unwrap_or(i32::MAX),
        }
    }

    pub(super) fn open_link(&self, link: Link) {
        if shell::open(&self.target(link)).is_err() {
            self.show_notice(Notice::OpenFailed);
        }
    }

    pub(super) fn target(&self, link: Link) -> String {
        match link {
            Link::Folder => self.dir.to_string_lossy().into_owned(),
            Link::Source => SOURCE.to_owned(),
            Link::Releases => RELEASES.to_owned(),
            Link::Slint => SLINT.to_owned(),
        }
    }
}
