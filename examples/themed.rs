//! Runs the app in a fixed theme, for screenshots: `themed <light|dark> <folder> [language]`. The
//! screens for start problems follow Windows, as the settings cannot be read then, so there is no
//! other way to see them in both themes and in every language. Used by `tools/shots.ps1`.

#![windows_subsystem = "windows"]

use std::path::Path;

use slint::ComponentHandle;
use yulist::app::bridge::{self, App, Theme};
use yulist::app::locale;
use yulist::platform::window::set_dark_title_bar;
use yulist::store;

fn main() {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let [theme, folder, language @ ..] = arguments.as_slice() else {
        panic!("usage: themed <light|dark> <folder> [language]");
    };
    let folder = Path::new(folder);
    let dark = theme == "dark";
    // `build` starts no timers, so nothing changes the theme back.
    let ui = bridge::build(folder).unwrap();
    ui.window().global::<Theme>().set_dark(dark);
    if let [language] = language {
        slint::select_bundled_translation(language).unwrap();
        if let Some(backup) = store::backups(folder).first() {
            let date = locale::day_title(locale::pick(Some(language), &[]), backup.date);
            ui.window().global::<App>().set_backup_date(date.into());
        }
    }
    ui.window().show().unwrap();
    slint::invoke_from_event_loop(move || set_dark_title_bar(dark)).unwrap();
    slint::run_event_loop().unwrap();
}
