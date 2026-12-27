//! Test helper: saves tasks until it is killed, printing each id once it is on disk.

use std::io::Write;
use std::path::PathBuf;

use jiff::Timestamp;
use yulist::domain::{Period, Task};
use yulist::store::{Change, Store, StoreError};

fn main() -> Result<(), StoreError> {
    let dir = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .expect("usage: crash_writer <dir>"),
    );
    let store = Store::open(&dir)?;
    let mut out = std::io::stdout();
    loop {
        let id = store.next_id()?;
        store.apply(&[Change::Put(Task {
            id,
            title: format!("task {id}"),
            note: String::new(),
            important: false,
            done_at: None,
            period: Period::Day(jiff::civil::date(2027, 1, 1)),
            origin: None,
            daily: false,
            days: Vec::new(),
            ticks: Vec::new(),
            order: 0,
            created_at: Timestamp::UNIX_EPOCH,
        })])?;
        writeln!(out, "{id}")?;
        out.flush()?;
    }
}
