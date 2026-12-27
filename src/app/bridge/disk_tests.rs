//! What the user sees when the disk fails under the real database.

use i_slint_backend_testing::{self as testing, AccessibleRole};
use slint::ComponentHandle;
use slint::platform::{Key, WindowEvent};

use super::{App, Ui, build};
use crate::app::AppState;
use crate::domain::Task;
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
