//! Drives the real window through the testing backend: keys, clicks and accessible elements.
//! Shared with the unit tests of the bridge, so everything of the app comes from the parent.

use std::path::Path;
use std::time::Duration;

use i_slint_backend_testing::{self as testing, AccessibleRole, ElementHandle, ElementQuery};
use jiff::civil::Date;
use jiff::{Timestamp, ZonedDateTime};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, SharedString};
use tempfile::TempDir;

use super::{AppState, FirstDay, Page, Settings, Store, Task, ThemeChoice, Ui, build};

pub fn english() -> Settings {
    Settings {
        language: Some("en".into()),
        first_day: FirstDay::Monday,
        first_page: Page::Day,
        theme: ThemeChoice::Light,
        ..Settings::default()
    }
}

pub fn today() -> Date {
    ZonedDateTime::now().date()
}

/// Creates the data the way an earlier run would have left it.
pub fn seed(dir: &Path, settings: Settings, titles: &[&str]) {
    let store = Store::open(dir).unwrap();
    store.save_settings(&settings).unwrap();
    let mut app = AppState::open(store, ZonedDateTime::now().datetime()).unwrap();
    for title in titles {
        app.add(title, Timestamp::now()).unwrap();
    }
}

pub fn open(dir: &Path) -> Ui {
    let ui = build(dir).unwrap();
    ui.window().show().unwrap();
    ui
}

pub fn start(titles: &[&str]) -> (TempDir, Ui) {
    testing::init_no_event_loop();
    let dir = tempfile::tempdir().unwrap();
    seed(dir.path(), english(), titles);
    let ui = open(dir.path());
    (dir, ui)
}

/// The buttons of the page, without those of the window.
pub fn choices(ui: &Ui) -> Vec<ElementHandle> {
    let mut buttons = by_role(ui, AccessibleRole::Button);
    let window = [
        "Minimize",
        "Maximize",
        "Close YuList",
        "Kecilkan",
        "Besarkan",
        "Tutup YuList",
    ];
    buttons.retain(|button| {
        let label = button.accessible_label().unwrap_or_default();
        !window.contains(&label.as_str())
    });
    buttons
}

/// The tasks of today. After a recovery the settings are new, and with them the first page.
pub fn day_rows(ui: &Ui) -> Vec<String> {
    press_with(ui, Key::Control, '1');
    rows(ui)
}

/// What is on disk once the app has let go of it.
pub fn saved(dir: &Path, ui: Ui) -> Vec<Task> {
    drop(ui);
    Store::open(dir).unwrap().all().unwrap()
}

pub fn send(ui: &Ui, event: WindowEvent) {
    ui.window().window().dispatch_event(event);
}

pub fn press(ui: &Ui, key: impl Into<SharedString>) {
    let text = key.into();
    send(ui, WindowEvent::KeyPressed { text: text.clone() });
    send(ui, WindowEvent::KeyReleased { text });
}

pub fn press_with(ui: &Ui, modifier: Key, key: impl Into<SharedString>) {
    let text: SharedString = modifier.into();
    send(ui, WindowEvent::KeyPressed { text: text.clone() });
    press(ui, key);
    send(ui, WindowEvent::KeyReleased { text });
}

pub fn type_text(ui: &Ui, text: &str) {
    for character in text.chars() {
        press(ui, character);
    }
}

pub fn wait(time: Duration) {
    testing::mock_elapsed_time(time);
}

/// The search passes an element again for every element the compiler merged into its parent.
pub fn distinct(found: impl IntoIterator<Item = ElementHandle>) -> Vec<ElementHandle> {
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

pub fn all(ui: &Ui, label: &str) -> Vec<ElementHandle> {
    distinct(ElementHandle::find_by_accessible_label(ui.window(), label))
}

pub fn shown(ui: &Ui, label: &str) -> bool {
    !all(ui, label).is_empty()
}

pub fn one(ui: &Ui, label: &str) -> ElementHandle {
    all(ui, label)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("nothing is labelled {label:?}"))
}

pub fn by_role(ui: &Ui, role: AccessibleRole) -> Vec<ElementHandle> {
    let query = ElementQuery::from_root(ui.window()).match_descendants();
    distinct(query.match_accessible_role(role).find_all())
}

pub fn labels(ui: &Ui, role: AccessibleRole) -> Vec<String> {
    by_role(ui, role)
        .iter()
        .filter_map(|element| element.accessible_label())
        .map(String::from)
        .collect()
}

pub fn rows(ui: &Ui) -> Vec<String> {
    labels(ui, AccessibleRole::ListItem)
}

pub fn checked(ui: &Ui, title: &str) -> bool {
    by_role(ui, AccessibleRole::Checkbox)
        .into_iter()
        .find(|check| check.accessible_label().is_some_and(|label| label == title))
        .and_then(|check| check.accessible_checked())
        .unwrap_or_else(|| panic!("no checkbox for {title:?}"))
}

pub fn field(ui: &Ui, label: &str) -> String {
    one(ui, label).accessible_value().unwrap().into()
}

/// The button in the details that shows the date and opens the calendar.
pub fn calendar_button(ui: &Ui, date: &str) -> ElementHandle {
    by_role(ui, AccessibleRole::Button)
        .into_iter()
        .find(|button| button.accessible_value().is_some_and(|value| value == date))
        .unwrap()
}

pub fn click(element: &ElementHandle) {
    element.mock_single_click(PointerEventButton::Left);
}

/// The user goes to another program, or comes back.
pub fn set_active(ui: &Ui, active: bool) {
    send(ui, WindowEvent::WindowActiveChanged(active));
    wait(Duration::from_millis(20));
}

/// 960 shows the list and the details side by side; 720 lets the details cover the list.
pub fn set_width(ui: &Ui, width: f32) {
    let size = slint::LogicalSize::new(width, 640.);
    ui.window().window().set_size(size);
}

/// A key that is held down: pressed once, then repeated by the system.
pub fn hold(ui: &Ui, key: impl Into<SharedString>) {
    let text = key.into();
    send(ui, WindowEvent::KeyPressed { text: text.clone() });
    for _ in 0..3 {
        send(ui, WindowEvent::KeyPressRepeated { text: text.clone() });
    }
    send(ui, WindowEvent::KeyReleased { text });
}

pub fn list_rows(ui: &Ui) -> Vec<ElementHandle> {
    by_role(ui, AccessibleRole::ListItem)
}

pub fn damage(dir: &Path) -> Vec<u8> {
    let bytes = b"not a database".to_vec();
    std::fs::write(dir.join("yulist.redb"), &bytes).unwrap();
    bytes
}
