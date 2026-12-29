//! Indicator definitions, settings schema, and built-in registry types.

mod catalog;

pub use catalog::{choice_label, definition, offered, ALL};

use serde_json::Value;

/// As many as the old app lets a chart have.
pub const MOST: usize = 100;

/// Over the candles, or on a pane of its own below them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Over the candles.
    Chart,
    /// On a pane of its own.
    Pane,
}

/// What can be set for an indicator.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Setting {
    /// A number between `least` and `most`.
    Number {
        /// Default value.
        usual: f64,
        /// Least value.
        least: f64,
        /// Largest value.
        most: f64,
        /// Only whole numbers.
        whole: bool,
    },
    /// On or off, with its default.
    Switch(bool),
    /// One of these words; `names` are what the dictionaries call them, in the same order.
    Choice {
        /// Default word.
        usual: &'static str,
        /// Every word it can be.
        all: &'static [&'static str],
        /// Dictionary names of those words.
        names: &'static [&'static str],
    },
    /// A colour, with its default as the old app writes colours.
    Colour(&'static str),
    /// Free text, with its default.
    Words(&'static str),
}

/// One setting of an indicator.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Input {
    /// Its name in the saved indicator.
    pub key: &'static str,
    /// The name the dictionaries know it by.
    pub label: &'static str,
    /// The page it is on.
    pub group: &'static str,
    /// What kind of value it is and its default.
    pub setting: Setting,
}

impl Input {
    pub(crate) fn usual(&self) -> Value {
        match self.setting {
            Setting::Number { usual, .. } => zt_core::drawings::number(usual),
            Setting::Switch(on) => on.into(),
            Setting::Choice { usual, .. } | Setting::Colour(usual) | Setting::Words(usual) => {
                usual.into()
            }
        }
    }
}

/// How it draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Lines of values, one for each candle.
    Lines,
    /// Swings broken: trend continued or turned.
    MarketStructure,
    /// Trendlines from swings, their breaks and retests.
    Trendlines,
    /// One module of the ICT engine; its settings are kept as the old app keeps them.
    Ict,
    /// A table of several intervals.
    Watch,
    /// A Pine script kept in `extensions.pine`.
    Pine,
}

/// The Pine Script indicator: what it draws comes from its script.
pub const PINE: Definition = Definition {
    id: zt_pine::DEFINITION_ID,
    name: "Pine Script",
    version: 1,
    place: Place::Chart,
    kind: Kind::Pine,
    inputs: &[],
    lines: &[],
    alone: false,
};

/// A kind of indicator the app can add.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Definition {
    /// Id saved with each instance, such as `builtin.ema`.
    pub id: &'static str,
    /// Name shown in menus.
    pub name: &'static str,
    /// Version of its saved form; newer saved versions are left untouched.
    pub version: u64,
    /// Over the candles or in a pane.
    pub place: Place,
    /// How it draws.
    pub kind: Kind,
    /// Its settings.
    pub inputs: &'static [Input],
    /// Its lines as they are until someone chooses a colour.
    pub(crate) lines: &'static [(&'static str, &'static str)],
    /// At most one on a chart.
    pub alone: bool,
}

impl Definition {
    /// Whether colour and width are set on a page of their own.
    pub fn has_look(&self) -> bool {
        self.kind == Kind::Lines
    }
}

/// The page of the inputs of the built-in indicators.
pub const PARAMETERS: &str = "indicatorParameters";

pub(super) const fn period(key: &'static str, label: &'static str, usual: f64) -> Input {
    Input {
        key,
        label,
        group: PARAMETERS,
        setting: Setting::Number {
            usual,
            least: 1.0,
            most: 10_000.0,
            whole: true,
        },
    }
}

pub(super) const DEVIATIONS: Input = Input {
    key: "deviations",
    label: "deviations",
    group: PARAMETERS,
    setting: Setting::Number {
        usual: 2.0,
        least: 1.0,
        most: 20.0,
        whole: false,
    },
};

pub(super) const fn number(key: &'static str, usual: f64, least: f64, most: f64) -> Input {
    Input {
        key,
        label: key,
        group: PARAMETERS,
        setting: Setting::Number {
            usual,
            least,
            most,
            whole: false,
        },
    }
}

pub(super) const fn lines(
    id: &'static str,
    name: &'static str,
    place: Place,
    inputs: &'static [Input],
    lines: &'static [(&'static str, &'static str)],
) -> Definition {
    Definition {
        id,
        name,
        version: 1,
        place,
        kind: Kind::Lines,
        inputs,
        lines,
        alone: false,
    }
}
