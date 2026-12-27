//! Fills a new data folder from a JSON file, for screenshots and measurements:
//! `seed <folder> <file>`. Used by `tools/shots.ps1`.

use std::path::Path;

use jiff::{SignedDuration, Timestamp, ToSpan, ZonedDateTime};
use serde::Deserialize;
use yulist::app::AppState;
use yulist::store::{self, Settings, Store};

#[derive(Default, Deserialize)]
#[serde(default)]
struct Seed {
    settings: Settings,
    tasks: Vec<SeedTask>,
    /// That many more tasks with made-up titles.
    more: usize,
    /// Leaves a backup and a damaged task file.
    damaged: bool,
    /// Backups of the last days, and one each from before an import and a deletion.
    backups: bool,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SeedTask {
    title: String,
    note: String,
    important: bool,
    done: bool,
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
    seed.tasks.extend((1..=seed.more).map(|number| SeedTask {
        title: format!("Task number {number}"),
        done: number % 3 == 0,
        ..SeedTask::default()
    }));

    let store = Store::open(folder).unwrap();
    store.save_settings(&seed.settings).unwrap();
    let mut app = AppState::open(store, ZonedDateTime::now().datetime()).unwrap();
    let today = app.today();
    for task in seed.tasks {
        let id = app.add(&task.title, Timestamp::now()).unwrap();
        app.edit(id, &task.title, &task.note, task.important, today)
            .unwrap();
        if task.done {
            app.toggle(id, Timestamp::now()).unwrap();
        }
    }
    if seed.backups {
        for age in 0..7 {
            let day = today.checked_sub(age.days()).unwrap();
            store::daily_backup(app.store(), folder, day).unwrap();
        }
        let file = folder.join("tasks.json");
        store::export(&file, &app.store().all().unwrap()).unwrap();
        let hours = |hours| Timestamp::now() - SignedDuration::from_hours(hours);
        store::import(app.store(), &file, folder, hours(30)).unwrap();
        store::wipe(app.store(), folder, hours(1)).unwrap();
        store::import(app.store(), &file, folder, hours(0)).unwrap();
    }
    if seed.damaged {
        store::daily_backup(app.store(), folder, today).unwrap();
        drop(app);
        std::fs::write(folder.join("yulist.redb"), "damaged").unwrap();
    }
}
