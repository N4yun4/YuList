use std::path::Path;

use jiff::civil::date;
use redb::{Database, ReadableDatabase, ReadableTable, TableDefinition};
use yulist::domain::{Period, Task};
use yulist::store::{
    Accent, Change, Density, FirstDay, Motion, NewTaskPosition, Page, Settings, Store, StoreError,
    TextSize, ThemeChoice, WindowPlace, import,
};

const META: TableDefinition<&str, &[u8]> = TableDefinition::new("meta");
const TASKS: TableDefinition<u64, &[u8]> = TableDefinition::new("tasks");

fn task(id: u64, day: i8, order: i64) -> Task {
    Task {
        daily: false,
        days: Vec::new(),
        ticks: Vec::new(),
        id,
        title: format!("task {id}"),
        note: "note".into(),
        important: true,
        done_at: Some("2027-01-01T03:00:00Z".parse().unwrap()),
        period: Period::Day(date(2027, 1, day)),
        origin: Some(Period::Week(date(2026, 12, 28))),
        order,
        created_at: "2026-12-27T00:00:00Z".parse().unwrap(),
    }
}

fn day(day: i8) -> Period {
    Period::Day(date(2027, 1, day))
}

fn put_raw<K: redb::Key + 'static>(
    dir: &Path,
    table: TableDefinition<K, &[u8]>,
    key: K::SelfType<'_>,
    value: &[u8],
) {
    let db = Database::create(dir.join("yulist.redb")).unwrap();
    let txn = db.begin_write().unwrap();
    txn.open_table(table).unwrap().insert(key, value).unwrap();
    txn.commit().unwrap();
}

#[test]
fn put_then_read_back_after_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    store.apply(&[Change::Put(task(1, 1, 0))]).unwrap();
    drop(store);

    let store = Store::open(dir.path()).unwrap();
    assert_eq!(store.get(1), Ok(Some(task(1, 1, 0))));
    assert_eq!(store.get(2), Ok(None));
}

#[test]
fn in_period_is_sorted_by_order_then_id() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let tasks = [
        task(1, 1, 5),
        task(2, 1, -5),
        task(3, 1, 5),
        task(4, 2, i64::MIN),
    ];
    store.replace_all(&tasks).unwrap();

    let ids: Vec<u64> = store
        .in_period(day(1))
        .unwrap()
        .iter()
        .map(|t| t.id)
        .collect();
    assert_eq!(ids, [2, 1, 3]);
}

#[test]
fn moving_period_updates_index() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    store.apply(&[Change::Put(task(1, 1, 0))]).unwrap();
    store.apply(&[Change::Put(task(1, 2, 0))]).unwrap();

    assert_eq!(store.in_period(day(1)), Ok(vec![]));
    assert_eq!(store.in_period(day(2)), Ok(vec![task(1, 2, 0)]));
}

#[test]
fn apply_returns_inverse() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    store.apply(&[Change::Put(task(1, 1, 0))]).unwrap();

    let cases = [
        vec![Change::Put(task(2, 1, 0))],
        vec![Change::Put(task(1, 2, 7))],
        vec![Change::Delete(1)],
        vec![Change::Delete(99)],
        vec![
            Change::Put(task(3, 1, 0)),
            Change::Put(task(3, 2, 1)),
            Change::Delete(3),
        ],
        vec![
            Change::Put(task(1, 2, 7)),
            Change::Delete(1),
            Change::Put(task(1, 3, 9)),
        ],
    ];
    for changes in cases {
        let before = store.all().unwrap();
        let inverse = store.apply(&changes).unwrap();
        store.apply(&inverse).unwrap();
        assert_eq!(store.all().unwrap(), before, "{changes:?}");
        assert_eq!(store.in_period(day(1)).unwrap(), before, "{changes:?}");
        assert_eq!(store.in_period(day(2)), Ok(vec![]), "{changes:?}");
        assert_eq!(store.in_period(day(3)), Ok(vec![]), "{changes:?}");
    }
}

#[test]
fn ids_are_never_reused() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    assert_eq!(store.next_id(), Ok(1));

    let undo = store.apply(&[Change::Put(task(1, 1, 0))]).unwrap();
    store.apply(&undo).unwrap();
    assert_eq!(store.next_id(), Ok(2));

    store.apply(&[Change::Put(task(9, 1, 0))]).unwrap();
    store.apply(&[Change::Delete(9)]).unwrap();
    assert_eq!(store.next_id(), Ok(10));

    store.replace_all(&[task(3, 1, 0)]).unwrap();
    assert_eq!(store.next_id(), Ok(10));
    store.replace_all(&[task(20, 1, 0)]).unwrap();
    assert_eq!(store.next_id(), Ok(21));
    store.replace_all(&[]).unwrap();
    drop(store);
    assert_eq!(Store::open(dir.path()).unwrap().next_id(), Ok(21));
}

#[test]
fn replace_all_drops_old_tasks_and_index_entries() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    store.replace_all(&[task(1, 1, 0)]).unwrap();
    store.replace_all(&[task(2, 2, 0), task(2, 3, 0)]).unwrap();

    assert_eq!(store.all(), Ok(vec![task(2, 3, 0)]));
    assert_eq!(store.in_period(day(1)), Ok(vec![]));
    assert_eq!(store.in_period(day(2)), Ok(vec![]));
}

#[test]
fn newer_schema_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    store.apply(&[Change::Put(task(1, 1, 0))]).unwrap();
    drop(store);
    put_raw(dir.path(), META, "schema", b"99");

    assert!(matches!(
        Store::open(dir.path()),
        Err(StoreError::TooNew(99))
    ));

    let db = Database::open(dir.path().join("yulist.redb")).unwrap();
    let txn = db.begin_read().unwrap();
    let meta = txn.open_table(META).unwrap();
    assert_eq!(meta.get("schema").unwrap().unwrap().value(), b"99");
    assert_eq!(meta.get("next_id").unwrap().unwrap().value(), b"2");
    let tasks = txn.open_table(TASKS).unwrap();
    let stored: Task = serde_json::from_slice(tasks.get(1).unwrap().unwrap().value()).unwrap();
    assert_eq!(stored, task(1, 1, 0));
}

#[test]
fn garbage_file_is_corrupt_and_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("yulist.redb");
    std::fs::write(&file, b"bukan database").unwrap();

    assert!(matches!(Store::open(dir.path()), Err(StoreError::Corrupt)));
    assert_eq!(std::fs::read(&file).unwrap(), b"bukan database");
}

#[test]
fn undecodable_record_is_corrupt_not_a_panic() {
    let mut bad_month = task(1, 1, 0);
    bad_month.period = Period::Month {
        year: 2027,
        month: 13,
    };
    for record in [b"{}".to_vec(), serde_json::to_vec(&bad_month).unwrap()] {
        let dir = tempfile::tempdir().unwrap();
        drop(Store::open(dir.path()).unwrap());
        put_raw(dir.path(), TASKS, 1, &record);

        let store = Store::open(dir.path()).unwrap();
        assert_eq!(store.get(1), Err(StoreError::Corrupt));
        assert_eq!(store.all(), Err(StoreError::Corrupt));
        assert_eq!(store.apply(&[Change::Delete(1)]), Err(StoreError::Corrupt));
    }
}

#[test]
fn empty_file_is_corrupt_and_stays_empty() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("yulist.redb");
    std::fs::write(&file, b"").unwrap();

    assert!(matches!(Store::open(dir.path()), Err(StoreError::Corrupt)));
    assert_eq!(std::fs::read(&file).unwrap(), b"");
}

#[test]
fn database_without_a_schema_is_corrupt_and_unchanged() {
    let record = serde_json::to_vec(&task(7, 1, 0)).unwrap();
    let no_meta = tempfile::tempdir().unwrap();
    put_raw(no_meta.path(), TASKS, 7, &record);
    let no_schema = tempfile::tempdir().unwrap();
    put_raw(no_schema.path(), META, "next_id", b"8");

    assert!(matches!(
        Store::open(no_meta.path()),
        Err(StoreError::Corrupt)
    ));
    assert!(matches!(
        Store::open(no_schema.path()),
        Err(StoreError::Corrupt)
    ));

    // redb itself rewrites bookkeeping pages on open, so compare what is stored, not the bytes.
    let db = Database::open(no_meta.path().join("yulist.redb")).unwrap();
    let txn = db.begin_read().unwrap();
    assert_eq!(txn.list_tables().unwrap().count(), 1);
    let tasks = txn.open_table(TASKS).unwrap();
    assert_eq!(tasks.get(7).unwrap().unwrap().value(), record);

    let db = Database::open(no_schema.path().join("yulist.redb")).unwrap();
    let txn = db.begin_read().unwrap();
    assert_eq!(txn.list_tables().unwrap().count(), 1);
    let meta = txn.open_table(META).unwrap();
    assert!(meta.get("schema").unwrap().is_none());
    assert_eq!(meta.get("next_id").unwrap().unwrap().value(), b"8");
}

#[test]
fn failed_apply_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    drop(Store::open(dir.path()).unwrap());
    put_raw(dir.path(), TASKS, 1, b"{}");
    let store = Store::open(dir.path()).unwrap();

    assert_eq!(
        store.apply(&[Change::Put(task(2, 1, 0)), Change::Delete(1)]),
        Err(StoreError::Corrupt)
    );
    assert_eq!(store.get(2), Ok(None));
    assert_eq!(store.in_period(day(1)), Ok(vec![]));
    assert_eq!(store.next_id(), Ok(1));
}

#[test]
fn second_open_is_in_use() {
    let dir = tempfile::tempdir().unwrap();
    let _first = Store::open(dir.path()).unwrap();
    assert!(matches!(Store::open(dir.path()), Err(StoreError::InUse)));
}

#[test]
fn settings_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    assert_eq!(store.settings(), Ok(Settings::default()));

    let settings = Settings {
        sidebar_closed: true,
        language: Some("id".into()),
        first_day: FirstDay::Saturday,
        first_page: Page::Week,
        day_start_hour: 4,
        autostart: true,
        always_on_top: true,
        theme: ThemeChoice::Dark,
        accent: Accent::Pink,
        text_size: TextSize::Large,
        density: Density::Compact,
        motion: Motion::Off,
        new_task_position: NewTaskPosition::Top,
        done_to_bottom: true,
        hide_done: true,
        window: Some(WindowPlace {
            x: -8,
            y: 40,
            width: 900,
            height: 600,
            maximized: true,
        }),
    };
    store.save_settings(&settings).unwrap();
    drop(store);
    assert_eq!(Store::open(dir.path()).unwrap().settings(), Ok(settings));
}

#[test]
fn unknown_setting_falls_back_alone() {
    let dir = tempfile::tempdir().unwrap();
    drop(Store::open(dir.path()).unwrap());
    put_raw(
        dir.path(),
        META,
        "settings",
        br#"{"accent":"Neon","hide_done":true,"day_start_hour":9}"#,
    );

    let settings = Store::open(dir.path()).unwrap().settings().unwrap();
    assert_eq!(settings.accent, Accent::default());
    assert!(settings.hide_done);
    assert_eq!(settings.day_start_hour, 0);
    assert_eq!(
        settings,
        Settings {
            hide_done: true,
            ..Settings::default()
        }
    );
}

#[test]
fn half_made_database_from_a_killed_first_start_is_replaced() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("yulist.redb.new"), [0; 4096]).unwrap();

    let store = Store::open(dir.path()).unwrap();
    assert_eq!(store.next_id(), Ok(1));
    assert!(!dir.path().join("yulist.redb.new").exists());
}

#[test]
fn damaged_file_is_corrupt_and_never_panics() {
    let original = tempfile::tempdir().unwrap();
    let tasks: Vec<Task> = (1..=300).map(|id| task(id, 1, id as i64)).collect();
    let store = Store::open(original.path()).unwrap();
    store.replace_all(&tasks).unwrap();
    drop(store);
    let bytes = std::fs::read(original.path().join("yulist.redb")).unwrap();

    // Dense over the header, then evenly over the rest of the file.
    let offsets = (0..512)
        .step_by(16)
        .chain((512..bytes.len()).step_by(bytes.len() / 600));
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("yulist.redb");
    let mut corrupt = 0;
    for offset in offsets {
        let mut damaged = bytes.clone();
        let end = bytes.len().min(offset + 16);
        damaged[offset..end].iter_mut().for_each(|b| *b = !*b);
        std::fs::write(&file, &damaged).unwrap();

        let read = Store::open(dir.path()).and_then(|store| store.all());
        match read {
            Ok(read) => assert!(read == tasks, "offset {offset}: tasks changed"),
            Err(StoreError::Corrupt) => {
                assert!(
                    std::fs::read(&file).unwrap() == damaged,
                    "offset {offset}: damaged file was rewritten"
                );
                corrupt += 1;
            }
            Err(other) => panic!("offset {offset}: {other:?}"),
        }
        assert!(file.exists(), "offset {offset}: file gone");
    }
    assert!(corrupt > 0, "no damage was detected, so nothing was tested");
    println!("{corrupt} offsets reported Corrupt");
}

/// The files were written by the released v0.1.0. They must stay readable as they are.
#[test]
fn data_of_version_0_1_is_read_unchanged() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/v0.1");
    let dir = tempfile::tempdir().unwrap();
    std::fs::copy(data.join("yulist.redb"), dir.path().join("yulist.redb")).unwrap();
    let store = Store::open(dir.path()).unwrap();
    let settings = store.settings().unwrap();
    assert_eq!(
        settings,
        Settings {
            language: Some("id".into()),
            theme: ThemeChoice::Dark,
            accent: Accent::Green,
            first_day: FirstDay::Sunday,
            day_start_hour: 3,
            ..Settings::default()
        }
    );
    let day = Period::Day(date(2026, 12, 27));
    let tasks = store.in_period(day).unwrap();
    let titles: Vec<_> = tasks.iter().map(|task| task.title.as_str()).collect();
    assert_eq!(
        titles,
        ["Kumpulkan laporan", "洗濯物を取り込む", "Beli galon"]
    );
    assert_eq!(tasks[0].note, "Baris satu\nBaris dua");
    assert!(tasks[0].important && tasks[1].done_at.is_some());
    assert!(tasks.iter().all(|task| task.origin.is_none()));

    let other = tempfile::tempdir().unwrap();
    let restored = Store::open(other.path()).unwrap();
    let backup = data.join("backup.json");
    let now = "2027-01-01T03:00:00Z".parse().unwrap();
    assert_eq!(import(&restored, &backup, other.path(), now), Ok(3));
    assert_eq!(restored.all(), store.all());
}

#[test]
fn days_are_read_in_one_go_and_without_targets() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let week = Task {
        period: Period::Week(date(2027, 1, 4)),
        ..task(9, 1, 0)
    };
    let tasks = [
        task(1, 3, 0),
        task(2, 1, 5),
        task(3, 1, 2),
        task(4, 7, 0),
        week,
    ];
    store.apply(&tasks.map(Change::Put)).unwrap();
    let ids = |first, last| -> Vec<u64> {
        let days = store.in_days(date(2027, 1, first), date(2027, 1, last));
        days.unwrap().iter().map(|task| task.id).collect()
    };
    assert_eq!(ids(1, 6), [3, 2, 1]);
    assert_eq!(ids(3, 7), [1, 4]);
    assert!(ids(4, 6).is_empty());
}
