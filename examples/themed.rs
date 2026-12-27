//! Runs the app in a fixed theme, for screenshots: `themed <light|dark> <folder>`. The screens
//! for start problems follow Windows, as the settings cannot be read then, so there is no other
//! way to see them in both themes. Used by `tools/shots.ps1`.

#![windows_subsystem = "windows"]

use std::path::Path;

use slint::ComponentHandle;
use yulist::app::bridge::{self, Theme};
use yulist::platform::window::set_dark_title_bar;

fn main() {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let [theme, folder] = arguments.as_slice() else {
        panic!("usage: themed <light|dark> <folder>");
    };
    let dark = theme == "dark";
    // `build` starts no timers, so nothing changes the theme back.
    let ui = bridge::build(Path::new(folder)).unwrap();
    ui.window().global::<Theme>().set_dark(dark);
    ui.window().show().unwrap();
    slint::invoke_from_event_loop(move || set_dark_title_bar(dark)).unwrap();
    slint::run_event_loop().unwrap();
}
