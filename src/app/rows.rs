//! Keeps the list models equal to what is stored while touching as little of them as possible.

use slint::{Model, SharedString, VecModel};

use super::bridge::{BackupRow, TaskRow};
use crate::domain::{Period, Task};

/// A row of a list, told apart from the others by its id.
pub trait Row: Clone + PartialEq + 'static {
    fn id(&self) -> &SharedString;
}

impl Row for TaskRow {
    fn id(&self) -> &SharedString {
        &self.id
    }
}

impl Row for BackupRow {
    fn id(&self) -> &SharedString {
        &self.id
    }
}

/// `name` gives the name of the period that the task was a target of.
pub fn row(task: &Task, name: impl Fn(Period) -> SharedString) -> TaskRow {
    TaskRow {
        id: slint::format!("{}", task.id),
        title: task.title.as_str().into(),
        done: task.done_at.is_some(),
        important: task.important,
        origin: task.origin.map(name).unwrap_or_default(),
    }
}

/// Sets the row at `index`, which is there or comes next, if it is not that already.
pub fn put<T: Clone + PartialEq + 'static>(model: &VecModel<T>, index: usize, row: T) {
    match model.row_data(index) {
        None => model.push(row),
        Some(old) if old != row => model.set_row_data(index, row),
        Some(_) => {}
    }
}

/// Replacing the whole model would rebuild every visible row, which loses the
/// keyboard focus, hover and animations. Only the stretch between the unchanged ends is exchanged.
pub fn sync<R: Row>(model: &VecModel<R>, new: Vec<R>) {
    let old: Vec<_> = model.iter().map(|row| row.id().clone()).collect();
    let same = |(old, new): &(&SharedString, &R)| *old == new.id();
    let start = old.iter().zip(&new).take_while(same).count();
    let shorter = old.len().min(new.len());
    let end = old
        .iter()
        .rev()
        .zip(new.iter().rev())
        .take(shorter - start)
        .take_while(same)
        .count();
    let removed = old.len() - start - end;
    let added = new.len() - start - end;
    if removed + added > 64 {
        model.set_vec(new);
        return;
    }
    for _ in 0..removed {
        model.remove(start);
    }
    for (index, row) in new.into_iter().enumerate() {
        if (start..start + added).contains(&index) {
            model.insert(index, row);
        } else if model.row_data(index).as_ref() != Some(&row) {
            model.set_row_data(index, row);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(ids: &str) -> Vec<TaskRow> {
        ids.chars()
            .map(|id| TaskRow {
                id: id.into(),
                done: id.is_uppercase(),
                ..TaskRow::default()
            })
            .collect()
    }

    #[test]
    fn model_always_ends_up_equal() {
        let long = "abcdefghijklmnopqrstuvwxyz".repeat(4);
        let lists = [
            "", "a", "abc", "acb", "cab", "xabc", "abx", "b", "xyz", "aXc", &long,
        ];
        for from in lists {
            for to in lists {
                let model = VecModel::from(rows(from));
                sync(&model, rows(to));
                let ids: String = model.iter().map(|row| row.id.to_string()).collect();
                assert_eq!(ids, to, "from {from:?}");
            }
        }
    }

    #[test]
    fn a_change_inside_a_row_is_kept() {
        let model = VecModel::from(rows("ab"));
        let mut new = rows("ab");
        new[1].title = "new".into();
        sync(&model, new.clone());
        assert_eq!(model.row_data(1), Some(new[1].clone()));
    }
}
