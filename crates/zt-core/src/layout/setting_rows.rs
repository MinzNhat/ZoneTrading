//! One line of a settings dialog: what it is about, and the values that stand beside its name.
use crate::drawings::Colour;

#[derive(Clone, Debug, PartialEq)]
pub enum Held {
    Switch(bool),
    Colour(Colour),
    Number {
        /// As it is typed: a part of one is shown in percent.
        value: f64,
        least: f64,
        most: f64,
        percent: bool,
    },
    Choice {
        now: String,
        all: &'static [&'static str],
    },
    Words(String),
    /// One of a list known only when it runs, such as a Pine input's `options`. Numbers are
    /// kept as numbers.
    Options {
        now: String,
        all: Vec<String>,
        numbers: bool,
    },
    /// A moment, in milliseconds since 1970 as Pine keeps `input.time`.
    Time(i64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub path: String,
    pub held: Held,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// Written above it when a group begins with it.
    pub heading: Option<&'static str>,
    /// What the row is about; the dictionaries know these names.
    pub name: &'static str,
    /// Which point or level it is, counted from one.
    pub index: Option<usize>,
    /// Shown as it is in place of `name`, for names a script gives.
    pub title: Option<String>,
    pub parts: Vec<Part>,
}
