//! Fills a new data folder from a JSON file, for screenshots and measurements:
//! `seed <folder> <file>`. Used by `tools/shots.ps1`.

use std::path::Path;

use jiff::{SignedDuration, Timestamp, ToSpan, ZonedDateTime};
use serde::Deserialize;
use yulist::app::AppState;
use yulist::domain::Period;
use yulist::store::{self, Settings, Store};

#[derive(Default, Deserialize)]
#[serde(default)]
struct Seed {
    settings: Settings,
    tasks: Vec<SeedTask>,
    /// That many more tasks with made-up titles.
    more: usize,
    /// They go to that many days around today, one after the other.
    spread: usize,
    /// Leaves a backup and a damaged task file.
    damaged: bool,
    /// Leaves a backup and no task file.
    missing: bool,
    /// Backups of the last days, and one each from before an import and a deletion.
    backups: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SeedTask {
    title: String,
    note: String,
    important: bool,
    /// A target to tick every day; `ticked` are the days it was, counted from today.
    daily: bool,
    ticked: Vec<i64>,
    /// The days of the month it is for.
    only: Vec<i8>,
    done: bool,
    /// Counted from today; for a week or month, any day in it.
    day: i64,
    period: Kind,
    /// It was a target of the month first.
    from_month: bool,
}

#[derive(Default, Deserialize)]
enum Kind {
    #[default]
    Day,
    Week,
    Month,
}

fn main() {
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    let [folder, file] = arguments.as_slice() else {
        panic!("usage: seed <folder> <file>");
    };
    let folder = Path::new(folder);
    assert!(!folder.exists(), "the folder must be new");
    std::fs::create_dir_all(folder).unwrap();
    let mut seed: Seed = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    let spread = seed.spread.max(1);
    seed.tasks.extend((1..=seed.more).map(|number| SeedTask {
        title: format!("Task number {number}"),
        done: number % 3 == 0,
        day: (number % spread) as i64 - (spread / 2) as i64,
        ..SeedTask::default()
    }));

    let store = Store::open(folder).unwrap();
    store.save_settings(&seed.settings).unwrap();
    let mut app = AppState::open(store, ZonedDateTime::now().datetime()).unwrap();
    let today = app.today();
    for task in seed.tasks {
        let date = today.checked_add(task.day.days()).unwrap();
        let period = match task.period {
            Kind::Day => Period::Day(date),
            Kind::Week => Period::week_containing(date, app.first_day()),
            Kind::Month => Period::month_containing(date),
        };
        let id = app.add_to(&task.title, period, Timestamp::now()).unwrap();
        app.edit(id, &task.title, &task.note, task.important)
            .unwrap();
        if task.from_month {
            app.move_to(id, Period::month_containing(date)).unwrap();
            app.move_to(id, period).unwrap();
        }
        app.set_daily(id, task.daily).unwrap();
        let only = task
            .only
            .iter()
            .map(|day| date.first_of_month().saturating_add((day - 1).days()));
        app.set_dates(id, period, only.collect(), task.daily)
            .unwrap();
        for day in task.ticked {
            let day = today.checked_add(day.days()).unwrap();
            app.toggle_on(id, Some(day), Timestamp::now()).unwrap();
        }
        if task.done {
            app.toggle(id, Timestamp::now()).unwrap();
        }
    }
    if seed.backups {
        let file = folder.join("tasks.json");
        store::export(&file, &app.store().all().unwrap()).unwrap();
        let hours = |hours| Timestamp::now() - SignedDuration::from_hours(hours);
        let daily = |age: i64| {
            let day = today.checked_sub(age.days()).unwrap();
            store::daily_backup(app.store(), folder, day).unwrap();
        };
        // In the order they would be made: the list goes by when a file was written.
        (1..7).rev().for_each(daily);
        store::import(app.store(), &file, folder, hours(30)).unwrap();
        daily(0);
        store::wipe(app.store(), folder, hours(1)).unwrap();
        store::import(app.store(), &file, folder, hours(0)).unwrap();
    }
    if seed.damaged || seed.missing {
        store::daily_backup(app.store(), folder, today).unwrap();
        drop(app);
        let file = folder.join("yulist.redb");
        match seed.missing {
            true => std::fs::remove_file(file).unwrap(),
            false => std::fs::write(file, "damaged").unwrap(),
        }
    }
}
