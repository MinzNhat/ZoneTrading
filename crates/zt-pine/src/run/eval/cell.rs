//! Per-site value history (Cell) and rolling indicator state (State).

use super::Value;

#[derive(Clone, Default)]
pub struct Cell {
    pub(super) now: Value,
    pub(super) bar: usize,
    pub(super) hist: Vec<Value>,
    pub(super) keep: bool,
    pub(super) set: bool,
}

impl Cell {
    pub(super) fn at(&self, bar: usize) -> Value {
        if !self.set {
            return Value::Na;
        }
        match bar.cmp(&self.bar) {
            std::cmp::Ordering::Equal => self.now.clone(),
            std::cmp::Ordering::Less => self.hist.get(bar).cloned().unwrap_or_default(),
            std::cmp::Ordering::Greater if self.keep => self.now.clone(),
            std::cmp::Ordering::Greater => Value::Na,
        }
    }

    pub(super) fn write(&mut self, value: Value, bar: usize) {
        if self.set && self.bar < bar {
            while self.hist.len() < self.bar {
                self.hist.push(Value::Na);
            }
            if self.hist.len() == self.bar {
                self.hist.push(self.now.clone());
            }
            let fill = if self.keep {
                self.now.clone()
            } else {
                Value::Na
            };
            while self.hist.len() < bar {
                self.hist.push(fill.clone());
            }
        }
        self.now = value;
        self.bar = bar;
        self.set = true;
    }
}

/// The state of one stateful call.
#[derive(Clone, Default)]
pub struct State {
    pub buf: Vec<f64>,
    pub last: Option<usize>,
    pub old: f64,
    pub now: f64,
    pub extra: Vec<f64>,
}

impl State {
    /// Called at most once a bar, or again on the same bar: the last value is replaced.
    pub fn push(&mut self, value: f64, bar: usize) {
        if self.last == Some(bar) {
            if let Some(last) = self.buf.last_mut() {
                *last = value;
            }
        } else {
            self.old = self.now;
            self.buf.push(value);
            self.last = Some(bar);
        }
    }
}
