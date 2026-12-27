//! Connects the window to the application state.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use jiff::civil::{Date, DateTime};
use jiff::{Timestamp, ZonedDateTime};
use slint::{
    CloseRequestResponse, ComponentHandle, Model, ModelRc, SharedString, Timer, TimerMode, VecModel,
};

use super::calendar::Calendar;
use super::locale::{self, Lang};
use super::{ActionError, AppState};
use crate::domain::{Period, TitleError};
use crate::platform::{system, window as platform_window};
use crate::store::{
    self, Accent, Backup, Density, Motion, Page, Settings, StoreError, TextSize, ThemeChoice,
    WindowPlace,
};

mod data;
mod detail;
#[cfg(test)]
mod disk_tests;
mod draft;
mod place;
mod settings;
mod show;
mod start;

slint::include_modules!();

const MESSAGE_TIME: Duration = Duration::from_secs(6);
const FIRST_TICK: Duration = Duration::from_secs(1);
const CLOCK_INTERVAL: Duration = Duration::from_secs(30);
const THEME_INTERVAL: Duration = Duration::from_secs(2);

#[derive(Debug)]
pub enum StartError {
    /// The window could not be created.
    Window(slint::PlatformError),
}

impl From<slint::PlatformError> for StartError {
    fn from(error: slint::PlatformError) -> Self {
        StartError::Window(error)
    }
}

/// The window has a type with the name `Cell`.
type Slot<T> = std::cell::Cell<T>;

/// The window and everything behind it.
pub struct Ui {
    window: MainWindow,
    bridge: Rc<Bridge>,
}

impl Ui {
    pub fn window(&self) -> &MainWindow {
        &self.window
    }

    /// What the clock does every half minute.
    pub fn tick(&self, now: DateTime) {
        self.bridge.tick(now);
    }

    /// Writes all tasks to the file the user chose.
    pub fn export_to(&self, path: &Path) {
        self.bridge.export_to(path);
    }

    /// Asks whether the tasks in the file should replace the current ones.
    pub fn offer_import(&self, path: &Path) {
        self.bridge.offer_import(path);
    }
}

/// `build_with` without a Run value: the app cannot be made to start with Windows.
pub fn build(dir: &Path) -> Result<Ui, StartError> {
    build_with(dir, None)
}

/// Creates the window for the data in `dir` without showing it or starting the clock.
/// `run_value` names the registry value that starts the app with Windows.
pub fn build_with(dir: &Path, run_value: Option<&str>) -> Result<Ui, StartError> {
    let window = MainWindow::new()?;
    let bridge = Rc::new(Bridge {
        window: window.as_weak(),
        dir: dir.to_owned(),
        run_value: run_value.map(str::to_owned),
        state: RefCell::new(None),
        lang: Slot::new(locale::pick(None, &[])),
        tasks: Rc::default(),
        week_tasks: Default::default(),
        week: Rc::default(),
        month: Rc::default(),
        days: Rc::default(),
        next: Rc::default(),
        shown: Slot::new(None),
        time: Slot::new(now()),
        calendar: RefCell::new(None),
        calendar_days: Rc::default(),
        calendar_task: RefCell::default(),
        draft: Slot::new(None),
        draft_days: RefCell::default(),
        message_timer: Timer::default(),
        theme_timer: Timer::default(),
        backups: RefCell::default(),
        backup_rows: Rc::default(),
        asked: RefCell::default(),
        picking: Slot::new(None),
        picked: Arc::default(),
        loaded: RefCell::default(),
        warned: RefCell::default(),
        offered: RefCell::default(),
        backup_failed: Slot::new(false),
        place: Slot::new(None),
    });
    bridge.connect(&window);
    bridge.open_store();
    bridge.restore_place(&window);
    Ok(Ui { window, bridge })
}

/// Runs the app until its window is closed.
pub fn run(dir: &Path, run_value: Option<&str>) {
    let result = build_with(dir, run_value).and_then(|ui| {
        // Soon, for those who only have a quick look, but not before the first frame.
        tick_after(Rc::downgrade(&ui.bridge), FIRST_TICK);
        ui.bridge.watch_theme();
        ui.window.show()?;
        // The native window is created by the event loop, before it runs what is posted to it.
        let dark = ui.window.global::<Theme>().get_dark();
        let _ = slint::invoke_from_event_loop(move || platform_window::dress(dark));
        Ok(slint::run_event_loop()?)
    });
    if let Err(StartError::Window(error)) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

fn now() -> DateTime {
    ZonedDateTime::now().datetime()
}

/// Goes on every half minute, and when the clock on the home page changes.
fn tick_after(bridge: Weak<Bridge>, time: Duration) {
    Timer::single_shot(time, move || {
        let Some(running) = bridge.upgrade() else {
            return;
        };
        running.tick(now());
        let left = 60_000
            - ZonedDateTime::now()
                .strftime("%S%3f")
                .to_string()
                .parse()
                .unwrap_or(0);
        // A little later: a timer may be early.
        let minute = Duration::from_millis(left + 20);
        tick_after(bridge, minute.min(CLOCK_INTERVAL));
    });
}

pub(crate) struct Bridge {
    window: slint::Weak<MainWindow>,
    dir: PathBuf,
    /// The registry value of "Open when Windows starts", if this run may touch it.
    run_value: Option<String>,
    /// `None` while there is a start problem.
    state: RefCell<Option<AppState>>,
    lang: Slot<&'static Lang>,
    /// The tasks of the day, or the targets of the week or month.
    tasks: Rc<VecModel<TaskRow>>,
    /// The tasks of the days of the week, and of the week as a whole.
    week_tasks: [Rc<VecModel<TaskRow>>; show::WHOLE_WEEK + 1],
    week: Rc<VecModel<Cell>>,
    month: Rc<VecModel<Cell>>,
    /// The week in the sidebar.
    days: Rc<VecModel<Cell>>,
    next: Rc<VecModel<TaskRow>>,
    /// What the lists hold now.
    shown: Slot<Option<Period>>,
    /// When the clock last ticked.
    time: Slot<DateTime>,
    calendar: RefCell<Option<Calendar>>,
    calendar_days: Rc<VecModel<CalendarDay>>,
    /// The id of the task it is open for, or nothing for the form of a new task.
    calendar_task: RefCell<SharedString>,
    /// When the task in that form is for.
    draft: Slot<Option<Period>>,
    /// The days of its period that it is for, as in `Task`.
    draft_days: RefCell<Vec<Date>>,
    message_timer: Timer,
    /// Runs only while the theme follows Windows.
    theme_timer: Timer,
    /// The backups in the order the settings list them, and their rows.
    backups: RefCell<Vec<Backup>>,
    backup_rows: Rc<VecModel<BackupRow>>,
    /// The file the open question is about.
    asked: RefCell<Option<PathBuf>>,
    /// What the open file dialog is for. Its answer comes from another thread.
    picking: Slot<Option<data::Purpose>>,
    picked: Arc<Mutex<Option<PathBuf>>>,
    /// The stored title and note as the panel last got them. Text that differs is unsaved.
    loaded: RefCell<Option<(SharedString, SharedString)>>,
    /// The unsaved title and note that already kept the window from closing.
    warned: RefCell<Option<(SharedString, SharedString)>>,
    /// The backup that the recovery screen offers.
    offered: RefCell<Option<PathBuf>>,
    /// A failing backup is reported once, not every half minute.
    backup_failed: Slot<bool>,
    /// Where the window was when it was last neither maximized nor minimized.
    place: Slot<Option<WindowPlace>>,
}

impl Bridge {
    /// Runs `f` with the window. There is none only while the app is shutting down.
    fn ui<R: Default>(&self, f: impl FnOnce(&MainWindow, App) -> R) -> R {
        self.window
            .upgrade()
            .map(|window| f(&window, window.global::<App>()))
            .unwrap_or_default()
    }

    /// Routes every callback here.
    fn connect(self: &Rc<Self>, window: &MainWindow) {
        let app = window.global::<App>();
        app.set_tasks(ModelRc::from(self.tasks.clone()));
        app.set_week(ModelRc::from(self.week.clone()));
        app.set_month(ModelRc::from(self.month.clone()));
        app.set_days(ModelRc::from(self.days.clone()));
        app.set_calendar_days(ModelRc::from(self.calendar_days.clone()));
        app.set_next(ModelRc::from(self.next.clone()));
        app.set_data_folder(self.dir.to_string_lossy().as_ref().into());
        app.on_font_for(|text| locale::font_for(&text).into());

        /// `on!(callback(arguments) => method)`: the closures must not keep the bridge alive.
        macro_rules! on {
            ($global:ident: $($connect:ident($($arg:ident),*) => $method:ident;)+) => {$(
                let weak = Rc::downgrade(self);
                $global.$connect(move |$($arg),*| {
                    weak.upgrade().map(|bridge| bridge.$method($($arg),*)).unwrap_or_default()
                });
            )+};
        }
        on! { app:
            on_show(view) => show;
            on_close_settings() => close_settings;
            on_minimize() => minimize;
            on_open_day(key) => open_day;
            on_step(by) => step;
            on_go_today() => go_today;
            on_add(title) => add;
            on_open_draft() => open_draft;
            on_draft_for(when) => draft_for;
            on_cancel_draft() => cancel_draft;
            on_add_draft() => add_draft;
            on_toggle(id, day) => toggle;
            on_toggle_daily(id) => toggle_daily;
            on_toggle_sidebar() => toggle_sidebar;
            on_toggle_important(id) => toggle_important;
            on_move(id, index) => reorder;
            on_move_by(id, rows) => move_by;
            on_move_to(id, key) => move_to;
            on_delete(id) => delete;
            on_undo() => undo;
            on_dismiss_notice() => dismiss_notice;
            on_open_detail(id) => open_detail;
            on_close_detail() => close_detail;
            on_check_title() => check_title;
            on_leave_field() => leave_field;
            on_show_calendar(id) => show_calendar;
            on_calendar_step_days(days) => calendar_step_days;
            on_calendar_step_months(months) => calendar_step_months;
            on_calendar_extend(days) => calendar_extend;
            on_calendar_drag(from, to) => calendar_drag;
            on_calendar_enter() => calendar_enter;
            on_pick_days(from, to) => pick_days;
            on_finish_calendar() => finish_calendar;
            on_toggle_draft_daily() => toggle_draft_daily;
            on_pick_week() => pick_week;
            on_pick_month() => pick_month;
            on_restore_backup() => restore_backup;
            on_start_empty() => start_empty;
            on_try_again() => open_store;
        }
        let prefs = window.global::<Prefs>();
        prefs.set_backups(ModelRc::from(self.backup_rows.clone()));
        prefs.set_version(env!("CARGO_PKG_VERSION").into());
        on! { prefs:
            on_show_section(section) => show_section;
            on_choose(setting, option) => choose;
            on_open(link) => open_link;
            on_export() => pick_export;
            on_import() => pick_import;
            on_file_picked() => file_picked;
            on_restore(index) => offer_restore;
            on_delete_all() => ask_delete_all;
            on_reset() => ask_reset;
            on_answer(yes) => answer;
        }
        let weak = Rc::downgrade(self);
        window.window().on_close_requested(move || {
            match weak.upgrade().is_none_or(|bridge| bridge.closing()) {
                true => CloseRequestResponse::HideWindow,
                false => CloseRequestResponse::KeepWindowShown,
            }
        });
    }

    // Settings and the clock

    /// Makes the window look and speak the way `settings` say. Can be called at any time.
    pub(crate) fn apply_settings(&self, settings: &Settings) {
        let lang = locale::pick(settings.language.as_deref(), &locale::windows_languages());
        self.lang.set(lang);
        self.ui(|window, app| {
            let theme = window.global::<Theme>();
            theme.set_accent_color(match settings.accent {
                Accent::Green => AccentColor::Green,
                Accent::Blue => AccentColor::Blue,
                Accent::Purple => AccentColor::Purple,
                Accent::Orange => AccentColor::Orange,
                Accent::Pink => AccentColor::Pink,
                Accent::Gray => AccentColor::Gray,
            });
            theme.set_scale(match settings.text_size {
                TextSize::Small => 0.9,
                TextSize::Normal => 1.0,
                TextSize::Large => 1.15,
            });
            theme.set_compact(settings.density == Density::Compact);
            theme.set_animated(match settings.motion {
                Motion::System => system::animations_enabled(),
                Motion::On => true,
                Motion::Off => false,
            });
            app.set_always_on_top(settings.always_on_top);
            app.set_sidebar_closed(settings.sidebar_closed);
            app.set_ui_font(locale::ui_font(lang).into());
            // Every language in LANGS has a catalogue, which a test checks.
            let _ = slint::select_bundled_translation(lang.code);
        });
        self.set_dark(match settings.theme {
            ThemeChoice::System => system::dark_mode(),
            ThemeChoice::Light => false,
            ThemeChoice::Dark => true,
        });
        // Neither does anything before `watch_theme`.
        match settings.theme {
            ThemeChoice::System => self.theme_timer.restart(),
            ThemeChoice::Light | ThemeChoice::Dark => self.theme_timer.stop(),
        }
        self.show_choices(settings);
        self.show_clock();
        self.refresh();
    }

    fn set_dark(&self, dark: bool) {
        self.ui(|window, _| window.global::<Theme>().set_dark(dark));
        platform_window::dress(dark);
    }

    /// From now on a theme that follows Windows changes along with it.
    fn watch_theme(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        self.theme_timer
            .start(TimerMode::Repeated, THEME_INTERVAL, move || {
                if let Some(bridge) = weak.upgrade() {
                    bridge.follow_windows_theme();
                }
            });
        let state = self.state.borrow();
        let theme = state.as_ref().map(|state| state.settings().theme);
        if theme.is_some_and(|theme| theme != ThemeChoice::System) {
            self.theme_timer.stop();
        }
    }

    fn follow_windows_theme(&self) {
        let dark = system::dark_mode();
        if self.ui(|window, _| window.global::<Theme>().get_dark()) != dark {
            self.set_dark(dark);
        }
    }

    fn tick(&self, now: DateTime) {
        self.time.set(now);
        self.show_clock();
        // Before the backup, which then has the note as well.
        self.save_note();
        let Some((rolled, backup)) = self.state.borrow_mut().as_mut().map(|state| {
            let rolled = state.clock(now);
            let backup = store::daily_backup(state.store(), &self.dir, state.today());
            (rolled, backup)
        }) else {
            return;
        };
        if rolled {
            self.refresh();
            self.show_draft();
        }
        let failed_before = self.backup_failed.replace(backup.is_err());
        if backup.is_err() && !failed_before {
            self.show_notice(Notice::BackupFailed);
        }
        if backup == Ok(true) {
            self.list_backups();
        }
        self.check_autostart();
        self.remember_place();
    }

    // The day

    fn show(&self, view: View) {
        let Some(page) = show::page_of(view) else {
            self.open_settings();
            return;
        };
        let shown = self.state.borrow().as_ref().map(AppState::page);
        // Back from the settings, an open task is still open.
        if shown == Some(page) {
            self.close_settings();
            return;
        }
        if !self.close_detail() {
            self.show_page_view();
            return;
        }
        self.ui(|_, app| app.set_view(view));
        self.change(|state| state.show(page));
    }

    /// Text that cannot be saved is no reason to stay in the settings: this is where it is.
    fn close_settings(&self) {
        self.leave_detail();
        self.show_page_view();
    }

    fn minimize(&self) {
        platform_window::minimize();
    }

    fn show_page_view(&self) {
        let page = self.state.borrow().as_ref().map(AppState::page);
        if let Some(page) = page {
            self.ui(|_, app| app.set_view(show::view_of(page)));
        }
    }

    fn open_day(&self, key: SharedString) {
        if let Some(Period::Day(date)) = show::period_of(&key) {
            self.change(|state| {
                state.show(Page::Day);
                state.select(date);
            });
        }
    }

    fn step(&self, by: i32) {
        self.change(|state| state.step(by.into()));
    }

    fn go_today(&self) {
        self.change(|state| state.select(state.today()));
    }

    /// Shows something else, unless the open task has text that cannot be saved.
    fn change(&self, change: impl FnOnce(&mut AppState)) {
        if !self.close_detail() {
            return;
        }
        if let Some(state) = self.state.borrow_mut().as_mut() {
            change(state);
        }
        self.refresh();
    }

    /// Returns the row of the new task, or -1 if it was not added.
    fn add(&self, title: SharedString) -> i32 {
        if title.trim().is_empty() {
            return -1;
        }
        let Some(period) = self.page_target() else {
            return -1;
        };
        match self.act(|state| state.add_to(&title, period, Timestamp::now())) {
            Some(Ok(id)) => self.mark_new(id).unwrap_or(0),
            Some(Err(ActionError::Title(error))) => {
                self.ui(|_, app| app.set_add_issue(issue(&error)));
                -1
            }
            _ => -1,
        }
    }

    /// Where a new task goes: what the page is about, or in the week the chosen card.
    fn page_target(&self) -> Option<Period> {
        let state = self.state.borrow();
        let state = state.as_ref()?;
        let chosen = usize::try_from(self.ui(|_, app| app.get_cell())).ok();
        let card = chosen
            .filter(|_| state.page() == Page::Week)
            .and_then(|cell| self.week.row_data(cell));
        let period = card.and_then(|card| show::period_of(&card.key));
        Some(period.unwrap_or(state.period()))
    }

    /// Makes a new task the chosen one, and returns its row if it is on the page.
    fn mark_new(&self, id: u64) -> Option<i32> {
        let (cell, row) = self.locate(&id.to_string())?;
        self.ui(|_, app| {
            // The marked row belongs to the open task, if there is one.
            if !app.get_detail_open() {
                app.set_cell(cell);
                app.set_current(row);
            }
        });
        Some(row)
    }

    /// `day` is that of the row.
    fn toggle(&self, id: SharedString, day: SharedString) {
        let day = day.parse().ok();
        self.act_on(&id, |state, id| state.toggle_on(id, day, Timestamp::now()));
    }

    fn toggle_daily(&self, id: SharedString) {
        self.act_on(&id, |state, id| {
            let task = state.store().get(id)?.ok_or(ActionError::Missing)?;
            state.set_daily(id, !task.daily)
        });
    }

    fn toggle_important(&self, id: SharedString) {
        self.act_on(&id, |state, id| {
            let task = state.store().get(id)?.ok_or(ActionError::Missing)?;
            state.edit(id, &task.title, &task.note, !task.important)
        });
    }

    fn reorder(&self, id: SharedString, index: i32) {
        let index = usize::try_from(index).unwrap_or(0);
        self.act_on(&id, |state, id| state.reorder(id, index));
    }

    fn move_by(&self, id: SharedString, rows: i32) {
        self.act_on(&id, |state, id| state.shift(id, rows.into()));
    }

    fn move_to(&self, id: SharedString, key: SharedString) {
        if let Some(period) = show::period_of(&key) {
            self.act_on(&id, |state, id| state.move_to(id, period));
        }
    }

    fn delete(&self, id: SharedString) {
        if self.act_on(&id, |state, id| state.delete(id)) {
            // The file may have failed right after the deletion, and the undo went with it.
            if self.state.borrow().is_some() {
                self.show_notice(Notice::TaskDeleted);
            }
        }
    }

    /// Unlike `act`, saves the panel afterwards: saved first, its text would be what is undone.
    fn undo(&self) {
        let detail_open = self.ui(|_, app| app.get_detail_open());
        let undo = |state: &mut AppState| {
            let result = state.undo();
            // The home page has no place for an open task.
            if detail_open && state.page() == Page::Home {
                state.show(Page::Day);
            }
            result
        };
        let Some(result) = self.state.borrow_mut().as_mut().map(undo) else {
            return;
        };
        self.finish(result.as_ref().err());
        if result.is_ok() {
            self.save_detail();
        }
    }

    /// Runs an action that may write, then shows what is stored, whether it worked or not.
    fn act<T>(
        &self,
        action: impl FnOnce(&mut AppState) -> Result<T, ActionError>,
    ) -> Option<Result<T, ActionError>> {
        // First, so that undo will take back this action and not the edit before it.
        if !self.save_detail() {
            return None;
        }
        let result = self.state.borrow_mut().as_mut().map(action)?;
        self.finish(result.as_ref().err());
        Some(result)
    }

    /// `act` for the task with this id. Returns whether it worked.
    fn act_on(
        &self,
        id: &str,
        action: impl FnOnce(&mut AppState, u64) -> Result<(), ActionError>,
    ) -> bool {
        let Ok(id) = id.parse() else { return false };
        matches!(self.act(|state| action(state, id)), Some(Ok(())))
    }

    fn finish(&self, error: Option<&ActionError>) {
        match error {
            // Undo now belongs to this action, so the message about a deletion has to go.
            None => self.dismiss_notice(),
            Some(ActionError::Store(error)) => {
                if matches!(error, StoreError::Io(_)) {
                    self.reopen();
                }
                self.show_notice(Notice::SaveFailed);
            }
            Some(ActionError::Title(_) | ActionError::Missing) => {}
        }
        self.refresh();
    }

    /// Opens the file again: after an I/O error redb refuses all work on the open one. Returns
    /// whether that worked; if not, the problem is shown instead of the app.
    fn reopen(&self) -> bool {
        let Some(state) = self.state.take() else {
            return false;
        };
        match state.reopen(|| self.open_state()) {
            Ok(state) => {
                self.state.replace(Some(state));
                true
            }
            Err(error) => {
                // What could be undone is forgotten.
                self.dismiss_notice();
                self.show_problem(&error);
                false
            }
        }
    }

    fn show_notice(&self, notice: Notice) {
        let good = is_good_news(notice);
        self.ui(|_, app| {
            app.set_notice_is_good(good);
            app.set_notice(notice);
        });
        if !good {
            self.message_timer.stop();
            return;
        }
        let window = self.window.clone();
        self.message_timer
            .start(TimerMode::SingleShot, MESSAGE_TIME, move || {
                if let Some(window) = window.upgrade() {
                    window.global::<App>().set_notice(Notice::None);
                }
            });
    }

    fn dismiss_notice(&self) {
        self.message_timer.stop();
        self.ui(|_, app| app.set_notice(Notice::None));
    }

    // The end

    /// Returns whether the window may go. It stays once for text that would be lost.
    fn closing(&self) -> bool {
        if !self.leave_detail() {
            let text = self.ui(|_, app| Some((app.get_detail_title(), app.get_detail_note())));
            if self.warned.replace(text.clone()) != text {
                self.show_page_view();
                return false;
            }
        }
        self.remember_place();
        if let Some(state) = self.state.borrow_mut().as_mut() {
            let window = self.place.get();
            if window != state.settings().window {
                let settings = Settings {
                    window,
                    ..state.settings().clone()
                };
                // The app is going away; losing the place of its window is harmless.
                let _ = state.update_settings(settings, now());
            }
        }
        true
    }
}

/// These leave by themselves; a problem stays until it is closed or solved.
fn is_good_news(notice: Notice) -> bool {
    matches!(
        notice,
        Notice::TaskDeleted
            | Notice::TaskAdded
            | Notice::TasksExported
            | Notice::TasksImported
            | Notice::TasksRestored
            | Notice::AllDeleted
    )
}

fn issue(error: &TitleError) -> TitleIssue {
    match error {
        TitleError::Empty => TitleIssue::Empty,
        TitleError::TooLong => TitleIssue::TooLong,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;

    fn build_in(dir: &Path) -> Ui {
        i_slint_backend_testing::init_no_event_loop();
        let store = Store::open(dir).unwrap();
        let mut state = AppState::open(store, now()).unwrap();
        state.add("stored", Timestamp::now()).unwrap();
        drop(state);
        build(dir).unwrap()
    }

    #[test]
    fn a_failed_write_is_reported_and_the_stored_state_shown_again() {
        let dir = tempfile::tempdir().unwrap();
        let ui = build_in(dir.path());
        let app = ui.window.global::<App>();
        // What the list would show had the write gone through.
        let mut row = ui.bridge.tasks.row_data(0).unwrap();
        row.done = true;
        ui.bridge.tasks.set_row_data(0, row);

        let failure = || Err::<(), _>(ActionError::Store(StoreError::Io("disk full".into())));
        ui.bridge.act(|_| failure());
        assert_eq!(app.get_notice(), Notice::SaveFailed);
        assert!(!ui.bridge.tasks.row_data(0).unwrap().done);

        // It stays until something is saved again.
        ui.bridge.toggle(ui.bridge.id_at(0).unwrap(), "".into());
        assert_eq!(app.get_notice(), Notice::None);
    }

    #[test]
    fn a_failing_backup_is_reported_once() {
        let dir = tempfile::tempdir().unwrap();
        let ui = build_in(dir.path());
        let app = ui.window.global::<App>();
        // A file where the folder should be.
        std::fs::write(dir.path().join("backups"), "").unwrap();
        ui.tick(now());
        assert_eq!(app.get_notice(), Notice::BackupFailed);
        ui.bridge.dismiss_notice();
        ui.tick(now());
        assert_eq!(app.get_notice(), Notice::None);
    }

    #[test]
    fn a_callback_for_a_task_that_is_gone_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let ui = build_in(dir.path());
        let app = ui.window.global::<App>();
        for id in ["999", "", "-1", "not a number"] {
            app.invoke_delete(id.into());
            app.invoke_toggle(id.into(), "".into());
            app.invoke_toggle_daily(id.into());
            app.invoke_move_by(id.into(), 1);
            app.invoke_open_detail(id.into());
        }
        assert_eq!(ui.bridge.tasks.row_count(), 1);
        assert!(!ui.bridge.tasks.row_data(0).unwrap().done);
        assert!(!app.get_detail_open());
        assert_eq!(app.get_notice(), Notice::None);
    }
}
