//! Pure domain rules: no I/O, no clock, no UI.

mod day;
mod period;
mod task;

pub use day::logical_today;
pub use period::Period;
pub use task::{ORDER_STEP, Task, TitleError, clean_title, order_between};
