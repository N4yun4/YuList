//! Everything kept on disk. Errors are codes; the UI turns them into sentences.

mod db;
mod settings;

pub use db::{Change, Store, StoreError};
pub use settings::{
    Accent, Density, FirstDay, Motion, NewTaskPosition, Settings, TextSize, ThemeChoice,
    WindowPlace,
};
