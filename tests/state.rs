use jiff::Timestamp;
use jiff::civil::{Date, DateTime, date};
use tempfile::TempDir;
use yulist::app::{ActionError, AppState};
use yulist::domain::{Period, TitleError};
use yulist::store::{FirstDay, NewTaskPosition, Page, Settings, Store};

const TODAY: Date = Date::constant(2027, 1, 10);

fn noon(day: Date) -> DateTime {
    day.at(12, 0, 0, 0)
}

fn stamp() -> Timestamp {
    "2027-01-10T12:00:00Z".parse().unwrap()
}

/// The folder is returned so it outlives the state.
fn open() -> (TempDir, AppState) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let app = AppState::open(store, noon(TODAY)).unwrap();
    (dir, app)
}

fn add(app: &mut AppState, title: &str) -> u64 {
    app.add(title, stamp()).unwrap()
}

fn titles(app: &AppState) -> Vec<String> {
    app.tasks().unwrap().into_iter().map(|t| t.title).collect()
}

fn set(app: &mut AppState, change: impl FnOnce(&mut Settings)) {
    let mut settings = app.settings().clone();
    change(&mut settings);
    app.update_settings(settings, noon(TODAY)).unwrap();
}

#[test]
fn clock_follows_today_only_when_viewing_today() {
    let (_dir, mut app) = open();
    let tomorrow = date(2027, 1, 11);
    assert!(!app.clock(TODAY.at(23, 59, 0, 0)));
    assert!(app.clock(noon(tomorrow)));
    assert_eq!((app.today(), app.selected()), (tomorrow, tomorrow));

    app.step(-3);
    assert!(app.clock(noon(date(2027, 1, 12))));
    assert_eq!(app.selected(), date(2027, 1, 8));
    assert_eq!(app.today(), date(2027, 1, 12));
}

#[test]
fn day_start_hour_moves_midnight() {
    let (_dir, mut app) = open();
    let next = date(2027, 1, 11);
    let mut settings = app.settings().clone();
    settings.day_start_hour = 4;
    app.update_settings(settings.clone(), next.at(2, 0, 0, 0))
        .unwrap();
    assert_eq!((app.today(), app.selected()), (TODAY, TODAY));
    assert!(!app.clock(next.at(3, 59, 0, 0)));
    assert!(app.clock(next.at(4, 0, 0, 0)));
    assert_eq!(app.today(), next);

    settings.day_start_hour = 6;
    app.update_settings(settings, next.at(4, 0, 0, 0)).unwrap();
    assert_eq!((app.today(), app.selected()), (TODAY, TODAY));
    assert_eq!(app.store().settings().unwrap().day_start_hour, 6);
}

#[test]
fn open_reads_the_stored_settings() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path()).unwrap();
    let settings = Settings {
        day_start_hour: 4,
        ..Settings::default()
    };
    store.save_settings(&settings).unwrap();
    let app = AppState::open(store, date(2027, 1, 11).at(2, 0, 0, 0)).unwrap();
    assert_eq!(app.settings(), &settings);
    assert_eq!((app.today(), app.selected()), (TODAY, TODAY));
}

#[test]
fn add_cleans_the_title_and_edit_does_too() {
    let (_dir, mut app) = open();
    let id = add(&mut app, "  beli \n galon ");
    assert_eq!(titles(&app), ["beli galon"]);
    app.edit(id, " cuci\tbaju ", "note", true).unwrap();
    let task = app.store().get(id).unwrap().unwrap();
    assert_eq!(task.title, "cuci baju");
    assert_eq!(task.note, "note");
    assert!(task.important);
    assert_eq!(task.period, Period::Day(TODAY));
    assert_eq!(task.created_at, stamp());
}

#[test]
fn bad_input_is_reported() {
    let (_dir, mut app) = open();
    let id = add(&mut app, "a");
    let long = "x".repeat(201);
    assert_eq!(
        app.add(&long, stamp()),
        Err(ActionError::Title(TitleError::TooLong))
    );
    assert_eq!(
        app.edit(id, " ", "", false),
        Err(ActionError::Title(TitleError::Empty))
    );
    assert_eq!(app.edit(99, "b", "", false), Err(ActionError::Missing));
    assert_eq!(app.toggle(99, stamp()), Err(ActionError::Missing));
    assert_eq!(app.delete(99), Err(ActionError::Missing));
    assert_eq!(app.reorder(99, 0), Err(ActionError::Missing));
    assert_eq!(titles(&app), ["a"]);
}

#[test]
fn undo_delete_restores_same_position() {
    let (_dir, mut app) = open();
    add(&mut app, "a");
    let b = add(&mut app, "b");
    add(&mut app, "c");
    app.delete(b).unwrap();
    assert_eq!(titles(&app), ["a", "c"]);
    assert_eq!(app.undo(), Ok(true));
    assert_eq!(titles(&app), ["a", "b", "c"]);
}

#[test]
fn undo_after_navigating_returns_to_task_day() {
    let (_dir, mut app) = open();
    let id = add(&mut app, "a");
    app.delete(id).unwrap();
    app.step(5);
    assert_eq!(app.undo(), Ok(true));
    assert_eq!(app.selected(), TODAY);
    assert_eq!(titles(&app), ["a"]);
}

#[test]
fn undo_covers_add_toggle_and_edit() {
    let (_dir, mut app) = open();
    let id = add(&mut app, "a");
    app.step(2);
    assert_eq!(app.undo(), Ok(true));
    assert_eq!(app.selected(), TODAY);
    assert!(titles(&app).is_empty());

    let id2 = add(&mut app, "b");
    assert_ne!(id, id2);
    app.toggle(id2, stamp()).unwrap();
    assert_eq!(app.progress(), Ok((1, 1)));
    app.step(1);
    assert_eq!(app.undo(), Ok(true));
    assert_eq!((app.selected(), app.progress()), (TODAY, Ok((0, 1))));

    let moved = date(2027, 1, 20);
    app.move_to(id2, Period::Day(moved)).unwrap();
    assert!(titles(&app).is_empty());
    app.select(moved);
    assert_eq!(titles(&app), ["b"]);
    assert_eq!(app.undo(), Ok(true));
    assert_eq!(app.selected(), TODAY);
    assert_eq!(titles(&app), ["b"]);
}

#[test]
fn toggle_twice_reopens_the_task() {
    let (_dir, mut app) = open();
    let id = add(&mut app, "a");
    app.toggle(id, stamp()).unwrap();
    assert_eq!(app.store().get(id).unwrap().unwrap().done_at, Some(stamp()));
    app.toggle(id, stamp()).unwrap();
    assert_eq!(app.store().get(id).unwrap().unwrap().done_at, None);
}

#[test]
fn undo_twice_is_noop() {
    let (_dir, mut app) = open();
    assert_eq!(app.undo(), Ok(false));
    add(&mut app, "a");
    add(&mut app, "b");
    assert_eq!(app.undo(), Ok(true));
    assert_eq!(app.undo(), Ok(false));
    assert_eq!(titles(&app), ["a"]);
}

#[test]
fn settings_change_keeps_undo() {
    let (_dir, mut app) = open();
    let id = add(&mut app, "a");
    app.delete(id).unwrap();
    set(&mut app, |s| s.hide_done = true);
    assert_eq!(app.undo(), Ok(true));
    assert_eq!(titles(&app), ["a"]);
}

#[test]
fn data_replaced_drops_undo() {
    let (_dir, mut app) = open();
    add(&mut app, "a");
    app.data_replaced();
    assert_eq!(app.undo(), Ok(false));
    assert_eq!(titles(&app), ["a"]);
}

#[test]
fn actions_without_effect_keep_undo() {
    let (_dir, mut app) = open();
    let a = add(&mut app, "a");
    let b = add(&mut app, "b");
    app.delete(b).unwrap();
    app.edit(a, " a ", "", false).unwrap();
    app.move_to(a, Period::Day(TODAY)).unwrap();
    app.reorder(a, 0).unwrap();
    app.reorder(a, 50).unwrap();
    assert_eq!(app.undo(), Ok(true));
    assert_eq!(titles(&app), ["a", "b"]);
}

#[test]
fn failed_add_keeps_undo() {
    let (_dir, mut app) = open();
    let id = add(&mut app, "a");
    app.delete(id).unwrap();
    assert_eq!(
        app.add("  ", stamp()),
        Err(ActionError::Title(TitleError::Empty))
    );
    assert_eq!(app.undo(), Ok(true));
    assert_eq!(titles(&app), ["a"]);
}

#[test]
fn reorder_many_times_keeps_order() {
    let (_dir, mut app) = open();
    let mut expected: Vec<String> = ["a", "b", "c", "d", "e"].map(String::from).into();
    for title in &expected {
        add(&mut app, title);
    }
    for _ in 0..200 {
        let last = app.tasks().unwrap().last().unwrap().id;
        let before = titles(&app);
        app.reorder(last, 1).unwrap();
        let moved = expected.pop().unwrap();
        expected.insert(1, moved);
        assert_eq!(titles(&app), expected);
        assert_ne!(before, expected);
    }
}

#[test]
fn one_undo_restores_a_renumbering_reorder() {
    let (_dir, mut app) = open();
    for title in ["a", "b", "c"] {
        add(&mut app, title);
    }
    // Halving the gap at index 1 runs out of room, so some move rewrites several tasks.
    let mut renumbered = false;
    for _ in 0..30 {
        let before = app.tasks().unwrap();
        let last = before.last().unwrap().id;
        app.reorder(last, 1).unwrap();
        let changed = app
            .tasks()
            .unwrap()
            .iter()
            .filter(|t| !before.contains(t))
            .count();
        if changed > 1 {
            assert_eq!(app.undo(), Ok(true));
            assert_eq!(app.tasks().unwrap(), before);
            renumbered = true;
            break;
        }
    }
    assert!(renumbered);
}

#[test]
fn reorder_with_hidden_and_grouped_done() {
    for (hide_done, done_to_bottom) in [(true, false), (false, true), (true, true)] {
        let (_dir, mut app) = open();
        let ids: Vec<u64> = ["a", "x", "b", "y", "c"]
            .iter()
            .map(|title| add(&mut app, title))
            .collect();
        app.toggle(ids[1], stamp()).unwrap();
        app.toggle(ids[3], stamp()).unwrap();
        set(&mut app, |s| {
            s.hide_done = hide_done;
            s.done_to_bottom = done_to_bottom;
        });
        let done: &[&str] = if hide_done { &[] } else { &["x", "y"] };
        let expect = |open: [&'static str; 3]| [&open[..], done].concat();

        app.reorder(ids[4], 0).unwrap();
        assert_eq!(titles(&app), expect(["c", "a", "b"]));
        app.reorder(ids[4], 1).unwrap();
        assert_eq!(titles(&app), expect(["a", "c", "b"]));
        app.reorder(ids[0], 2).unwrap();
        assert_eq!(titles(&app), expect(["c", "b", "a"]));
        // Past the end of the open group, the task stops at the group's end.
        app.reorder(ids[4], 4).unwrap();
        assert_eq!(titles(&app), expect(["b", "a", "c"]));
    }

    let (_dir, mut app) = open();
    let ids: Vec<u64> = ["x", "a", "y"]
        .iter()
        .map(|title| add(&mut app, title))
        .collect();
    app.toggle(ids[0], stamp()).unwrap();
    app.toggle(ids[2], stamp()).unwrap();
    set(&mut app, |s| s.done_to_bottom = true);
    app.reorder(ids[2], 0).unwrap();
    assert_eq!(titles(&app), ["a", "y", "x"]);
}

#[test]
fn new_task_position_top_and_bottom() {
    let (_dir, mut app) = open();
    add(&mut app, "a");
    add(&mut app, "b");
    let tomorrow = date(2027, 1, 11);
    app.select(tomorrow);
    let c = add(&mut app, "c");
    let d = add(&mut app, "d");
    app.select(TODAY);

    app.move_to(c, Period::Day(TODAY)).unwrap();
    assert_eq!(titles(&app), ["a", "b", "c"]);

    set(&mut app, |s| s.new_task_position = NewTaskPosition::Top);
    add(&mut app, "top");
    assert_eq!(titles(&app), ["top", "a", "b", "c"]);
    app.move_to(d, Period::Day(TODAY)).unwrap();
    assert_eq!(titles(&app), ["d", "top", "a", "b", "c"]);
}

#[test]
fn done_to_bottom_is_display_only() {
    let (_dir, mut app) = open();
    let a = add(&mut app, "a");
    add(&mut app, "b");
    app.toggle(a, stamp()).unwrap();
    set(&mut app, |s| s.done_to_bottom = true);
    assert_eq!(titles(&app), ["b", "a"]);
    set(&mut app, |s| s.done_to_bottom = false);
    assert_eq!(titles(&app), ["a", "b"]);
    set(&mut app, |s| s.hide_done = true);
    assert_eq!(titles(&app), ["b"]);
    assert_eq!(app.progress(), Ok((1, 2)));
}

#[test]
fn step_stops_at_date_limits() {
    let (_dir, mut app) = open();
    for (days, limit) in [
        (i64::MAX, Date::MAX),
        (i64::MIN, Date::MIN),
        (7_000_000, Date::MAX),
        (-7_000_000, Date::MIN),
    ] {
        app.select(TODAY);
        app.step(days);
        assert_eq!(app.selected(), limit);
    }
    app.step(-1);
    assert_eq!(app.selected(), Date::MIN);
    assert_eq!(app.tasks(), Ok(vec![]));
    add(&mut app, "edge");
    assert_eq!(titles(&app), ["edge"]);
}

#[test]
fn reopening_keeps_the_day_and_the_undo() {
    let (dir, mut app) = open();
    app.step(2);
    let id = add(&mut app, "kept");
    app.delete(id).unwrap();
    app.step(1);
    let day = app.selected();
    let again = || AppState::open(Store::open(dir.path())?, noon(TODAY));
    let mut app = app.reopen(again).unwrap();
    assert_eq!(app.selected(), day);
    assert_eq!(app.undo(), Ok(true));
    assert_eq!(titles(&app), ["kept"]);
}

const JANUARY: Period = Period::Month {
    year: 2027,
    month: 1,
};

/// A Sunday inside the week that starts on Monday the 4th.
const WEEK: Period = Period::Week(Date::constant(2027, 1, 4));

fn open_on(page: Page) -> (TempDir, AppState) {
    let (dir, mut app) = open();
    set(&mut app, |s| s.first_day = FirstDay::Monday);
    app.show(page);
    (dir, app)
}

fn stored(app: &AppState, id: u64) -> yulist::domain::Task {
    app.store().get(id).unwrap().unwrap()
}

#[test]
fn every_page_adds_to_the_period_it_shows() {
    for (page, period) in [
        (Page::Home, Period::Day(TODAY)),
        (Page::Day, Period::Day(TODAY)),
        (Page::Week, WEEK),
        (Page::Month, JANUARY),
    ] {
        let (_dir, mut app) = open_on(page);
        let id = add(&mut app, "a");
        assert_eq!(stored(&app, id).period, period);
        assert_eq!(titles(&app), ["a"]);
        assert_eq!(app.progress(), Ok((0, 1)));
        // What is written on it does not change where it is.
        app.edit(id, "b", "note", true).unwrap();
        assert_eq!(stored(&app, id).period, period);
    }
}

#[test]
fn a_page_steps_by_what_it_shows() {
    for (page, next) in [
        (Page::Day, date(2027, 1, 11)),
        (Page::Week, date(2027, 1, 17)),
        (Page::Month, date(2027, 2, 10)),
    ] {
        let (_dir, mut app) = open_on(page);
        assert!(app.is_current());
        app.step(1);
        assert_eq!((app.page(), app.selected()), (page, next));
        assert!(!app.is_current());
        app.step(-1);
        assert!(app.is_current());
    }
    // From the home page the arrows lead to the days beside today, and home is today again.
    let (_dir, mut app) = open_on(Page::Home);
    app.step(-1);
    assert_eq!((app.page(), app.selected()), (Page::Day, date(2027, 1, 9)));
    app.show(Page::Home);
    assert_eq!(app.selected(), TODAY);
}

#[test]
fn a_short_month_between_is_no_reason_to_leave_the_current_one() {
    let (_dir, mut app) = open_on(Page::Month);
    app.clock(noon(date(2027, 1, 31)));
    app.step(1);
    app.step(-1);
    assert_eq!(app.selected(), date(2027, 1, 28));
    assert!(app.is_current());
    assert!(app.clock(noon(date(2027, 2, 1))));
    assert!(app.is_current());
    assert_eq!(app.selected(), date(2027, 2, 1));
}

#[test]
fn a_target_taken_up_on_a_day_remembers_where_it_comes_from() {
    let (_dir, mut app) = open_on(Page::Month);
    let id = add(&mut app, "write chapter 3");
    let day = Period::Day(date(2027, 1, 12));
    let origin = |app: &AppState| stored(app, id).origin;

    app.move_to(id, WEEK).unwrap();
    assert_eq!(origin(&app), Some(JANUARY));
    app.move_to(id, day).unwrap();
    assert_eq!(origin(&app), Some(JANUARY));
    app.move_to(id, Period::Day(TODAY)).unwrap();
    assert_eq!(origin(&app), Some(JANUARY));
    // Moved, not copied.
    assert!(app.tasks_in(JANUARY).unwrap().is_empty());
    assert_eq!(app.store().all().unwrap().len(), 1);

    // As a target of a month it comes from nowhere.
    app.move_to(id, JANUARY).unwrap();
    assert_eq!(origin(&app), None);
    app.move_to(id, day).unwrap();
    let other = Period::Day(TODAY);
    app.move_to(id, WEEK).unwrap();
    app.move_to(id, other).unwrap();
    assert_eq!(origin(&app), Some(JANUARY));

    // A task of a day never was a target.
    let plain = app.add_to("plain", day, stamp()).unwrap();
    app.move_to(plain, other).unwrap();
    assert_eq!(stored(&app, plain).origin, None);
}

#[test]
fn undo_goes_back_to_where_the_change_can_be_seen() {
    let (_dir, mut app) = open_on(Page::Week);
    let id = app
        .add_to("a", Period::Day(date(2027, 1, 5)), stamp())
        .unwrap();
    // The week has that day on it, so there is no need to leave it.
    app.delete(id).unwrap();
    app.show(Page::Month);
    app.undo().unwrap();
    assert_eq!((app.page(), app.selected()), (Page::Week, TODAY));

    // The month does not have the tasks of a week on it.
    app.show(Page::Month);
    let id = app.add_to("b", WEEK, stamp()).unwrap();
    app.toggle(id, stamp()).unwrap();
    app.undo().unwrap();
    assert_eq!((app.page(), app.period()), (Page::Week, WEEK));

    // The targets of the month around the week are on it, those of another month are not.
    let id = app.add_to("c", JANUARY, stamp()).unwrap();
    app.delete(id).unwrap();
    app.undo().unwrap();
    assert_eq!((app.page(), app.period()), (Page::Week, WEEK));
    let march = Period::month_containing(date(2027, 3, 1));
    let id = app.add_to("d", march, stamp()).unwrap();
    app.delete(id).unwrap();
    app.undo().unwrap();
    assert_eq!((app.page(), app.period()), (Page::Month, march));
}

#[test]
fn tasks_are_ordered_within_their_own_period() {
    let (_dir, mut app) = open_on(Page::Week);
    let day = Period::Day(date(2027, 1, 5));
    let [_, _, c] = ["a", "b", "c"].map(|title| app.add_to(title, day, stamp()).unwrap());
    let shown = |app: &AppState| -> Vec<String> {
        let tasks = app.tasks_in(day).unwrap();
        tasks.into_iter().map(|task| task.title).collect()
    };
    app.shift(c, -1).unwrap();
    assert_eq!(shown(&app), ["a", "c", "b"]);
    app.shift(c, -5).unwrap();
    assert_eq!(shown(&app), ["c", "a", "b"]);
    app.reorder(c, 2).unwrap();
    assert_eq!(shown(&app), ["a", "b", "c"]);
    assert!(app.tasks().unwrap().is_empty());
}

#[test]
fn the_app_opens_with_the_chosen_page() {
    let (dir, mut app) = open();
    assert_eq!(app.page(), Page::Home);
    set(&mut app, |s| s.first_page = Page::Month);
    drop(app);
    let app = AppState::open(Store::open(dir.path()).unwrap(), noon(TODAY)).unwrap();
    assert_eq!((app.page(), app.period()), (Page::Month, JANUARY));
}

#[test]
fn undo_on_a_later_day_does_not_show_an_old_day_as_home() {
    let (_dir, mut app) = open_on(Page::Home);
    let id = add(&mut app, "a");
    app.toggle(id, stamp()).unwrap();
    assert!(app.clock(noon(date(2027, 1, 11))));
    assert_eq!(app.undo(), Ok(true));
    assert_eq!((app.page(), app.selected()), (Page::Day, TODAY));
}

/// Titles on a page with whether they are ticked, without the order they were ticked in.
fn items(app: &AppState, period: Period) -> Vec<(String, bool)> {
    let items = app.group(period).unwrap().items;
    items.into_iter().map(|i| (i.task.title, i.done)).collect()
}

fn figures(app: &AppState, period: Period) -> (usize, usize) {
    let group = app.group(period).unwrap();
    (group.done, group.total)
}

#[test]
fn targets_are_shown_and_ticked_on_the_days_of_their_period() {
    let (_dir, mut app) = open();
    let week = Period::week_containing(TODAY, app.first_day());
    let year = app.add_to("pay the fees", JANUARY, stamp()).unwrap();
    app.add_to("tidy up", week, stamp()).unwrap();
    add(&mut app, "own");
    let open = |title: &str| (title.to_owned(), false);
    // The own tasks come first, and the targets do not count among them.
    let today = Period::Day(TODAY);
    let all = [open("own"), open("tidy up"), open("pay the fees")];
    assert_eq!(items(&app, today), all);
    assert_eq!(figures(&app, today), (0, 1));
    assert_eq!(items(&app, week), [open("tidy up"), open("pay the fees")]);
    let february = Period::Day(date(2027, 2, 1));
    assert_eq!(items(&app, february), []);

    // Ticked on another day, it was done on that day, and is not shown on the others any more.
    let friday = date(2027, 1, 8);
    app.toggle_on(year, Some(friday), stamp()).unwrap();
    assert!(items(&app, Period::Day(friday)).contains(&("pay the fees".into(), true)));
    assert_eq!(items(&app, today), all[..2]);
    assert_eq!(items(&app, JANUARY), [("pay the fees".into(), true)]);
    app.undo().unwrap();
    assert_eq!(items(&app, today), all);
}

#[test]
fn a_daily_target_is_ticked_on_each_day_by_itself() {
    let (_dir, mut app) = open();
    // Otherwise Friday and Sunday may be in different weeks.
    set(&mut app, |s| s.first_day = FirstDay::Monday);
    let id = app.add_to("push-ups", JANUARY, stamp()).unwrap();
    app.set_daily(id, true).unwrap();
    let day = |n| Period::Day(date(2027, 1, n));
    app.toggle_on(id, Some(TODAY), stamp()).unwrap();
    app.toggle_on(id, Some(date(2027, 1, 8)), stamp()).unwrap();
    assert_eq!(items(&app, day(10)), [("push-ups".into(), true)]);
    assert_eq!(items(&app, day(9)), [("push-ups".into(), false)]);
    assert_eq!(
        (figures(&app, day(8)), figures(&app, day(9))),
        ((1, 1), (0, 1))
    );
    let kept = |app: &AppState| app.group(JANUARY).unwrap().items[0].kept;
    assert_eq!(kept(&app), Some((2, 31)));

    // In the week it is on the days and not among the targets of the week.
    let week = Period::week_containing(TODAY, app.first_day());
    assert_eq!(items(&app, week), []);
    let days = app.days_with_daily(&app.week_days()).unwrap();
    assert!(days.iter().all(|(_, group)| group.total == 1));
    assert_eq!(days.iter().filter(|(_, group)| group.done == 1).count(), 2);

    // The same tick again takes it away, and so does undo with what was last.
    app.toggle_on(id, Some(TODAY), stamp()).unwrap();
    assert_eq!(kept(&app), Some((1, 31)));
    app.undo().unwrap();
    assert_eq!(kept(&app), Some((2, 31)));
    // Taken up for one day, it is a task like any other.
    app.move_to(id, day(12)).unwrap();
    assert_eq!(items(&app, day(12)), [("push-ups".into(), false)]);
    assert_eq!(items(&app, day(10)), []);
}

#[test]
fn a_target_that_was_done_keeps_its_day_when_it_becomes_daily() {
    let (_dir, mut app) = open();
    let id = app.add_to("push-ups", JANUARY, stamp()).unwrap();
    app.toggle_on(id, Some(date(2027, 1, 6)), stamp()).unwrap();
    app.set_daily(id, true).unwrap();
    assert_eq!(stored(&app, id).ticks, [date(2027, 1, 6)]);
    assert_eq!(stored(&app, id).done_at, None);
    // A day has no daily targets of its own.
    let plain = add(&mut app, "own");
    app.set_daily(plain, true).unwrap();
    assert!(!stored(&app, plain).daily);
}

#[test]
fn hidden_and_sorted_targets_follow_the_settings() {
    let (_dir, mut app) = open();
    let done = app.add_to("a", JANUARY, stamp()).unwrap();
    app.add_to("b", JANUARY, stamp()).unwrap();
    app.toggle(done, stamp()).unwrap();
    set(&mut app, |s| s.done_to_bottom = true);
    let today = Period::Day(TODAY);
    assert_eq!(
        items(&app, today),
        [("b".into(), false), ("a".into(), true)]
    );
    set(&mut app, |s| s.hide_done = true);
    assert_eq!(items(&app, today), [("b".into(), false)]);
}

#[test]
fn a_daily_target_can_be_for_some_days_only() {
    let (_dir, mut app) = open();
    let id = app.add_to("push-ups", JANUARY, stamp()).unwrap();
    app.set_daily(id, true).unwrap();
    let day = |n| date(2027, 1, n);
    app.toggle_on(id, Some(day(5)), stamp()).unwrap();
    app.toggle_on(id, Some(day(6)), stamp()).unwrap();
    app.set_dates(id, JANUARY, (6..=9).map(day).collect(), true)
        .unwrap();
    let on = |app: &AppState, n| items(app, Period::Day(day(n))).len();
    assert_eq!([5, 6, 9, 10].map(|n| on(&app, n)), [0, 1, 1, 0]);
    // The tick of the 5th does not count, and is still there if that day comes back.
    let shown = |app: &AppState| app.group(JANUARY).unwrap().items.remove(0);
    assert_eq!(shown(&app).kept, Some((1, 4)));
    // Today, the 10th, is not one of its days, so the month ticks the last one.
    assert_eq!((shown(&app).day, shown(&app).done), (Some(day(9)), false));
    app.toggle(id, stamp()).unwrap();
    assert_eq!(stored(&app, id).ticks, [day(5), day(6), day(9)]);

    // All days, however they are chosen, are stored as such; no day at all makes no sense.
    app.set_dates(id, JANUARY, (1..=31).map(day).collect(), true)
        .unwrap();
    assert_eq!(stored(&app, id).days, []);
    assert_eq!(shown(&app).kept, Some((3, 31)));
    app.undo().unwrap();
    assert_eq!(shown(&app).kept, Some((2, 4)));
    // In another month there are no such days, so it is for all of them.
    let february = Period::month_containing(date(2027, 2, 1));
    app.move_to(id, february).unwrap();
    assert_eq!(items(&app, Period::Day(date(2027, 2, 1))).len(), 1);
}
