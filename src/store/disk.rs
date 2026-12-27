//! A disk that fails when a unit test asks for it, below the real database.

use std::cell::Cell;
use std::fs::{File, OpenOptions};
use std::io;
use std::ops::Bound;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use redb::backends::FileBackend;
use redb::{BackendError, Builder, Database, StorageBackend};

use super::StoreError;

thread_local! {
    static WRITES_LEFT: Cell<Option<u32>> = const { Cell::new(None) };
    static VANISHES: Cell<bool> = const { Cell::new(false) };
    static GONE: Cell<bool> = const { Cell::new(false) };
    static UNCACHED: Cell<bool> = const { Cell::new(false) };
}

/// After this many more writes the open file stops working until it is opened again.
pub(crate) fn fail_after(writes: u32) {
    WRITES_LEFT.set(Some(writes));
    VANISHES.set(false);
}

/// Like `fail_after`, but then the whole disk is gone, as after `set_gone(true)`.
pub(crate) fn vanish_after(writes: u32) {
    WRITES_LEFT.set(Some(writes));
    VANISHES.set(true);
}

/// Whether the failure asked for has not happened. Forgets it.
pub(crate) fn still_waiting() -> bool {
    WRITES_LEFT.take().is_some()
}

/// While `true`, no file can be used or opened.
pub(crate) fn set_gone(gone: bool) {
    GONE.set(gone);
}

/// Files opened from now on are read from the disk every time.
pub(crate) fn turn_cache_off() {
    UNCACHED.set(true);
}

pub(super) fn create(builder: Builder, path: &Path) -> Result<Database, StoreError> {
    let mut options = OpenOptions::new();
    let file = options.create(true).truncate(false);
    database(builder, file.read(true).write(true), path)
}

pub(super) fn open(builder: Builder, path: &Path) -> Result<Database, StoreError> {
    if std::fs::metadata(path)?.len() == 0 {
        // As the real one does.
        return Err(StoreError::Corrupt);
    }
    database(builder, OpenOptions::new().read(true).write(true), path)
}

fn database(
    mut builder: Builder,
    options: &OpenOptions,
    path: &Path,
) -> Result<Database, StoreError> {
    if GONE.get() {
        return Err(failure().into());
    }
    if UNCACHED.get() {
        builder.set_cache_size(0);
    }
    let file: File = options.open(path)?;
    Ok(builder.create_with_backend(FailingFile {
        file: FileBackend::new(file),
        broken: AtomicBool::new(false),
    })?)
}

fn failure() -> io::Error {
    io::Error::other("the test disk fails")
}

#[derive(Debug)]
struct FailingFile {
    file: FileBackend,
    broken: AtomicBool,
}

impl FailingFile {
    fn check(&self) -> Result<(), BackendError> {
        if WRITES_LEFT.get() == Some(0) {
            WRITES_LEFT.set(None);
            self.broken.store(true, Ordering::Relaxed);
            GONE.set(VANISHES.get());
        }
        if GONE.get() || self.broken.load(Ordering::Relaxed) {
            return Err(failure().into());
        }
        Ok(())
    }

    fn check_write(&self) -> Result<(), BackendError> {
        self.check()?;
        WRITES_LEFT.set(WRITES_LEFT.get().map(|left| left - 1));
        Ok(())
    }
}

type Edge = Bound<u64>;

impl StorageBackend for FailingFile {
    fn len(&self) -> Result<u64, BackendError> {
        self.check()?;
        self.file.len()
    }

    fn read(&self, offset: u64, out: &mut [u8]) -> Result<(), BackendError> {
        self.check()?;
        self.file.read(offset, out)
    }

    fn set_len(&self, len: u64) -> Result<(), BackendError> {
        self.check_write()?;
        self.file.set_len(len)
    }

    fn sync_data(&self) -> Result<(), BackendError> {
        self.check_write()?;
        self.file.sync_data()
    }

    fn write(&self, offset: u64, data: &[u8]) -> Result<(), BackendError> {
        self.check_write()?;
        self.file.write(offset, data)
    }

    // Closing and unlocking work on a broken handle too.
    fn close(&self) -> Result<(), BackendError> {
        self.file.close()
    }

    fn try_lock_range(&self, start: Edge, end: Edge) -> Result<bool, BackendError> {
        self.file.try_lock_range(start, end)
    }

    fn try_lock_shared_range(&self, start: Edge, end: Edge) -> Result<bool, BackendError> {
        self.file.try_lock_shared_range(start, end)
    }

    fn lock_range(&self, start: Edge, end: Edge) -> Result<(), BackendError> {
        self.file.lock_range(start, end)
    }

    fn lock_shared_range(&self, start: Edge, end: Edge) -> Result<(), BackendError> {
        self.file.lock_shared_range(start, end)
    }

    fn unlock_range(&self, start: Edge, end: Edge) -> Result<(), BackendError> {
        self.file.unlock_range(start, end)
    }

    fn query_lock_range(&self, start: Edge, end: Edge) -> Result<bool, BackendError> {
        self.file.query_lock_range(start, end)
    }
}
