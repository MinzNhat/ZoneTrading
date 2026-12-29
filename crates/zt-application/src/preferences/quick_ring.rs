//! The quick ring: a right-button drag on the chart opens eight places around the pointer.
//! The bottom place opens the ring's settings; the other seven hold what the trader put there
//! (an interval, a drawing tool or a symbol). Letting go over a place picks it; letting go
//! near the centre picks nothing.
use serde_json::{json, Value};

use zt_core::drawings::Tool;
use zt_core::market::Timeframe;

/// Places around the centre, the first at the top, then clockwise.
pub const PLACES: usize = 8;
/// The bottom place: the ring's settings.
pub const SETTINGS: usize = 4;
/// What the trader fills: every place but the settings.
pub const SLOTS: usize = PLACES - 1;

/// What one place of the quick ring holds.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Slot {
    /// Nothing.
    #[default]
    Empty,
    /// Switches the chart to this timeframe.
    Timeframe(Timeframe),
    /// A drawing tool, by its id.
    Tool(&'static str),
    /// Opens this symbol.
    Symbol(String),
    /// Opens the chart settings.
    ChartSettings,
}

impl Slot {
    /// Its kind, as saved: `empty`, `timeframe`, `tool` or `symbol`.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::Timeframe(_) => "timeframe",
            Self::Tool(_) => "tool",
            Self::Symbol(_) => "symbol",
            Self::ChartSettings => "chart-settings",
        }
    }

    fn to_value(&self) -> Value {
        match self {
            Self::Empty => json!({ "kind": "empty" }),
            Self::Timeframe(one) => json!({ "kind": "timeframe", "value": one.as_str() }),
            Self::Tool(id) => json!({ "kind": "tool", "value": id }),
            Self::Symbol(name) => json!({ "kind": "symbol", "value": name }),
            Self::ChartSettings => json!({ "kind": "chart-settings" }),
        }
    }

    fn from_value(value: &Value) -> Self {
        let text = value.get("value").and_then(Value::as_str).unwrap_or("");
        match value.get("kind").and_then(Value::as_str) {
            Some("timeframe") => Timeframe::parse(text).map_or(Self::Empty, Self::Timeframe),
            Some("tool") => Tool::of(text).map_or(Self::Empty, |tool| Self::Tool(tool.id)),
            Some("symbol") if !text.trim().is_empty() => Self::Symbol(text.trim().to_string()),
            Some("chart-settings") => Self::ChartSettings,
            _ => Self::Empty,
        }
    }
}

/// The quick ring: what each place the trader fills holds.
#[derive(Clone, Debug, PartialEq)]
pub struct Ring {
    /// The places, in order around the ring.
    pub slots: [Slot; SLOTS],
}

impl Default for Ring {
    /// The intervals traders switch between most.
    fn default() -> Self {
        let interval = |name| Timeframe::parse(name).map_or(Slot::Empty, Slot::Timeframe);
        Self {
            slots: [
                interval("1m"),
                interval("5m"),
                interval("15m"),
                interval("1h"),
                interval("4h"),
                interval("1d"),
                interval("1w"),
            ],
        }
    }
}

impl Ring {
    /// The place a slot sits at: the slots go round the ring, skipping the settings.
    pub fn place_of(slot: usize) -> usize {
        if slot >= SETTINGS {
            slot + 1
        } else {
            slot
        }
    }

    /// The slot at a place; `None` for the settings.
    pub fn slot_at(place: usize) -> Option<usize> {
        match place {
            SETTINGS => None,
            p if p > SETTINGS && p < PLACES => Some(p - 1),
            p if p < SETTINGS => Some(p),
            _ => None,
        }
    }

    /// The ring as saved.
    pub fn to_value(&self) -> Value {
        Value::Array(self.slots.iter().map(Slot::to_value).collect())
    }

    /// What was saved; anything missing or unknown is an empty slot.
    pub fn from_value(value: &Value) -> Self {
        let Some(all) = value.as_array() else {
            return Self::default();
        };
        let mut ring = Self {
            slots: Default::default(),
        };
        for (slot, saved) in ring.slots.iter_mut().zip(all) {
            *slot = Slot::from_value(saved);
        }
        ring
    }
}

/// The place in the direction of `(dx, dy)` from the centre (screen y grows down), or none
/// while the pointer is still within `dead` of the centre.
pub fn place_at(dx: f64, dy: f64, dead: f64) -> Option<usize> {
    if dx.hypot(dy) < dead {
        return None;
    }
    // Clockwise from the top.
    let turn = dx.atan2(-dy).rem_euclid(std::f64::consts::TAU);
    let step = std::f64::consts::TAU / PLACES as f64;
    Some((turn / step).round() as usize % PLACES)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directions_pick_places_clockwise_from_the_top() {
        assert_eq!(place_at(0.0, -40.0, 20.0), Some(0));
        assert_eq!(place_at(40.0, -40.0, 20.0), Some(1));
        assert_eq!(place_at(40.0, 0.0, 20.0), Some(2));
        assert_eq!(place_at(0.0, 40.0, 20.0), Some(SETTINGS));
        assert_eq!(place_at(-40.0, 0.0, 20.0), Some(6));
        assert_eq!(place_at(5.0, 5.0, 20.0), None);
    }

    #[test]
    fn slots_go_round_the_settings() {
        let places: Vec<usize> = (0..SLOTS).map(Ring::place_of).collect();
        assert_eq!(places, vec![0, 1, 2, 3, 5, 6, 7]);
        for slot in 0..SLOTS {
            assert_eq!(Ring::slot_at(Ring::place_of(slot)), Some(slot));
        }
        assert_eq!(Ring::slot_at(SETTINGS), None);
    }

    #[test]
    fn a_ring_is_saved_and_read_back() {
        let mut ring = Ring::default();
        ring.slots[1] = Slot::Tool("trendline");
        ring.slots[2] = Slot::Symbol("XAUUSD".into());
        ring.slots[3] = Slot::Empty;
        ring.slots[4] = Slot::ChartSettings;
        assert_eq!(Ring::from_value(&ring.to_value()), ring);
        let odd = json!([{ "kind": "tool", "value": "no-such-tool" }]);
        assert_eq!(Ring::from_value(&odd).slots[0], Slot::Empty);
    }
}
