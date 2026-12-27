//! Fills a new data folder from a JSON file, for screenshots and measurements:
//! `seed <folder> <file>`. Used by `tools/shots.ps1`.

use std::path::Path;

use jiff::{Timestamp, ZonedDateTime};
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
    if seed.damaged {
        store::daily_backup(app.store(), folder, today).unwrap();
        drop(app);
        std::fs::write(folder.join("yulist.redb"), "damaged").unwrap();
    }
}
