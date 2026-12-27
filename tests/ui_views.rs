//! The home page, the week and the month, used the way a person does.

#[allow(dead_code)]
mod drive;

use std::time::Duration;

use drive::*;
use i_slint_backend_testing::{self as testing, AccessibleRole, ElementHandle};
use jiff::civil::{Date, Weekday};
use jiff::{Timestamp, ToSpan, ZonedDateTime};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model};
use tempfile::TempDir;
use yulist::app::bridge::{App, Ui, View, build};
use yulist::app::{AppState, locale};
use yulist::domain::{Period, Task};
use yulist::store::{FirstDay, Page, Settings, Store, ThemeChoice};

fn day(offset: i64) -> Period {
    Period::Day(today() + offset.days())
}

fn week() -> Period {
    Period::week_containing(today(), Weekday::Monday)
}

fn month() -> Period {
    Period::month_containing(today())
}

fn title_of(date: Date) -> String {
    locale::day_title(locale::pick(Some("en"), &[]), date)
}

/// A day of this week other than today, and still in this month if that is possible.
fn other_day() -> Date {
    let Period::Week(monday) = week() else {
        unreachable!()
    };
    let mut days: Vec<Date> = (0..7).map(|n| monday + n.days()).collect();
    days.retain(|date| *date != today());
    days.sort_by_key(|date| date.month() != today().month());
    days[0]
}

fn start_on(page: Page, tasks: &[(&str, Period)]) -> (TempDir, Ui) {
    testing::init_no_event_loop();
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    store
        .save_settings(&Settings {
            first_page: page,
            ..english()
        })
        .unwrap();
    let mut state = AppState::open(store, ZonedDateTime::now().datetime()).unwrap();
    for (title, period) in tasks {
        state.add_to(title, *period, Timestamp::now()).unwrap();
    }
    drop(state);
    let ui = open(dir.path());
    ui.window()
        .window()
        .set_size(slint::LogicalSize::new(1120., 720.));
    (dir, ui)
}

/// Every stored task with its period.
fn periods(dir: &TempDir, ui: Ui) -> Vec<(String, Period)> {
    let mut tasks: Vec<_> = saved(dir.path(), ui)
        .into_iter()
        .map(|task| (task.title, task.period))
        .collect();
    tasks.sort_by(|a, b| a.0.cmp(&b.0));
    tasks
}

fn row(ui: &Ui, title: &str) -> ElementHandle {
    let mut rows = list_rows(ui);
    rows.retain(|row| row.accessible_label().is_some_and(|label| label == title));
    rows.remove(0)
}

fn middle(element: &ElementHandle) -> LogicalPosition {
    let (place, size) = (element.absolute_position(), element.size());
    LogicalPosition::new(place.x + size.width / 2., place.y + size.height / 2.)
}

fn drag(ui: &Ui, from: LogicalPosition, to: LogicalPosition) {
    let button = PointerEventButton::Left;
    send(ui, WindowEvent::PointerMoved { position: from });
    send(
        ui,
        WindowEvent::PointerPressed {
            position: from,
            button,
        },
    );
    for step in 1..=10 {
        let part = step as f32 / 10.;
        let position = LogicalPosition::new(
            from.x + (to.x - from.x) * part,
            from.y + (to.y - from.y) * part,
        );
        send(ui, WindowEvent::PointerMoved { position });
    }
    send(
        ui,
        WindowEvent::PointerReleased {
            position: to,
            button,
        },
    );
}

/// The card of a day in the week, or the cell of one in the month.
fn place_of(ui: &Ui, role: AccessibleRole, date: Date) -> ElementHandle {
    let label = title_of(date);
    let mut found = by_role(ui, role);
    found.retain(|element| {
        element
            .accessible_label()
            .is_some_and(|known| known == label)
    });
    // The sidebar has the days as well, further to the left.
    found.sort_by(|a, b| {
        let x = |element: &ElementHandle| element.absolute_position().x;
        x(a).total_cmp(&x(b))
    });
    found.pop().unwrap()
}

fn view(ui: &Ui) -> View {
    ui.window().global::<App>().get_view()
}

#[test]
fn home_shows_what_comes_next_and_how_far_everything_is() {
    let (dir, ui) = start_on(
        Page::Home,
        &[
            ("one", day(0)),
            ("two", day(0)),
            ("three", day(0)),
            ("four", day(0)),
            ("tomorrow", day(1)),
            ("target", week()),
        ],
    );
    assert!(shown(&ui, &title_of(today())));
    assert!(shown(&ui, "one") && shown(&ui, "three"));
    assert!(!shown(&ui, "four") && !shown(&ui, "tomorrow") && !shown(&ui, "target"));
    let figure = |ui: &Ui, label| {
        let mut found = all(ui, label);
        found.retain(|element| element.accessible_role() == Some(AccessibleRole::Button));
        String::from(found[0].accessible_description().unwrap())
    };
    assert_eq!(figure(&ui, "Today"), "0 of 4 done");
    assert_eq!(figure(&ui, "Week targets"), "0 of 1 done");
    assert_eq!(figure(&ui, "Month targets"), "No tasks");

    click(&by_role(&ui, AccessibleRole::Checkbox)[0]);
    assert_eq!(figure(&ui, "Today"), "1 of 4 done");
    assert!(!shown(&ui, "one") && shown(&ui, "four"));

    // A new task is for today.
    press_with(&ui, Key::Control, 'n');
    type_text(&ui, "five");
    press(&ui, Key::Return);
    assert_eq!(figure(&ui, "Today"), "1 of 5 done");

    // A task opens where it is.
    click(&one(&ui, "two"));
    assert_eq!(view(&ui), View::Day);
    assert_eq!(field(&ui, "Title"), "two");
    assert!(periods(&dir, ui).contains(&("five".into(), day(0))));
}

#[test]
fn the_pages_are_reached_by_keyboard_and_the_first_one_is_a_setting() {
    let (_dir, ui) = start_on(Page::Month, &[]);
    assert_eq!(view(&ui), View::Month);
    for (key, page) in [
        ('0', View::Home),
        ('1', View::Day),
        ('2', View::Week),
        ('3', View::Month),
    ] {
        press_with(&ui, Key::Control, key);
        assert_eq!(view(&ui), page);
    }
    // Back from the settings to the page they were opened from.
    press_with(&ui, Key::Control, ',');
    assert_eq!(view(&ui), View::Settings);
    press(&ui, Key::Escape);
    assert_eq!(view(&ui), View::Month);
}

#[test]
fn the_week_shows_its_days_and_its_targets() {
    let other = other_day();
    let (dir, ui) = start_on(
        Page::Week,
        &[
            ("now", day(0)),
            ("other", Period::Day(other)),
            ("target", week()),
            ("month", month()),
        ],
    );
    let mut shown_rows = rows(&ui);
    shown_rows.sort();
    // The target of the month can be ticked here too.
    assert_eq!(shown_rows, ["month", "now", "other", "target"]);
    assert_eq!(by_role(&ui, AccessibleRole::Groupbox).len(), 8);

    // Without another choice, a task is for the week as a whole.
    press_with(&ui, Key::Control, 'n');
    type_text(&ui, "whole");
    press(&ui, Key::Return);
    // The button of a day aims the field at that day.
    click(&one(&ui, &format!("Add task on {}", title_of(other))));
    type_text(&ui, "aimed");
    press(&ui, Key::Return);
    let stored = periods(&dir, ui);
    assert!(stored.contains(&("whole".into(), week())));
    assert!(stored.contains(&("aimed".into(), Period::Day(other))));
}

#[test]
fn a_target_is_dragged_onto_a_day_and_keeps_where_it_came_from() {
    let other = other_day();
    let (dir, ui) = start_on(Page::Week, &[("a", week()), ("b", week())]);
    let card = place_of(&ui, AccessibleRole::Groupbox, other);
    drag(&ui, middle(&row(&ui, "a")), middle(&card));
    let place = middle(&row(&ui, "a"));
    assert!(place.x > card.absolute_position().x);
    assert!(place.x < card.absolute_position().x + card.size().width);

    // Between the cards nothing happens.
    let gap = LogicalPosition::new(card.absolute_position().x - 5., middle(&card).y);
    drag(&ui, middle(&row(&ui, "b")), gap);

    press_with(&ui, Key::Control, 'z');
    drag(&ui, middle(&row(&ui, "a")), middle(&card));
    let tasks = saved(dir.path(), ui);
    let find = |title: &str| -> &Task { tasks.iter().find(|task| task.title == title).unwrap() };
    assert_eq!(find("a").period, Period::Day(other));
    assert_eq!(find("a").origin, Some(week()));
    assert_eq!(find("b").period, week());
    assert_eq!(find("b").origin, None);
}

#[test]
fn rows_are_reordered_within_a_card() {
    let (_dir, ui) = start_on(Page::Week, &[("a", week()), ("b", week()), ("c", week())]);
    let (from, to) = (middle(&row(&ui, "a")), middle(&row(&ui, "c")));
    drag(&ui, from, LogicalPosition::new(to.x, to.y + 8.));
    assert_eq!(rows(&ui), ["b", "c", "a"]);
}

#[test]
fn the_week_works_by_keyboard() {
    let Period::Week(monday) = week() else {
        unreachable!()
    };
    let sunday = Period::Day(monday + 6.days());
    let (dir, ui) = start_on(Page::Week, &[("target", week()), ("last", sunday)]);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Space);
    assert!(checked(&ui, "target"));
    // From the whole week to its last day, and no further than the first.
    press(&ui, Key::LeftArrow);
    press(&ui, Key::Space);
    assert!(checked(&ui, "last"));
    press(&ui, Key::Return);
    assert_eq!(field(&ui, "Title"), "last");
    press(&ui, Key::Escape);
    for _ in 0..9 {
        press(&ui, Key::LeftArrow);
    }
    press_with(&ui, Key::Control, 'n');
    type_text(&ui, "first");
    press(&ui, Key::Return);
    let stored = periods(&dir, ui);
    assert!(stored.contains(&("first".into(), Period::Day(monday))));
}

#[test]
fn moving_a_task_follows_it_to_its_new_card() {
    let (dir, ui) = start_on(Page::Week, &[("a", day(0)), ("b", week())]);
    click(&row(&ui, "a"));
    assert_eq!(field(&ui, "Title"), "a");
    click(&calendar_button(&ui, &title_of(today())));
    click(&one(&ui, "Whole week"));
    // The panel still shows it, and now says what it belongs to.
    assert_eq!(field(&ui, "Title"), "a");
    let app = ui.window().global::<App>();
    assert_eq!((app.get_cell(), app.get_current()), (7, 1));
    assert_eq!(app.get_detail_date(), app.get_title());
    assert_eq!(periods(&dir, ui)[0], ("a".into(), week()));
}

#[test]
fn a_task_is_moved_from_the_menu() {
    let (dir, ui) = start_on(Page::Day, &[("a", day(0)), ("b", day(0))]);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Menu);
    press(&ui, Key::DownArrow);
    press(&ui, Key::DownArrow);
    press(&ui, Key::Return);
    assert!(shown(&ui, "Whole month"));
    click(&one(&ui, "Whole month"));
    // It is still on the day, but among the targets.
    assert_eq!(rows(&ui), ["b", "a"]);
    // A coarser period is not something the task was a target of.
    let tasks = saved(dir.path(), ui);
    let moved = tasks.iter().find(|task| task.title == "a").unwrap();
    assert_eq!((moved.period, moved.origin), (month(), None));
}

#[test]
fn the_month_shows_targets_and_opens_days() {
    let (dir, ui) = start_on(Page::Month, &[("now", day(0)), ("target", month())]);
    assert_eq!(rows(&ui), ["target"]);
    let cell = place_of(&ui, AccessibleRole::Button, today());
    assert_eq!(cell.accessible_description().unwrap(), "0 of 1 done");

    press_with(&ui, Key::Control, 'n');
    type_text(&ui, "added");
    press(&ui, Key::Return);
    assert_eq!(rows(&ui), ["target", "added"]);

    drag(&ui, middle(&row(&ui, "target")), middle(&cell));
    assert_eq!(rows(&ui), ["added"]);
    let cell = place_of(&ui, AccessibleRole::Button, today());
    assert_eq!(cell.accessible_description().unwrap(), "0 of 2 done");
    click(&cell);
    assert_eq!(view(&ui), View::Day);
    assert_eq!(rows(&ui), ["now", "target", "added"]);
    let tasks = saved(dir.path(), ui);
    let target = tasks.iter().find(|task| task.title == "target").unwrap();
    assert_eq!((target.period, target.origin), (day(0), Some(month())));
}

#[test]
fn weeks_and_months_are_leafed_through() {
    let (_dir, ui) = start_on(Page::Week, &[("a", week()), ("b", month())]);
    let title = |ui: &Ui| ui.window().global::<App>().get_title();
    for (page, task, next) in [('2', "a", "Next week"), ('3', "b", "Next month")] {
        press_with(&ui, Key::Control, page);
        let now = title(&ui);
        assert!(
            !choices(&ui)
                .iter()
                .any(|b| b.accessible_label().unwrap() == "Today")
        );
        assert_eq!(rows(&ui)[0], task);
        press_with(&ui, Key::Alt, Key::LeftArrow);
        assert_ne!(title(&ui), now);
        assert!(!rows(&ui).iter().any(|row| row == task));
        press_with(&ui, Key::Alt, Key::RightArrow);
        assert_eq!(title(&ui), now);
        click(&one(&ui, next));
        assert_ne!(title(&ui), now);
        click(&one(&ui, "Today"));
        assert_eq!(title(&ui), now);
        assert_eq!(rows(&ui)[0], task);
    }
}

#[test]
fn a_new_day_moves_every_page_along() {
    let (_dir, ui) = start_on(Page::Home, &[("yesterday's", day(0)), ("next", day(1))]);
    assert!(shown(&ui, "yesterday's"));
    ui.tick(today().tomorrow().unwrap().at(0, 1, 0, 0));
    assert!(shown(&ui, &title_of(today() + 1.days())));
    assert!(shown(&ui, "next") && !shown(&ui, "yesterday's"));
    let english = locale::pick(Some("en"), &[]);
    let clock = locale::time_of_day(english, jiff::civil::time(0, 1, 0, 0));
    assert!(shown(&ui, &clock));
}

#[test]
fn text_that_is_too_long_keeps_its_page() {
    let (_dir, ui) = start_on(Page::Week, &[("a", week())]);
    click(&row(&ui, "a"));
    one(&ui, "Title").set_accessible_value("x".repeat(201));
    press_with(&ui, Key::Control, '3');
    assert_eq!(view(&ui), View::Week);
    assert_eq!(field(&ui, "Title"), "x".repeat(201));
    one(&ui, "Title").set_accessible_value("short");
    press_with(&ui, Key::Control, '3');
    assert_eq!(view(&ui), View::Month);
}

/// The other days of this week, first to last.
fn other_days() -> Vec<Date> {
    let Period::Week(monday) = week() else {
        unreachable!()
    };
    let days = (0..7).map(|n| monday + n.days());
    days.filter(|date| *date != today()).collect()
}

#[test]
fn another_card_is_used_while_a_task_is_open() {
    let days = other_days();
    let (near, far) = (Period::Day(days[1]), Period::Day(days[2]));
    let (dir, ui) = start_on(Page::Week, &[("open", near), ("other", far)]);
    let place = |ui: &Ui| {
        let row = row(ui, "other");
        // Right of the tick, where a wider card would have it.
        let corner = row.absolute_position();
        LogicalPosition::new(corner.x + 40., corner.y + row.size().height / 2.)
    };
    // Neither a still pointer nor one that trembles a little ticks or moves the task.
    for tremble in [0., 2.] {
        click(&row(&ui, "open"));
        assert_eq!(field(&ui, "Title"), "open");
        wait(Duration::from_secs(1));
        let position = place(&ui);
        let button = PointerEventButton::Left;
        send(&ui, WindowEvent::PointerMoved { position });
        send(&ui, WindowEvent::PointerPressed { position, button });
        let position = LogicalPosition::new(position.x + tremble, position.y);
        send(&ui, WindowEvent::PointerMoved { position });
        send(&ui, WindowEvent::PointerReleased { position, button });
        assert_eq!(field(&ui, "Title"), "other");
        assert!(!checked(&ui, "other"));
        wait(Duration::from_secs(1));
    }
    // An empty place of another card closes the panel.
    click(&place_of(&ui, AccessibleRole::Groupbox, days[3]));
    assert!(!shown(&ui, "Delete task"));
    assert!(periods(&dir, ui).contains(&("other".into(), far)));
}

#[test]
fn the_second_click_of_a_double_click_does_not_reach_another_task() {
    let days = other_days();
    let tasks: Vec<_> = (0..6)
        .map(|n| (["a", "b", "c", "d", "e", "f"][n], Period::Day(days[n])))
        .collect();
    let (_dir, ui) = start_on(Page::Week, &tasks);
    let at = middle(&row(&ui, "b"));
    let button = PointerEventButton::Left;
    for _ in 0..2 {
        send(&ui, WindowEvent::PointerMoved { position: at });
        send(
            &ui,
            WindowEvent::PointerPressed {
                position: at,
                button,
            },
        );
        send(
            &ui,
            WindowEvent::PointerReleased {
                position: at,
                button,
            },
        );
    }
    assert_eq!(field(&ui, "Title"), "b");
    assert!(tasks.iter().all(|(title, _)| !checked(&ui, title)));
}

#[test]
fn the_keyboard_works_after_a_target_was_opened() {
    let (_dir, ui) = start_on(Page::Month, &[("target", month())]);
    click(&row(&ui, "target"));
    assert_eq!(field(&ui, "Title"), "target");
    press(&ui, Key::Escape);
    assert!(!shown(&ui, "Delete task"));
    press(&ui, Key::Space);
    assert!(checked(&ui, "target"));
    // From the targets to the days, and into one of them.
    press(&ui, Key::LeftArrow);
    press(&ui, Key::RightArrow);
    press(&ui, Key::Return);
    assert_eq!(view(&ui), View::Day);
}

#[test]
fn hidden_tasks_are_not_announced_in_the_month() {
    testing::init_no_event_loop();
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let settings = Settings {
        first_page: Page::Month,
        hide_done: true,
        ..english()
    };
    store.save_settings(&settings).unwrap();
    let mut state = AppState::open(store, ZonedDateTime::now().datetime()).unwrap();
    for title in ["a", "b", "c", "d", "e"] {
        let id = state.add_to(title, day(0), Timestamp::now()).unwrap();
        if title != "a" {
            state.toggle(id, Timestamp::now()).unwrap();
        }
    }
    drop(state);
    let ui = open(dir.path());
    let app = ui.window().global::<App>();
    let cards = app.get_month();
    let card = cards.iter().find(|card| card.today).unwrap();
    assert_eq!((card.total, card.listed), (5, 1));
}

#[test]
fn undo_never_hides_the_open_task_behind_the_home_page() {
    let (_dir, ui) = start_on(Page::Home, &[("a", day(0)), ("b", day(0))]);
    click(&by_role(&ui, AccessibleRole::Checkbox)[0]);
    press_with(&ui, Key::Control, '1');
    click(&row(&ui, "b"));
    press_with(&ui, Key::Control, 'z');
    assert!(!checked(&ui, "a"));
    assert_eq!(view(&ui), View::Day);
    assert_eq!(field(&ui, "Title"), "b");
}

const PLUS: &str = "Add task with details";

fn form_is_open(ui: &Ui) -> bool {
    ui.window().global::<App>().get_draft_open()
}

/// The button of the form, not the one of a card with a longer name.
fn form_button(ui: &Ui, label: &str) -> ElementHandle {
    let mut buttons = by_role(ui, AccessibleRole::Button);
    buttons.retain(|b| b.accessible_label().is_some_and(|l| l == label));
    buttons.remove(0)
}

fn chosen(ui: &Ui, chip: &str) -> bool {
    let chips = by_role(ui, AccessibleRole::RadioButton);
    let mut chips = chips
        .iter()
        .filter(|c| c.accessible_label().is_some_and(|l| l == chip));
    chips.next().unwrap().accessible_checked() == Some(true)
}

fn choose_chip(ui: &Ui, chip: &str) {
    let mut chips = by_role(ui, AccessibleRole::RadioButton);
    chips.retain(|c| c.accessible_label().is_some_and(|l| l == chip));
    click(&chips[0]);
}

#[test]
fn the_plus_button_adds_a_task_with_everything_about_it() {
    let (dir, ui) = start_on(Page::Day, &[("old", day(0))]);
    click(&one(&ui, PLUS));
    assert!(form_is_open(&ui));
    assert!(chosen(&ui, "Today"));
    // The keyboard is in the title already, and clicking in the form leaves it there.
    type_text(&ui, "Pay rent");
    choose_chip(&ui, "Tomorrow");
    assert!(chosen(&ui, "Tomorrow") && !chosen(&ui, "Today"));
    click(&one(&ui, "Important"));
    click(&one(&ui, "Note"));
    type_text(&ui, "By bank transfer");
    press(&ui, Key::Return);
    type_text(&ui, "before noon");
    click(&form_button(&ui, "Add"));

    assert!(!form_is_open(&ui));
    // It is on another day, so the page does not show it but a message says where it is.
    assert_eq!(rows(&ui), ["old"]);
    let tomorrow = title_of(today() + 1.day());
    assert!(shown(&ui, &format!("Added to {tomorrow}")));
    // The next task can be typed at once, and nothing of the last one is left.
    type_text(&ui, "quick");
    press(&ui, Key::Return);
    assert_eq!(rows(&ui), ["old", "quick"]);

    let tasks = saved(dir.path(), ui);
    let task = tasks.iter().find(|task| task.title == "Pay rent").unwrap();
    assert_eq!(task.period, day(1));
    assert_eq!(task.note, "By bank transfer\nbefore noon");
    assert!(task.important);
    let quick = tasks.iter().find(|task| task.title == "quick").unwrap();
    assert!(quick.period == day(0) && quick.note.is_empty() && !quick.important);
}

#[test]
fn undoing_a_task_for_another_day_stays_on_the_page() {
    let (dir, ui) = start_on(Page::Day, &[("old", day(0))]);
    click(&one(&ui, PLUS));
    type_text(&ui, "new");
    choose_chip(&ui, "Tomorrow");
    press(&ui, Key::Return);
    assert!(!form_is_open(&ui));
    click(&form_button(&ui, "Undo"));
    assert_eq!(view(&ui), View::Day);
    assert_eq!(rows(&ui), ["old"]);
    assert_eq!(periods(&dir, ui).len(), 1);
}

#[test]
fn the_form_starts_with_what_the_page_is_about() {
    let (_dir, ui) = start_on(Page::Month, &[]);
    press_with(&ui, Key::Control, '1');
    for (key, chip) in [
        ('0', "Today"),
        ('2', "This week"),
        ('3', "This month"),
        ('1', "Today"),
    ] {
        press_with(&ui, Key::Control, key);
        assert!(!form_is_open(&ui), "the form stayed open on another page");
        click(&one(&ui, PLUS));
        assert!(chosen(&ui, chip), "{chip} is not chosen");
    }
}

#[test]
fn the_form_works_by_keyboard() {
    let (dir, ui) = start_on(Page::Home, &[]);
    let open_form = || {
        send(
            &ui,
            WindowEvent::KeyPressed {
                text: Key::Shift.into(),
            },
        );
        press_with(&ui, Key::Control, 'N');
        send(
            &ui,
            WindowEvent::KeyReleased {
                text: Key::Shift.into(),
            },
        );
    };
    open_form();
    assert!(form_is_open(&ui));
    type_text(&ui, "one");
    press(&ui, Key::Return);
    assert!(!form_is_open(&ui));

    open_form();
    type_text(&ui, "two");
    // Past the four choices for the date, the date, and the switch.
    for _ in 0..7 {
        press(&ui, Key::Tab);
    }
    type_text(&ui, "note");
    assert_eq!(field(&ui, "Note"), "note");
    // Escape closes the form, but what was typed is there again.
    press(&ui, Key::Escape);
    assert!(!form_is_open(&ui));
    open_form();
    assert_eq!(field(&ui, "Note"), "note");
    assert_eq!(field(&ui, "Add task"), "two");
    press_with(&ui, Key::Control, Key::Return);
    assert!(!form_is_open(&ui));
    assert_eq!(view(&ui), View::Home);

    let tasks = saved(dir.path(), ui);
    let notes: Vec<_> = tasks.iter().map(|t| (&*t.title, &*t.note)).collect();
    assert_eq!(notes, [("one", ""), ("two", "note")]);
}

#[test]
fn cancelling_the_form_forgets_everything_in_it() {
    let (dir, ui) = start_on(Page::Day, &[]);
    click(&one(&ui, PLUS));
    type_text(&ui, "never");
    choose_chip(&ui, "Tomorrow");
    click(&one(&ui, "Important"));
    click(&one(&ui, "Note"));
    type_text(&ui, "mind");
    click(&form_button(&ui, "Cancel"));
    assert!(!form_is_open(&ui));
    assert_eq!(field(&ui, "Add task"), "");
    click(&one(&ui, PLUS));
    assert_eq!(field(&ui, "Note"), "");
    assert!(chosen(&ui, "Today"));
    assert!(!ui.window().global::<App>().get_draft_important());
    assert!(saved(dir.path(), ui).is_empty());
}

#[test]
fn the_form_says_what_is_wrong_with_a_title() {
    let (dir, ui) = start_on(Page::Day, &[]);
    click(&one(&ui, PLUS));
    click(&form_button(&ui, "Add"));
    assert!(form_is_open(&ui));
    assert!(shown(&ui, "A task needs a title"));
    ui.window()
        .global::<App>()
        .set_add_title("x".repeat(201).into());
    click(&form_button(&ui, "Add"));
    assert!(form_is_open(&ui));
    assert!(shown(&ui, "Titles can have at most 200 characters"));
    assert!(!shown(&ui, "A task needs a title"));
    assert!(saved(dir.path(), ui).is_empty());
}

#[test]
fn a_new_task_can_be_for_any_day_in_the_calendar() {
    let (dir, ui) = start_on(Page::Day, &[]);
    click(&one(&ui, PLUS));
    type_text(&ui, "later");
    click(&calendar_button(&ui, &title_of(today())));
    // Three weeks on; no button stands for that day.
    for _ in 0..3 {
        press(&ui, Key::DownArrow);
    }
    press(&ui, Key::Return);
    assert!(form_is_open(&ui));
    for chip in ["Today", "Tomorrow", "This week", "This month"] {
        assert!(!chosen(&ui, chip));
    }
    click(&form_button(&ui, "Add"));
    assert_eq!(periods(&dir, ui), [("later".to_owned(), day(21))]);
}

#[test]
fn a_click_beside_the_form_closes_it_and_reaches_nothing_else() {
    let (dir, ui) = start_on(Page::Day, &[("task", day(0))]);
    click(&one(&ui, PLUS));
    let place = row(&ui, "task").absolute_position();
    let position = LogicalPosition::new(place.x + 16., place.y + 20.);
    let button = PointerEventButton::Left;
    send(&ui, WindowEvent::PointerMoved { position });
    send(&ui, WindowEvent::PointerPressed { position, button });
    send(&ui, WindowEvent::PointerReleased { position, button });
    assert!(!form_is_open(&ui));
    assert!(!ui.window().global::<App>().get_detail_open());
    assert!(saved(dir.path(), ui)[0].done_at.is_none());
}

/// Presses a button of the form that is so many tab stops away, and types on.
fn type_after_button(tabs: usize) {
    let (_dir, ui) = start_on(Page::Day, &[("old", day(0))]);
    click(&one(&ui, PLUS));
    type_text(&ui, "first");
    for _ in 0..tabs {
        press(&ui, Key::Tab);
    }
    press(&ui, Key::Return);
    assert!(!form_is_open(&ui), "the button was not reached");
    wait(Duration::from_millis(50));
    type_text(&ui, "next");
    assert_eq!(field(&ui, "Add task"), "next");
}

#[test]
fn the_next_title_can_be_typed_after_cancelling_by_keyboard() {
    type_after_button(8);
}

#[test]
fn the_next_title_can_be_typed_after_adding_by_keyboard() {
    type_after_button(9);
}

/// The switch for a target that is ticked every day, in the form or the details.
fn daily_switch(ui: &Ui) -> Option<ElementHandle> {
    let mut found = by_role(ui, AccessibleRole::Switch);
    found.retain(|s| s.accessible_label().is_some_and(|l| l == "Every day"));
    found.pop()
}

#[test]
fn a_target_of_the_month_is_seen_and_ticked_on_the_day() {
    let (dir, ui) = start_on(Page::Day, &[("own", day(0)), ("push-ups", month())]);
    assert_eq!(rows(&ui), ["own", "push-ups"]);
    // It has no place of its own here, so it cannot be dragged.
    let grip = |title: &str| {
        let row = row(&ui, title);
        LogicalPosition::new(row.absolute_position().x + 12., middle(&row).y)
    };
    drag(&ui, grip("push-ups"), grip("own"));
    assert_eq!(rows(&ui), ["own", "push-ups"]);

    click(&row(&ui, "push-ups"));
    let switch = daily_switch(&ui).unwrap();
    assert_eq!(switch.accessible_checked(), Some(false));
    click(&switch);
    assert_eq!(daily_switch(&ui).unwrap().accessible_checked(), Some(true));
    assert!(!checked(&ui, "push-ups"));
    press(&ui, Key::Escape);
    press(&ui, Key::End);
    press(&ui, " ");
    assert!(checked(&ui, "push-ups"));
    let said = row(&ui, "push-ups").accessible_description().unwrap();
    assert!(said.contains("Ticked on 1 of"), "{said}");
    // Tomorrow it waits again, and the plain task is not there.
    if (today() + 1.days()).month() == today().month() {
        press_with(&ui, Key::Alt, Key::RightArrow);
        assert_eq!(rows(&ui), ["push-ups"]);
        assert!(!checked(&ui, "push-ups"));
    }
    let tasks = saved(dir.path(), ui);
    let task = tasks.iter().find(|task| task.title == "push-ups").unwrap();
    assert_eq!((task.period, &task.ticks[..]), (month(), &[today()][..]));
}

#[test]
fn a_plain_task_cannot_be_daily() {
    let (_dir, ui) = start_on(Page::Day, &[("own", day(0))]);
    click(&row(&ui, "own"));
    assert!(daily_switch(&ui).is_none());
}

#[test]
fn a_daily_target_is_added_with_the_form_and_ticked_in_the_week() {
    let (dir, ui) = start_on(Page::Week, &[]);
    click(&one(&ui, PLUS));
    choose_chip(&ui, "Today");
    assert!(daily_switch(&ui).is_none());
    choose_chip(&ui, "This week");
    click(&daily_switch(&ui).unwrap());
    type_text(&ui, "push-ups");
    press_with(&ui, Key::Control, Key::Return);
    assert!(!form_is_open(&ui));
    // On each day, and where the target itself is.
    let app = ui.window().global::<App>();
    let week_list = app.get_week();
    assert!((0..8).all(|cell| week_list.row_data(cell).unwrap().tasks.row_count() == 1));

    let date = other_day();
    let card = place_of(&ui, AccessibleRole::Groupbox, date);
    let mut ticks = by_role(&ui, AccessibleRole::Checkbox);
    let (corner, size) = (card.absolute_position(), card.size());
    ticks.retain(|tick| {
        let place = middle(tick);
        (corner.x..corner.x + size.width).contains(&place.x)
            && (corner.y..corner.y + size.height).contains(&place.y)
    });
    click(&ticks[0]);
    let done: Vec<bool> = (0..7)
        .map(|cell| week_list.row_data(cell).unwrap().done == 1)
        .collect();
    assert_eq!(done.iter().filter(|done| **done).count(), 1);
    assert_eq!(saved(dir.path(), ui)[0].ticks, [date]);
}

#[test]
fn a_daily_target_is_not_dragged_onto_a_day() {
    let (dir, ui) = start_on(Page::Week, &[("push-ups", week())]);
    click(&row(&ui, "push-ups"));
    click(&daily_switch(&ui).unwrap());
    press(&ui, Key::Escape);
    let rows = list_rows(&ui);
    let target = place_of(&ui, AccessibleRole::Groupbox, other_day());
    drag(&ui, middle(rows.last().unwrap()), middle(&target));
    assert_eq!(periods(&dir, ui), [("push-ups".into(), week())]);
}

#[test]
fn home_has_a_chart_of_the_week() {
    let (_dir, ui) = start_on(Page::Home, &[("a", day(0)), ("b", day(0))]);
    let bar = || {
        let label = title_of(today());
        let mut found = by_role(&ui, AccessibleRole::Button);
        found.retain(|b| b.accessible_label().is_some_and(|l| l == label));
        // The sidebar has the day as well, further to the left.
        found.sort_by(|a, b| a.absolute_position().x.total_cmp(&b.absolute_position().x));
        found.pop().unwrap()
    };
    assert_eq!(bar().accessible_description().unwrap(), "0 of 2 done");
    let mut tick = by_role(&ui, AccessibleRole::Checkbox);
    click(&tick.remove(0));
    assert_eq!(bar().accessible_description().unwrap(), "1 of 2 done");
    click(&bar());
    assert_eq!(view(&ui), View::Day);
    assert_eq!(rows(&ui), ["a", "b"]);
}

#[test]
fn the_sidebar_closes_opens_and_stays_the_way_it_was_left() {
    let (dir, ui) = start_on(Page::Day, &[("own", day(0))]);
    let left = |ui: &Ui| row(ui, "own").absolute_position().x;
    let before = left(&ui);
    click(&one(&ui, "Hide the sidebar"));
    assert!(left(&ui) < before - 100.);
    assert!(all(&ui, "Settings").is_empty());
    // The days can still be leafed through, and shortcuts work.
    click(&one(&ui, "Next day"));
    assert!(rows(&ui).is_empty());
    press_with(&ui, Key::Control, "t");
    assert_eq!(rows(&ui), ["own"]);
    drop(ui);

    let ui = open(dir.path());
    assert!(all(&ui, "Hide the sidebar").is_empty());
    // The settings keep the list of their pages.
    press_with(&ui, Key::Control, ",");
    assert!(shown(&ui, "Appearance"));
    press(&ui, Key::Escape);
    press_with(&ui, Key::Control, "b");
    assert!(shown(&ui, "Hide the sidebar"));
    press_with(&ui, Key::Control, "b");
    click(&one(&ui, "Show the sidebar"));
    assert!(shown(&ui, "Hide the sidebar"));
}

/// The days of this month in the open calendar.
fn calendar_days(ui: &Ui) -> Vec<ElementHandle> {
    let first = today().first_of_month();
    let days = (0..today().days_in_month()).map(|day| first + day.days());
    let buttons = by_role(ui, AccessibleRole::Button);
    // The date of a task and the days in the sidebar have the same names, but are wider.
    days.map(|day| {
        let mut found = buttons.iter().filter(|button| {
            button
                .accessible_label()
                .is_some_and(|label| label == title_of(day))
                && button.size().width < 40.
        });
        found.next().expect("a day of the calendar").clone()
    })
    .collect()
}

fn marked(ui: &Ui) -> Vec<i8> {
    let days = (1i8..).zip(calendar_days(ui));
    days.filter(|(_, day)| day.accessible_item_selected() == Some(true))
        .map(|(number, _)| number)
        .collect()
}

/// Drags in the calendar that opened below `line`. Places in it are reported from its own corner.
fn drag_days(ui: &Ui, line: &ElementHandle, from: i8, to: i8) {
    let corner = line.absolute_position();
    let below = corner.y + line.size().height + 4.;
    let days = calendar_days(ui);
    let place = |day: i8| {
        let at = middle(&days[day as usize - 1]);
        LogicalPosition::new(corner.x + at.x, below + at.y)
    };
    drag(ui, place(from), place(to));
}

fn numbers(days: &[Date]) -> Vec<i8> {
    days.iter().map(|day| day.day()).collect()
}

#[test]
fn dates_are_dragged_in_the_calendar_of_a_new_task() {
    let (dir, ui) = start_on(Page::Month, &[]);
    click(&one(&ui, PLUS));
    type_text(&ui, "push-ups");
    let name = locale::month_title(locale::pick(Some("en"), &[]), today());
    let line = one(&ui, "Date");
    assert_eq!(line.accessible_value().unwrap(), name.as_str());
    click(&line);
    assert!(marked(&ui).is_empty());
    drag_days(&ui, &line, 1, 19);
    assert_eq!(marked(&ui), (1..=19).collect::<Vec<i8>>());
    // It stays open for others: a chosen one is taken out again, and another is added.
    click(&calendar_days(&ui)[4]);
    click(&calendar_days(&ui)[24]);
    let expected: Vec<i8> = (1..=19).filter(|n| *n != 5).chain([25]).collect();
    assert_eq!(marked(&ui), expected);
    click(&one(&ui, "Done"));
    assert!(!shown(&ui, "Done"));
    let value = one(&ui, "Date").accessible_value().unwrap();
    assert_eq!(value, format!("{name}: 1–4, 6–19, 25"));
    assert!(shown(&ui, "On the chosen dates"));
    press_with(&ui, Key::Control, Key::Return);
    assert!(!form_is_open(&ui));
    let task = saved(dir.path(), ui).remove(0);
    assert_eq!((task.period, task.daily), (month(), true));
    assert_eq!(numbers(&task.days), expected);
}

#[test]
fn a_task_of_one_day_can_be_dragged_over_several() {
    let (dir, ui) = start_on(Page::Day, &[("push-ups", day(0))]);
    click(&row(&ui, "push-ups"));
    let line = calendar_button(&ui, &title_of(today()));
    click(&line);
    assert_eq!(marked(&ui), [today().day()]);
    drag_days(&ui, &line, 3, 9);
    assert_eq!(marked(&ui), [3, 4, 5, 6, 7, 8, 9]);
    // Nothing is stored before the calendar is closed, and then it is one step to undo.
    press(&ui, Key::Return);
    assert!(!shown(&ui, "Done"));
    let value = one(&ui, "Date").accessible_value().unwrap();
    assert!(value.ends_with(": 3–9"), "{value}");
    press(&ui, Key::Escape);
    press_with(&ui, Key::Control, "z");
    let task = saved(dir.path(), ui).remove(0);
    assert_eq!((task.period, task.daily), (day(0), false));
}

#[test]
fn dates_of_a_target_are_chosen_by_keyboard_in_another_month() {
    let (dir, ui) = start_on(Page::Month, &[("push-ups", month())]);
    click(&row(&ui, "push-ups"));
    click(&one(&ui, "Date"));
    press(&ui, Key::PageDown);
    let next = today().saturating_add(1.month());
    // Towards the middle of the month, where there is room.
    let (arrow, end) = match next.day() > 15 {
        true => (Key::LeftArrow, next.day() - 3),
        false => (Key::RightArrow, next.day() + 3),
    };
    for _ in 0..3 {
        press_with(&ui, Key::Shift, arrow);
    }
    press(&ui, Key::Return);
    assert!(!shown(&ui, "Done"));
    let task = saved(dir.path(), ui).remove(0);
    assert_eq!(task.period, Period::month_containing(next));
    let chosen: Vec<i8> = (next.day().min(end)..=next.day().max(end)).collect();
    assert_eq!(numbers(&task.days), chosen);
}
