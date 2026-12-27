//! Drives the real window through the testing backend: keys, clicks and accessible elements.

use std::path::Path;
use std::time::Duration;

use i_slint_backend_testing::{self as testing, AccessibleRole, ElementHandle, ElementQuery};
use jiff::civil::Date;
use jiff::{Timestamp, ToSpan, ZonedDateTime};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, SharedString};
use tempfile::TempDir;
use yulist::app::bridge::{App, Theme, Ui, build};
use yulist::app::{AppState, locale};
use yulist::domain::{Period, Task};
use yulist::store::{self, Density, FirstDay, Settings, Store, ThemeChoice};

fn english() -> Settings {
    Settings {
        language: Some("en".into()),
        first_day: FirstDay::Monday,
        theme: ThemeChoice::Light,
        ..Settings::default()
    }
}

fn today() -> Date {
    ZonedDateTime::now().date()
}

/// Creates the data the way an earlier run would have left it.
fn seed(dir: &Path, settings: Settings, titles: &[&str]) {
    let store = Store::open(dir).unwrap();
    store.save_settings(&settings).unwrap();
    let mut app = AppState::open(store, ZonedDateTime::now().datetime()).unwrap();
    for title in titles {
        app.add(title, Timestamp::now()).unwrap();
    }
}

fn open(dir: &Path) -> Ui {
    let ui = build(dir).unwrap();
    ui.window().show().unwrap();
    ui
}

fn start(titles: &[&str]) -> (TempDir, Ui) {
    testing::init_no_event_loop();
    let dir = tempfile::tempdir().unwrap();
    seed(dir.path(), english(), titles);
    let ui = open(dir.path());
    (dir, ui)
}

/// What is on disk once the app has let go of it.
fn saved(dir: &Path, ui: Ui) -> Vec<Task> {
    drop(ui);
    Store::open(dir).unwrap().all().unwrap()
}

fn send(ui: &Ui, event: WindowEvent) {
    ui.window().window().dispatch_event(event);
}

fn press(ui: &Ui, key: impl Into<SharedString>) {
    let text = key.into();
    send(ui, WindowEvent::KeyPressed { text: text.clone() });
    send(ui, WindowEvent::KeyReleased { text });
}

fn press_with(ui: &Ui, modifier: Key, key: impl Into<SharedString>) {
    let text: SharedString = modifier.into();
    send(ui, WindowEvent::KeyPressed { text: text.clone() });
    press(ui, key);
    send(ui, WindowEvent::KeyReleased { text });
}

fn type_text(ui: &Ui, text: &str) {
    for character in text.chars() {
        press(ui, character);
    }
}

fn wait(time: Duration) {
    testing::mock_elapsed_time(time);
}

/// The search passes an element again for every element the compiler merged into its parent.
fn distinct(found: impl IntoIterator<Item = ElementHandle>) -> Vec<ElementHandle> {
    let mut distinct: Vec<ElementHandle> = Vec::new();
    // Different elements with the same label never cover exactly the same place.
    let place = |e: &ElementHandle| (e.absolute_position(), e.size());
    for element in found {
        if distinct.iter().all(|known| place(known) != place(&element)) {
            distinct.push(element);
        }
    }
    distinct
}

fn all(ui: &Ui, label: &str) -> Vec<ElementHandle> {
    distinct(ElementHandle::find_by_accessible_label(ui.window(), label))
}

fn shown(ui: &Ui, label: &str) -> bool {
    !all(ui, label).is_empty()
}

fn one(ui: &Ui, label: &str) -> ElementHandle {
    all(ui, label)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("nothing is labelled {label:?}"))
}

fn by_role(ui: &Ui, role: AccessibleRole) -> Vec<ElementHandle> {
    let query = ElementQuery::from_root(ui.window()).match_descendants();
    distinct(query.match_accessible_role(role).find_all())
}

fn labels(ui: &Ui, role: AccessibleRole) -> Vec<String> {
    by_role(ui, role)
        .iter()
        .filter_map(|element| element.accessible_label())
        .map(String::from)
        .collect()
}

fn rows(ui: &Ui) -> Vec<String> {
    labels(ui, AccessibleRole::ListItem)
}

fn checked(ui: &Ui, title: &str) -> bool {
    by_role(ui, AccessibleRole::Checkbox)
        .into_iter()
        .find(|check| check.accessible_label().is_some_and(|label| label == title))
        .and_then(|check| check.accessible_checked())
        .unwrap_or_else(|| panic!("no checkbox for {title:?}"))
}

fn field(ui: &Ui, label: &str) -> String {
    one(ui, label).accessible_value().unwrap().into()
}

/// The button in the details that shows the date and opens the calendar.
fn calendar_button(ui: &Ui, date: &str) -> ElementHandle {
    by_role(ui, AccessibleRole::Button)
        .into_iter()
        .find(|button| button.accessible_value().is_some_and(|value| value == date))
        .unwrap()
}

fn click(element: &ElementHandle) {
    element.mock_single_click(PointerEventButton::Left);
}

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
    // Open, Important, Move up, Move down, Delete; entries that cannot be used are skipped.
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
    choose(2);
    assert_eq!(rows(&ui), ["second", "first", "third"]);
    // "second" is on top now, so "Move up" is skipped.
    choose(2);
    assert_eq!(rows(&ui), ["first", "second", "third"]);
    choose(4);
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
    for _ in 0..4 {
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
        ..Settings::default()
    };
    seed(dir.path(), settings, &["satu"]);
    let ui = open(dir.path());
    let theme = ui.window().global::<Theme>();
    assert!(theme.get_dark());
    assert_eq!(
        theme.get_accent(),
        slint::Color::from_rgb_u8(0x84, 0xB3, 0xEE)
    );
    assert_eq!(theme.get_scale(), 1.15);
    assert_eq!(theme.get_row_height(), 32. * 1.15);
    assert_eq!(theme.get_motion(), 0);
    assert!(ui.window().global::<App>().get_always_on_top());
    assert!(shown(&ui, "0 dari 1 selesai"));
    assert_eq!(labels(&ui, AccessibleRole::Tab), ["Hari", "Setelan"]);
    let indonesian = locale::pick(Some("id"), &[]);
    assert!(shown(&ui, &locale::day_title(indonesian, today())));
}

fn damage(dir: &Path) -> Vec<u8> {
    let bytes = b"not a database".to_vec();
    std::fs::write(dir.join("yulist.redb"), &bytes).unwrap();
    bytes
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
    let buttons = by_role(&ui, AccessibleRole::Button);
    assert_eq!(buttons.len(), 2);
    buttons[0].invoke_accessible_default_action();

    assert_eq!(rows(&ui), ["one", "two"]);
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
    let buttons = by_role(&ui, AccessibleRole::Button);
    assert_eq!(buttons.len(), 1);
    click(&buttons[0]);
    press_with(&ui, Key::Control, 'n');
    type_text(&ui, "fresh");
    press(&ui, Key::Return);
    assert_eq!(rows(&ui), ["fresh"]);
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
    assert!(by_role(&ui, AccessibleRole::Button).is_empty());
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
    let retry = by_role(&ui, AccessibleRole::Button).remove(0);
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
    by_role(&ui, AccessibleRole::Button)[0].invoke_accessible_default_action();
    assert_eq!(rows(&ui), ["one"]);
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
