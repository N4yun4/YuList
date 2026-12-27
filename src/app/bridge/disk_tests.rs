//! What the user sees when the disk fails under the real database.

use i_slint_backend_testing::{self as testing, AccessibleRole};
use slint::ComponentHandle;
use slint::platform::{Key, WindowEvent};

use super::{App, Link, Theme, Ui, build, build_with};
use crate::app::AppState;
use crate::domain::Task;
use crate::platform::{autostart, system};
use crate::store::{self, FirstDay, Settings, Store, ThemeChoice, disk};

#[allow(dead_code)]
#[path = "../../../tests/drive/mod.rs"]
mod drive;
use drive::*;

const NOT_SAVED: &str = "The change could not be saved";

/// The first task is open and `text` is typed in its note.
fn type_note(ui: &Ui, text: &str) {
    press(ui, Key::DownArrow);
    press(ui, Key::Return);
    one(ui, "Note").set_accessible_value(text);
}

#[test]
fn after_a_failed_write_the_text_stays_and_can_be_saved() {
    let (dir, ui) = start(&["a", "b"]);
    set_width(&ui, 960.);
    type_note(&ui, "typed text");
    disk::fail_after(0);
    press(&ui, Key::Tab);
    assert!(shown(&ui, NOT_SAVED));
    assert_eq!(field(&ui, "Note"), "typed text");

    // Leaving fails too: the text must not go with the panel.
    disk::fail_after(0);
    press(&ui, Key::Escape);
    assert_eq!(field(&ui, "Note"), "typed text");
    disk::fail_after(0);
    click(&list_rows(&ui)[1]);
    assert_eq!(field(&ui, "Title"), "a");
    assert_eq!(field(&ui, "Note"), "typed text");

    // The disk works again.
    press(&ui, Key::Escape);
    assert!(!shown(&ui, "Note"));
    assert!(!shown(&ui, NOT_SAVED));
    press(&ui, Key::Space);
    assert!(checked(&ui, "a"));
    let tasks = saved(dir.path(), ui);
    assert_eq!(tasks[0].note, "typed text");
    assert!(tasks[0].done_at.is_some());
}

#[test]
fn after_a_failed_write_the_same_day_shows_what_is_stored() {
    let (_dir, ui) = start(&[]);
    press_with(&ui, Key::Alt, Key::RightArrow);
    press_with(&ui, Key::Control, 'n');
    type_text(&ui, "for tomorrow");
    press(&ui, Key::Return);
    press(&ui, Key::Escape);
    disk::fail_after(0);
    press(&ui, Key::Space);
    assert!(shown(&ui, NOT_SAVED));
    assert_eq!(rows(&ui), ["for tomorrow"]);
    assert!(!checked(&ui, "for tomorrow"));
    press(&ui, Key::Space);
    assert!(checked(&ui, "for tomorrow"));
    assert!(!shown(&ui, NOT_SAVED));
}

#[test]
fn a_failed_undo_keeps_what_is_being_typed() {
    let (_dir, ui) = start(&["a", "b"]);
    set_width(&ui, 960.);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Delete);
    press(&ui, Key::Return);
    one(&ui, "Note").set_accessible_value("typed text");
    disk::fail_after(0);
    click(&one(&ui, "Undo"));
    assert!(shown(&ui, NOT_SAVED));
    assert_eq!(field(&ui, "Note"), "typed text");
}

#[test]
fn a_read_that_fails_once_is_tried_again() {
    disk::turn_cache_off();
    let (_dir, ui) = start(&["a"]);
    // Breaks the open file without the bridge hearing of it.
    disk::fail_after(0);
    let settings = Settings::default();
    let state = ui.bridge.state.borrow();
    let store = state.as_ref().unwrap().store();
    assert!(store.save_settings(&settings).is_err());
    assert!(store.all().is_err());
    drop(state);
    press_with(&ui, Key::Alt, Key::RightArrow);
    assert!(rows(&ui).is_empty());
    press_with(&ui, Key::Alt, Key::LeftArrow);
    assert_eq!(rows(&ui), ["a"]);
    assert_eq!(
        ui.window().global::<App>().get_notice(),
        super::Notice::None
    );
}

#[test]
fn a_disk_that_stays_away_shows_the_problem_and_gives_the_text_back() {
    let (dir, ui) = start(&["a"]);
    type_note(&ui, "typed text");
    disk::set_gone(true);
    press(&ui, Key::Tab);
    assert!(shown(&ui, "Your task file could not be opened"));
    assert!(labels(&ui, AccessibleRole::Tab).is_empty());
    click(&one(&ui, "Try again"));
    assert!(labels(&ui, AccessibleRole::Tab).is_empty());

    disk::set_gone(false);
    // The screen follows the language of Windows after the second try.
    by_role(&ui, AccessibleRole::Button)[0].invoke_accessible_default_action();
    assert_eq!(field(&ui, "Note"), "typed text");
    press(&ui, Key::Escape);
    press(&ui, Key::Escape);
    assert_eq!(saved(dir.path(), ui)[0].note, "typed text");
}

#[test]
fn a_failed_write_is_seen_when_the_details_cover_the_list() {
    let (_dir, ui) = start(&["a"]);
    set_width(&ui, 720.);
    type_note(&ui, "typed text");
    disk::fail_after(0);
    press(&ui, Key::Tab);
    assert!(rows(&ui).is_empty(), "the panel should cover the list");
    assert!(shown(&ui, NOT_SAVED));
}

#[test]
fn closing_warns_once_when_the_text_cannot_be_saved() {
    let visible = |ui: &Ui| ui.window().window().is_visible();
    let (dir, ui) = start(&["a"]);
    type_note(&ui, "typed text");
    disk::fail_after(0);
    send(&ui, WindowEvent::CloseRequested);
    assert!(visible(&ui));
    assert!(shown(&ui, NOT_SAVED));
    assert_eq!(field(&ui, "Note"), "typed text");
    // It works again, so nothing is lost after all.
    send(&ui, WindowEvent::CloseRequested);
    assert!(!visible(&ui));
    assert_eq!(saved(dir.path(), ui)[0].note, "typed text");

    // The second time nothing helps, but the window has to go when asked again.
    let ui = open(dir.path());
    type_note(&ui, "more text");
    disk::fail_after(0);
    send(&ui, WindowEvent::CloseRequested);
    assert!(visible(&ui));
    disk::fail_after(0);
    send(&ui, WindowEvent::CloseRequested);
    assert!(!visible(&ui));
    assert_eq!(saved(dir.path(), ui)[0].note, "typed text");
}

#[test]
fn a_restore_that_fails_anywhere_leaves_the_damaged_file_in_place() {
    testing::init_no_event_loop();
    let recover_failing_after = |writes: u32| {
        let dir = tempfile::tempdir().unwrap();
        seed(dir.path(), english(), &["one", "two"]);
        let store = Store::open(dir.path()).unwrap();
        store::daily_backup(&store, dir.path(), today()).unwrap();
        drop(store);
        let damaged = damage(dir.path());
        let ui = open(dir.path());
        disk::fail_after(writes);
        by_role(&ui, AccessibleRole::Button)[0].invoke_accessible_default_action();
        if disk::still_waiting() {
            assert_eq!(rows(&ui), ["one", "two"]);
            return true;
        }
        if labels(&ui, AccessibleRole::Tab).is_empty() {
            assert!(ui.window().global::<App>().get_recovery_failed());
            let file = dir.path().join("yulist.redb");
            assert_eq!(std::fs::read(file).unwrap(), damaged, "write {writes}");
            // The next start offers the same again, and this time it works.
            drop(ui);
            let ui = open(dir.path());
            by_role(&ui, AccessibleRole::Button)[0].invoke_accessible_default_action();
            assert_eq!(rows(&ui), ["one", "two"], "write {writes}");
        } else {
            // The failure came after everything was stored.
            assert_eq!(rows(&ui), ["one", "two"], "write {writes}");
        }
        false
    };
    assert!((0..200).any(recover_failing_after));
}

#[test]
fn a_restore_that_fails_anywhere_asks_again_when_the_file_was_missing() {
    testing::init_no_event_loop();
    let recover_failing_after = |writes: u32| {
        let dir = tempfile::tempdir().unwrap();
        seed(dir.path(), english(), &["one", "two"]);
        let store = Store::open(dir.path()).unwrap();
        store::daily_backup(&store, dir.path(), today()).unwrap();
        drop(store);
        std::fs::remove_file(dir.path().join("yulist.redb")).unwrap();
        let ui = open(dir.path());
        disk::fail_after(writes);
        by_role(&ui, AccessibleRole::Button)[0].invoke_accessible_default_action();
        let held_out = disk::still_waiting();
        if labels(&ui, AccessibleRole::Tab).is_empty() {
            let app = ui.window().global::<App>();
            assert!(app.get_recovery_failed());
            assert_eq!(app.get_problem(), super::StartProblem::Missing);
            drop(ui);
            let ui = open(dir.path());
            let app = ui.window().global::<App>();
            assert_eq!(app.get_problem(), super::StartProblem::Missing);
            by_role(&ui, AccessibleRole::Button)[0].invoke_accessible_default_action();
            assert_eq!(rows(&ui), ["one", "two"], "write {writes}");
        } else {
            assert_eq!(rows(&ui), ["one", "two"], "write {writes}");
        }
        held_out
    };
    assert!((0..200).any(recover_failing_after));
}

#[test]
fn a_task_file_that_vanishes_is_reported_and_not_replaced() {
    let (dir, ui) = start(&["a"]);
    ui.tick(super::now());
    std::fs::remove_file(dir.path().join("yulist.redb")).unwrap();
    disk::fail_after(0);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Space);
    assert!(shown(&ui, "Your task file is missing"));
    click(&one(&ui, "Restore backup"));
    assert_eq!(rows(&ui), ["a"]);
}

#[test]
fn a_note_that_the_clock_cannot_save_stays_in_the_panel() {
    let (dir, ui) = start(&["a"]);
    set_width(&ui, 960.);
    type_note(&ui, "typed text");
    disk::fail_after(0);
    ui.tick(super::now());
    assert!(shown(&ui, NOT_SAVED));
    assert_eq!(field(&ui, "Note"), "typed text");
    // The disk works again.
    ui.tick(super::now());
    assert!(!shown(&ui, NOT_SAVED));
    assert_eq!(saved(dir.path(), ui)[0].note, "typed text");
}

#[test]
fn an_undo_that_could_not_be_written_can_be_tried_again() {
    let (dir, ui) = start(&["a", "b"]);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Delete);
    disk::fail_after(0);
    click(&one(&ui, "Undo"));
    assert!(shown(&ui, NOT_SAVED));
    assert_eq!(rows(&ui), ["b"]);
    press_with(&ui, Key::Control, 'z');
    assert_eq!(rows(&ui), ["a", "b"]);
    assert!(!shown(&ui, NOT_SAVED));
    assert_eq!(saved(dir.path(), ui).len(), 2);
}

/// Deletes a task on a disk that breaks after some writes. Returns whether it held out.
fn delete_failing_after(writes: u32, vanish: bool) -> bool {
    let dir = tempfile::tempdir().unwrap();
    seed(dir.path(), english(), &["a", "b"]);
    let ui = open(dir.path());
    press(&ui, Key::DownArrow);
    match vanish {
        true => disk::vanish_after(writes),
        false => disk::fail_after(writes),
    }
    press(&ui, Key::Delete);
    let held_out = disk::still_waiting();
    disk::set_gone(false);
    if labels(&ui, AccessibleRole::Tab).is_empty() {
        by_role(&ui, AccessibleRole::Button)[0].invoke_accessible_default_action();
    }
    if shown(&ui, "Undo") {
        click(&one(&ui, "Undo"));
        assert_eq!(rows(&ui), ["a", "b"], "write {writes}, vanish {vanish}");
    }
    held_out
}

#[test]
fn undo_is_offered_only_when_it_works() {
    disk::turn_cache_off();
    testing::init_no_event_loop();
    for vanish in [false, true] {
        assert!((0..50).any(|writes| delete_failing_after(writes, vanish)));
    }
}

fn open_settings(ui: &Ui, section: &str) {
    press_with(ui, Key::Control, ',');
    click(&one(ui, section));
}

/// Clicks the button or switch with this label; the row has it as text as well.
fn use_control(ui: &Ui, role: AccessibleRole, label: &str) {
    let found = by_role(ui, role).into_iter().find(|element| {
        let name = element.accessible_label();
        name.is_some_and(|name| name == label)
    });
    found.unwrap().invoke_accessible_default_action();
}

#[test]
fn a_setting_that_cannot_be_saved_goes_back() {
    let (dir, ui) = start(&["a"]);
    let theme = ui.window().global::<Theme>();
    let chosen = |label: &str| one(&ui, label).accessible_checked();
    open_settings(&ui, "Appearance");
    disk::fail_after(0);
    use_control(&ui, AccessibleRole::RadioButton, "Dark");
    assert!(shown(&ui, NOT_SAVED));
    assert_eq!(chosen("Dark"), Some(false));
    assert_eq!(chosen("Light"), Some(true));
    assert!(!theme.get_dark());

    // The disk works again.
    use_control(&ui, AccessibleRole::RadioButton, "Dark");
    assert!(!shown(&ui, NOT_SAVED));
    assert_eq!(chosen("Dark"), Some(true));
    assert!(theme.get_dark());
    drop(ui);
    let stored = Store::open(dir.path()).unwrap().settings().unwrap();
    assert_eq!(stored.theme, ThemeChoice::Dark);
}

#[test]
fn autostart_follows_what_is_stored_when_saving_fails() {
    testing::init_no_event_loop();
    let run = format!("YuList-test-disk-{}", std::process::id());
    struct Remove<'a>(&'a str);
    impl Drop for Remove<'_> {
        fn drop(&mut self) {
            let _ = autostart::set(self.0, None);
        }
    }
    let _remove = Remove(&run);
    // The disk breaks at each write in turn; after the last ones the change is stored.
    let held_out = |writes: u32| {
        let dir = tempfile::tempdir().unwrap();
        seed(dir.path(), english(), &[]);
        let ui = build_with(dir.path(), Some(&run)).unwrap();
        ui.window().show().unwrap();
        open_settings(&ui, "General");
        let label = "Open when Windows starts";
        disk::fail_after(writes);
        use_control(&ui, AccessibleRole::Switch, label);
        let held_out = disk::still_waiting();
        let switch = by_role(&ui, AccessibleRole::Switch).remove(0);
        drop(ui.bridge.state.take());
        let stored = Store::open(dir.path()).unwrap().settings().unwrap();
        assert_eq!(switch.accessible_checked(), Some(stored.autostart));
        assert_eq!(autostart::get(&run).is_some(), stored.autostart);
        autostart::set(&run, None).unwrap();
        held_out
    };
    assert!(!held_out(0));
    assert!((1..50).any(held_out));
}

/// Replaces all tasks on a disk that breaks after some writes, then tries to undo the deletion
/// made before that. Returns whether the disk held out.
fn replace_failing_after(writes: u32, replace: &dyn Fn(&Ui), new: &[&str]) -> bool {
    let dir = tempfile::tempdir().unwrap();
    seed(dir.path(), english(), &["a", "b"]);
    let store = Store::open(dir.path()).unwrap();
    store::export(&dir.path().join("two.json"), &store.all().unwrap()).unwrap();
    store::daily_backup(&store, dir.path(), today()).unwrap();
    drop(store);
    let ui = open(dir.path());
    press(&ui, Key::DownArrow);
    press(&ui, Key::Delete);
    assert_eq!(rows(&ui), ["b"]);

    open_settings(&ui, "Data");
    replace(&ui);
    disk::fail_after(writes);
    // The question puts the keyboard on "Cancel"; the other button follows.
    press(&ui, Key::Tab);
    press(&ui, Key::Return);
    let held_out = disk::still_waiting();
    assert_eq!(shown(&ui, NOT_SAVED), !held_out, "write {writes}");
    press(&ui, Key::Escape);
    let after = rows(&ui);
    assert!(
        after == new || !held_out && after == ["b"],
        "write {writes}: {after:?}"
    );
    press_with(&ui, Key::Control, 'z');
    assert_eq!(rows(&ui), after, "write {writes}: undo mixed old and new");
    let stored: Vec<String> = saved(dir.path(), ui).into_iter().map(|t| t.title).collect();
    assert_eq!(stored, after, "write {writes}");
    held_out
}

#[test]
fn undo_never_reaches_over_replaced_tasks_even_after_a_failed_write() {
    testing::init_no_event_loop();
    let delete_all = |ui: &Ui| use_control(ui, AccessibleRole::Button, "Delete all tasks");
    let import = |ui: &Ui| ui.offer_import(&ui.bridge.dir.join("two.json"));
    let restore = |ui: &Ui| ui.bridge.offer_restore(0);
    let sweep = |replace: &dyn Fn(&Ui), new: &[&str]| {
        assert!((0..200).any(|writes| replace_failing_after(writes, replace, new)));
    };
    sweep(&delete_all, &[]);
    sweep(&import, &["a", "b"]);
    sweep(&restore, &["a", "b"]);
}

#[test]
fn text_that_cannot_be_saved_stops_a_replacement() {
    let (dir, ui) = start(&["a"]);
    type_note(&ui, "typed text");
    open_settings(&ui, "Data");
    use_control(&ui, AccessibleRole::Button, "Delete all tasks");
    // Text that is only now unsaved, as if saving it had failed before.
    let app = ui.window().global::<App>();
    app.set_detail_note("more text".into());
    disk::fail_after(0);
    press(&ui, Key::Tab);
    press(&ui, Key::Return);
    assert!(shown(&ui, NOT_SAVED));
    assert_eq!(field(&ui, "Note"), "more text");
    assert!(store::backups(dir.path()).is_empty());
    assert_eq!(saved(dir.path(), ui).len(), 1);
}

#[test]
fn a_disk_that_goes_away_in_the_settings_shows_the_problem_and_comes_back() {
    let (_dir, ui) = start(&["a"]);
    open_settings(&ui, "Data");
    use_control(&ui, AccessibleRole::Button, "Delete all tasks");
    disk::set_gone(true);
    press(&ui, Key::Tab);
    press(&ui, Key::Return);
    assert!(shown(&ui, "Your task file could not be opened"));
    assert!(!shown(&ui, "Delete all tasks?"));
    disk::set_gone(false);
    click(&one(&ui, "Try again"));
    assert!(shown(&ui, "Back"));
    press(&ui, Key::Escape);
    assert_eq!(rows(&ui), ["a"]);
}

#[test]
fn a_theme_that_follows_windows_changes_with_it() {
    let (_dir, ui) = start(&[]);
    let theme = ui.window().global::<Theme>();
    assert!(!ui.bridge.theme_timer.running(), "building starts no timer");
    ui.bridge.watch_theme();
    // It is the light one.
    assert!(!ui.bridge.theme_timer.running());
    open_settings(&ui, "Appearance");
    use_control(&ui, AccessibleRole::RadioButton, "Windows");
    assert!(ui.bridge.theme_timer.running());
    // As if Windows had changed since.
    theme.set_dark(!system::dark_mode());
    wait(std::time::Duration::from_millis(1900));
    assert_ne!(theme.get_dark(), system::dark_mode());
    wait(std::time::Duration::from_millis(200));
    assert_eq!(theme.get_dark(), system::dark_mode());
    use_control(&ui, AccessibleRole::RadioButton, "Dark");
    assert!(!ui.bridge.theme_timer.running());
}

/// Only looked up: a test must not open the browser.
#[test]
fn links_lead_to_the_right_places() {
    let (dir, ui) = start(&[]);
    let target = |link| ui.bridge.target(link);
    assert_eq!(target(Link::Folder), dir.path().to_string_lossy());
    assert_eq!(target(Link::Source), "https://github.com/N4yun4/YuList");
    assert_eq!(
        target(Link::Releases),
        "https://github.com/N4yun4/YuList/releases"
    );
    assert_eq!(target(Link::Slint), "https://slint.dev/");
}

#[test]
fn an_export_that_cannot_read_the_tasks_does_not_blame_the_file() {
    const NOT_WRITTEN: &str = "The file could not be written";
    disk::turn_cache_off();
    let (dir, ui) = start(&["a", "b"]);
    let file = dir.path().join("out.json");
    open_settings(&ui, "Data");
    disk::set_gone(true);
    ui.export_to(&file);
    assert!(!shown(&ui, NOT_WRITTEN));
    assert!(shown(&ui, "Your task file could not be opened"));
    assert!(!file.exists());
    disk::set_gone(false);
    click(&one(&ui, "Try again"));
    assert!(
        !shown(&ui, "The tasks could not be read"),
        "they can be now"
    );
    ui.export_to(&file);
    assert!(shown(&ui, "2 tasks exported"));
    assert_eq!(store::check(&file), Ok(2));
}

#[test]
fn an_export_works_again_after_a_read_that_failed_once() {
    disk::turn_cache_off();
    let (dir, ui) = start(&["a"]);
    let file = dir.path().join("out.json");
    // Breaks the open file without the bridge hearing of it.
    disk::fail_after(0);
    let state = ui.bridge.state.borrow();
    let store = state.as_ref().unwrap().store();
    assert!(store.save_settings(&Settings::default()).is_err());
    assert!(store.all().is_err());
    drop(state);
    ui.export_to(&file);
    assert!(shown(&ui, "The tasks could not be read"));
    assert!(!shown(&ui, NOT_SAVED));
    ui.export_to(&file);
    assert!(shown(&ui, "1 task exported"));
}
