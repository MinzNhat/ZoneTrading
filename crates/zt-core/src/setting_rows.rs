//! One line of a settings dialog: what it is about, and the values that stand beside its name.
use crate::drawings::Colour;

/// What a settings row holds.
#[derive(Clone, Debug, PartialEq)]
pub enum Held {
    /// On or off.
    Switch(bool),
    /// A colour.
    Colour(Colour),
    /// A number between `least` and `most`.
    Number {
        /// As it is typed: a part of one is shown in percent.
        value: f64,
        /// Least value.
        least: f64,
        /// Largest value.
        most: f64,
        /// Shown in percent.
        percent: bool,
    },
    /// One of fixed words.
    Choice {
        /// The word chosen now.
        now: String,
        /// Every word it can be.
        all: &'static [&'static str],
    },
    /// Free text.
    Words(String),
    /// One of a list known only when it runs, such as a Pine input's `options`. Numbers are
    /// kept as numbers.
    Options {
        /// The value chosen now, as text.
        now: String,
        /// Every value it can be, as text.
        all: Vec<String>,
        /// The values are numbers.
        numbers: bool,
    },
    /// A moment, in milliseconds since 1970 as Pine keeps `input.time`.
    Time(i64),
}

/// One control of a row, and where in the document it writes.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// Path of the field it writes, such as `style/lineWidth`.
    pub path: String,
    /// What it holds.
    pub held: Held,
}

/// One row of a settings page.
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
    /// Its controls, left to right.
    pub parts: Vec<Part>,
}
