use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use jiff::Timestamp;
use jiff::civil::{Date, date};
use serde_json::{Value, json};
use tempfile::TempDir;
use yulist::domain::{Period, Task};
use yulist::store::{
    Accent, BackupKind, Change, ImportError, Settings, Store, backups, check, daily_backup, export,
    import, put_back, set_aside_corrupt, wipe,
};

fn now() -> Timestamp {
    "2027-01-10T12:00:00Z".parse().unwrap()
}

fn task(id: u64, title: &str) -> Task {
    Task {
        daily: false,
        days: Vec::new(),
        ticks: Vec::new(),
        id,
        title: title.into(),
        note: "catatan".into(),
        important: id.is_multiple_of(2),
        done_at: id.is_multiple_of(3).then(now),
        period: Period::Week(date(2027, 1, 4)),
        origin: Some(Period::Month {
            year: 2026,
            month: 12,
        }),
        order: -(id as i64),
        created_at: now(),
    }
}

/// A temporary data folder holding a store with two tasks.
fn filled() -> (TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    store
        .apply(&[
            Change::Put(task(1, "beli galon")),
            Change::Put(task(3, "cuci baju")),
        ])
        .unwrap();
    (dir, store)
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn write(dir: &Path, content: &str) -> PathBuf {
    let path = dir.join("input.json");
    fs::write(&path, content).unwrap();
    path
}

/// An export of one valid task, altered by `edit`.
fn document(edit: impl FnOnce(&mut Value)) -> String {
    let mut document = json!({"app": "YuList", "schema": 1, "tasks": [task(10, "baru")]});
    edit(&mut document);
    document.to_string()
}

fn assert_rejected(content: &str, expected: ImportError) {
    let (dir, store) = filled();
    let before = store.all().unwrap();
    let path = write(dir.path(), content);
    assert_eq!(
        import(&store, &path, dir.path(), now()),
        Err(expected),
        "{content}"
    );
    assert_eq!(store.all().unwrap(), before);
    assert!(backups(dir.path()).is_empty());
}

#[test]
fn export_import_round_trip() {
    let (dir, store) = filled();
    let before = store.all().unwrap();
    let path = dir.path().join("export.json");
    fs::write(&path, "an older export the user chose to overwrite").unwrap();
    export(&path, &store.all().unwrap()).unwrap();

    let written: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(written["app"], "YuList");
    assert_eq!(written["schema"], 1);
    assert!(!dir.path().join("export.json.tmp").exists());

    let other = tempfile::tempdir().unwrap();
    let target = Store::open(other.path()).unwrap();
    assert_eq!(import(&target, &path, other.path(), now()), Ok(2));
    assert_eq!(target.all().unwrap(), before);
}

#[test]
fn export_does_not_touch_files_that_look_like_its_draft() {
    let (dir, store) = filled();
    let folder = dir.path().join("out");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("export.json.tmp"), "mine").unwrap();
    fs::write(folder.join("export.json.yulist-tmp"), "also mine").unwrap();

    export(&folder.join("export.json"), &store.all().unwrap()).unwrap();

    assert_eq!(
        names(&folder),
        ["export.json", "export.json.tmp", "export.json.yulist-tmp"]
    );
    let read = |name: &str| fs::read_to_string(folder.join(name)).unwrap();
    assert_eq!(read("export.json.tmp"), "mine");
    assert_eq!(read("export.json.yulist-tmp"), "also mine");
}

#[test]
fn failed_export_leaves_nothing_behind() {
    let (dir, store) = filled();
    let target = dir.path().join("taken");
    fs::create_dir(&target).unwrap();
    let before = names(dir.path());
    assert!(export(&target, &store.all().unwrap()).is_err());
    assert_eq!(names(dir.path()), before);
}

#[test]
fn daily_backup_once_and_keeps_seven() {
    let (dir, store) = filled();
    let folder = dir.path().join("backups");
    let export_path = dir.path().join("export.json");
    export(&export_path, &store.all().unwrap()).unwrap();
    import(&store, &export_path, dir.path(), now()).unwrap();
    let safety = names(&folder);
    assert_eq!(safety.len(), 1);

    let day = |n: i8| -> Date { date(2027, 1, n) };
    for n in 1..=9 {
        assert_eq!(daily_backup(&store, dir.path(), day(n)), Ok(true));
        assert_eq!(daily_backup(&store, dir.path(), day(n)), Ok(false));
    }

    let mut expected = safety;
    expected.extend((3..=9).map(|n| format!("yulist-2027-01-0{n}.json")));
    expected.sort();
    assert_eq!(names(&folder), expected);
}

#[test]
fn future_dated_backups_do_not_crowd_out_real_days() {
    let (dir, store) = filled();
    for n in 10..17 {
        daily_backup(&store, dir.path(), date(2027, 2, n)).unwrap();
    }
    for n in 1..=9 {
        assert_eq!(daily_backup(&store, dir.path(), date(2027, 1, n)), Ok(true));
    }

    let mut expected: Vec<String> = (3..=9)
        .map(|n| format!("yulist-2027-01-0{n}.json"))
        .collect();
    expected.extend((10..17).map(|n| format!("yulist-2027-02-{n}.json")));
    assert_eq!(names(&dir.path().join("backups")), expected);
}

#[test]
fn empty_store_is_not_backed_up() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    for n in 1..=7 {
        let path = dir.path().join("backups");
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join(format!("yulist-2027-01-0{n}.json")), "good").unwrap();
    }
    let before = names(&dir.path().join("backups"));
    assert_eq!(
        daily_backup(&store, dir.path(), date(2027, 1, 8)),
        Ok(false)
    );
    assert_eq!(names(&dir.path().join("backups")), before);
}

#[test]
fn backups_are_newest_first_and_skip_what_is_unreadable() {
    let (dir, store) = filled();
    assert!(backups(dir.path()).is_empty());
    daily_backup(&store, dir.path(), date(2027, 1, 9)).unwrap();
    daily_backup(&store, dir.path(), date(2027, 1, 10)).unwrap();
    wipe(&store, dir.path(), now()).unwrap();

    let folder = dir.path().join("backups");
    let good = fs::read(folder.join("yulist-2027-01-09.json")).unwrap();
    fs::write(folder.join("yulist-2027-01-11.json"), "{\"app\":").unwrap();
    fs::write(folder.join("yulist-2027-01-12.json"), [0xff, 0xfe, 0]).unwrap();
    fs::write(folder.join("yulist-2027-13-01.json"), &good).unwrap();
    fs::write(folder.join("before-wipe-x.json"), &good).unwrap();
    fs::write(folder.join("before-wipe-9223372036854775807.json"), &good).unwrap();
    fs::write(folder.join("yulist-2027-01-13.json.tmp"), &good).unwrap();
    fs::write(folder.join("é.json"), &good).unwrap();
    fs::create_dir(folder.join("yulist-2027-01-14.json")).unwrap();

    let found: Vec<(String, Date, usize)> = backups(dir.path())
        .into_iter()
        .map(|b| {
            let name = b.path.file_name().unwrap().to_string_lossy().into_owned();
            (name, b.date, b.tasks)
        })
        .collect();
    let wiped = format!("before-wipe-{}.json", now().as_millisecond());
    assert_eq!(
        found,
        [
            (wiped, date(2027, 1, 10), 2),
            ("yulist-2027-01-10.json".into(), date(2027, 1, 10), 2),
            ("yulist-2027-01-09.json".into(), date(2027, 1, 9), 2),
        ]
    );
}

#[test]
fn rejects_newer_schema() {
    // A later format may not have tasks of today's shape at all.
    assert_rejected(
        r#"{"app":"YuList","schema":2,"tasks":{}}"#,
        ImportError::TooNew(2),
    );
}

#[test]
fn rejects_truncated_file() {
    let whole = document(|_| {});
    assert_rejected(&whole[..whole.len() / 2], ImportError::Invalid);
}

#[test]
fn rejects_other_json() {
    assert_rejected(r#"{"name":"package","tasks":[]}"#, ImportError::NotYuList);
    assert_rejected("[1,2,3]", ImportError::NotYuList);
    assert_rejected(
        &document(|d| d["app"] = json!("Other")),
        ImportError::NotYuList,
    );
    assert_rejected(&document(|d| d["schema"] = json!(0)), ImportError::Invalid);
    assert_rejected(
        &document(|d| d["tasks"] = json!(null)),
        ImportError::Invalid,
    );
}

#[test]
fn rejects_duplicate_ids() {
    let content = document(|d| d["tasks"] = json!([task(10, "a"), task(10, "b")]));
    assert_rejected(&content, ImportError::Invalid);
}

#[test]
fn rejects_reserved_id() {
    for id in [u64::MAX / 2 + 1, u64::MAX - 1, u64::MAX] {
        let content = document(|d| d["tasks"][0]["id"] = json!(id));
        assert_rejected(&content, ImportError::Invalid);
    }
}

#[test]
fn accepts_the_largest_allowed_id() {
    let (dir, store) = filled();
    let content = document(|d| d["tasks"][0]["id"] = json!(u64::MAX / 2));
    let path = write(dir.path(), &content);
    assert_eq!(import(&store, &path, dir.path(), now()), Ok(1));
    assert_eq!(store.next_id(), Ok(u64::MAX / 2 + 1));
}

#[test]
fn rejects_empty_title() {
    let long = "a".repeat(201);
    let odd = ["two\nlines", "bell\u{7}", "\u{200B}"];
    for title in ["", "   ", " padded ", long.as_str()]
        .into_iter()
        .chain(odd)
    {
        let content = document(|d| d["tasks"][0]["title"] = json!(title));
        assert_rejected(&content, ImportError::Invalid);
    }
}

#[test]
fn rejects_invalid_period() {
    let bad = [
        json!({"Month": {"year": 2027, "month": 13}}),
        json!({"Month": {"year": 2027, "month": 0}}),
        json!({"Month": {"year": 10000, "month": 1}}),
        json!({"Week": "2027-01-05"}),
        json!({"Day": "2027-02-30"}),
    ];
    for period in bad {
        for field in ["period", "origin"] {
            let content = document(|d| d["tasks"][0][field] = period.clone());
            assert_rejected(&content, ImportError::Invalid);
        }
    }
}

#[test]
fn missing_import_file_is_an_io_error() {
    let (dir, store) = filled();
    let missing = dir.path().join("nothing.json");
    assert!(matches!(
        import(&store, &missing, dir.path(), now()),
        Err(ImportError::Io(_))
    ));
}

#[test]
fn wipe_keeps_settings_and_can_be_restored() {
    let (dir, store) = filled();
    let before = store.all().unwrap();
    let settings = Settings {
        accent: Accent::Green,
        ..Settings::default()
    };
    store.save_settings(&settings).unwrap();

    wipe(&store, dir.path(), now()).unwrap();
    assert!(store.all().unwrap().is_empty());
    assert_eq!(store.settings().unwrap(), settings);

    let backup = backups(dir.path()).remove(0);
    assert_eq!(import(&store, &backup.path, dir.path(), now()), Ok(2));
    assert_eq!(store.all().unwrap(), before);
}

#[test]
fn safety_backups_never_overwrite_each_other() {
    let (dir, store) = filled();
    wipe(&store, dir.path(), now()).unwrap();
    wipe(&store, dir.path(), now()).unwrap();
    let mut counts: Vec<usize> = backups(dir.path()).iter().map(|b| b.tasks).collect();
    counts.sort();
    assert_eq!(counts, [0, 2]);
}

#[test]
fn backups_say_why_and_when_they_were_made() {
    let (dir, store) = filled();
    let (day, time) = {
        let made = jiff::tz::TimeZone::system().to_datetime(now());
        (made.date(), made.time())
    };
    daily_backup(&store, dir.path(), day).unwrap();
    let path = write(dir.path(), &document(|_| {}));
    import(&store, &path, dir.path(), now()).unwrap();
    let later = now() + jiff::SignedDuration::from_secs(1);
    wipe(&store, dir.path(), later).unwrap();

    let found: Vec<_> = backups(dir.path())
        .into_iter()
        .map(|b| (b.kind, b.time))
        .collect();
    let second = time.wrapping_add(jiff::SignedDuration::from_secs(1));
    assert_eq!(
        found,
        [
            (BackupKind::BeforeWipe, Some(second)),
            (BackupKind::BeforeImport, Some(time)),
            (BackupKind::Daily, None),
        ]
    );
}

#[test]
fn import_is_refused_when_backup_cannot_be_written() {
    let (dir, store) = filled();
    let before = store.all().unwrap();
    fs::write(dir.path().join("backups"), "not a folder").unwrap();
    let path = write(dir.path(), &document(|_| {}));

    assert!(matches!(
        import(&store, &path, dir.path(), now()),
        Err(ImportError::Store(_))
    ));
    assert!(wipe(&store, dir.path(), now()).is_err());
    assert_eq!(store.all().unwrap(), before);
}

#[test]
fn corrupt_file_is_renamed_not_deleted() {
    let dir = tempfile::tempdir().unwrap();
    assert!(set_aside_corrupt(dir.path()).is_err());

    let file = dir.path().join("yulist.redb");
    fs::write(&file, "first").unwrap();
    let first = set_aside_corrupt(dir.path()).unwrap();
    assert!(!file.exists());
    fs::write(&file, "second").unwrap();
    let second = set_aside_corrupt(dir.path()).unwrap();

    assert_ne!(first, second);
    assert_eq!(fs::read_to_string(first).unwrap(), "first");
    assert_eq!(fs::read_to_string(second).unwrap(), "second");
}

#[test]
fn a_file_set_aside_can_be_put_back_over_an_unfinished_one() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("yulist.redb");
    for unfinished in [Some("new"), Some("newer"), None] {
        fs::write(&file, "damaged").unwrap();
        let aside = set_aside_corrupt(dir.path()).unwrap();
        if let Some(text) = unfinished {
            fs::write(&file, text).unwrap();
        }
        put_back(dir.path(), &aside).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "damaged");
        assert_eq!(names(dir.path()), ["yulist.redb", "yulist.unfinished.redb"]);
    }
    let kept = dir.path().join("yulist.unfinished.redb");
    assert_eq!(fs::read_to_string(kept).unwrap(), "newer");
}

#[test]
fn check_accepts_what_import_accepts() {
    let (dir, store) = filled();
    let good = dir.path().join("good.json");
    export(&good, &store.all().unwrap()).unwrap();
    assert_eq!(check(&good), Ok(2));
    let bad = write(dir.path(), "{}");
    assert_eq!(check(&bad), Err(ImportError::NotYuList));
    assert!(matches!(check(dir.path()), Err(ImportError::Io(_))));
}

#[test]
fn a_daily_backup_made_after_a_safety_copy_comes_first() {
    let (dir, store) = filled();
    let day = jiff::tz::TimeZone::system().to_datetime(now()).date();
    wipe(&store, dir.path(), now()).unwrap();
    store.apply(&[Change::Put(task(5, "baru"))]).unwrap();
    daily_backup(&store, dir.path(), day).unwrap();
    // The clock of the disk may be too coarse to tell them apart.
    let written = |kind: BackupKind, second: u64| {
        let found = backups(dir.path()).into_iter().find(|b| b.kind == kind);
        let file = fs::File::options().write(true).open(found.unwrap().path);
        let time = SystemTime::UNIX_EPOCH + Duration::from_secs(second);
        file.unwrap().set_modified(time).unwrap();
    };
    let order = || -> Vec<BackupKind> { backups(dir.path()).iter().map(|b| b.kind).collect() };
    written(BackupKind::BeforeWipe, 0);
    written(BackupKind::Daily, 60);
    assert_eq!(order(), [BackupKind::Daily, BackupKind::BeforeWipe]);
    written(BackupKind::BeforeWipe, 120);
    assert_eq!(order(), [BackupKind::BeforeWipe, BackupKind::Daily]);
}
