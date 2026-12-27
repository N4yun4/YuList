//! The settings screen, used the way a person does.

#[allow(dead_code)]
mod approval;
#[allow(dead_code)]
mod drive;

use std::path::{Path, PathBuf};
use std::time::Duration;

use drive::*;
use i_slint_backend_testing::{self as testing, AccessibleRole, ElementHandle};
use jiff::{Timestamp, ToSpan, ZonedDateTime};
use slint::ComponentHandle;
use slint::platform::{Key, WindowEvent};
use tempfile::TempDir;
use yulist::app::bridge::{AccentColor, App, Prefs, Setting, Theme, Ui, View, build, build_with};
use yulist::app::{AppState, locale};
use yulist::domain::Task;
use yulist::platform::autostart;
use yulist::store::{
    self, Accent, Density, FirstDay, Motion, NewTaskPosition, Page, Settings, Store, TextSize,
    ThemeChoice,
};

const NOT_READABLE: &str =
    "This file is damaged or does not come from YuList. Nothing was changed.";
const TOO_NEW: &str = "This file comes from a newer YuList. Nothing was changed.";
const REFUSED: &str = "Windows did not allow this change";
const DELETE_ALL: &str = "Delete all tasks?";
const REPLACE: &str = "Replace all tasks?";

fn open_settings(ui: &Ui, section: &str) {
    press_with(ui, Key::Control, ',');
    show_section(ui, section);
}

fn show_section(ui: &Ui, section: &str) {
    let tab = by_role(ui, AccessibleRole::Tab)
        .into_iter()
        .find(|tab| tab.accessible_label().is_some_and(|label| label == section))
        .unwrap_or_else(|| panic!("no section {section:?}"));
    click(&tab);
    wait(Duration::from_millis(20));
}

fn value(ui: &Ui, label: &str) -> String {
    let elements = all(ui, label);
    let found = elements.iter().find_map(|e| e.accessible_value());
    found
        .unwrap_or_else(|| panic!("{label:?} has no value"))
        .into()
}

fn is_on(ui: &Ui, label: &str) -> bool {
    let elements = all(ui, label);
    let found = elements.iter().find_map(|e| e.accessible_checked());
    found.unwrap_or_else(|| panic!("{label:?} is no switch"))
}

/// Chooses from a list that opens.
fn select(ui: &Ui, label: &str, option: &str) {
    let list = by_role(ui, AccessibleRole::Combobox)
        .into_iter()
        .find(|list| list.accessible_label().is_some_and(|found| found == label))
        .unwrap_or_else(|| panic!("no list {label:?}"));
    click(&list);
    let options = by_role(ui, AccessibleRole::ListItem);
    options
        .iter()
        .find(|item| item.accessible_label().is_some_and(|found| found == option))
        .unwrap_or_else(|| panic!("{label:?} does not offer {option:?}"))
        .invoke_accessible_default_action();
}

fn button(ui: &Ui, label: &str) -> ElementHandle {
    by_role(ui, AccessibleRole::Button)
        .into_iter()
        .find(|button| {
            button
                .accessible_label()
                .is_some_and(|found| found == label)
        })
        .unwrap_or_else(|| panic!("no button {label:?}"))
}

fn stored(dir: &Path) -> Settings {
    Store::open(dir).unwrap().settings().unwrap()
}

/// Writes an export of tasks with these titles next to the data and returns its path.
fn export_of(titles: &[&str]) -> (TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    seed(dir.path(), Settings::default(), titles);
    let store = Store::open(dir.path()).unwrap();
    let path = dir.path().join("my tasks.json");
    store::export(&path, &store.all().unwrap()).unwrap();
    (dir, path)
}

fn titles(dir: &Path) -> Vec<String> {
    let tasks = Store::open(dir).unwrap().all().unwrap();
    tasks.into_iter().map(|task| task.title).collect()
}

#[test]
fn every_setting_is_saved_and_restored() {
    testing::init_no_event_loop();
    let value_name = RunValue::new("saved");
    let dir = tempfile::tempdir().unwrap();
    seed(dir.path(), Settings::default(), &["one"]);
    let open = || {
        let ui = build_with(dir.path(), Some(&value_name.0)).unwrap();
        ui.window().show().unwrap();
        press_with(&ui, Key::Control, ',');
        ui
    };
    let ui = open();
    // The names of languages are the same in every language, and so is the second list entry.
    by_role(&ui, AccessibleRole::Combobox)[0].invoke_accessible_default_action();
    let names = labels(&ui, AccessibleRole::ListItem);
    assert_eq!(names[1..], ["English", "Bahasa Indonesia"]);
    by_role(&ui, AccessibleRole::ListItem)[1].invoke_accessible_default_action();

    assert_eq!(value(&ui, "Language"), "English");
    select(&ui, "First day of the week", "Saturday");
    let english = locale::pick(Some("en"), &[]);
    let four = locale::hour_of_day(english, 4);
    select(&ui, "A new day starts at", &four);
    select(&ui, "YuList opens with", "Week");
    click(&one(&ui, "Open when Windows starts"));
    click(&one(&ui, "Keep on top of other windows"));
    show_section(&ui, "Appearance");
    for choice in ["Dark", "Purple", "Large", "Compact", "Off"] {
        click(&one(&ui, choice));
    }
    show_section(&ui, "Tasks");
    click(&one(&ui, "Top"));
    click(&one(&ui, "Move done tasks to the bottom"));
    click(&one(&ui, "Hide done tasks"));
    drop(ui);

    let expected = Settings {
        sidebar_closed: false,
        language: Some("en".into()),
        first_day: FirstDay::Saturday,
        first_page: Page::Week,
        day_start_hour: 4,
        autostart: true,
        always_on_top: true,
        theme: ThemeChoice::Dark,
        accent: Accent::Purple,
        text_size: TextSize::Large,
        density: Density::Compact,
        motion: Motion::Off,
        new_task_position: NewTaskPosition::Top,
        done_to_bottom: true,
        hide_done: true,
        window: None,
    };
    assert_eq!(stored(dir.path()), expected);

    let ui = open();
    assert_eq!(value(&ui, "Language"), "English");
    assert_eq!(value(&ui, "First day of the week"), "Saturday");
    assert_eq!(value(&ui, "A new day starts at"), four);
    assert_eq!(value(&ui, "YuList opens with"), "Week");
    assert!(is_on(&ui, "Open when Windows starts"));
    assert!(is_on(&ui, "Keep on top of other windows"));
    show_section(&ui, "Appearance");
    let shown_as = |label| value(&ui, label);
    assert_eq!(shown_as("Theme"), "Dark");
    assert_eq!(shown_as("Colour"), "Purple");
    assert_eq!(shown_as("Text size"), "Large");
    assert_eq!(shown_as("List density"), "Compact");
    assert_eq!(shown_as("Animations"), "Off");
    show_section(&ui, "Tasks");
    assert_eq!(shown_as("New tasks go to the"), "Top");
    assert!(is_on(&ui, "Move done tasks to the bottom"));
    assert!(is_on(&ui, "Hide done tasks"));
}

#[test]
fn language_switch_changes_labels_live() {
    let (_dir, ui) = start(&["one"]);
    open_settings(&ui, "General");
    select(&ui, "Language", "Bahasa Indonesia");
    let sections = ["Umum", "Tampilan", "Tugas", "Data", "Pintasan", "Tentang"];
    assert_eq!(labels(&ui, AccessibleRole::Tab), sections);
    assert_eq!(value(&ui, "Hari baru dimulai pukul"), "00.00");
    press(&ui, Key::Escape);
    assert_eq!(
        labels(&ui, AccessibleRole::Tab),
        ["Hari", "Minggu", "Bulan", "Beranda"]
    );
    let indonesian = locale::pick(Some("id"), &[]);
    assert!(shown(&ui, &locale::day_title(indonesian, today())));
    assert!(shown(&ui, "0 dari 1 selesai"));
}

#[test]
fn theme_accent_and_size_apply_live() {
    let (_dir, ui) = start(&[]);
    let theme = ui.window().global::<Theme>();
    open_settings(&ui, "Appearance");
    assert!(!theme.get_dark());
    click(&one(&ui, "Dark"));
    assert!(theme.get_dark());
    click(&one(&ui, "Blue"));
    assert_eq!(theme.get_accent_color(), AccentColor::Blue);
    assert_eq!(value(&ui, "Colour"), "Blue");
    let (accent, glass, page) = (theme.get_accent(), theme.get_glass(), theme.get_page());
    click(&one(&ui, "Green"));
    assert_eq!(theme.get_accent_color(), AccentColor::Green);
    // Not only the buttons: the whole window takes the colour.
    assert_ne!(theme.get_accent(), accent);
    assert_ne!(theme.get_glass(), glass);
    assert_ne!(theme.get_page(), page);
    click(&one(&ui, "Large"));
    assert_eq!(theme.get_scale(), 1.15);
    click(&one(&ui, "Compact"));
    assert_eq!(theme.get_row_height(), 32. * 1.15);
    // One of the two is a change, whatever Windows says.
    click(&one(&ui, "Off"));
    assert_eq!(theme.get_motion(), 0);
    click(&one(&ui, "On"));
    assert_eq!(theme.get_motion(), 140);
    show_section(&ui, "General");
    click(&one(&ui, "Keep on top of other windows"));
    assert!(ui.window().global::<App>().get_always_on_top());
}

#[test]
fn task_settings_apply_to_the_list_at_once() {
    let (_dir, ui) = start(&["a", "b"]);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Space);
    open_settings(&ui, "Tasks");
    click(&one(&ui, "Move done tasks to the bottom"));
    press(&ui, Key::Escape);
    assert_eq!(rows(&ui), ["b", "a"]);
    open_settings(&ui, "Tasks");
    click(&one(&ui, "Hide done tasks"));
    click(&one(&ui, "Top"));
    press(&ui, Key::Escape);
    assert_eq!(rows(&ui), ["b"]);
    press_with(&ui, Key::Control, 'n');
    type_text(&ui, "c");
    press(&ui, Key::Return);
    assert_eq!(rows(&ui), ["c", "b"]);
}

#[test]
fn reset_restores_defaults_but_keeps_tasks() {
    testing::init_no_event_loop();
    let run = RunValue::new("reset");
    let dir = tempfile::tempdir().unwrap();
    let window = Some(store::WindowPlace {
        x: 40,
        y: 40,
        width: 901,
        height: 701,
        maximized: false,
    });
    let settings = Settings {
        accent: Accent::Pink,
        hide_done: true,
        autostart: true,
        window,
        ..english()
    };
    seed(dir.path(), settings.clone(), &["one", "two"]);
    let ui = build_with(dir.path(), Some(&run.0)).unwrap();
    ui.window().show().unwrap();
    open_settings(&ui, "About");
    click(&button(&ui, "Reset settings"));
    assert!(shown(&ui, "Reset all settings?"));
    click(&button(&ui, "Cancel"));
    assert!(autostart::get(&run.0).is_some());
    click(&button(&ui, "Reset settings"));
    click(&button(&ui, "Reset"));
    assert!(!shown(&ui, "Reset all settings?"));
    assert_eq!(autostart::get(&run.0), None);
    drop(ui);
    let expected = Settings {
        window,
        ..Settings::default()
    };
    assert_eq!(stored(dir.path()), expected);
    assert_eq!(titles(dir.path()), ["one", "two"]);
}

#[test]
fn wipe_needs_confirmation() {
    let (dir, ui) = start(&["one", "two"]);
    let kinds = || -> Vec<_> {
        let backups = store::backups(dir.path());
        backups.into_iter().map(|b| (b.kind, b.tasks)).collect()
    };
    open_settings(&ui, "Data");
    click(&button(&ui, "Delete all tasks"));
    assert!(shown(&ui, DELETE_ALL));
    // The keyboard is on the safe choice.
    press(&ui, Key::Return);
    assert!(!shown(&ui, DELETE_ALL));
    click(&button(&ui, "Delete all tasks"));
    press(&ui, Key::Escape);
    assert!(!shown(&ui, DELETE_ALL));
    assert!(shown(&ui, "Back"), "Esc also left the settings");
    assert!(kinds().is_empty());
    press(&ui, Key::Escape);
    assert_eq!(rows(&ui), ["one", "two"]);

    open_settings(&ui, "Data");
    click(&button(&ui, "Delete all tasks"));
    click(&button(&ui, "Delete all"));
    assert!(shown(&ui, "2 tasks deleted"));
    assert_eq!(kinds(), [(store::BackupKind::BeforeWipe, 2)]);
    press(&ui, Key::Escape);
    assert!(rows(&ui).is_empty());
    wait(Duration::from_millis(6100));
    assert!(!shown(&ui, "2 tasks deleted"));
    assert!(saved(dir.path(), ui).is_empty());
}

#[test]
fn restore_backup_from_list() {
    testing::init_no_event_loop();
    let dir = tempfile::tempdir().unwrap();
    seed(dir.path(), english(), &["one", "two"]);
    {
        let store = Store::open(dir.path()).unwrap();
        store::daily_backup(&store, dir.path(), today() - 1.days()).unwrap();
        store.replace_all(&[]).unwrap();
        let now = ZonedDateTime::now().datetime();
        let mut app = AppState::open(store, now).unwrap();
        app.add("three", Timestamp::now()).unwrap();
        store::daily_backup(app.store(), dir.path(), today()).unwrap();
    }
    let ui = open(dir.path());
    open_settings(&ui, "Data");
    let day = |days: i32| locale::day_title(locale::pick(Some("en"), &[]), today() + days.days());
    let label = |days: i32| format!("Restore: {}", day(days));
    assert!(shown(&ui, &label(0)));
    click(&button(&ui, &label(-1)));
    assert!(shown(&ui, REPLACE));
    click(&button(&ui, "Cancel"));
    assert_eq!(rows(&ui), Vec::<String>::new(), "still in the settings");
    click(&button(&ui, &label(-1)));
    click(&button(&ui, "Replace"));
    assert!(shown(&ui, "2 tasks restored"));
    // What was there before is now in the list as well, and its question tells it apart.
    let backups = store::backups(dir.path());
    assert_eq!(backups[0].kind, store::BackupKind::BeforeImport);
    assert_eq!(backups[0].tasks, 1);
    let restore = labels(&ui, AccessibleRole::Button);
    let restore = restore
        .iter()
        .filter(|label| label.starts_with("Restore: "));
    let restore: Vec<_> = restore.collect();
    assert_eq!(restore.len(), 3);
    let asked = |name: &str| {
        click(&button(&ui, name));
        let texts = labels(&ui, AccessibleRole::Text);
        click(&button(&ui, "Cancel"));
        let start = "The backup from ";
        texts
            .into_iter()
            .find(|text| text.starts_with(start))
            .unwrap()
    };
    let time = locale::time_of_day(locale::pick(Some("en"), &[]), backups[0].time.unwrap());
    let before = format!("{} (Before replacing, {time})", day(0));
    assert!(asked(restore[0]).contains(&before), "{}", asked(restore[0]));
    let daily = format!("{} (Daily)", day(0));
    assert!(asked(restore[1]).contains(&daily), "{}", asked(restore[1]));
    press(&ui, Key::Escape);
    assert_eq!(rows(&ui), ["one", "two"]);
}

#[test]
fn an_empty_list_of_backups_says_so() {
    let (_dir, ui) = start(&[]);
    open_settings(&ui, "Data");
    assert!(shown(&ui, "There are no backups yet"));
}

#[test]
fn export_and_import_replace_everything_after_a_question() {
    let (dir, ui) = start(&["one"]);
    let file = dir.path().join("out.json");
    open_settings(&ui, "Data");
    ui.export_to(&file);
    assert!(shown(&ui, "1 task exported"));
    assert_eq!(store::check(&file), Ok(1));

    let (_other, path) = export_of(&["x", "y"]);
    ui.offer_import(&path);
    assert!(shown(&ui, REPLACE));
    assert!(shown(
        &ui,
        "my tasks.json has 2 tasks. They take the place of all your current tasks."
    ));
    press(&ui, Key::Escape);
    assert_eq!(store::backups(dir.path()).len(), 0);
    ui.offer_import(&path);
    click(&button(&ui, "Replace"));
    assert!(shown(&ui, "2 tasks imported"));
    press(&ui, Key::Escape);
    assert_eq!(rows(&ui), ["x", "y"]);
    assert_eq!(store::backups(dir.path())[0].tasks, 1);
}

#[test]
fn import_error_is_shown() {
    let (dir, ui) = start(&["one"]);
    open_settings(&ui, "Data");
    let file = dir.path().join("broken.json");
    let newer = r#"{"app":"YuList","schema":99,"tasks":[]}"#;
    for (content, message) in [
        ("{\"app\":\"YuList\"", NOT_READABLE),
        ("{}", NOT_READABLE),
        (newer, TOO_NEW),
    ] {
        std::fs::write(&file, content).unwrap();
        ui.offer_import(&file);
        assert!(!shown(&ui, REPLACE));
        assert!(shown(&ui, message), "{content}");
    }
    ui.offer_import(&dir.path().join("missing.json"));
    assert!(shown(
        &ui,
        "This file could not be opened. Nothing was changed."
    ));
    // It stays until it is closed.
    wait(Duration::from_millis(7000));
    click(&button(&ui, "Close"));
    press(&ui, Key::Escape);
    assert_eq!(rows(&ui), ["one"]);
    assert!(store::backups(dir.path()).is_empty());
}

#[test]
fn a_file_that_changes_after_the_question_is_checked_again() {
    let (_dir, ui) = start(&["one"]);
    open_settings(&ui, "Data");
    let (_other, path) = export_of(&["x"]);
    ui.offer_import(&path);
    std::fs::write(&path, "{}").unwrap();
    click(&button(&ui, "Replace"));
    assert!(shown(&ui, NOT_READABLE));
    press(&ui, Key::Escape);
    assert_eq!(rows(&ui), ["one"]);
}

#[test]
fn a_failed_export_is_reported() {
    let (dir, ui) = start(&["one"]);
    open_settings(&ui, "Data");
    ui.export_to(&dir.path().join("no such folder").join("out.json"));
    assert!(shown(&ui, "The file could not be written"));
}

#[test]
fn replacing_the_tasks_ends_undo_and_closes_the_open_task() {
    let (dir, ui) = start(&["one", "two"]);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Delete);
    press(&ui, Key::Return);
    one(&ui, "Note").set_accessible_value("typed text");
    open_settings(&ui, "Data");
    let (_other, path) = export_of(&["x"]);
    ui.offer_import(&path);
    click(&button(&ui, "Replace"));
    press(&ui, Key::Escape);
    assert!(!shown(&ui, "Note"), "the open task is gone");
    press_with(&ui, Key::Control, 'z');
    assert_eq!(rows(&ui), ["x"]);
    // The text went into the backup.
    let backup = store::backups(dir.path()).remove(0).path;
    assert!(
        std::fs::read_to_string(backup)
            .unwrap()
            .contains("typed text")
    );
}

#[test]
fn typed_text_is_saved_before_the_settings_open() {
    let (dir, ui) = start(&["one"]);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Return);
    one(&ui, "Note").set_accessible_value("typed text");
    click(&one(&ui, "Settings"));
    assert!(shown(&ui, "Back"));
    let stored = |ui: Ui| -> Vec<Task> { saved(dir.path(), ui) };
    assert_eq!(stored(ui)[0].note, "typed text");
}

#[test]
fn a_title_that_is_too_long_keeps_the_settings_closed() {
    let (_dir, ui) = start(&["old"]);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Return);
    let ways: [&dyn Fn(); 2] = [&|| click(&one(&ui, "Settings")), &|| {
        press_with(&ui, Key::Control, ',')
    }];
    for open in ways {
        one(&ui, "Title").set_accessible_value("y".repeat(201));
        open();
        wait(Duration::from_millis(20));
        assert!(!shown(&ui, "Back"));
        assert!(shown(&ui, "Titles can have at most 200 characters"));
        press_with(&ui, Key::Control, Key::End);
        press(&ui, Key::Backspace);
        assert_eq!(field(&ui, "Title").len(), 200, "no focus in the title");
    }
}

#[test]
fn autostart_is_written_updated_and_removed() {
    testing::init_no_event_loop();
    let run = RunValue::new("autostart");
    let dir = tempfile::tempdir().unwrap();
    seed(dir.path(), english(), &[]);
    let this = format!("\"{}\"", std::env::current_exe().unwrap().display());
    let open = |run: Option<&str>| {
        let ui = build_with(dir.path(), run).unwrap();
        ui.window().show().unwrap();
        ui
    };
    let ui = open(Some(&run.0));
    assert_eq!(autostart::get(&run.0), None, "off, so nothing is written");
    open_settings(&ui, "General");
    click(&one(&ui, "Open when Windows starts"));
    assert_eq!(autostart::get(&run.0), Some(this.clone()));
    drop(ui);

    // The app has moved since.
    let old = Path::new(r"C:\old\yulist.exe");
    autostart::set(&run.0, Some(old)).unwrap();
    drop(open(None));
    assert_ne!(autostart::get(&run.0), Some(this.clone()));
    let ui = open(Some(&run.0));
    assert_eq!(autostart::get(&run.0), Some(this));
    open_settings(&ui, "General");
    click(&one(&ui, "Open when Windows starts"));
    assert_eq!(autostart::get(&run.0), None);
    drop(ui);
    assert!(!stored(dir.path()).autostart);
}

#[test]
fn a_refused_autostart_turns_the_switch_back() {
    // Without a name for the Run value, as with --data, it cannot be written.
    let (dir, ui) = start(&[]);
    open_settings(&ui, "General");
    click(&one(&ui, "Open when Windows starts"));
    assert!(!is_on(&ui, "Open when Windows starts"));
    assert!(shown(&ui, REFUSED));
    // The next change that works takes the message away.
    click(&one(&ui, "Keep on top of other windows"));
    assert!(!shown(&ui, REFUSED));
    drop(ui);
    let settings = stored(dir.path());
    assert!(!settings.autostart);
    assert!(settings.always_on_top);
}

/// Opens the settings and walks to a section, then `controls` further, with Tab only.
fn walk(ui: &Ui, section: usize, controls: usize) {
    press(ui, Key::Escape);
    press_with(ui, Key::Control, ',');
    wait(Duration::from_millis(20));
    // Back comes first, then the sections.
    for _ in 0..section + 2 {
        press(ui, Key::Tab);
    }
    press(ui, Key::Return);
    wait(Duration::from_millis(20));
    for _ in 0..5 - section + controls {
        press(ui, Key::Tab);
    }
}

#[test]
fn settings_reachable_by_keyboard() {
    let (_dir, ui) = start(&["first"]);
    set_width(&ui, 720.);
    assert!(!shown(&ui, "Back"));
    walk(&ui, 0, 1);
    assert_eq!(value(&ui, "Language"), "English");
    press(&ui, Key::DownArrow);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Return);
    assert_eq!(value(&ui, "Bahasa"), "Bahasa Indonesia");
    press(&ui, Key::Return);
    press(&ui, Key::UpArrow);
    press(&ui, Key::Space);
    assert_eq!(value(&ui, "Language"), "English");

    press(&ui, Key::Tab);
    press(&ui, Key::Return);
    press(&ui, Key::Escape);
    assert!(shown(&ui, "Back"), "Esc closed more than the list");
    press(&ui, Key::Return);
    press(&ui, Key::End);
    press(&ui, Key::Return);
    assert_eq!(value(&ui, "First day of the week"), "Saturday");
    press(&ui, Key::Tab);
    let midnight = value(&ui, "A new day starts at");
    press(&ui, Key::Space);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Space);
    assert_ne!(value(&ui, "A new day starts at"), midnight);
    press(&ui, Key::Tab);
    press(&ui, Key::Space);
    press(&ui, Key::End);
    press(&ui, Key::Space);
    assert_eq!(value(&ui, "YuList opens with"), "Month");
    press(&ui, Key::Tab);
    press(&ui, Key::Space);
    assert!(shown(&ui, REFUSED), "the switch was not reached");
    press(&ui, Key::Tab);
    press(&ui, Key::Return);
    assert!(is_on(&ui, "Keep on top of other windows"));

    walk(&ui, 1, 0);
    for (label, first, second) in [
        ("Theme", "Light", "Dark"),
        ("Colour", "Blue", "Green"),
        ("Text size", "Normal", "Large"),
        ("List density", "Comfortable", "Compact"),
        ("Animations", "Windows", "On"),
    ] {
        press(&ui, Key::Tab);
        assert_eq!(value(&ui, label), first);
        press(&ui, Key::RightArrow);
        assert_eq!(value(&ui, label), second);
        press(&ui, Key::End);
        press(&ui, Key::Home);
        press(&ui, Key::LeftArrow);
        press(&ui, Key::DownArrow);
    }

    walk(&ui, 2, 1);
    press(&ui, Key::RightArrow);
    assert_eq!(value(&ui, "New tasks go to the"), "Top");
    for label in ["Move done tasks to the bottom", "Hide done tasks"] {
        press(&ui, Key::Tab);
        press(&ui, Key::Space);
        assert!(is_on(&ui, label));
    }

    // Open folder, Export, Import, then this one. It gets the keyboard back after the question.
    walk(&ui, 3, 4);
    for _ in 0..2 {
        press(&ui, Key::Space);
        assert!(shown(&ui, DELETE_ALL));
        press(&ui, Key::Escape);
        wait(Duration::from_millis(20));
    }

    // Source code, Releases, then this one.
    walk(&ui, 5, 3);
    press(&ui, Key::Space);
    assert!(shown(&ui, "Reset all settings?"));
    press(&ui, Key::Escape);
    wait(Duration::from_millis(20));

    press(&ui, Key::Escape);
    assert!(!shown(&ui, "Back"));
    press(&ui, Key::DownArrow);
    press(&ui, Key::Delete);
    assert!(rows(&ui).is_empty());
}

#[test]
fn the_question_keeps_the_keyboard() {
    let (_dir, ui) = start(&["one"]);
    open_settings(&ui, "Data");
    let ask = || click(&button(&ui, "Delete all tasks"));
    ask();
    press_with(&ui, Key::Control, 'n');
    press_with(&ui, Key::Control, 'z');
    press(&ui, Key::DownArrow);
    // Round and round, forwards and backwards, and back on the safe choice.
    for _ in 0..4 {
        press(&ui, Key::Tab);
    }
    for _ in 0..2 {
        press_with(&ui, Key::Shift, Key::Backtab);
    }
    assert!(shown(&ui, DELETE_ALL));
    press(&ui, Key::Return);
    assert!(!shown(&ui, DELETE_ALL));
    assert_eq!(ui.window().global::<App>().get_total_count(), 1);
    ask();
    press(&ui, Key::Tab);
    press(&ui, Key::Return);
    assert!(shown(&ui, "1 task deleted"));
    // The shortcuts still work.
    press(&ui, Key::Escape);
    assert!(!shown(&ui, "Back"));
}

#[test]
fn the_app_can_be_closed_from_the_settings() {
    let (dir, ui) = start(&["one"]);
    open_settings(&ui, "Appearance");
    click(&one(&ui, "Orange"));
    send(&ui, WindowEvent::CloseRequested);
    assert!(!ui.window().window().is_visible());
    drop(ui);
    assert_eq!(stored(dir.path()).accent, Accent::Orange);
}

/// A Run value of the test's own, removed even when an assertion fails.
struct RunValue(String);

impl RunValue {
    fn new(test: &str) -> RunValue {
        RunValue(format!("YuList-test-{test}-{}", std::process::id()))
    }
}

impl Drop for RunValue {
    fn drop(&mut self) {
        let _ = autostart::set(&self.0, None);
    }
}

#[test]
fn narrowing_the_window_leaves_the_keyboard_in_the_settings() {
    let (_dir, ui) = start(&["one"]);
    set_width(&ui, 960.);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Return);
    open_settings(&ui, "Tasks");
    // Behind the settings, the open task now covers the list.
    set_width(&ui, 720.);
    wait(Duration::from_millis(20));
    press(&ui, Key::Escape);
    assert!(!shown(&ui, "Back"));
}

/// Tasks with a daily backup of each of the last days, and the settings on the oldest one.
fn on_the_oldest_backup(days: i32) -> (TempDir, Ui) {
    testing::init_no_event_loop();
    let dir = tempfile::tempdir().unwrap();
    seed(dir.path(), english(), &["one", "two"]);
    let store = Store::open(dir.path()).unwrap();
    for age in (1..=days).rev() {
        store::daily_backup(&store, dir.path(), today() - age.days()).unwrap();
    }
    drop(store);
    let ui = open(dir.path());
    // Open folder, Export and Import come before the list.
    walk(&ui, 3, 3 + days as usize);
    (dir, ui)
}

fn backups_shown(ui: &Ui) -> usize {
    let buttons = labels(ui, AccessibleRole::Button);
    buttons
        .iter()
        .filter(|label| label.starts_with("Restore: "))
        .count()
}

#[test]
fn a_backup_made_meanwhile_leaves_the_keyboard_where_it_is() {
    let (_dir, ui) = on_the_oldest_backup(1);
    ui.tick(ZonedDateTime::now().datetime());
    wait(Duration::from_millis(20));
    assert_eq!(backups_shown(&ui), 2);
    press(&ui, Key::Space);
    wait(Duration::from_millis(20));
    let english = locale::pick(Some("en"), &[]);
    let yesterday = locale::day_title(english, today() - 1.days());
    let texts = labels(&ui, AccessibleRole::Text);
    assert!(
        texts
            .iter()
            .any(|text| text.starts_with(&format!("The backup from {yesterday}"))),
        "{texts:?}"
    );
}

#[test]
fn a_backup_made_during_a_question_leaves_the_keyboard_in_the_question() {
    let (_dir, ui) = on_the_oldest_backup(1);
    press(&ui, Key::Space);
    wait(Duration::from_millis(20));
    ui.tick(ZonedDateTime::now().datetime());
    wait(Duration::from_millis(20));
    assert_eq!(backups_shown(&ui), 2);
    press(&ui, Key::Escape);
    wait(Duration::from_millis(20));
    assert!(!shown(&ui, REPLACE));
    // Back on the button that asked.
    press(&ui, Key::Space);
    wait(Duration::from_millis(20));
    assert!(shown(&ui, REPLACE));
}

#[test]
fn a_backup_that_goes_does_not_take_the_keyboard_along() {
    let (_dir, ui) = on_the_oldest_backup(7);
    ui.tick(ZonedDateTime::now().datetime());
    wait(Duration::from_millis(20));
    assert_eq!(backups_shown(&ui), 7);
    press(&ui, Key::Escape);
    assert!(!shown(&ui, "Back"));
}

#[test]
fn a_backup_that_goes_while_the_user_is_elsewhere_does_not_either() {
    let (_dir, ui) = on_the_oldest_backup(7);
    set_active(&ui, true);
    set_active(&ui, false);
    ui.tick(ZonedDateTime::now().datetime());
    wait(Duration::from_millis(20));
    assert_eq!(backups_shown(&ui), 7);
    set_active(&ui, true);
    press(&ui, Key::Escape);
    assert!(!shown(&ui, "Back"));
}

#[test]
fn a_message_that_leaves_by_itself_does_not_take_the_keyboard_along() {
    let (_dir, ui) = start(&["one"]);
    // Open folder, Export and Import come before it; there are no backups.
    walk(&ui, 3, 4);
    press(&ui, Key::Space);
    wait(Duration::from_millis(20));
    press(&ui, Key::Tab);
    press(&ui, Key::Return);
    wait(Duration::from_millis(20));
    assert!(shown(&ui, "1 task deleted"));
    press(&ui, Key::Tab);
    wait(Duration::from_millis(6100));
    assert!(!shown(&ui, "1 task deleted"));
    press(&ui, Key::Escape);
    assert!(!shown(&ui, "Back"));
}

#[test]
fn a_switch_that_windows_overrules_says_so() {
    const OFF: &str = "Windows has this switched off, under Settings > Apps > Startup.";
    testing::init_no_event_loop();
    let run = RunValue::new("approval");
    let approval = approval::Approval::new(&run.0);
    approval.switch(false);
    let dir = tempfile::tempdir().unwrap();
    seed(dir.path(), english(), &[]);
    let ui = build_with(dir.path(), Some(&run.0)).unwrap();
    ui.window().show().unwrap();
    open_settings(&ui, "General");
    assert!(!shown(&ui, OFF), "it is off here as well");
    click(&one(&ui, "Open when Windows starts"));
    assert!(is_on(&ui, "Open when Windows starts"));
    assert!(shown(&ui, OFF));
    // Switched on in Windows while the settings are open.
    approval.switch(true);
    ui.tick(ZonedDateTime::now().datetime());
    assert!(!shown(&ui, OFF));
    approval.switch(false);
    show_section(&ui, "Tasks");
    show_section(&ui, "General");
    assert!(shown(&ui, OFF));
    click(&one(&ui, "Open when Windows starts"));
    assert!(!shown(&ui, OFF));
}

#[test]
fn names_that_no_control_repeats_are_read_out() {
    let (_dir, ui) = start(&[]);
    open_settings(&ui, "Data");
    let texts = labels(&ui, AccessibleRole::Text);
    assert!(texts.iter().any(|text| text == "Data folder"), "{texts:?}");
    assert!(texts.iter().any(|text| text == "Backups"), "{texts:?}");
    assert!(!texts.iter().any(|text| text == "Delete all tasks"));
    show_section(&ui, "About");
    let texts = labels(&ui, AccessibleRole::Text);
    assert!(texts.iter().any(|text| text == "YuList"), "{texts:?}");
}

#[test]
fn a_new_start_of_the_day_keeps_the_chosen_day_and_the_open_task() {
    let (dir, ui) = start(&["today"]);
    set_width(&ui, 960.);
    for _ in 0..3 {
        press_with(&ui, Key::Alt, Key::RightArrow);
    }
    press_with(&ui, Key::Control, 'n');
    type_text(&ui, "later");
    press(&ui, Key::Return);
    press(&ui, Key::Escape);
    press(&ui, Key::Return);
    one(&ui, "Note").set_accessible_value("typed text");
    let app = ui.window().global::<App>();
    let day = app.get_title();

    open_settings(&ui, "General");
    let english = locale::pick(Some("en"), &[]);
    select(&ui, "A new day starts at", &locale::hour_of_day(english, 6));
    press(&ui, Key::Escape);
    assert_eq!(app.get_title(), day);
    assert_eq!(rows(&ui), ["later"]);
    assert_eq!(field(&ui, "Title"), "later");
    assert_eq!(field(&ui, "Note"), "typed text");
    // The task stays on its day, and the app goes on from there.
    press_with(&ui, Key::Alt, Key::LeftArrow);
    assert!(rows(&ui).is_empty());
    press_with(&ui, Key::Alt, Key::RightArrow);
    assert_eq!(rows(&ui), ["later"]);
    let tasks = saved(dir.path(), ui);
    let later = tasks.iter().find(|task| task.title == "later").unwrap();
    assert_eq!(later.note, "typed text");
    assert_eq!(stored(dir.path()).day_start_hour, 6);
}

#[test]
fn ctrl_1_opens_the_day_view() {
    let (_dir, ui) = start(&["one"]);
    open_settings(&ui, "Appearance");
    press_with(&ui, Key::Control, '1');
    wait(Duration::from_millis(20));
    assert!(!shown(&ui, "Back"));
    // The keyboard came along.
    press(&ui, Key::DownArrow);
    press(&ui, Key::Return);
    assert_eq!(field(&ui, "Title"), "one");

    // On the day view it changes nothing, not even the title being typed.
    type_text(&ui, " ");
    let typed = field(&ui, "Title");
    press_with(&ui, Key::Control, '1');
    assert_eq!(field(&ui, "Title"), typed);

    open_settings(&ui, "Shortcuts");
    assert_eq!(value(&ui, "Day view"), "Ctrl+1");
    open_settings(&ui, "Data");
    click(&button(&ui, "Delete all tasks"));
    press_with(&ui, Key::Control, '1');
    assert!(shown(&ui, DELETE_ALL), "the question comes first");
}

#[test]
fn ctrl_1_goes_to_a_title_that_cannot_be_saved() {
    let (_dir, ui) = start(&["old"]);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Return);
    one(&ui, "Title").set_accessible_value("y".repeat(201));
    // The app itself does not open the settings over such a title.
    ui.window().global::<App>().set_view(View::Settings);
    wait(Duration::from_millis(20));
    press_with(&ui, Key::Control, '1');
    wait(Duration::from_millis(20));
    assert!(shown(&ui, "Titles can have at most 200 characters"));
    press_with(&ui, Key::Control, Key::End);
    press(&ui, Key::Backspace);
    assert_eq!(field(&ui, "Title").len(), 200);
}

#[test]
fn a_new_file_knows_that_the_app_starts_with_windows() {
    testing::init_no_event_loop();
    let run = RunValue::new("recovery");
    autostart::set(&run.0, Some(Path::new(r"C:\old\yulist.exe"))).unwrap();
    let dir = tempfile::tempdir().unwrap();
    damage(dir.path());
    let ui = build_with(dir.path(), Some(&run.0)).unwrap();
    ui.window().show().unwrap();
    // The only button is "Start empty", in the language of Windows.
    click(&choices(&ui)[0]);
    let prefs = ui.window().global::<Prefs>();
    assert!(prefs.get_now().autostart);
    let this = format!("\"{}\"", std::env::current_exe().unwrap().display());
    assert_eq!(autostart::get(&run.0), Some(this));
    // So it can be switched off again.
    prefs.invoke_choose(Setting::Autostart, 0);
    assert_eq!(autostart::get(&run.0), None);
    drop(ui);
    let ui = build_with(dir.path(), Some(&run.0)).unwrap();
    assert!(!ui.window().global::<Prefs>().get_now().autostart);
}

/// Colours from 0 to 1, without their alpha.
type Rgb = [f32; 3];

fn over(top: slint::Color, below: Rgb) -> Rgb {
    let top = top.to_argb_f32();
    let mix = |new: f32, old: f32| new * top.alpha + old * (1.0 - top.alpha);
    [
        mix(top.red, below[0]),
        mix(top.green, below[1]),
        mix(top.blue, below[2]),
    ]
}

fn stops(brush: &slint::Brush) -> Vec<Rgb> {
    let slint::Brush::LinearGradient(gradient) = brush else {
        panic!("not a gradient: {brush:?}");
    };
    gradient
        .stops()
        .map(|stop| over(stop.color, [0.0; 3]))
        .collect()
}

/// The contrast of WCAG 2.
fn contrast(text: slint::Color, below: Rgb) -> f32 {
    let light = |colour: Rgb| {
        let linear = colour.map(|part| match part {
            part if part <= 0.040_45 => part / 12.92,
            part => ((part + 0.055) / 1.055).powf(2.4),
        });
        0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2]
    };
    let (one, other) = (light(over(text, below)), light(below));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

#[test]
fn every_colour_fills_the_window_and_stays_readable() {
    let (_dir, ui) = start(&[]);
    let theme = ui.window().global::<Theme>();
    let mut problems = Vec::new();
    for dark in [false, true] {
        theme.set_dark(dark);
        let mut seen = Vec::new();
        for accent in [
            AccentColor::Blue,
            AccentColor::Green,
            AccentColor::Purple,
            AccentColor::Orange,
            AccentColor::Pink,
            AccentColor::Gray,
        ] {
            theme.set_accent_color(accent);
            let look = (
                theme.get_glass_top(),
                stops(&theme.get_page()),
                stops(&theme.get_sky()),
            );
            assert!(
                !seen.contains(&look),
                "{accent:?} looks like another colour"
            );
            seen.push(look);

            let mut check = |what: &str, text: slint::Color, below: &[Rgb], least: f32| {
                let worst = below
                    .iter()
                    .map(|&b| contrast(text, b))
                    .fold(f32::MAX, f32::min);
                if worst < least {
                    problems.push(format!("{accent:?}, dark {dark}: {what} {worst:.2}"));
                }
            };
            let page = stops(&theme.get_page());
            let glass = stops(&theme.get_glass());
            let sky = stops(&theme.get_sky());
            let on = |colour: slint::Color, below: &[Rgb]| -> Vec<Rgb> {
                below.iter().map(|&b| over(colour, b)).collect()
            };
            let cards = on(theme.get_card(), &page);
            let today = on(theme.get_today(), &page);
            let floating = [over(theme.get_bg(), [0.0; 3])];
            for (name, below) in [
                ("page", page.clone()),
                ("card", cards.clone()),
                ("row under the pointer", on(theme.get_fill(), &cards)),
                ("today", today.clone()),
                ("glass", glass.clone()),
                ("notch", on(theme.get_field(), &glass[..1])),
                ("menu", floating.to_vec()),
                ("next tasks", on(theme.get_sky_card(), &sky[..3])),
                ("capsule", on(theme.get_fill(), &sky[sky.len() - 1..])),
            ] {
                check(&format!("text on {name}"), theme.get_text(), &below, 7.0);
                check(
                    &format!("quiet text on {name}"),
                    theme.get_muted(),
                    &below,
                    4.5,
                );
            }
            check("accent on page", theme.get_accent(), &page, 4.5);
            check("accent on today", theme.get_accent(), &today, 4.5);
            check(
                "text on accent",
                theme.get_on_accent(),
                &[over(theme.get_accent(), [0.0; 3])],
                4.5,
            );
            check(
                "open page",
                theme.get_active(),
                &on(theme.get_card_over(), &on(theme.get_fill(), &glass[..1])),
                4.5,
            );
            check("warning", theme.get_warning(), &[page, cards].concat(), 4.5);
            check(
                "name and date on the sky",
                theme.get_on_sky(),
                &sky[..2],
                4.5,
            );
        }
    }
    assert!(
        problems.is_empty(),
        "too hard to read:\n{}",
        problems.join("\n")
    );
}
