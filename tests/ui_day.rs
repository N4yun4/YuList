//! The day view and the recovery screen, used the way a person does.

mod drive;

use std::path::Path;
use std::time::Duration;

use drive::*;
use i_slint_backend_testing::{self as testing, AccessibleRole, ElementHandle};
use jiff::{Timestamp, ToSpan, ZonedDateTime};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};
use yulist::app::bridge::{AccentColor, App, StartProblem, Theme, Ui, View, build};
use yulist::app::{AppState, locale};
use yulist::domain::{Period, Task};
use yulist::store::{self, Density, FirstDay, Page, Settings, Store, ThemeChoice};

#[test]
fn add_toggle_delete_undo_by_keyboard() {
    let (dir, ui) = start(&[]);
    assert!(shown(&ui, "Nothing planned for this day"));

    press_with(&ui, Key::Control, 'n');
    type_text(&ui, "buy water");
    press(&ui, Key::Return);
    type_text(&ui, "call home");
    press(&ui, Key::Return);
    assert_eq!(rows(&ui), ["buy water", "call home"]);
    assert_eq!(field(&ui, "Add task"), "");
    assert!(shown(&ui, "0 of 2 done"));

    press(&ui, Key::Escape);
    press(&ui, Key::UpArrow);
    press(&ui, Key::Space);
    assert!(checked(&ui, "buy water"));
    assert!(!checked(&ui, "call home"));
    assert!(shown(&ui, "1 of 2 done"));

    press(&ui, Key::Delete);
    assert_eq!(rows(&ui), ["call home"]);
    assert!(shown(&ui, "Task deleted"));

    press_with(&ui, Key::Control, 'z');
    assert_eq!(rows(&ui), ["buy water", "call home"]);
    assert!(checked(&ui, "buy water"));
    assert!(!shown(&ui, "Task deleted"));

    let tasks = saved(dir.path(), ui);
    assert_eq!(tasks.len(), 2);
    assert!(tasks[0].done_at.is_some());
    assert_eq!(tasks[0].period, Period::Day(today()));
}

#[test]
fn space_in_title_field_types_space() {
    let (_dir, ui) = start(&["first", "second"]);
    press(&ui, Key::DownArrow);
    press_with(&ui, Key::Control, 'n');
    type_text(&ui, "a b");
    assert_eq!(field(&ui, "Add task"), "a b");
    assert!(!checked(&ui, "first"));
}

#[test]
fn editing_keys_in_a_text_field_never_reach_the_list() {
    let (_dir, ui) = start(&["first", "second"]);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Space);
    press_with(&ui, Key::Control, 'n');
    // Nothing to delete, move over or undo in the empty field: still its keys.
    for key in [Key::Delete, Key::UpArrow, Key::DownArrow, Key::Return] {
        press(&ui, key);
    }
    press_with(&ui, Key::Control, 'z');
    type_text(&ui, "x");
    assert_eq!(field(&ui, "Add task"), "x");
    assert_eq!(rows(&ui), ["first", "second"]);
    assert!(checked(&ui, "first"), "Ctrl+Z undid the list");
    assert!(!shown(&ui, "Title"), "Enter opened a task");
}

#[test]
fn title_error_is_shown_and_text_kept() {
    let (_dir, ui) = start(&[]);
    let long = "x".repeat(201);
    let message = "Titles can have at most 200 characters";
    one(&ui, "Add task").set_accessible_value(&long);
    press_with(&ui, Key::Control, 'n');
    press(&ui, Key::Return);
    assert!(shown(&ui, message));
    assert_eq!(field(&ui, "Add task"), long);
    assert!(rows(&ui).is_empty());

    press(&ui, Key::End);
    press(&ui, Key::Backspace);
    assert!(!shown(&ui, message));
    press(&ui, Key::Return);
    assert_eq!(rows(&ui), ["x".repeat(200)]);
}

#[test]
fn delete_message_leaves_after_six_seconds() {
    let (_dir, ui) = start(&["first", "second", "third"]);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Delete);
    wait(Duration::from_millis(5900));
    assert!(shown(&ui, "Task deleted"));
    // A second deletion gets its own six seconds.
    press(&ui, Key::Delete);
    wait(Duration::from_millis(5900));
    assert!(shown(&ui, "Task deleted"));
    wait(Duration::from_millis(200));
    assert!(!shown(&ui, "Task deleted"));
    assert_eq!(rows(&ui), ["third"]);
}

#[test]
fn undo_button_restores_the_task_and_a_new_action_removes_it() {
    let (_dir, ui) = start(&["first", "second"]);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Delete);
    click(&one(&ui, "Undo"));
    assert_eq!(rows(&ui), ["first", "second"]);

    // The button would now undo the tick instead, so it must be gone.
    press(&ui, Key::Delete);
    press(&ui, Key::Space);
    assert!(!shown(&ui, "Undo"));
}

#[test]
fn details_are_saved_when_a_field_or_the_panel_is_left() {
    let (dir, ui) = start(&["draft", "other"]);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Return);
    assert_eq!(field(&ui, "Title"), "draft");
    press(&ui, Key::End);
    type_text(&ui, " 2");
    press(&ui, Key::Tab);
    assert_eq!(rows(&ui), ["draft 2", "other"]);

    one(&ui, "Note").set_accessible_value("bring the form");
    press(&ui, Key::Escape);
    assert!(!shown(&ui, "Note"));

    // Leaving for another task saves too.
    click(&one(&ui, "draft 2"));
    assert_eq!(field(&ui, "Note"), "bring the form");
    one(&ui, "Note").set_accessible_value("bring both forms");
    click(&by_role(&ui, AccessibleRole::ListItem)[1]);
    assert_eq!(field(&ui, "Title"), "other");
    assert_eq!(field(&ui, "Note"), "");

    let tasks = saved(dir.path(), ui);
    assert_eq!(tasks[0].title, "draft 2");
    assert_eq!(tasks[0].note, "bring both forms");
}

#[test]
fn a_bad_title_in_the_details_keeps_the_saved_one_and_the_note() {
    let (dir, ui) = start(&["keep me"]);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Return);
    press_with(&ui, Key::Control, 'a');
    press(&ui, Key::Delete);
    one(&ui, "Note").set_accessible_value("still saved");
    press(&ui, Key::Tab);
    assert!(shown(&ui, "A task needs a title"));
    assert_eq!(field(&ui, "Title"), "");
    press(&ui, Key::Escape);
    assert_eq!(rows(&ui), ["keep me"]);
    assert_eq!(saved(dir.path(), ui)[0].note, "still saved");
}

#[test]
fn closing_the_window_saves_the_open_field_and_the_window_place() {
    let (dir, ui) = start(&["draft"]);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Return);
    press(&ui, Key::End);
    type_text(&ui, "!");
    let size = slint::PhysicalSize::new(901, 701);
    ui.window().window().set_size(size);
    send(&ui, WindowEvent::CloseRequested);
    assert_eq!(saved(dir.path(), ui)[0].title, "draft!");

    let again = open(dir.path());
    assert_eq!(again.window().window().size(), size);
}

#[test]
fn a_window_place_outside_every_screen_is_ignored() {
    testing::init_no_event_loop();
    let dir = tempfile::tempdir().unwrap();
    let window = Some(store::WindowPlace {
        x: 90_000,
        y: 90_000,
        width: 901,
        height: 701,
        maximized: false,
    });
    let settings = Settings {
        window,
        ..english()
    };
    seed(dir.path(), settings, &[]);
    let ui = open(dir.path());
    assert_ne!(ui.window().window().size().width, 901);
}

#[test]
fn row_menu_marks_moves_and_deletes_by_keyboard() {
    let (dir, ui) = start(&["first", "second", "third"]);
    press(&ui, Key::DownArrow);
    press(&ui, Key::DownArrow);
    // Open, Important, Move to, Move up, Move down, Delete; entries that cannot be used are skipped.
    let choose = |steps_down: usize| {
        press(&ui, Key::Menu);
        for _ in 0..steps_down {
            press(&ui, Key::DownArrow);
        }
        press(&ui, Key::Return);
        assert!(!shown(&ui, "Move up"), "the menu stayed open");
    };
    choose(1);
    let important = by_role(&ui, AccessibleRole::ListItem)[1].accessible_description();
    assert_eq!(important.unwrap(), "Important");
    choose(3);
    assert_eq!(rows(&ui), ["second", "first", "third"]);
    // "second" is on top now, so "Move up" is skipped.
    choose(3);
    assert_eq!(rows(&ui), ["first", "second", "third"]);
    choose(5);
    assert_eq!(rows(&ui), ["first", "third"]);
    press_with(&ui, Key::Control, 'z');
    choose(0);
    assert!(shown(&ui, "Title"));
    assert!(saved(dir.path(), ui)[1].important);
}

#[test]
fn an_open_menu_acts_on_its_own_task_after_the_list_changed() {
    let (_dir, ui) = start(&["first", "second", "third"]);
    press(&ui, Key::DownArrow);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Menu);
    // "first" leaves the list while the menu for "second" is open.
    let elsewhere = ui.window().global::<App>();
    let first = slint::Model::row_data(&elsewhere.get_tasks(), 0).unwrap();
    elsewhere.invoke_delete(first.id);
    assert_eq!(rows(&ui), ["second", "third"]);
    for _ in 0..5 {
        press(&ui, Key::DownArrow);
    }
    press(&ui, Key::Return);
    assert_eq!(rows(&ui), ["third"]);
}

#[test]
fn dragging_a_row_reorders_the_list() {
    let (_dir, ui) = start(&["first", "second", "third"]);
    let rows_now = by_role(&ui, AccessibleRole::ListItem);
    let (from, to) = (&rows_now[0], &rows_now[2]);
    let height = from.size().height;
    let grip_x = from.absolute_position().x + 20.;
    let middle = |row: &ElementHandle| row.absolute_position().y + height / 2.;
    let at = |y: f32| LogicalPosition::new(grip_x, y);
    let button = PointerEventButton::Left;
    let (start, end) = (middle(from), middle(to) + height / 4.);
    send(
        &ui,
        WindowEvent::PointerMoved {
            position: at(start),
        },
    );
    let position = at(start);
    send(&ui, WindowEvent::PointerPressed { position, button });
    for step in 1..=10 {
        let y = start + (end - start) * step as f32 / 10.;
        send(&ui, WindowEvent::PointerMoved { position: at(y) });
    }
    let position = at(end);
    send(&ui, WindowEvent::PointerReleased { position, button });
    assert_eq!(rows(&ui), ["second", "third", "first"]);
}

#[test]
fn clicking_the_circle_ticks_and_clicking_the_row_opens() {
    let (_dir, ui) = start(&["first"]);
    let check = by_role(&ui, AccessibleRole::Checkbox).remove(0);
    click(&check);
    assert!(checked(&ui, "first"));
    assert!(!shown(&ui, "Title"));
    click(&by_role(&ui, AccessibleRole::ListItem)[0]);
    assert_eq!(field(&ui, "Title"), "first");
    assert!(checked(&ui, "first"));
}

#[test]
fn days_are_reached_by_keyboard_and_today_button_shows_only_elsewhere() {
    let (_dir, ui) = start(&["now"]);
    let english = locale::pick(Some("en"), &[]);
    let title = |days: i32| locale::day_title(english, today() + days.days());
    assert!(shown(&ui, &title(0)));
    assert!(!shown(&ui, "Today"));

    press_with(&ui, Key::Alt, Key::RightArrow);
    assert!(shown(&ui, &title(1)));
    assert!(rows(&ui).is_empty());
    press_with(&ui, Key::Alt, Key::LeftArrow);
    press_with(&ui, Key::Alt, Key::LeftArrow);
    assert!(shown(&ui, &title(-1)));
    assert!(shown(&ui, "Today"));

    press_with(&ui, Key::Control, 't');
    assert_eq!(rows(&ui), ["now"]);
    assert!(!shown(&ui, "Today"));

    // The same by mouse, after which the keyboard still works.
    click(&one(&ui, "Next day"));
    click(&one(&ui, "Today"));
    press(&ui, Key::DownArrow);
    press(&ui, Key::Space);
    assert!(checked(&ui, "now"));
}

#[test]
fn a_new_day_moves_the_view_along() {
    let (_dir, ui) = start(&["yesterday's"]);
    let english = locale::pick(Some("en"), &[]);
    ui.tick(today().tomorrow().unwrap().at(0, 1, 0, 0));
    let title = locale::day_title(english, today().tomorrow().unwrap());
    assert!(shown(&ui, &title));
    assert!(rows(&ui).is_empty());
    assert!(!shown(&ui, "Today"));
}

#[test]
fn tick_makes_the_daily_backup() {
    let (dir, ui) = start(&["precious"]);
    assert!(store::backups(dir.path()).is_empty());
    ui.tick(ZonedDateTime::now().datetime());
    assert_eq!(store::backups(dir.path())[0].tasks, 1);
}

#[test]
fn the_calendar_moves_a_task_to_another_day() {
    let (dir, ui) = start(&["move me"]);
    let english = locale::pick(Some("en"), &[]);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Return);
    let date = locale::day_title(english, today());
    calendar_button(&ui, &date).invoke_accessible_default_action();
    assert!(shown(&ui, "Mon"));
    // A week and a day ahead of the focused day.
    press(&ui, Key::DownArrow);
    press(&ui, Key::RightArrow);
    press(&ui, Key::Return);
    assert!(!shown(&ui, "Mon"), "the calendar stayed open");
    assert!(rows(&ui).is_empty());
    let target = today() + 8.days();
    assert_eq!(saved(dir.path(), ui)[0].period, Period::Day(target));
}

#[test]
fn the_calendar_starts_on_the_chosen_day() {
    testing::init_no_event_loop();
    let dir = tempfile::tempdir().unwrap();
    let settings = Settings {
        first_day: FirstDay::Sunday,
        ..english()
    };
    seed(dir.path(), settings, &["x"]);
    let ui = open(dir.path());
    press(&ui, Key::DownArrow);
    press(&ui, Key::Return);
    let english = locale::pick(Some("en"), &[]);
    let date = locale::day_title(english, today());
    calendar_button(&ui, &date).invoke_accessible_default_action();
    let x = |label: &str| one(&ui, label).absolute_position().x;
    assert!(x("Sun") < x("Mon"));
    assert!(x("Mon") < x("Sat"));
}

#[test]
fn saved_settings_are_applied_at_start() {
    testing::init_no_event_loop();
    let dir = tempfile::tempdir().unwrap();
    let settings = Settings {
        language: Some("id".into()),
        theme: ThemeChoice::Dark,
        accent: store::Accent::Blue,
        text_size: store::TextSize::Large,
        density: Density::Compact,
        motion: store::Motion::Off,
        always_on_top: true,
        first_page: Page::Day,
        ..Settings::default()
    };
    seed(dir.path(), settings, &["satu"]);
    let ui = open(dir.path());
    let theme = ui.window().global::<Theme>();
    assert!(theme.get_dark());
    assert_eq!(theme.get_accent_color(), AccentColor::Blue);
    assert_eq!(theme.get_scale(), 1.15);
    assert_eq!(theme.get_row_height(), 32. * 1.15);
    assert_eq!(theme.get_motion(), 0);
    assert!(ui.window().global::<App>().get_always_on_top());
    assert!(shown(&ui, "0 dari 1 selesai"));
    assert_eq!(
        labels(&ui, AccessibleRole::Tab),
        ["Hari", "Minggu", "Bulan", "Beranda"]
    );
    let indonesian = locale::pick(Some("id"), &[]);
    assert!(shown(&ui, &locale::day_title(indonesian, today())));
}

#[test]
fn corrupt_store_shows_recovery() {
    testing::init_no_event_loop();
    // Without a language setting to read, the screen follows Windows; find it by role.
    let dir = tempfile::tempdir().unwrap();
    seed(dir.path(), english(), &["one", "two"]);
    {
        let store = Store::open(dir.path()).unwrap();
        store::daily_backup(&store, dir.path(), today()).unwrap();
        // Newer, but nothing to bring back.
        store.replace_all(&[]).unwrap();
        store::wipe(&store, dir.path(), Timestamp::now()).unwrap();
    }
    let damaged = damage(dir.path());

    let ui = open(dir.path());
    assert!(labels(&ui, AccessibleRole::Tab).is_empty());
    let untouched = std::fs::read(dir.path().join("yulist.redb")).unwrap();
    assert_eq!(untouched, damaged, "nothing may change before the choice");
    let buttons = choices(&ui);
    assert_eq!(buttons.len(), 2);
    buttons[0].invoke_accessible_default_action();

    assert_eq!(day_rows(&ui), ["one", "two"]);
    let kept = std::fs::read(dir.path().join("yulist.corrupt-1.redb")).unwrap();
    assert_eq!(kept, damaged);
    // The app is usable at once.
    press(&ui, Key::DownArrow);
    press(&ui, Key::Space);
    assert!(checked(&ui, "one"));
}

#[test]
fn recovery_can_start_empty() {
    testing::init_no_event_loop();
    let dir = tempfile::tempdir().unwrap();
    let damaged = damage(dir.path());
    let ui = open(dir.path());
    // Without a backup, starting empty is the only offer.
    let buttons = choices(&ui);
    assert_eq!(buttons.len(), 1);
    click(&buttons[0]);
    press_with(&ui, Key::Control, 'n');
    type_text(&ui, "fresh");
    press(&ui, Key::Return);
    assert_eq!(day_rows(&ui), ["fresh"]);
    let kept = std::fs::read(dir.path().join("yulist.corrupt-1.redb")).unwrap();
    assert_eq!(kept, damaged);
}

#[test]
fn a_store_from_a_newer_version_is_only_reported() {
    testing::init_no_event_loop();
    let dir = tempfile::tempdir().unwrap();
    seed(dir.path(), english(), &["one"]);
    let file = dir.path().join("yulist.redb");
    {
        let meta: redb::TableDefinition<&str, &[u8]> = redb::TableDefinition::new("meta");
        let txn = redb::Database::open(&file).unwrap().begin_write().unwrap();
        let schema: &[u8] = b"99";
        txn.open_table(meta)
            .unwrap()
            .insert("schema", schema)
            .unwrap();
        txn.commit().unwrap();
    }
    let ui = open(dir.path());
    assert!(labels(&ui, AccessibleRole::Tab).is_empty());
    assert!(choices(&ui).is_empty());
    drop(ui);
    assert_eq!(
        Store::open(dir.path()).err(),
        Some(store::StoreError::TooNew(99))
    );
    assert!(!dir.path().join("yulist.corrupt-1.redb").exists());
}

#[test]
fn a_store_in_use_can_be_tried_again() {
    testing::init_no_event_loop();
    let dir = tempfile::tempdir().unwrap();
    seed(dir.path(), english(), &["one"]);
    let other = Store::open(dir.path()).unwrap();
    let ui = open(dir.path());
    let retry = choices(&ui).remove(0);
    click(&retry);
    assert!(labels(&ui, AccessibleRole::Tab).is_empty());
    drop(other);
    click(&retry);
    assert_eq!(rows(&ui), ["one"]);
}

#[test]
fn only_visible_rows_exist_and_the_current_one_is_scrolled_to() {
    testing::init_no_event_loop();
    let dir = tempfile::tempdir().unwrap();
    let titles: Vec<String> = (0..1000).map(|i| format!("task {i}")).collect();
    let titles: Vec<&str> = titles.iter().map(String::as_str).collect();
    seed(dir.path(), english(), &titles);
    let ui = open(dir.path());
    assert!(rows(&ui).len() < 40);
    press(&ui, Key::DownArrow);
    press(&ui, Key::End);
    assert!(rows(&ui).contains(&"task 999".to_owned()));
    press(&ui, Key::Home);
    assert!(rows(&ui).contains(&"task 0".to_owned()));
}

#[test]
fn keyboard_works_after_the_panel_goes_away_by_mouse() {
    let (_dir, ui) = start(&["first", "second"]);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Return);
    // The keyboard is in the title field, which disappears with the panel.
    click(&one(&ui, "Delete task"));
    assert!(!shown(&ui, "Title"));
    press(&ui, Key::Space);
    assert!(checked(&ui, "second"));
}

#[test]
fn narrowing_the_window_with_an_open_task_keeps_the_keyboard() {
    let (_dir, ui) = start(&["first"]);
    let size = |width| slint::LogicalSize::new(width, 600.);
    ui.window().window().set_size(size(960.));
    click(&by_role(&ui, AccessibleRole::ListItem)[0]);
    ui.window().window().set_size(size(720.));
    wait(Duration::from_millis(20));
    assert!(rows(&ui).is_empty(), "the panel should cover the list");
    press(&ui, Key::Escape);
    assert_eq!(rows(&ui), ["first"]);
}

#[test]
fn no_other_row_is_marked_once_the_open_task_has_left_the_day() {
    let (_dir, ui) = start(&["moves", "stays"]);
    ui.window()
        .window()
        .set_size(slint::LogicalSize::new(960., 640.));
    press(&ui, Key::DownArrow);
    press(&ui, Key::Return);
    let date = locale::day_title(locale::pick(Some("en"), &[]), today());
    calendar_button(&ui, &date).invoke_accessible_default_action();
    press(&ui, Key::RightArrow);
    press(&ui, Key::Return);
    assert_eq!(rows(&ui), ["stays"]);
    assert_eq!(field(&ui, "Title"), "moves");
    let row = by_role(&ui, AccessibleRole::ListItem).remove(0);
    assert_eq!(row.accessible_item_selected(), Some(false));
}

#[test]
fn recovery_uses_an_older_backup_when_the_newest_cannot_be_read() {
    testing::init_no_event_loop();
    let dir = tempfile::tempdir().unwrap();
    seed(dir.path(), english(), &["one"]);
    {
        let store = Store::open(dir.path()).unwrap();
        store::daily_backup(&store, dir.path(), today() - 1.days()).unwrap();
        store::daily_backup(&store, dir.path(), today()).unwrap();
    }
    // Still counts as one task, but the task itself is no longer valid.
    let newest = store::backups(dir.path()).remove(0).path;
    let text = std::fs::read_to_string(&newest).unwrap();
    std::fs::write(&newest, text.replace("\"title\"", "\"other\"")).unwrap();
    assert_eq!(store::backups(dir.path())[0].tasks, 1);
    damage(dir.path());

    let ui = open(dir.path());
    choices(&ui)[0].invoke_accessible_default_action();
    assert_eq!(day_rows(&ui), ["one"]);
}

#[test]
fn an_edit_takes_the_place_of_the_deletion_in_undo() {
    let (_dir, ui) = start(&["first", "second"]);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Delete);
    press(&ui, Key::Return);
    one(&ui, "Note").set_accessible_value("changed");
    press(&ui, Key::Escape);
    // Its button would undo the note, not the deletion.
    assert!(!shown(&ui, "Task deleted"));
    press_with(&ui, Key::Control, 'z');
    assert_eq!(rows(&ui), ["second"]);
    press(&ui, Key::Return);
    assert_eq!(field(&ui, "Note"), "");
}

const TOO_LONG: &str = "Titles can have at most 200 characters";

#[test]
fn undo_brings_back_the_task_and_keeps_what_is_being_typed() {
    let (dir, ui) = start(&["A", "B"]);
    set_width(&ui, 960.);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Delete);
    press(&ui, Key::Return);
    press(&ui, Key::Tab);
    for _ in 0..2 {
        press(&ui, Key::Tab);
    }
    type_text(&ui, "typed text");
    assert_eq!(field(&ui, "Note"), "typed text");
    click(&one(&ui, "Undo"));

    assert_eq!(rows(&ui), ["A", "B"]);
    assert_eq!(field(&ui, "Note"), "typed text");
    assert!(!shown(&ui, "Undo"));
    let tasks = saved(dir.path(), ui);
    assert_eq!(tasks[0].title, "A");
    assert_eq!(tasks[1].note, "typed text");
}

#[test]
fn undo_keeps_a_title_that_is_too_long_to_save() {
    let (_dir, ui) = start(&["A", "B"]);
    set_width(&ui, 960.);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Delete);
    press(&ui, Key::Return);
    let long = "y".repeat(201);
    one(&ui, "Title").set_accessible_value(&long);
    click(&one(&ui, "Undo"));
    assert_eq!(rows(&ui), ["A", "B"]);
    assert_eq!(field(&ui, "Title"), long);
    assert!(shown(&ui, TOO_LONG));
}

#[test]
fn a_title_that_is_too_long_is_not_left_behind() {
    let (dir, ui) = start(&["old", "other"]);
    set_width(&ui, 960.);
    let english = locale::pick(Some("en"), &[]);
    let day = locale::day_title(english, today());
    press(&ui, Key::DownArrow);
    press(&ui, Key::Return);
    let long = "y".repeat(201);
    one(&ui, "Title").set_accessible_value(&long);

    // Every way out, first from the title, then with the keyboard elsewhere.
    let ways: [(&str, &dyn Fn()); 7] = [
        ("another row", &|| click(&list_rows(&ui)[1])),
        ("its own row", &|| click(&list_rows(&ui)[0])),
        ("Esc", &|| press(&ui, Key::Escape)),
        ("the close button", &|| click(&one(&ui, "Close details"))),
        ("the next day", &|| {
            press_with(&ui, Key::Alt, Key::RightArrow)
        }),
        ("the day button", &|| click(&one(&ui, "Previous day"))),
        ("today", &|| press_with(&ui, Key::Control, 't')),
    ];
    for (name, leave) in ways {
        // The note, so that the title has to take the keyboard back.
        for _ in 0..3 {
            press(&ui, Key::Tab);
        }
        leave();
        assert!(shown(&ui, &day), "{name} changed the day");
        assert!(shown(&ui, TOO_LONG), "{name} dropped the warning");
        assert_eq!(field(&ui, "Title"), long, "{name} dropped the title");
        press_with(&ui, Key::Control, Key::End);
        type_text(&ui, "z");
        assert_eq!(field(&ui, "Title"), format!("{long}z"), "{name}: no focus");
        press(&ui, Key::Backspace);
    }

    press(&ui, Key::Backspace);
    press(&ui, Key::Escape);
    assert!(!shown(&ui, "Title"));
    assert_eq!(saved(dir.path(), ui)[0].title, "y".repeat(200));
}

#[test]
fn a_title_that_is_too_long_keeps_a_covering_panel_open() {
    let (_dir, ui) = start(&["old"]);
    set_width(&ui, 720.);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Return);
    one(&ui, "Title").set_accessible_value("y".repeat(201));
    press_with(&ui, Key::Control, 'n');
    press(&ui, Key::End);
    type_text(&ui, "z");
    assert_eq!(field(&ui, "Title").len(), 202);
}

#[test]
fn arrow_keys_do_not_move_away_from_a_title_that_is_too_long() {
    let (_dir, ui) = start(&["old", "other"]);
    set_width(&ui, 960.);
    click(&list_rows(&ui)[0]);
    one(&ui, "Title").set_accessible_value("y".repeat(201));
    // The keyboard is still on the list.
    press(&ui, Key::DownArrow);
    assert_eq!(field(&ui, "Title").len(), 201);
    let marked = |i: usize| list_rows(&ui)[i].accessible_item_selected();
    assert_eq!((marked(0), marked(1)), (Some(true), Some(false)));
}

#[test]
fn closing_with_a_title_that_is_too_long_warns_once() {
    let (dir, ui) = start(&["old"]);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Return);
    let visible = || ui.window().window().is_visible();
    one(&ui, "Title").set_accessible_value("y".repeat(201));
    send(&ui, WindowEvent::CloseRequested);
    assert!(visible());
    assert!(shown(&ui, TOO_LONG));
    // Other text is a new loss, so it is worth a new warning.
    one(&ui, "Title").set_accessible_value("y".repeat(202));
    send(&ui, WindowEvent::CloseRequested);
    assert!(visible());
    send(&ui, WindowEvent::CloseRequested);
    assert!(!visible());
    assert_eq!(saved(dir.path(), ui)[0].title, "old");
}

#[test]
fn closing_with_an_empty_title_keeps_the_old_one() {
    let (dir, ui) = start(&["old"]);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Return);
    one(&ui, "Title").set_accessible_value("");
    send(&ui, WindowEvent::CloseRequested);
    assert!(!ui.window().window().is_visible());
    assert_eq!(saved(dir.path(), ui)[0].title, "old");
}

#[test]
fn holding_a_key_acts_on_one_task_only() {
    let (_dir, ui) = start(&["a", "b", "c", "d"]);
    press(&ui, Key::DownArrow);
    hold(&ui, Key::Delete);
    assert_eq!(rows(&ui), ["b", "c", "d"]);
    press_with(&ui, Key::Control, 'z');
    assert_eq!(rows(&ui), ["a", "b", "c", "d"]);
    press(&ui, Key::Home);
    hold(&ui, Key::Space);
    assert!(checked(&ui, "a"));
}

#[test]
fn the_menu_of_another_row_leaves_the_open_task_marked() {
    let (_dir, ui) = start(&["a", "b", "c"]);
    set_width(&ui, 960.);
    let marked = || -> Vec<bool> {
        let rows = list_rows(&ui);
        let selected = |row: &ElementHandle| row.accessible_item_selected().unwrap();
        rows.iter().map(selected).collect()
    };
    let open_menu = |row: usize| {
        list_rows(&ui)[row].mock_single_click(PointerEventButton::Right);
        assert!(shown(&ui, "Move up"));
    };
    click(&list_rows(&ui)[0]);
    open_menu(2);
    assert_eq!(marked(), [false, false, true], "the menu belongs to c");
    press(&ui, Key::Escape);
    assert_eq!(marked(), [true, false, false]);
    // A choice about another task does not touch the open one either.
    open_menu(2);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Return);
    assert_eq!(field(&ui, "Title"), "a");
    assert_eq!(marked(), [true, false, false]);
    press(&ui, Key::Delete);
    assert_eq!(rows(&ui), ["b", "c"]);
}

#[test]
fn the_menu_moves_the_keyboard_to_its_row_only_after_a_choice() {
    let (_dir, ui) = start(&["a", "b", "c"]);
    press(&ui, Key::DownArrow);
    list_rows(&ui)[2].mock_single_click(PointerEventButton::Right);
    press(&ui, Key::Escape);
    press(&ui, Key::Space);
    assert!(checked(&ui, "a"));
    assert!(!checked(&ui, "c"));
    list_rows(&ui)[2].mock_single_click(PointerEventButton::Right);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Return);
    press(&ui, Key::Space);
    assert!(checked(&ui, "c"));
}

#[test]
fn an_empty_list_shows_that_it_has_the_keyboard() {
    let (_dir, ui) = start(&["only"]);
    let rings = || -> Vec<_> {
        ElementHandle::find_by_element_type_name(ui.window(), "FocusRing")
            .map(|ring| ring.absolute_position().y)
            .collect()
    };
    press(&ui, Key::DownArrow);
    press(&ui, Key::Delete);
    assert!(shown(&ui, "Nothing planned for this day"));
    let list = rings();
    assert!(!list.is_empty());
    press_with(&ui, Key::Control, 'n');
    assert!(rings().iter().all(|ring| !list.contains(ring)));
}

#[test]
fn messages_are_shown_over_the_details_and_in_the_settings() {
    let (dir, ui) = start(&["a"]);
    set_width(&ui, 720.);
    let message = "Today's backup could not be written";
    press(&ui, Key::DownArrow);
    press(&ui, Key::Return);
    // A file where the folder should be.
    std::fs::write(dir.path().join("backups"), "").unwrap();
    ui.tick(ZonedDateTime::now().datetime());
    assert!(rows(&ui).is_empty(), "the panel should cover the list");
    assert!(shown(&ui, message));
    click(&one(&ui, "Settings"));
    assert!(shown(&ui, message));
    click(&one(&ui, "Close"));
    assert!(!shown(&ui, message));
}

/// Puts bytes that are not JSON where the app expects some.
fn garble(dir: &Path, change: impl FnOnce(&redb::WriteTransaction)) {
    let txn = redb::Database::open(dir.join("yulist.redb"))
        .unwrap()
        .begin_write()
        .unwrap();
    change(&txn);
    txn.commit().unwrap();
}

#[test]
fn a_day_that_cannot_be_read_says_so() {
    testing::init_no_event_loop();
    let dir = tempfile::tempdir().unwrap();
    seed(dir.path(), english(), &["one"]);
    garble(dir.path(), |txn| {
        let tasks: redb::TableDefinition<u64, &[u8]> = redb::TableDefinition::new("tasks");
        let garbage: &[u8] = b"garbage";
        txn.open_table(tasks).unwrap().insert(1, garbage).unwrap();
    });
    let ui = open(dir.path());
    assert!(!shown(&ui, "The change could not be saved"));
    assert!(shown(&ui, "The tasks could not be read"));
}

#[test]
fn an_unreadable_day_is_shown_as_such_and_left_again() {
    testing::init_no_event_loop();
    let dir = tempfile::tempdir().unwrap();
    seed(dir.path(), english(), &["a", "b"]);
    {
        let store = Store::open(dir.path()).unwrap();
        let now = ZonedDateTime::now().datetime();
        let mut app = AppState::open(store, now).unwrap();
        app.step(1);
        app.add("tomorrow", Timestamp::now()).unwrap();
    }
    garble(dir.path(), |txn| {
        let tasks: redb::TableDefinition<u64, &[u8]> = redb::TableDefinition::new("tasks");
        let garbage: &[u8] = b"garbage";
        txn.open_table(tasks).unwrap().insert(3, garbage).unwrap();
    });
    let message = "The tasks could not be read";
    let title = |days: i32| {
        let english = locale::pick(Some("en"), &[]);
        locale::day_title(english, today() + days.days())
    };
    let ui = open(dir.path());
    assert!(shown(&ui, "0 of 2 done"));
    press_with(&ui, Key::Alt, Key::RightArrow);
    assert!(shown(&ui, message));
    // The sidebar names the days of the week as well.
    let shown_title = ui.window().global::<App>().get_title();
    assert_eq!(shown_title, title(1));
    assert!(shown(&ui, "Today"));
    assert!(rows(&ui).is_empty());
    assert!(!shown(&ui, "0 of 2 done"));
    assert!(!shown(&ui, "Nothing planned for this day"));

    press_with(&ui, Key::Alt, Key::RightArrow);
    assert!(!shown(&ui, message));
    assert!(shown(&ui, "Nothing planned for this day"));
    press_with(&ui, Key::Control, 't');
    assert_eq!(rows(&ui), ["a", "b"]);
}

#[test]
fn damaged_settings_can_be_recovered_from() {
    testing::init_no_event_loop();
    let dir = tempfile::tempdir().unwrap();
    seed(dir.path(), english(), &["one"]);
    {
        let store = Store::open(dir.path()).unwrap();
        store::daily_backup(&store, dir.path(), today()).unwrap();
    }
    garble(dir.path(), |txn| {
        let meta: redb::TableDefinition<&str, &[u8]> = redb::TableDefinition::new("meta");
        let garbage: &[u8] = b"garbage";
        let mut meta = txn.open_table(meta).unwrap();
        meta.insert("settings", garbage).unwrap();
    });
    let ui = open(dir.path());
    assert!(labels(&ui, AccessibleRole::Tab).is_empty());
    choices(&ui)[0].invoke_accessible_default_action();
    assert_eq!(day_rows(&ui), ["one"]);
    assert!(dir.path().join("yulist.corrupt-1.redb").exists());
}

/// A damaged store with a backup of one task from yesterday and one of two tasks from today.
fn damaged_with_backups(dir: &Path) -> Vec<store::Backup> {
    seed(dir, english(), &["one"]);
    let store = Store::open(dir).unwrap();
    store::daily_backup(&store, dir, today() - 1.days()).unwrap();
    let now = ZonedDateTime::now().datetime();
    let mut app = AppState::open(store, now).unwrap();
    app.add("two", Timestamp::now()).unwrap();
    store::daily_backup(app.store(), dir, today()).unwrap();
    drop(app);
    damage(dir);
    store::backups(dir)
}

/// Still counts its tasks, but they are no longer valid.
fn spoil(backup: &store::Backup) {
    let text = std::fs::read_to_string(&backup.path).unwrap();
    std::fs::write(&backup.path, text.replace("\"title\"", "\"other\"")).unwrap();
}

#[test]
fn recovery_names_the_backup_it_will_restore() {
    testing::init_no_event_loop();
    let dir = tempfile::tempdir().unwrap();
    let backups = damaged_with_backups(dir.path());
    let ui = open(dir.path());
    let app = ui.window().global::<App>();
    assert_eq!(app.get_backup_tasks(), 2);
    drop(ui);

    spoil(&backups[0]);
    let ui = open(dir.path());
    let app = ui.window().global::<App>();
    assert_eq!(app.get_backup_tasks(), 1);
    let yesterday = today() - 1.days();
    let day = yesterday.day().to_string();
    assert!(app.get_backup_date().contains(&day));
    choices(&ui)[0].invoke_accessible_default_action();
    drop(ui);
    assert_eq!(Store::open(dir.path()).unwrap().all().unwrap().len(), 1);
}

#[test]
fn a_restore_that_cannot_work_leaves_the_damaged_file_in_place() {
    testing::init_no_event_loop();
    let dir = tempfile::tempdir().unwrap();
    let backups = damaged_with_backups(dir.path());
    let ui = open(dir.path());
    // Both go bad after the screen has offered one of them.
    backups.iter().for_each(spoil);
    choices(&ui)[0].invoke_accessible_default_action();
    assert!(labels(&ui, AccessibleRole::Tab).is_empty());
    let app = ui.window().global::<App>();
    assert!(app.get_recovery_failed());
    assert_eq!(app.get_backup_tasks(), 0, "nothing is left to offer");
    drop(ui);

    let file = dir.path().join("yulist.redb");
    assert_eq!(std::fs::read(file).unwrap(), b"not a database");
    assert!(!dir.path().join("yulist.corrupt-1.redb").exists());
    let ui = open(dir.path());
    assert!(labels(&ui, AccessibleRole::Tab).is_empty());
}

#[test]
fn restoring_works_when_the_damaged_file_has_gone() {
    testing::init_no_event_loop();
    let dir = tempfile::tempdir().unwrap();
    damaged_with_backups(dir.path());
    let ui = open(dir.path());
    std::fs::remove_file(dir.path().join("yulist.redb")).unwrap();
    choices(&ui)[0].invoke_accessible_default_action();
    assert_eq!(day_rows(&ui), ["one", "two"]);
}

#[test]
fn restoring_fills_an_empty_file_but_keeps_one_with_tasks() {
    testing::init_no_event_loop();
    for (there, after) in [
        (&[] as &[&str], &["one", "two"] as &[&str]),
        (&["x"], &["x"]),
    ] {
        let dir = tempfile::tempdir().unwrap();
        damaged_with_backups(dir.path());
        let ui = open(dir.path());
        std::fs::remove_file(dir.path().join("yulist.redb")).unwrap();
        seed(dir.path(), english(), there);
        choices(&ui)[0].invoke_accessible_default_action();
        assert_eq!(day_rows(&ui), after);
    }
}

#[test]
fn a_refused_close_shows_the_title_that_is_too_long() {
    let (_dir, ui) = start(&["old"]);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Return);
    one(&ui, "Title").set_accessible_value("y".repeat(201));
    // The app itself does not open the settings over such a title.
    ui.window().global::<App>().set_view(View::Settings);
    wait(Duration::from_millis(20));
    assert!(!shown(&ui, TOO_LONG));
    send(&ui, WindowEvent::CloseRequested);
    wait(Duration::from_millis(20));
    assert!(ui.window().window().is_visible());
    assert!(shown(&ui, TOO_LONG));
    press_with(&ui, Key::Control, Key::End);
    press(&ui, Key::Backspace);
    assert_eq!(
        field(&ui, "Title").len(),
        200,
        "the keyboard is not in the title"
    );
}

/// Two tasks, the first one deleted just now, and the keyboard on "Undo".
fn on_undo() -> (tempfile::TempDir, Ui) {
    let (dir, ui) = start(&["a", "b"]);
    set_active(&ui, true);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Delete);
    assert!(shown(&ui, "Task deleted"));
    // The form for a new task and its field come in between.
    press(&ui, Key::Tab);
    press(&ui, Key::Tab);
    press(&ui, Key::Tab);
    wait(Duration::from_millis(20));
    (dir, ui)
}

#[test]
fn a_message_that_leaves_by_itself_does_not_take_the_keyboard_along() {
    let (_dir, ui) = on_undo();
    wait(Duration::from_millis(6100));
    assert!(!shown(&ui, "Task deleted"));
    press(&ui, Key::Space);
    assert!(checked(&ui, "b"), "back on the list");
    press_with(&ui, Key::Control, ',');
    assert!(shown(&ui, "Back"));
}

#[test]
fn a_message_that_leaves_while_the_user_is_elsewhere_does_not_either() {
    let (_dir, ui) = on_undo();
    set_active(&ui, false);
    wait(Duration::from_millis(6100));
    assert!(!shown(&ui, "Task deleted"));
    set_active(&ui, true);
    press_with(&ui, Key::Control, ',');
    assert!(shown(&ui, "Back"));
}

#[test]
fn undo_keeps_the_keyboard_while_the_user_is_elsewhere() {
    let (_dir, ui) = on_undo();
    set_active(&ui, false);
    set_active(&ui, true);
    press(&ui, Key::Return);
    assert_eq!(rows(&ui), ["a", "b"]);
}

#[test]
fn the_window_carries_the_app_icon() {
    let (_dir, ui) = start(&[]);
    let icon = ui.window().get_app_icon();
    assert_eq!(icon.size(), [256, 256].into());
    // The window system gets these pixels; without a decoder there would be none.
    assert!(icon.to_rgba8().is_some());
}

/// Moves the open task to a neighbouring day of the same month, with the mouse only.
fn move_to_a_neighbouring_day(ui: &Ui) {
    let english = locale::pick(Some("en"), &[]);
    let day = today();
    click(&calendar_button(ui, &locale::day_title(english, day)));
    let step = if day.last_of_month() == day { -1 } else { 1 };
    let target = locale::day_title(english, day + step.days());
    click(&button(ui, &target));
    wait(Duration::from_millis(20));
}

fn button(ui: &Ui, label: &str) -> ElementHandle {
    let mut buttons = by_role(ui, AccessibleRole::Button);
    buttons.retain(|button| button.accessible_label().is_some_and(|name| name == label));
    // A day is in the sidebar too, further to the left.
    let x = |button: &ElementHandle| button.absolute_position().x;
    buttons
        .into_iter()
        .max_by(|a, b| x(a).total_cmp(&x(b)))
        .unwrap_or_else(|| panic!("no button {label:?}"))
}

#[test]
fn the_open_task_stays_open_when_it_leaves_the_day_by_mouse() {
    let (_dir, ui) = start(&["first", "moves"]);
    set_width(&ui, 960.);
    click(&list_rows(&ui)[1]);
    move_to_a_neighbouring_day(&ui);
    assert_eq!(rows(&ui), ["first"]);
    assert_eq!(field(&ui, "Title"), "moves");
    // Away to another program and back.
    set_active(&ui, true);
    set_active(&ui, false);
    set_active(&ui, true);
    assert_eq!(field(&ui, "Title"), "moves");
    // The arrows still reach the list.
    press(&ui, Key::DownArrow);
    assert_eq!(field(&ui, "Title"), "first");
}

/// One task today and one tomorrow, side by side with the details.
fn today_and_tomorrow() -> (tempfile::TempDir, Ui) {
    testing::init_no_event_loop();
    let dir = tempfile::tempdir().unwrap();
    seed(dir.path(), english(), &["for today"]);
    let store = Store::open(dir.path()).unwrap();
    let mut app = AppState::open(store, ZonedDateTime::now().datetime()).unwrap();
    app.step(1);
    app.add("for tomorrow", Timestamp::now()).unwrap();
    drop(app);
    let ui = open(dir.path());
    set_width(&ui, 960.);
    (dir, ui)
}

#[test]
fn the_open_task_stays_open_when_a_new_day_begins() {
    let (_dir, ui) = today_and_tomorrow();
    click(&list_rows(&ui)[0]);
    ui.tick(today().tomorrow().unwrap().at(0, 1, 0, 0));
    wait(Duration::from_millis(20));
    assert_eq!(rows(&ui), ["for tomorrow"]);
    assert_eq!(field(&ui, "Title"), "for today");
}

#[test]
fn the_open_task_stays_open_when_undo_goes_to_another_day() {
    let (_dir, ui) = today_and_tomorrow();
    press(&ui, Key::DownArrow);
    press(&ui, Key::Space);
    press_with(&ui, Key::Alt, Key::RightArrow);
    click(&list_rows(&ui)[0]);
    press_with(&ui, Key::Control, 'z');
    wait(Duration::from_millis(20));
    assert_eq!(rows(&ui), ["for today"]);
    assert_eq!(field(&ui, "Title"), "for tomorrow");
}

/// Opens the first task with the keyboard and goes on to its note.
fn go_to_the_note(ui: &Ui) {
    press(ui, Key::DownArrow);
    press(ui, Key::Return);
    // Date and Important come between the title and the note.
    for _ in 0..3 {
        press(ui, Key::Tab);
    }
}

#[test]
fn the_clock_saves_a_note_that_is_still_being_typed() {
    let (dir, ui) = start(&["title"]);
    set_width(&ui, 960.);
    go_to_the_note(&ui);
    type_text(&ui, "note");
    press(&ui, Key::LeftArrow);
    ui.tick(ZonedDateTime::now().datetime());
    wait(Duration::from_millis(20));
    // Neither the keyboard nor the cursor has moved.
    type_text(&ui, "xy");
    assert_eq!(field(&ui, "Note"), "notxye");
    ui.tick(ZonedDateTime::now().datetime());
    // The process ends without the window being closed.
    assert_eq!(saved(dir.path(), ui)[0].note, "notxye");
}

#[test]
fn the_clock_leaves_a_title_that_is_being_typed_alone() {
    let (dir, ui) = start(&["buy"]);
    set_width(&ui, 960.);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Return);
    one(&ui, "Note").set_accessible_value("typed text");
    press_with(&ui, Key::Control, Key::End);
    type_text(&ui, " ");
    ui.tick(ZonedDateTime::now().datetime());
    wait(Duration::from_millis(20));
    assert_eq!(field(&ui, "Title"), "buy ");
    type_text(&ui, "milk");
    assert_eq!(field(&ui, "Title"), "buy milk");
    ui.tick(ZonedDateTime::now().datetime());
    assert_eq!(field(&ui, "Title"), "buy milk");
    let task = saved(dir.path(), ui).remove(0);
    assert_eq!(task.title, "buy");
    assert_eq!(task.note, "typed text");
}

#[test]
fn the_clock_does_not_take_the_undo_of_a_deletion_away() {
    let (dir, ui) = start(&["A", "B"]);
    set_width(&ui, 960.);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Delete);
    go_to_the_note(&ui);
    type_text(&ui, "typed text");
    ui.tick(ZonedDateTime::now().datetime());
    click(&one(&ui, "Undo"));
    assert_eq!(rows(&ui), ["A", "B"]);

    // Once the message has gone, the note is saved.
    press(&ui, Key::Escape);
    press(&ui, Key::Home);
    press(&ui, Key::Delete);
    go_to_the_note(&ui);
    type_text(&ui, "!");
    ui.tick(ZonedDateTime::now().datetime());
    assert!(shown(&ui, "Undo"));
    wait(Duration::from_millis(6100));
    ui.tick(ZonedDateTime::now().datetime());
    let tasks = saved(dir.path(), ui);
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].note, "typed text!");
}

fn problem(ui: &Ui) -> StartProblem {
    ui.window().global::<App>().get_problem()
}

#[test]
fn a_first_start_asks_nothing() {
    testing::init_no_event_loop();
    let dir = tempfile::tempdir().unwrap();
    for folder in [dir.path().to_owned(), dir.path().join("new")] {
        let ui = open(&folder);
        assert_eq!(problem(&ui), StartProblem::None);
        assert!(rows(&ui).is_empty());
    }
}

#[test]
fn a_missing_task_file_can_be_restored_from_a_backup() {
    testing::init_no_event_loop();
    let dir = tempfile::tempdir().unwrap();
    damaged_with_backups(dir.path());
    let file = dir.path().join("yulist.redb");
    std::fs::remove_file(&file).unwrap();
    let ui = open(dir.path());
    assert_eq!(problem(&ui), StartProblem::Missing);
    assert_eq!(ui.window().global::<App>().get_backup_tasks(), 2);
    assert!(!file.exists(), "nothing may change before the choice");
    let buttons = choices(&ui);
    assert_eq!(buttons.len(), 2);
    buttons[0].invoke_accessible_default_action();
    assert_eq!(day_rows(&ui), ["one", "two"]);
    drop(ui);
    assert_eq!(day_rows(&open(dir.path())), ["one", "two"]);
}

#[test]
fn starting_empty_without_the_task_file_is_asked_only_once() {
    testing::init_no_event_loop();
    let dir = tempfile::tempdir().unwrap();
    damaged_with_backups(dir.path());
    std::fs::remove_file(dir.path().join("yulist.redb")).unwrap();
    let ui = open(dir.path());
    let buttons = choices(&ui);
    assert_eq!(problem(&ui), StartProblem::Missing);
    buttons[1].invoke_accessible_default_action();
    assert_eq!(problem(&ui), StartProblem::None);
    drop(ui);
    let ui = open(dir.path());
    assert_eq!(problem(&ui), StartProblem::None);
    assert!(rows(&ui).is_empty());
}

#[test]
fn a_damaged_file_that_was_only_set_aside_is_not_forgotten() {
    testing::init_no_event_loop();
    let dir = tempfile::tempdir().unwrap();
    damage(dir.path());
    store::set_aside_corrupt(dir.path()).unwrap();
    let ui = open(dir.path());
    assert_eq!(problem(&ui), StartProblem::Missing);
    let buttons = choices(&ui);
    assert_eq!(buttons.len(), 1, "there is no backup");
    buttons[0].invoke_accessible_default_action();
    drop(ui);
    assert_eq!(problem(&open(dir.path())), StartProblem::None);
}

#[test]
fn a_restore_that_cannot_work_leaves_the_file_missing() {
    testing::init_no_event_loop();
    let dir = tempfile::tempdir().unwrap();
    let backups = damaged_with_backups(dir.path());
    std::fs::remove_file(dir.path().join("yulist.redb")).unwrap();
    let ui = open(dir.path());
    backups.iter().for_each(spoil);
    choices(&ui)[0].invoke_accessible_default_action();
    assert_eq!(problem(&ui), StartProblem::Missing);
    assert!(ui.window().global::<App>().get_recovery_failed());
    drop(ui);
    assert_eq!(problem(&open(dir.path())), StartProblem::Missing);
}
