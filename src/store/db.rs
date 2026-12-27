use std::path::Path;

use jiff::civil::Date;
use redb::{
    Builder, Database, ReadableDatabase, ReadableTable, Table, TableDefinition, TableError,
};
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::Settings;
use crate::domain::{Period, Task};

pub(super) const FILE: &str = "yulist.redb";
/// The database is built under this name and renamed once it is complete.
const DRAFT: &str = "yulist.redb.new";
const CACHE_BYTES: usize = 4 * 1024 * 1024;
const SCHEMA: u32 = 1;

const TASKS: TableDefinition<u64, &[u8]> = TableDefinition::new("tasks");
/// `(kind, first day, order, id)`, so a range scan yields one period already sorted.
const BY_PERIOD: TableDefinition<(u8, i32, i64, u64), ()> = TableDefinition::new("by_period");
const META: TableDefinition<&str, &[u8]> = TableDefinition::new("meta");

#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Put(Task),
    Delete(u64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreError {
    Corrupt,
    /// See `file_is_missing`. `Store::open` does not check for it.
    Missing,
    InUse,
    TooNew(u32),
    Io(String),
}

impl From<std::io::Error> for StoreError {
    fn from(error: std::io::Error) -> Self {
        StoreError::Io(error.to_string())
    }
}

impl From<redb::Error> for StoreError {
    fn from(error: redb::Error) -> Self {
        use std::io::ErrorKind::{InvalidData, UnexpectedEof};
        match error {
            redb::Error::DatabaseAlreadyOpen => StoreError::InUse,
            redb::Error::Io(e) if !matches!(e.kind(), InvalidData | UnexpectedEof) => e.into(),
            redb::Error::Io(_)
            | redb::Error::Corrupted(_)
            | redb::Error::RepairAborted
            | redb::Error::UpgradeRequired(_)
            | redb::Error::TableTypeMismatch { .. }
            | redb::Error::TableIsMultimap(_)
            | redb::Error::TypeDefinitionChanged { .. }
            | redb::Error::TableDoesNotExist(_) => StoreError::Corrupt,
            other => StoreError::Io(other.to_string()),
        }
    }
}

macro_rules! from_redb {
    ($($error:ident),+) => {$(
        impl From<redb::$error> for StoreError {
            fn from(error: redb::$error) -> Self {
                redb::Error::from(error).into()
            }
        }
    )+};
}
from_redb!(
    DatabaseError,
    TransactionError,
    TableError,
    StorageError,
    CommitError
);

pub struct Store {
    db: Database,
}

impl Store {
    pub fn open(dir: &Path) -> Result<Store, StoreError> {
        std::fs::create_dir_all(dir)?;
        let store = Store {
            db: open_database(dir)?,
        };
        match store.schema()? {
            Some(SCHEMA) => {}
            Some(newer) if newer > SCHEMA => return Err(StoreError::TooNew(newer)),
            // A real database always has a schema, so never write one over what is there.
            _ => return Err(StoreError::Corrupt),
        }
        Ok(store)
    }

    pub fn next_id(&self) -> Result<u64, StoreError> {
        self.meta("next_id")?.ok_or(StoreError::Corrupt)
    }

    /// Applies all changes or none, and returns the changes that undo them.
    pub fn apply(&self, changes: &[Change]) -> Result<Vec<Change>, StoreError> {
        let txn = self.db.begin_write()?;
        let mut inverse = Vec::with_capacity(changes.len());
        {
            let mut tasks = txn.open_table(TASKS)?;
            let mut index = txn.open_table(BY_PERIOD)?;
            let mut meta = txn.open_table(META)?;
            let mut next_id: u64 = read(&meta, "next_id")?.ok_or(StoreError::Corrupt)?;
            for change in changes {
                match change {
                    Change::Put(task) => {
                        let old = put(&mut tasks, &mut index, task)?;
                        inverse.push(old.map_or(Change::Delete(task.id), Change::Put));
                        next_id = next_id.max(task.id.saturating_add(1));
                    }
                    Change::Delete(id) => {
                        if let Some(old) = remove(&mut tasks, &mut index, *id)? {
                            inverse.push(Change::Put(old));
                        }
                    }
                }
            }
            write(&mut meta, "next_id", &next_id)?;
        }
        txn.commit()?;
        inverse.reverse();
        Ok(inverse)
    }

    pub fn get(&self, id: u64) -> Result<Option<Task>, StoreError> {
        let tasks = self.db.begin_read()?.open_table(TASKS)?;
        tasks
            .get(id)?
            .map(|record| decode(record.value()))
            .transpose()
    }

    /// Tasks of one period, sorted by `(order, id)`.
    pub fn in_period(&self, period: Period) -> Result<Vec<Task>, StoreError> {
        self.between(period, period)
    }

    /// The tasks of the days from `first` to `last`, day by day. Targets are not among them.
    pub fn in_days(&self, first: Date, last: Date) -> Result<Vec<Task>, StoreError> {
        self.between(Period::Day(first), Period::Day(last))
    }

    fn between(&self, first: Period, last: Period) -> Result<Vec<Task>, StoreError> {
        let ((kind, start), (last_kind, end)) = (first.key(), last.key());
        let txn = self.db.begin_read()?;
        let tasks = txn.open_table(TASKS)?;
        let index = txn.open_table(BY_PERIOD)?;
        index
            .range((kind, start, i64::MIN, 0)..=(last_kind, end, i64::MAX, u64::MAX))?
            .map(|entry| {
                let id = entry?.0.value().3;
                let record = tasks.get(id)?.ok_or(StoreError::Corrupt)?;
                decode(record.value())
            })
            .collect()
    }

    pub fn all(&self) -> Result<Vec<Task>, StoreError> {
        let tasks = self.db.begin_read()?.open_table(TASKS)?;
        tasks
            .iter()?
            .map(|entry| decode(entry?.1.value()))
            .collect()
    }

    pub fn replace_all(&self, new: &[Task]) -> Result<(), StoreError> {
        let txn = self.db.begin_write()?;
        txn.delete_table(TASKS)?;
        txn.delete_table(BY_PERIOD)?;
        {
            let mut tasks = txn.open_table(TASKS)?;
            let mut index = txn.open_table(BY_PERIOD)?;
            let mut meta = txn.open_table(META)?;
            let mut next_id: u64 = read(&meta, "next_id")?.ok_or(StoreError::Corrupt)?;
            for task in new {
                put(&mut tasks, &mut index, task)?;
                next_id = next_id.max(task.id.saturating_add(1));
            }
            write(&mut meta, "next_id", &next_id)?;
        }
        txn.commit()?;
        Ok(())
    }

    pub fn settings(&self) -> Result<Settings, StoreError> {
        Ok(self.meta("settings")?.unwrap_or_default())
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<(), StoreError> {
        let txn = self.db.begin_write()?;
        write(&mut txn.open_table(META)?, "settings", settings)?;
        txn.commit()?;
        Ok(())
    }

    fn meta<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>, StoreError> {
        read(&self.db.begin_read()?.open_table(META)?, key)
    }

    fn schema(&self) -> Result<Option<u32>, StoreError> {
        match self.db.begin_read()?.open_table(META) {
            Ok(meta) => read(&meta, "schema"),
            Err(TableError::TableDoesNotExist(_)) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }
}

/// redb reports a file killed halfway through its creation as damaged, so a new database must
/// not appear under its real name until it is whole.
fn open_database(dir: &Path) -> Result<Database, StoreError> {
    let file = dir.join(FILE);
    if file.try_exists()? {
        return open_existing(&file);
    }
    let draft = dir.join(DRAFT);
    let create = || create_new(&draft);
    let db = match create() {
        Err(StoreError::Corrupt) => {
            std::fs::remove_file(&draft)?;
            create()?
        }
        other => other?,
    };
    // Another process may have finished while this one was getting the draft.
    if file.try_exists()? {
        drop(db);
        std::fs::remove_file(&draft)?;
        return open_existing(&file);
    }
    initialize(&db)?;
    std::fs::rename(&draft, &file)?;
    Ok(db)
}

fn builder() -> Builder {
    let mut builder = Database::builder();
    // Without the check redb trusts the file and may panic on damage, and with panic=abort
    // that would end the app before it could offer a backup.
    builder
        .set_cache_size(CACHE_BYTES)
        .set_check_integrity_on_open(true);
    builder
}

#[cfg(not(test))]
fn create_new(file: &Path) -> Result<Database, StoreError> {
    Ok(builder().create(file)?)
}

/// Unlike `create`, `open` refuses an empty file instead of starting a new database in it.
#[cfg(not(test))]
fn open_existing(file: &Path) -> Result<Database, StoreError> {
    Ok(builder().open(file)?)
}

// The unit tests need a disk that can fail.
#[cfg(test)]
fn create_new(file: &Path) -> Result<Database, StoreError> {
    super::disk::create(builder(), file)
}
#[cfg(test)]
fn open_existing(file: &Path) -> Result<Database, StoreError> {
    super::disk::open(builder(), file)
}

fn initialize(db: &Database) -> Result<(), StoreError> {
    let txn = db.begin_write()?;
    {
        txn.open_table(TASKS)?;
        txn.open_table(BY_PERIOD)?;
        let mut meta = txn.open_table(META)?;
        write(&mut meta, "schema", &SCHEMA)?;
        write(&mut meta, "next_id", &1u64)?;
    }
    txn.commit()?;
    Ok(())
}

type Tasks<'txn> = Table<'txn, u64, &'static [u8]>;
type Index<'txn> = Table<'txn, (u8, i32, i64, u64), ()>;

/// Stores a task and returns the one it replaced.
fn put(tasks: &mut Tasks, index: &mut Index, task: &Task) -> Result<Option<Task>, StoreError> {
    let old = remove(tasks, index, task.id)?;
    let (kind, start) = task.period.key();
    index.insert((kind, start, task.order, task.id), ())?;
    tasks.insert(task.id, encode(task)?.as_slice())?;
    Ok(old)
}

fn remove(tasks: &mut Tasks, index: &mut Index, id: u64) -> Result<Option<Task>, StoreError> {
    let Some(record) = tasks.remove(id)? else {
        return Ok(None);
    };
    let old = decode(record.value())?;
    let (kind, start) = old.period.key();
    index.remove((kind, start, old.order, id))?;
    Ok(Some(old))
}

fn read<T: DeserializeOwned>(
    meta: &impl ReadableTable<&'static str, &'static [u8]>,
    key: &str,
) -> Result<Option<T>, StoreError> {
    meta.get(key)?
        .map(|value| serde_json::from_slice(value.value()).map_err(|_| StoreError::Corrupt))
        .transpose()
}

fn write<T: Serialize>(
    meta: &mut Table<&'static str, &'static [u8]>,
    key: &str,
    value: &T,
) -> Result<(), StoreError> {
    meta.insert(key, encode(value)?.as_slice())?;
    Ok(())
}

fn encode<T: Serialize>(value: &T) -> Result<Vec<u8>, StoreError> {
    serde_json::to_vec(value).map_err(|e| StoreError::Io(e.to_string()))
}

/// `Period::key` panics on a month that is not on the calendar, so such a record is corrupt too.
fn decode(record: &[u8]) -> Result<Task, StoreError> {
    let task: Task = serde_json::from_slice(record).map_err(|_| StoreError::Corrupt)?;
    let valid = |period| match period {
        Period::Month { year, month } => jiff::civil::Date::new(year, month, 1).is_ok(),
        Period::Day(_) | Period::Week(_) => true,
    };
    if valid(task.period) && task.origin.is_none_or(valid) {
        Ok(task)
    } else {
        Err(StoreError::Corrupt)
    }
}
