//! Everything kept on disk. Errors are codes; the UI turns them into sentences.

mod db;
mod settings;
mod transfer;

pub use db::{Change, Store, StoreError};
pub use settings::{
    Accent, Density, FirstDay, Motion, NewTaskPosition, Settings, TextSize, ThemeChoice,
    WindowPlace,
};
pub use transfer::{
    Backup, ImportError, backups, daily_backup, export, import, set_aside_corrupt, wipe,
};
