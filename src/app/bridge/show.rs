//! What the window shows: the page, its tasks, and the figures around it.

use jiff::civil::Date;
use slint::{Model, ModelRc, SharedString, VecModel};

use super::{Bridge, Cell as Card, Figure, TaskRow, View};
use crate::app::state::{Group, Item};
use crate::app::{AppState, locale, rows};
use crate::domain::Period;
use crate::store::{Page, StoreError};

/// The week as a whole comes after its seven days.
pub(super) const WHOLE_WEEK: usize = 7;
/// No cell of the month has room for more dots.
const MONTH_ROWS: usize = 6;
/// The home page names only what comes next.
const NEXT_TASKS: usize = 3;

pub(super) fn view_of(page: Page) -> View {
    match page {
        Page::Home => View::Home,
        Page::Day => View::Day,
        Page::Week => View::Week,
        Page::Month => View::Month,
    }
}

pub(super) fn page_of(view: View) -> Option<Page> {
    match view {
        View::Home => Some(Page::Home),
        View::Day => Some(Page::Day),
        View::Week => Some(Page::Week),
        View::Month => Some(Page::Month),
        View::Settings => None,
    }
}

/// Periods travel through the window as text.
fn key(period: Period) -> SharedString {
    serde_json::to_string(&period).unwrap_or_default().into()
}

pub(super) fn period_of(key: &str) -> Option<Period> {
    serde_json::from_str(key).ok()
}

fn count(number: usize) -> i32 {
    number.try_into().unwrap_or(i32::MAX)
}

fn figure(group: &Group) -> Figure {
    Figure {
        done: count(group.done),
        total: count(group.total),
    }
}

/// What the page is about, as it is stored.
#[derive(Default)]
struct Content {
    /// The day, or the targets of the week or month.
    own: Group,
    /// The days of the week, or those of the calendar page.
    days: Vec<(Date, Group)>,
}

fn content(state: &AppState) -> Result<Content, StoreError> {
    let days = match state.page() {
        Page::Home | Page::Day => Vec::new(),
        Page::Week => state.days_with_daily(&state.week_days())?,
        Page::Month => state.days(&state.month_days())?,
    };
    Ok(Content {
        own: state.group(state.period())?,
        days,
    })
}

impl Bridge {
    /// Shows what is stored: the page, its tasks and the open task.
    pub(super) fn refresh(&self) {
        let read = || self.state.borrow().as_ref().map(content);
        let mut stored = read();
        if matches!(stored, Some(Err(StoreError::Io(_)))) {
            if !self.reopen() {
                return;
            }
            stored = read();
        }
        let Some(stored) = stored else { return };
        let unreadable = stored.is_err();
        let content = stored.unwrap_or_default();
        let open_task = self.detail_task();
        {
            let state = self.state.borrow();
            let Some(state) = state.as_ref() else { return };
            // Where the chosen task was.
            let (old_cell, old_index) = self.ui(|_, app| (app.get_cell(), app.get_current()));
            let old_id = self.id_at(old_index);
            let same_place = self.shown.replace(Some(state.period())) == Some(state.period());

            self.show_page(state, unreadable, &content);
            self.show_days(state);
            if state.page() == Page::Home {
                self.show_home(state, &content.own);
            }

            // Follow the chosen task. If it was deleted, stay at its place in the list; if it
            // is still open but somewhere else, no row stands for it.
            let found = old_id.and_then(|id| self.locate(&id));
            let cell = if same_place {
                old_cell
            } else {
                WHOLE_WEEK as i32
            };
            self.ui(|_, app| {
                app.set_cell(found.map_or(cell, |(cell, _)| cell));
                let last = self.current_list().row_count() as i32 - 1;
                app.set_current(match found {
                    Some((_, index)) => index,
                    None if same_place && matches!(open_task, Ok(None)) => old_index.min(last),
                    None => -1,
                });
            });
        }
        // A task that cannot be read leaves the panel as it is, with what was typed there.
        if let Ok(task) = open_task {
            self.show_detail(task);
        }
    }

    fn show_page(&self, state: &AppState, unreadable: bool, content: &Content) {
        let rows = |items: &[Item]| -> Vec<TaskRow> {
            let row = |item| rows::row(item, |origin| self.name_of(state, origin));
            items.iter().map(row).collect()
        };
        let week = state.page() == Page::Week;
        rows::sync(&self.tasks, rows(&content.own.items));
        if week {
            let nothing = Group::default();
            let whole = (state.selected(), &content.own);
            for (index, list) in self.week_tasks.iter().enumerate() {
                let day = content.days.get(index).map(|(date, group)| (*date, group));
                let (date, group) = match index {
                    WHOLE_WEEK => whole,
                    _ => day.unwrap_or((state.week_days()[index], &nothing)),
                };
                rows::sync(list, rows(&group.items));
                let mut card = self.card(state, date, group, ModelRc::from(list.clone()));
                if index == WHOLE_WEEK {
                    card.key = key(state.period());
                    card.today = false;
                }
                rows::put(&self.week, index, card);
            }
        }
        if state.page() == Page::Month {
            // The days are there even if their tasks cannot be read.
            let nothing: Vec<_> = state
                .month_days()
                .iter()
                .map(|d| (*d, Group::default()))
                .collect();
            let days = if content.days.is_empty() {
                &nothing
            } else {
                &content.days
            };
            for (index, (date, group)) in days.iter().enumerate() {
                let mut items: Vec<&Item> = group.items.iter().collect();
                items.sort_by_key(|item| (item.done, !item.task.important));
                let items: Vec<Item> = items.into_iter().take(MONTH_ROWS).cloned().collect();
                // The same list as before keeps the cell as it is.
                let new = rows(&items);
                let old = self.month.row_data(index).map(|card| card.tasks);
                let list = old
                    .filter(|old| old.iter().eq(new.iter().cloned()))
                    .unwrap_or_else(|| ModelRc::from(new.as_slice()));
                rows::put(&self.month, index, self.card(state, *date, group, list));
            }
            while self.month.row_count() > days.len() {
                self.month.remove(days.len());
            }
        }
        let first_day = state.first_day();
        let weekdays: Vec<SharedString> = (0..7)
            .map(|day| locale::weekday_short(self.lang.get(), first_day.wrapping_add(day)).into())
            .collect();
        self.ui(|_, app| {
            app.set_weekdays(ModelRc::from(weekdays.as_slice()));
            app.set_title(self.name_of(state, state.period()));
            app.set_unreadable(unreadable);
            app.set_is_current(state.is_current());
            app.set_done_count(count(content.own.done));
            app.set_total_count(count(content.own.total));
            if app.get_view() != View::Settings {
                app.set_view(view_of(state.page()));
            }
        });
    }

    /// The week beside the page. A day that cannot be read is reported where it is opened.
    fn show_days(&self, state: &AppState) {
        let dates = state.week_days();
        let (mut week, mut peak) = (Figure::default(), 0);
        for (index, date) in dates.into_iter().enumerate() {
            let group = state.group(Period::Day(date)).unwrap_or_default();
            let mut card = self.card(state, date, &group, ModelRc::default());
            card.tasks = self
                .days
                .row_data(index)
                .map(|old| old.tasks)
                .unwrap_or_default();
            week.done += card.done;
            week.total += card.total;
            peak = peak.max(card.total);
            card.weekday = locale::weekday(self.lang.get(), date.weekday()).into();
            rows::put(&self.days, index, card);
        }
        self.ui(|_, app| {
            app.set_days_figure(week);
            app.set_days_peak(peak);
            app.set_days_current(dates.contains(&state.today()));
            app.set_days_title(locale::days_title(self.lang.get(), dates[0], dates[6]).into());
        });
    }

    fn show_home(&self, state: &AppState, day: &Group) {
        let next = day.items.iter().filter(|item| !item.done);
        let next = next.take(NEXT_TASKS);
        let row = |item| rows::row(item, |origin| self.name_of(state, origin));
        rows::sync(&self.next, next.map(row).collect());
        let today = state.today();
        let targets = |period| figure(&state.group(period).unwrap_or_default());
        self.ui(|_, app| {
            app.set_date(locale::day_title(self.lang.get(), today).into());
            app.set_day_figure(figure(day));
            app.set_week_figure(targets(Period::week_containing(today, state.first_day())));
            app.set_month_figure(targets(Period::month_containing(today)));
        });
    }

    fn card(&self, state: &AppState, date: Date, group: &Group, tasks: ModelRc<TaskRow>) -> Card {
        let lang = self.lang.get();
        Card {
            key: key(Period::Day(date)),
            number: date.day().into(),
            weekday: locale::weekday_short(lang, date.weekday()).into(),
            label: locale::day_title(lang, date).into(),
            today: date == state.today(),
            in_month: date.month() == state.selected().month(),
            selected: date == state.selected(),
            tasks,
            done: count(group.done),
            total: count(group.total),
            listed: count(group.items.len()),
        }
    }

    pub(super) fn name_of(&self, state: &AppState, period: Period) -> SharedString {
        locale::period_title(self.lang.get(), period, state.first_day(), state.today()).into()
    }

    pub(super) fn show_clock(&self) {
        let clock = locale::time_of_day(self.lang.get(), self.time.get().time());
        self.ui(|_, app| app.set_clock(clock.into()));
    }

    /// The lists that rows can be chosen in, by cell.
    fn lists(&self) -> &[std::rc::Rc<VecModel<TaskRow>>] {
        match self.shown.get() {
            Some(Period::Week(_)) => &self.week_tasks,
            _ => std::slice::from_ref(&self.tasks),
        }
    }

    fn current_list(&self) -> &VecModel<TaskRow> {
        let cell = self.ui(|_, app| app.get_cell());
        let cell = usize::try_from(cell).unwrap_or(0);
        let lists = self.lists();
        &lists[cell.min(lists.len() - 1)]
    }

    pub(super) fn id_at(&self, index: i32) -> Option<SharedString> {
        let index = usize::try_from(index).ok()?;
        self.current_list().row_data(index).map(|row| row.id)
    }

    /// The cell and the row of a task, if it is on the page. A daily target is in several cells of
    /// the week, so the chosen one goes first. Outside the week there is one list,
    /// and the cell stays what it is.
    pub(super) fn locate(&self, id: &str) -> Option<(i32, i32)> {
        let found = |list: &VecModel<TaskRow>| list.iter().position(|row| row.id == id);
        let chosen = self.ui(|_, app| app.get_cell());
        let lists = self.lists().iter().enumerate();
        let mut lists: Vec<_> = lists.collect();
        lists.sort_by_key(|(cell, _)| *cell as i32 != chosen);
        let (cell, row) = lists
            .into_iter()
            .filter_map(|(cell, list)| Some((cell, found(list)?)))
            .next()?;
        let cell = match self.lists().len() {
            1 => WHOLE_WEEK,
            _ => cell,
        };
        Some((cell as i32, row as i32))
    }
}
