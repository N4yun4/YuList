//! Application state behind the UI: what is shown, what the user can do, and undo.

pub mod locale;
mod state;

pub use state::{ActionError, AppState};
