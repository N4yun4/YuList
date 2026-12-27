use jiff::civil::{Date, DateTime, Weekday};
use jiff::tz::TimeZone;
use jiff::{Span, Timestamp, ToSpan};

use crate::domain::{
    ORDER_STEP, Period, Task, TitleError, clean_title, logical_today, order_between,
};
use crate::platform::system;
use crate::store::{Change, FirstDay, NewTaskPosition, Page, Settings, Store, StoreError};

#[derive(Clone, Debug, PartialEq)]
pub enum ActionError {
    Title(TitleError),
    Store(StoreError),
    /// No task with that id.
    Missing,
}

impl From<TitleError> for ActionError {
    fn from(error: TitleError) -> Self {
        ActionError::Title(error)
    }
}

impl From<StoreError> for ActionError {
    fn from(error: StoreError) -> Self {
        ActionError::Store(error)
    }
}

/// A task as it is shown for a period. That may be a day, for a target of its week or month.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub task: Task,
    pub done: bool,
    /// The day that a tick is for. Without one it is for the moment it is made.
    pub day: Option<Date>,
    /// It belongs to the week or month around the shown period.
    pub target: bool,
    /// On how many days of its period a daily target is ticked, and how many there are.
    pub kept: Option<(usize, usize)>,
}

/// What a period has as the settings want it shown, and how many there are and are done with the
/// hidden ones. The targets of a longer period come last; they count only on the days that each
/// has a tick of its own for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Group {
    pub items: Vec<Item>,
    pub done: usize,
    pub total: usize,
}

impl Group {
    fn add(&mut self, other: Group) {
        self.items.extend(other.items);
        self.done += other.done;
        self.total += other.total;
    }
}

/// Puts a task in another period. It remembers the week or month it was a target of.
fn relocate(task: &mut Task, period: Period) {
    if task.period == period {
        return;
    }
    let coarser = |origin: &Period| origin.key().0 > period.key().0;
    task.origin = task.origin.or(Some(task.period)).filter(coarser);
    task.period = period;
    if matches!(period, Period::Day(_)) {
        task.daily = false;
    }
}

/// The last of the days that is not after `day`, or else the first one.
fn nearest(days: &[Date], day: Date) -> Option<Date> {
    let before = days.iter().rev().find(|&&other| other <= day);
    before.or(days.first()).copied()
}

struct Undo {
    changes: Vec<Change>,
    /// What to show once the changes are applied.
    place: (Page, Date),
}

pub struct AppState {
    store: Store,
    settings: Settings,
    today: Date,
    page: Page,
    /// The day that is shown, or one within the week or month that is.
    selected: Date,
    undo: Option<Undo>,
}

impl AppState {
    pub fn open(store: Store, now: DateTime) -> Result<AppState, StoreError> {
        let settings = store.settings()?;
        let today = logical_today(now, settings.day_start_hour);
        Ok(AppState {
            store,
            page: settings.first_page,
            settings,
            today,
            selected: today,
            undo: None,
        })
    }

    /// Closes the store and goes on with the one from `open`, which has to hold the same data:
    /// what is shown and the undo stay.
    pub fn reopen(
        self,
        open: impl FnOnce() -> Result<AppState, StoreError>,
    ) -> Result<AppState, StoreError> {
        let AppState {
            store,
            page,
            selected,
            undo,
            ..
        } = self;
        // The file can be open only once.
        drop(store);
        let state = open()?;
        Ok(AppState {
            page,
            selected,
            undo,
            ..state
        })
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn update_settings(&mut self, s: Settings, now: DateTime) -> Result<(), StoreError> {
        self.store.save_settings(&s)?;
        self.settings = s;
        self.clock(now);
        Ok(())
    }

    pub fn selected(&self) -> Date {
        self.selected
    }

    pub fn today(&self) -> Date {
        self.today
    }

    pub fn page(&self) -> Page {
        self.page
    }

    /// The home page is always about today; the others keep the day that was selected.
    pub fn show(&mut self, page: Page) {
        self.page = page;
        if page == Page::Home {
            self.selected = self.today;
        }
    }

    /// The period the page is about.
    pub fn period(&self) -> Period {
        self.period_at(self.selected)
    }

    /// Whether the page shows the current day, week or month.
    pub fn is_current(&self) -> bool {
        self.period() == self.period_at(self.today)
    }

    fn period_at(&self, date: Date) -> Period {
        match self.page {
            Page::Home | Page::Day => Period::Day(date),
            Page::Week => Period::week_containing(date, self.first_day()),
            Page::Month => Period::month_containing(date),
        }
    }

    /// The day a week starts on.
    pub fn first_day(&self) -> Weekday {
        match self.settings.first_day {
            FirstDay::System => system::first_day_of_week(),
            FirstDay::Monday => Weekday::Monday,
            FirstDay::Sunday => Weekday::Sunday,
            FirstDay::Saturday => Weekday::Saturday,
        }
    }

    /// The tasks of the shown period. See `tasks_in`.
    pub fn tasks(&self) -> Result<Vec<Task>, StoreError> {
        self.tasks_in(self.period())
    }

    /// The tasks as the settings want them shown; the stored order is not touched.
    pub fn tasks_in(&self, period: Period) -> Result<Vec<Task>, StoreError> {
        let items = self.own(period)?.items;
        Ok(items.into_iter().map(|item| item.task).collect())
    }

    /// The tasks of the period itself.
    fn own(&self, period: Period) -> Result<Group, StoreError> {
        let (first, last) = period.range(self.first_day());
        // In another week or month, a daily target shows the day closest to today.
        let day = self.today.clamp(first, last);
        let tasks = self.store.in_period(period)?;
        let items = tasks.into_iter().map(|task| self.item(task, day, false));
        Ok(self.arrange(items.collect()))
    }

    /// The tasks of the period, and the targets that can be ticked there.
    pub fn group(&self, period: Period) -> Result<Group, StoreError> {
        let mut group = self.own(period)?;
        let (first, last) = period.range(self.first_day());
        match period {
            Period::Day(day) => {
                let targets = self.targets(&self.periods_around(&[day]))?;
                self.add_targets(&mut group, day, &targets);
            }
            Period::Week(_) => {
                let day = self.today.clamp(first, last);
                let mut months = vec![Period::month_containing(first)];
                months.push(Period::month_containing(last));
                months.dedup();
                let mut items = self.targets(&months)?;
                // The daily ones are in the days.
                items.retain(|task| !task.is_daily() && self.shows(task, first, last));
                let items = items.into_iter().map(|task| self.item(task, day, true));
                group.items.extend(self.arrange(items.collect()).items);
            }
            Period::Month { .. } => {}
        }
        Ok(group)
    }

    /// The days that a daily target of the period is for: those chosen, or all of them.
    pub fn days_in(&self, period: Period, chosen: &[Date]) -> Vec<Date> {
        let (first, last) = period.range(self.first_day());
        let mut days: Vec<Date> = chosen.to_vec();
        days.retain(|day| (first..=last).contains(day));
        // None are left when a target went to another week or month.
        if days.is_empty() {
            let count = (last - first).get_days();
            days.extend((0..=count).map(|day| first.saturating_add(day.days())));
        }
        days
    }

    fn item(&self, task: Task, day: Date, target: bool) -> Item {
        let daily = task.is_daily();
        let days = match daily {
            true => self.days_in(task.period, &task.days),
            false => Vec::new(),
        };
        // Where the target itself is, a day without it shows the last one before that has it.
        let day = nearest(&days, day).unwrap_or(day);
        Item {
            done: match daily {
                true => task.ticks.binary_search(&day).is_ok(),
                false => task.done_at.is_some(),
            },
            day: (daily || target).then_some(day),
            kept: daily.then(|| {
                let ticks = task.ticks.iter();
                let ticks = ticks.filter(|day| days.contains(day)).count();
                (ticks, days.len())
            }),
            task,
            target,
        }
    }

    /// The week and the month of each day.
    fn periods_around(&self, days: &[Date]) -> Vec<Period> {
        let mut periods = Vec::new();
        for &day in days {
            let week = Period::week_containing(day, self.first_day());
            for period in [week, Period::month_containing(day)] {
                if !periods.contains(&period) {
                    periods.push(period);
                }
            }
        }
        periods
    }

    /// Targets that cannot be read are reported where they belong; a day shows its own tasks.
    fn targets(&self, periods: &[Period]) -> Result<Vec<Task>, StoreError> {
        let mut targets = Vec::new();
        for &period in periods {
            match self.store.in_period(period) {
                Err(StoreError::Corrupt) => {}
                other => targets.extend(other?),
            }
        }
        Ok(targets)
    }

    /// Whether a target is still open, or was done in these days.
    fn shows(&self, task: &Task, first: Date, last: Date) -> bool {
        task.done_at.is_none_or(|done| {
            let done = done.to_zoned_datetime(TimeZone::system()).datetime();
            (first..=last).contains(&logical_today(done, self.settings.day_start_hour))
        })
    }

    fn add_targets(&self, group: &mut Group, day: Date, targets: &[Task]) {
        let around = self.periods_around(&[day]);
        let here = targets.iter().filter(|task| around.contains(&task.period));
        let (daily, once): (Vec<&Task>, Vec<&Task>) = here.partition(|task| task.is_daily());
        let daily = daily
            .into_iter()
            .filter(|task| self.days_in(task.period, &task.days).contains(&day));
        let item = |task: &Task| self.item(task.clone(), day, true);
        group.add(self.arrange(daily.map(item).collect()));
        let once = once.into_iter().filter(|task| self.shows(task, day, day));
        group
            .items
            .extend(self.arrange(once.map(item).collect()).items);
    }

    /// `days` with the targets that are ticked on each. Those that are done once would only be
    /// the same on every day.
    pub fn days_with_daily(&self, days: &[Date]) -> Result<Vec<(Date, Group)>, StoreError> {
        let mut targets = self.targets(&self.periods_around(days))?;
        targets.retain(Task::is_daily);
        let mut groups = self.days(days)?;
        for (day, group) in &mut groups {
            self.add_targets(group, *day, &targets);
        }
        Ok(groups)
    }

    /// The tasks of days that follow each other.
    pub fn days(&self, days: &[Date]) -> Result<Vec<(Date, Group)>, StoreError> {
        let (Some(&first), Some(&last)) = (days.first(), days.last()) else {
            return Ok(Vec::new());
        };
        let mut stored = self.store.in_days(first, last)?.into_iter().peekable();
        let groups = days.iter().map(|&day| {
            let mut tasks = Vec::new();
            while let Some(task) = stored.next_if(|task| task.period == Period::Day(day)) {
                tasks.push(self.item(task, day, false));
            }
            (day, self.arrange(tasks))
        });
        Ok(groups.collect())
    }

    fn arrange(&self, mut items: Vec<Item>) -> Group {
        let total = items.len();
        let done = items.iter().filter(|item| item.done).count();
        if self.settings.hide_done {
            items.retain(|item| !item.done);
        } else if self.settings.done_to_bottom {
            items.sort_by_key(|item| item.done);
        }
        Group { items, done, total }
    }

    /// The days of the week around the selected one.
    pub fn week_days(&self) -> [Date; 7] {
        Period::days_of_week(self.selected, self.first_day())
    }

    /// The days of the whole weeks that hold the selected month.
    pub fn month_days(&self) -> Vec<Date> {
        let first = self.selected.first_of_month();
        let mut days = Vec::new();
        for week in 0..6 {
            let week =
                Period::days_of_week(first.saturating_add((7 * week).days()), self.first_day());
            if week.iter().any(|day| day.month() == first.month()) {
                days.extend(week);
            }
        }
        days.dedup();
        days
    }

    /// `(done, total)` of the shown period, hidden tasks included.
    pub fn progress(&self) -> Result<(usize, usize), StoreError> {
        self.progress_in(self.period())
    }

    pub fn progress_in(&self, period: Period) -> Result<(usize, usize), StoreError> {
        let group = self.group(period)?;
        Ok((group.done, group.total))
    }

    pub fn select(&mut self, date: Date) {
        self.selected = date;
    }

    /// Goes on by days, weeks or months, whichever the page shows.
    pub fn step(&mut self, by: i64) {
        let limit = if by < 0 { Date::MIN } else { Date::MAX };
        let span = match self.page {
            Page::Home | Page::Day => Span::new().try_days(by),
            Page::Week => Span::new().try_weeks(by),
            Page::Month => Span::new().try_months(by),
        };
        self.selected = span.map_or(limit, |span| self.selected.saturating_add(span));
        if self.page == Page::Home {
            self.page = Page::Day;
        }
    }

    /// Returns whether today changed. A view of the current period moves along with it.
    pub fn clock(&mut self, now: DateTime) -> bool {
        let today = logical_today(now, self.settings.day_start_hour);
        if today == self.today {
            return false;
        }
        if self.is_current() {
            self.selected = today;
        }
        self.today = today;
        true
    }

    /// Adds a task to the shown period.
    pub fn add(&mut self, title: &str, now: Timestamp) -> Result<u64, ActionError> {
        self.add_to(title, self.period(), now)
    }

    pub fn add_to(
        &mut self,
        title: &str,
        period: Period,
        now: Timestamp,
    ) -> Result<u64, ActionError> {
        self.add_with(title, "", [false, false], period, Vec::new(), now)
    }

    /// The marks are whether it is important, and whether it is a daily target. `days` are those
    /// it is for, as in `Task`.
    pub fn add_with(
        &mut self,
        title: &str,
        note: &str,
        [important, daily]: [bool; 2],
        period: Period,
        days: Vec<Date>,
        now: Timestamp,
    ) -> Result<u64, ActionError> {
        let task = Task {
            id: self.store.next_id()?,
            title: clean_title(title)?,
            note: note.to_owned(),
            important,
            done_at: None,
            period,
            origin: None,
            order: 0,
            created_at: now,
            daily: daily && !matches!(period, Period::Day(_)),
            days: self.stored_days(period, &days),
            ticks: Vec::new(),
        };
        let id = task.id;
        let changes = self.place_in(task)?;
        self.commit(changes, period)?;
        // Without the task there is nothing to see in another place.
        let here = (self.page, self.selected);
        if let Some(undo) = &mut self.undo {
            undo.place = here;
        }
        Ok(id)
    }

    /// Changes what a task says, not where it is.
    pub fn edit(
        &mut self,
        id: u64,
        title: &str,
        note: &str,
        important: bool,
    ) -> Result<(), ActionError> {
        let old = self.task(id)?;
        let new = Task {
            title: clean_title(title)?,
            note: note.to_owned(),
            important,
            ..old.clone()
        };
        if new == old {
            return Ok(());
        }
        let period = old.period;
        self.commit(vec![Change::Put(new)], period)
    }

    /// Moves a task to another day, week or month, where it goes in like a new one. A target that
    /// is taken up on a day or in a week remembers where it comes from.
    pub fn move_to(&mut self, id: u64, period: Period) -> Result<(), ActionError> {
        let mut task = self.task(id)?;
        let from = task.period;
        if from == period {
            return Ok(());
        }
        relocate(&mut task, period);
        let changes = self.place_in(task)?;
        self.commit(changes, from)
    }

    pub fn toggle(&mut self, id: u64, now: Timestamp) -> Result<(), ActionError> {
        self.toggle_on(id, None, now)
    }

    /// `day` is that of the item. On another day than today, a target was done at noon.
    pub fn toggle_on(
        &mut self,
        id: u64,
        day: Option<Date>,
        now: Timestamp,
    ) -> Result<(), ActionError> {
        let mut task = self.task(id)?;
        if task.is_daily() {
            let days = self.days_in(task.period, &task.days);
            if let Some(day) = nearest(&days, day.unwrap_or(self.today)) {
                task.tick(day);
            }
        } else {
            let noon = |day: Date| {
                day.at(12, 0, 0, 0)
                    .to_zoned_datetime(TimeZone::system())
                    .ok()
            };
            let other = day.filter(|&day| day != self.today).and_then(noon);
            task.done_at = match task.done_at {
                Some(_) => None,
                None => Some(other.map_or(now, |noon| noon.timestamp())),
            };
        }
        let period = task.period;
        self.commit(vec![Change::Put(task)], period)
    }

    /// Makes a target one to tick every day, or only once. The days it was ticked on are kept.
    pub fn set_daily(&mut self, id: u64, daily: bool) -> Result<(), ActionError> {
        let mut task = self.task(id)?;
        if task.daily == daily || matches!(task.period, Period::Day(_)) {
            return Ok(());
        }
        self.make_daily(&mut task, daily);
        let period = task.period;
        self.commit(vec![Change::Put(task)], period)
    }

    fn make_daily(&self, task: &mut Task, daily: bool) {
        if !daily || task.daily {
            task.daily = daily;
            return;
        }
        task.daily = true;
        if let Some(done) = task.done_at.take() {
            let done = done.to_zoned_datetime(TimeZone::system()).datetime();
            let day = logical_today(done, self.settings.day_start_hour);
            if !task.ticks.contains(&day) {
                task.tick(day);
            }
        }
    }

    /// All days are stored as none, so that they are still all of them in another month.
    fn stored_days(&self, period: Period, days: &[Date]) -> Vec<Date> {
        let mut days = self.days_in(period, days);
        if days == self.days_in(period, &[]) {
            days.clear();
        }
        days
    }

    /// Moves a task to a period if it is not there yet, and sets the days that it is for if it is
    /// a daily target. Other days keep their ticks, which do not count.
    pub fn set_dates(
        &mut self,
        id: u64,
        period: Period,
        days: Vec<Date>,
        daily: bool,
    ) -> Result<(), ActionError> {
        let old = self.task(id)?;
        let mut task = old.clone();
        relocate(&mut task, period);
        self.make_daily(&mut task, daily && !matches!(period, Period::Day(_)));
        task.days = match task.daily {
            true => self.stored_days(period, &days),
            false => Vec::new(),
        };
        if task == old {
            return Ok(());
        }
        let changes = match old.period == period {
            true => vec![Change::Put(task)],
            false => self.place_in(task)?,
        };
        self.commit(changes, old.period)
    }

    pub fn delete(&mut self, id: u64) -> Result<(), ActionError> {
        let period = self.task(id)?.period;
        self.commit(vec![Change::Delete(id)], period)
    }

    /// Moves a task up or down among the shown tasks of its period.
    pub fn shift(&mut self, id: u64, rows: i64) -> Result<(), ActionError> {
        let shown = self.tasks_in(self.task(id)?.period)?;
        let index = shown.iter().position(|task| task.id == id);
        let index = index.ok_or(ActionError::Missing)? as i64;
        let to = usize::try_from(index.saturating_add(rows)).unwrap_or(0);
        self.reorder(id, to)
    }

    /// `to_index` counts within `tasks_in` the task's period; a hidden task is `Missing`.
    pub fn reorder(&mut self, id: u64, to_index: usize) -> Result<(), ActionError> {
        let mut shown = self.own(self.task(id)?.period)?.items;
        let from = shown
            .iter()
            .position(|item| item.task.id == id)
            .ok_or(ActionError::Missing)?;
        let moved = shown[from].clone();
        // With done tasks at the bottom, a task cannot leave its own group.
        let mut start = 0;
        if self.settings.done_to_bottom {
            let done = moved.done;
            // Open tasks come first, so this is zero for them.
            start = shown[..from]
                .iter()
                .filter(|item| item.done != done)
                .count();
            shown.retain(|item| item.done == done);
        }
        let shown: Vec<Task> = shown.into_iter().map(|item| item.task).collect();
        self.move_within(
            moved.task,
            &shown,
            from - start,
            to_index.saturating_sub(start),
        )
    }

    /// Returns `false` when there is nothing to undo.
    pub fn undo(&mut self) -> Result<bool, ActionError> {
        let Some(undo) = &self.undo else {
            return Ok(false);
        };
        self.store.apply(&undo.changes)?;
        (self.page, self.selected) = undo.place;
        // Midnight has passed since, and the home page is about today only.
        if self.page == Page::Home && self.selected != self.today {
            self.page = Page::Day;
        }
        self.undo = None;
        Ok(true)
    }

    /// Call after an import or wipe: the stored undo refers to data that is gone.
    pub fn data_replaced(&mut self) {
        self.undo = None;
    }

    /// Moves `moved` from index `from` to `to` among `group`, the shown tasks it can swap with.
    fn move_within(
        &mut self,
        moved: Task,
        group: &[Task],
        from: usize,
        to: usize,
    ) -> Result<(), ActionError> {
        let to = to.min(group.len() - 1);
        if to == from {
            return Ok(());
        }
        let others: Vec<u64> = group
            .iter()
            .map(|task| task.id)
            .filter(|&id| id != moved.id)
            .collect();
        let period = moved.period;
        let mut all = self.store.in_period(period)?;
        all.retain(|task| task.id != moved.id);
        // Anchor on a shown neighbour, as hidden and other-group tasks may sit between.
        let position = |id: u64| all.iter().position(|task| task.id == id);
        let index = match others.get(to) {
            Some(&next) => position(next),
            None => position(others[to - 1]).map(|previous| previous + 1),
        }
        .ok_or(ActionError::Missing)?;
        let changes = place(all, index, moved);
        self.commit(changes, period)
    }

    fn task(&self, id: u64) -> Result<Task, ActionError> {
        self.store.get(id)?.ok_or(ActionError::Missing)
    }

    /// The changes that put a task, new to its period, where new tasks go.
    fn place_in(&self, task: Task) -> Result<Vec<Change>, StoreError> {
        let others = self.store.in_period(task.period)?;
        let index = match self.settings.new_task_position {
            NewTaskPosition::Top => 0,
            NewTaskPosition::Bottom => others.len(),
        };
        Ok(place(others, index, task))
    }

    /// Stays with the page that is shown if that has the period on it.
    fn place_of(&self, period: Period) -> (Page, Date) {
        let here = (self.page, self.selected);
        // Targets are shown on the days of their period too.
        let first_day = self.first_day();
        let (first, last) = period.range(first_day);
        let (from, to) = self.period().range(first_day);
        if !matches!(period, Period::Day(_))
            && self.page != Page::Month
            && first <= to
            && from <= last
        {
            return here;
        }
        match (self.page, period) {
            (Page::Home, Period::Day(day)) if day == self.selected => here,
            (Page::Week, Period::Day(day)) if self.period_at(day) == self.period() => here,
            _ if period == self.period() => here,
            (_, Period::Day(day)) => (Page::Day, day),
            (_, Period::Week(monday)) => (Page::Week, monday),
            (_, Period::Month { year, month }) => (Page::Month, Date::constant(year, month, 1)),
        }
    }

    /// `period` is where the change can be seen. The undo is replaced only once the store has
    /// taken the changes.
    fn commit(&mut self, changes: Vec<Change>, period: Period) -> Result<(), ActionError> {
        let changes = self.store.apply(&changes)?;
        let place = self.place_of(period);
        self.undo = Some(Undo { changes, place });
        Ok(())
    }
}

/// The changes that insert `task` at `index` of `others`, which is sorted and does not hold it.
fn place(mut others: Vec<Task>, index: usize, mut task: Task) -> Vec<Change> {
    let before = index.checked_sub(1).map(|i| others[i].order);
    let after = others.get(index).map(|next| next.order);
    if let Some(order) = order_between(before, after) {
        task.order = order;
        return vec![Change::Put(task)];
    }
    // No room between the neighbours: space the whole period out again.
    let id = task.id;
    others.insert(index, task);
    others
        .into_iter()
        .zip(0i64..)
        .filter_map(|(mut task, position)| {
            let order = position * ORDER_STEP;
            let changed = task.order != order || task.id == id;
            task.order = order;
            changed.then_some(Change::Put(task))
        })
        .collect()
}
