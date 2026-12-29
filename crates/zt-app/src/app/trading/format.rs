//! Trading profit formatting paired with UI tint.

use crate::features::trading::table::Tint;

pub(super) fn profit(value: f64) -> (String, Tint) {
    let tint = match value {
        value if value > 0.0 => Tint::Up,
        value if value < 0.0 => Tint::Down,
        _ => Tint::Plain,
    };
    (format!("{value:+.2}"), tint)
}
