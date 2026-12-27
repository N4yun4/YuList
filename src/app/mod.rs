//! Application state behind the UI: what is shown, what the user can do, and undo.

pub mod bridge;
mod calendar;
pub mod locale;
mod rows;
mod state;

pub use state::{ActionError, AppState, Group, Item};
