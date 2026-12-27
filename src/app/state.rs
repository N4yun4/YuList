use jiff::civil::{Date, DateTime};
use jiff::{Span, Timestamp};

use crate::domain::{
    ORDER_STEP, Period, Task, TitleError, clean_title, logical_today, order_between,
};
use crate::store::{Change, NewTaskPosition, Settings, Store, StoreError};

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

struct Undo {
    changes: Vec<Change>,
    /// The day to show once the changes are applied.
    day: Date,
}

pub struct AppState {
    store: Store,
    settings: Settings,
    today: Date,
    selected: Date,
    undo: Option<Undo>,
}

impl AppState {
    pub fn open(store: Store, now: DateTime) -> Result<AppState, StoreError> {
        let settings = store.settings()?;
        let today = logical_today(now, settings.day_start_hour);
        Ok(AppState {
            store,
            settings,
            today,
            selected: today,
            undo: None,
        })
    }

    /// Closes the store and goes on with the one from `open`, which has to hold the same data:
    /// the selected day and the undo stay.
    pub fn reopen(
        self,
        open: impl FnOnce() -> Result<AppState, StoreError>,
    ) -> Result<AppState, StoreError> {
        let AppState {
            store,
            selected,
            undo,
            ..
        } = self;
        // The file can be open only once.
        drop(store);
        let state = open()?;
        Ok(AppState {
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

    /// The selected day as the settings want it shown; the stored order is not touched.
    pub fn tasks(&self) -> Result<Vec<Task>, StoreError> {
        let mut tasks = self.day_tasks(self.selected)?;
        if self.settings.hide_done {
            tasks.retain(|task| task.done_at.is_none());
        } else if self.settings.done_to_bottom {
            tasks.sort_by_key(|task| task.done_at.is_some());
        }
        Ok(tasks)
    }

    /// `(done, total)` of the selected day, hidden tasks included.
    pub fn progress(&self) -> Result<(usize, usize), StoreError> {
        let tasks = self.day_tasks(self.selected)?;
        let done = tasks.iter().filter(|task| task.done_at.is_some()).count();
        Ok((done, tasks.len()))
    }

    pub fn select(&mut self, date: Date) {
        self.selected = date;
    }

    pub fn step(&mut self, days: i64) {
        let limit = if days < 0 { Date::MIN } else { Date::MAX };
        self.selected = Span::new()
            .try_days(days)
            .map_or(limit, |span| self.selected.saturating_add(span));
    }

    /// Returns whether today changed. A view of today moves along with it.
    pub fn clock(&mut self, now: DateTime) -> bool {
        let today = logical_today(now, self.settings.day_start_hour);
        if today == self.today {
            return false;
        }
        if self.selected == self.today {
            self.selected = today;
        }
        self.today = today;
        true
    }

    pub fn add(&mut self, title: &str, now: Timestamp) -> Result<u64, ActionError> {
        let task = Task {
            id: self.store.next_id()?,
            title: clean_title(title)?,
            note: String::new(),
            important: false,
            done_at: None,
            period: Period::Day(self.selected),
            origin: None,
            order: 0,
            created_at: now,
        };
        let id = task.id;
        let changes = self.place_in_day(task, self.selected)?;
        self.commit(changes, self.selected)?;
        Ok(id)
    }

    pub fn edit(
        &mut self,
        id: u64,
        title: &str,
        note: &str,
        important: bool,
        date: Date,
    ) -> Result<(), ActionError> {
        let old = self.task(id)?;
        let new = Task {
            title: clean_title(title)?,
            note: note.to_owned(),
            important,
            period: Period::Day(date),
            ..old.clone()
        };
        if new == old {
            return Ok(());
        }
        let day = self.day_of(&old);
        let changes = if new.period == old.period {
            vec![Change::Put(new)]
        } else {
            self.place_in_day(new, date)?
        };
        self.commit(changes, day)
    }

    pub fn toggle(&mut self, id: u64, now: Timestamp) -> Result<(), ActionError> {
        let mut task = self.task(id)?;
        task.done_at = match task.done_at {
            Some(_) => None,
            None => Some(now),
        };
        let day = self.day_of(&task);
        self.commit(vec![Change::Put(task)], day)
    }

    pub fn delete(&mut self, id: u64) -> Result<(), ActionError> {
        let day = self.day_of(&self.task(id)?);
        self.commit(vec![Change::Delete(id)], day)
    }

    /// `to_index` counts within `tasks()`; a task the view does not show is `Missing`.
    pub fn reorder(&mut self, id: u64, to_index: usize) -> Result<(), ActionError> {
        let mut shown = self.tasks()?;
        let from = shown
            .iter()
            .position(|task| task.id == id)
            .ok_or(ActionError::Missing)?;
        let moved = shown[from].clone();
        // With done tasks at the bottom, a task cannot leave its own group.
        let mut start = 0;
        if self.settings.done_to_bottom {
            let done = moved.done_at.is_some();
            // Open tasks come first, so this is zero for them.
            start = shown[..from]
                .iter()
                .filter(|task| task.done_at.is_some() != done)
                .count();
            shown.retain(|task| task.done_at.is_some() == done);
        }
        self.move_within(moved, &shown, from - start, to_index.saturating_sub(start))
    }

    /// Returns `false` when there is nothing to undo.
    pub fn undo(&mut self) -> Result<bool, ActionError> {
        let Some(undo) = &self.undo else {
            return Ok(false);
        };
        self.store.apply(&undo.changes)?;
        self.selected = undo.day;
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
        let mut day = self.day_tasks(self.selected)?;
        day.retain(|task| task.id != moved.id);
        // Anchor on a shown neighbour, as hidden and other-group tasks may sit between.
        let position = |id: u64| day.iter().position(|task| task.id == id);
        let index = match others.get(to) {
            Some(&next) => position(next),
            None => position(others[to - 1]).map(|previous| previous + 1),
        }
        .ok_or(ActionError::Missing)?;
        let changes = place(day, index, moved);
        self.commit(changes, self.selected)
    }

    fn day_tasks(&self, date: Date) -> Result<Vec<Task>, StoreError> {
        self.store.in_period(Period::Day(date))
    }

    fn task(&self, id: u64) -> Result<Task, ActionError> {
        self.store.get(id)?.ok_or(ActionError::Missing)
    }

    fn day_of(&self, task: &Task) -> Date {
        match task.period {
            Period::Day(day) => day,
            Period::Week(_) | Period::Month { .. } => self.selected,
        }
    }

    /// The changes that put a task, new to `date`, where new tasks go.
    fn place_in_day(&self, task: Task, date: Date) -> Result<Vec<Change>, StoreError> {
        let day = self.day_tasks(date)?;
        let index = match self.settings.new_task_position {
            NewTaskPosition::Top => 0,
            NewTaskPosition::Bottom => day.len(),
        };
        Ok(place(day, index, task))
    }

    /// The undo is replaced only once the store has taken the changes.
    fn commit(&mut self, changes: Vec<Change>, day: Date) -> Result<(), ActionError> {
        let changes = self.store.apply(&changes)?;
        self.undo = Some(Undo { changes, day });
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
    // No room between the neighbours: space the whole day out again.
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
