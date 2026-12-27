//! Everything kept on disk. Errors are codes; the UI turns them into sentences.

mod db;
#[cfg(test)]
pub(crate) mod disk;
mod settings;
mod transfer;

pub use db::{Change, Store, StoreError};
pub use settings::{
    Accent, Density, FirstDay, Motion, NewTaskPosition, Page, Settings, TextSize, ThemeChoice,
    WindowPlace,
};
pub use transfer::{
    Backup, BackupKind, ImportError, backups, check, daily_backup, export, file_is_missing, import,
    put_back, set_aside_corrupt, set_aside_unfinished, wipe,
};
