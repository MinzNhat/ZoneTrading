//! Undo/redo stack and mutation application for the drawing board.

use super::{Board, MOST_STEPS};
use crate::drawings::{
    in_order,
    sync::{equal, Mutation},
};

impl Board {
    /// Remembers changes that are on the board already.
    pub(super) fn record(&mut self, mut changes: Vec<Mutation>) {
        // A text not typed yet is only here: moving it is no change to save. It is saved,
        // where it was moved to, once it has words.
        if let Some(draft) = &self.draft {
            changes.retain(|one| one.id != *draft);
        }
        if changes.is_empty() {
            return;
        }
        self.styled = None;
        self.changes.extend(changes.iter().cloned());
        self.past.push(changes);
        self.future.clear();
        if self.past.len() > MOST_STEPS {
            self.past.remove(0);
        }
    }

    pub(super) fn apply(&mut self, mut changes: Vec<Mutation>) {
        changes.retain(|one| !equal(one.before.as_ref(), one.after.as_ref()));
        for one in &changes {
            self.perform(one);
        }
        self.record(changes);
    }

    pub(super) fn perform(&mut self, change: &Mutation) {
        match &change.after {
            Some(after) => self.put(after.clone()),
            None => {
                self.drawings.retain(|one| one.id() != change.id);
                self.chosen.retain(|id| *id != change.id);
            }
        }
        in_order(&mut self.drawings);
    }

    /// Takes the last step back. Only what it changed changes back.
    pub fn undo(&mut self) -> bool {
        let Some(step) = self.past.pop() else {
            return false;
        };
        let back: Vec<Mutation> = step.iter().rev().map(Mutation::back).collect();
        self.step(&back);
        self.future.push(step);
        true
    }

    /// Does again what was undone last. `false` when nothing was.
    pub fn redo(&mut self) -> bool {
        let Some(step) = self.future.pop() else {
            return false;
        };
        self.step(&step);
        self.past.push(step);
        true
    }

    pub(super) fn step(&mut self, changes: &[Mutation]) {
        for one in changes {
            let mut one = one.clone();
            // It may have changed on another device since.
            one.before = self.get(&one.id).cloned();
            self.perform(&one);
            self.changes.push(one);
        }
    }

    /// Something can be undone.
    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    /// Something can be done again.
    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    /// Dragging over colours is one step back, not a hundred.
    pub(super) fn join_steps(&mut self) {
        let Some(last) = self.past.pop() else {
            return;
        };
        let names =
            |step: &[Mutation]| -> Vec<String> { step.iter().map(|one| one.id.clone()).collect() };
        match self.past.last_mut() {
            Some(step) if names(step) == names(&last) => {
                for (one, newer) in step.iter_mut().zip(last) {
                    one.after = newer.after;
                }
            }
            _ => self.past.push(last),
        }
    }
}
