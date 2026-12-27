//! Everything that moves tasks in and out of the database as JSON files.

use std::cmp::Reverse;
use std::collections::HashSet;
use std::fs::File;
use std::io::{BufReader, ErrorKind, Write};
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use jiff::civil::{Date, Time, Weekday};
use jiff::tz::TimeZone;
use serde::de::IgnoredAny;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::db::FILE;
use super::{Store, StoreError};
use crate::domain::{Period, Task, clean_title};

const APP: &str = "YuList";
const SCHEMA: u32 = 1;
const BACKUP_DIR: &str = "backups";
const CORRUPT: &str = "yulist.corrupt-";
const UNFINISHED: &str = "yulist.unfinished.redb";
const DAILY: &str = "yulist-";
const BEFORE_IMPORT: &str = "before-import-";
const BEFORE_WIPE: &str = "before-wipe-";
const DAILY_KEPT: usize = 7;
/// Leaves room above every imported id for the tasks created afterwards.
const MAX_ID: u64 = u64::MAX / 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportError {
    NotYuList,
    TooNew(u32),
    Invalid,
    Io(String),
    Store(StoreError),
}

impl From<StoreError> for ImportError {
    fn from(error: StoreError) -> Self {
        ImportError::Store(error)
    }
}

/// What made the app write a backup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackupKind {
    Daily,
    BeforeImport,
    BeforeWipe,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Backup {
    pub path: PathBuf,
    pub kind: BackupKind,
    pub date: Date,
    /// Unknown for a daily one.
    pub time: Option<Time>,
    pub tasks: usize,
}

#[derive(Serialize)]
struct Export<'a> {
    app: &'a str,
    schema: u32,
    tasks: &'a [Task],
}

/// Replaces every task with those in the file, after backing up the current ones.
pub fn import(
    store: &Store,
    path: &Path,
    dir: &Path,
    now: Timestamp,
) -> Result<usize, ImportError> {
    let tasks = load(path)?;
    safety_backup(store, dir, BEFORE_IMPORT, now)?;
    store.replace_all(&tasks)?;
    Ok(tasks.len())
}

/// Whether `import` would accept the file, and how many tasks it would bring.
pub fn check(path: &Path) -> Result<usize, ImportError> {
    load(path).map(|tasks| tasks.len())
}

/// Returns whether a backup was made. An empty store is skipped so that it cannot push the
/// good backups out.
pub fn daily_backup(store: &Store, dir: &Path, today: Date) -> Result<bool, StoreError> {
    let folder = dir.join(BACKUP_DIR);
    let path = folder.join(format!("{DAILY}{today}.json"));
    if path.try_exists()? {
        return Ok(false);
    }
    let tasks = store.all()?;
    if tasks.is_empty() {
        return Ok(false);
    }
    std::fs::create_dir_all(&folder)?;
    export(&path, &tasks)?;
    prune(&folder, today);
    Ok(true)
}

/// The one written last comes first. The names do not tell: a daily one has no time in its name,
/// and after midnight it can still have the date of the day before.
pub fn backups(dir: &Path) -> Vec<Backup> {
    let Ok(entries) = std::fs::read_dir(dir.join(BACKUP_DIR)) else {
        return Vec::new();
    };
    let mut found: Vec<_> = entries
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let written = entry.metadata().and_then(|data| data.modified()).ok();
            let path = entry.path();
            let (kind, date, made) = dated(&path)?;
            let backup = Backup {
                kind,
                date,
                time: made.map(|(_, time)| time),
                tasks: count_tasks(&path)?,
                path,
            };
            Some(((written, date, made.map(|(millis, _)| millis)), backup))
        })
        .collect();
    found.sort_by_key(|(age, _)| Reverse(*age));
    found.into_iter().map(|(_, backup)| backup).collect()
}

/// Removes every task, after backing them up. Settings stay.
pub fn wipe(store: &Store, dir: &Path, now: Timestamp) -> Result<(), StoreError> {
    safety_backup(store, dir, BEFORE_WIPE, now)?;
    store.replace_all(&[])
}

/// Whether there is no database although backups or a damaged one show that there was. Opening the
/// store would then start an empty one, as on a first start.
pub fn file_is_missing(dir: &Path) -> std::io::Result<bool> {
    if dir.join(FILE).try_exists()? {
        return Ok(false);
    }
    let entries = match std::fs::read_dir(dir) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        other => other?,
    };
    let set_aside = entries.flatten().any(|entry| {
        let name = entry.file_name();
        name.to_str()
            .is_some_and(|name| name.starts_with(CORRUPT) && name.ends_with(".redb"))
    });
    let backed_up = || {
        std::fs::read_dir(dir.join(BACKUP_DIR)).is_ok_and(|entries| {
            entries
                .flatten()
                .any(|entry| dated(&entry.path()).is_some())
        })
    };
    Ok(set_aside || backed_up())
}

/// Renames a damaged database out of the way so that a new one can be created.
pub fn set_aside_corrupt(dir: &Path) -> std::io::Result<PathBuf> {
    let mut number = 1u32;
    loop {
        let target = dir.join(format!("{CORRUPT}{number}.redb"));
        // `rename` replaces an existing file, so the name has to be free.
        if !target.try_exists()? {
            std::fs::rename(dir.join(FILE), &target)?;
            return Ok(target);
        }
        number += 1;
    }
}

/// Takes back `set_aside_corrupt`, for when the new database could not be filled.
pub fn put_back(dir: &Path, aside: &Path) -> std::io::Result<()> {
    set_aside_unfinished(dir)?;
    std::fs::rename(aside, dir.join(FILE))
}

/// Moves a new database that could not be filled, if there is one, to a fixed name, over what an
/// earlier attempt left there.
pub fn set_aside_unfinished(dir: &Path) -> std::io::Result<()> {
    match std::fs::rename(dir.join(FILE), dir.join(UNFINISHED)) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn load(path: &Path) -> Result<Vec<Task>, ImportError> {
    let bytes = std::fs::read(path).map_err(|e| ImportError::Io(e.to_string()))?;
    parse(&bytes)
}

/// The only untrusted input of the app, so nothing reaches the store unchecked.
fn parse(bytes: &[u8]) -> Result<Vec<Task>, ImportError> {
    let mut document: Value = serde_json::from_slice(bytes).map_err(|_| ImportError::Invalid)?;
    if document.get("app").and_then(Value::as_str) != Some(APP) {
        return Err(ImportError::NotYuList);
    }
    match document.get("schema").and_then(Value::as_u64) {
        Some(schema) if schema == u64::from(SCHEMA) => {}
        Some(newer) if newer > u64::from(SCHEMA) => {
            return Err(ImportError::TooNew(newer.try_into().unwrap_or(u32::MAX)));
        }
        _ => return Err(ImportError::Invalid),
    }
    let tasks = document
        .get_mut("tasks")
        .ok_or(ImportError::Invalid)?
        .take();
    let tasks: Vec<Task> = serde_json::from_value(tasks).map_err(|_| ImportError::Invalid)?;
    let mut ids = HashSet::new();
    let valid = tasks.iter().all(|task| {
        task.id <= MAX_ID
            && ids.insert(task.id)
            && clean_title(&task.title).is_ok_and(|title| title == task.title)
            && valid_period(task.period)
            && task.origin.is_none_or(valid_period)
            && task.ticks.is_sorted_by(|a, b| a < b)
            && task.days.is_sorted_by(|a, b| a < b)
    });
    if valid {
        Ok(tasks)
    } else {
        Err(ImportError::Invalid)
    }
}

/// `Period::key` panics on a month that is not on the calendar.
fn valid_period(period: Period) -> bool {
    match period {
        Period::Day(_) => true,
        Period::Week(monday) => monday.weekday() == Weekday::Monday,
        Period::Month { year, month } => Date::new(year, month, 1).is_ok(),
    }
}

/// The copy that lets an import or wipe be undone. It never replaces an earlier one.
fn safety_backup(
    store: &Store,
    dir: &Path,
    prefix: &str,
    now: Timestamp,
) -> Result<(), StoreError> {
    let folder = dir.join(BACKUP_DIR);
    std::fs::create_dir_all(&folder)?;
    let mut millis = now.as_millisecond();
    let path = loop {
        let path = folder.join(format!("{prefix}{millis}.json"));
        if !path.try_exists()? {
            break path;
        }
        millis += 1;
    };
    export(&path, &store.all()?)
}

/// Writes an export through a temporary file, so the final name never holds half a document.
pub fn export(path: &Path, tasks: &[Task]) -> Result<(), StoreError> {
    let document = Export {
        app: APP,
        schema: SCHEMA,
        tasks,
    };
    let bytes = serde_json::to_vec(&document).map_err(|e| StoreError::Io(e.to_string()))?;
    let (draft, mut file) = create_draft(path)?;
    let written = file.write_all(&bytes).and_then(|()| file.sync_all());
    drop(file);
    if let Err(error) = written.and_then(|()| std::fs::rename(&draft, path)) {
        let _ = std::fs::remove_file(&draft);
        return Err(error.into());
    }
    Ok(())
}

/// A new file next to `path`. The folder may be the user's, so no existing file is reused.
fn create_draft(path: &Path) -> std::io::Result<(PathBuf, File)> {
    let mut number = 0u32;
    loop {
        let mut draft = path.as_os_str().to_owned();
        draft.push(".yulist-tmp");
        if number > 0 {
            draft.push(format!("-{number}"));
        }
        match File::create_new(&draft) {
            Ok(file) => return Ok((draft.into(), file)),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => number += 1,
            Err(e) => return Err(e),
        }
    }
}

/// Keeps the newest daily backups up to `today`. Later-dated ones, left by a clock that ran
/// ahead, are neither counted nor removed.
fn prune(folder: &Path, today: Date) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    let mut kept: Vec<(Date, PathBuf)> = entries
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let date = daily_date(path.file_name()?.to_str()?)?;
            (date <= today).then_some((date, path))
        })
        .collect();
    kept.sort_by(|a, b| b.cmp(a));
    for (_, path) in kept.into_iter().skip(DAILY_KEPT) {
        // The new backup is already safe; a leftover file is retried next time.
        let _ = std::fs::remove_file(path);
    }
}

/// The date in `yulist-YYYY-MM-DD.json`.
fn daily_date(name: &str) -> Option<Date> {
    let date = name.strip_prefix(DAILY)?.strip_suffix(".json")?;
    (date.len() == 10).then(|| date.parse().ok())?
}

/// The millisecond in the name of a backup, and the time of day that was.
type Made = (i64, Time);

/// Why and on which date a backup was made, and when exactly unless it is a daily one.
fn dated(path: &Path) -> Option<(BackupKind, Date, Option<Made>)> {
    let name = path.file_name()?.to_str()?;
    if let Some(date) = daily_date(name) {
        return Some((BackupKind::Daily, date, None));
    }
    let (kind, rest) = match name.strip_prefix(BEFORE_IMPORT) {
        Some(rest) => (BackupKind::BeforeImport, rest),
        None => (BackupKind::BeforeWipe, name.strip_prefix(BEFORE_WIPE)?),
    };
    let millis: i64 = rest.strip_suffix(".json")?.parse().ok()?;
    let made = Timestamp::from_millisecond(millis).ok()?;
    let made = TimeZone::system().to_datetime(made);
    Some((kind, made.date(), Some((millis, made.time()))))
}

/// Counts without keeping the tasks in memory.
fn count_tasks(path: &Path) -> Option<usize> {
    #[derive(Deserialize)]
    struct Summary {
        app: String,
        schema: u32,
        tasks: Vec<IgnoredAny>,
    }
    if !path.is_file() {
        return None;
    }
    let reader = BufReader::new(File::open(path).ok()?);
    let summary: Summary = serde_json::from_reader(reader).ok()?;
    (summary.app == APP && summary.schema == SCHEMA).then_some(summary.tasks.len())
}
