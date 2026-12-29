//! Adding, removing, and inspecting fib/channel/pitchfork level lists.

use super::{rows::value_of, schema::levels};
use crate::drawings::{options, Drawing};
use serde_json::{json, Value};

/// The lists of levels a person may make longer or shorter: their stored paths.
const LISTS: [&str; 5] = [
    "fibSettings/levels",
    "toolOptions/levels",
    "toolOptions/priceLevels",
    "toolOptions/timeLevels",
    "toolOptions/angles",
];
/// Ratios a new level takes in turn, the first one a drawing does not have yet.
const NEXT_RATIOS: [f64; 22] = [
    0.0, 0.236, 0.382, 0.5, 0.618, 0.705, 0.786, 0.886, 1.0, 1.272, 1.414, 1.618, 2.0, 2.272,
    2.414, 2.618, 3.0, 3.618, 4.236, 4.618, -0.272, -0.618,
];
const LEVEL_COLOURS: [&str; 10] = [
    "#787b86", "#f23645", "#ff9800", "#4caf50", "#089981", "#00bcd4", "#2962ff", "#9c27b0",
    "#e91e63", "#f0b90b",
];
const MOST_LEVELS: usize = 40;

/// The list a level row belongs to and its place in it, from the path of one of its values.
pub fn level_of(path: &str) -> Option<(&'static str, usize)> {
    LISTS.into_iter().find_map(|list| {
        let rest = path.strip_prefix(list)?.strip_prefix('/')?;
        let at = rest.split('/').next()?.parse().ok()?;
        Some((list, at))
    })
}

/// The lists of this drawing that can take another level.
pub fn level_lists(drawing: &Drawing) -> Vec<&'static str> {
    let wanted = levels(drawing);
    let mut all = Vec::new();
    for one in wanted
        .split_whitespace()
        .filter(|one| !one.starts_with('#'))
    {
        let path = one.replace('@', "toolOptions/");
        if let Some(list) = LISTS.into_iter().find(|list| *list == path) {
            all.push(list);
        }
    }
    all
}

pub(super) fn level_values(drawing: &Drawing, list: &str) -> Vec<Value> {
    let options = options::read(drawing);
    let path = list.replace("toolOptions/", "@");
    let all = value_of(drawing, &options, &path);
    all.and_then(|one| one.as_array().cloned())
        .unwrap_or_default()
}

fn store_levels(drawing: &mut Drawing, list: &str, all: Vec<Value>) {
    match list.strip_prefix("toolOptions/") {
        Some(key) => {
            let options = options::read(drawing);
            if options::is_before(drawing) {
                drawing.set("toolOptions", options);
            }
            drawing.set_in("toolOptions", key, Value::Array(all));
        }
        None => drawing.set_in("fibSettings", "levels", Value::Array(all)),
    }
}

/// One more level at the end of a list: the next usual ratio this drawing lacks.
pub fn add_level(drawing: &mut Drawing, list: &str) {
    let mut all = level_values(drawing, list);
    if all.len() >= MOST_LEVELS {
        return;
    }
    let value_of = |one: &Value| one.get("value").and_then(Value::as_f64).or(one.as_f64());
    let taken: Vec<f64> = all.iter().filter_map(value_of).collect();
    let fresh = |ratio: &&f64| !taken.iter().any(|one| (one - **ratio).abs() < 1e-9);
    let last = taken.iter().copied().fold(f64::MIN, f64::max);
    let value = NEXT_RATIOS.iter().find(fresh).copied();
    let value = value.unwrap_or(if last.is_finite() { last + 1.0 } else { 1.0 });
    let colour = LEVEL_COLOURS[all.len() % LEVEL_COLOURS.len()];
    let mut level = all.last().cloned().unwrap_or_else(|| json!({}));
    if !level.is_object() {
        level = json!({});
    }
    level["value"] = json!(value);
    level["color"] = colour.into();
    level["enabled"] = true.into();
    if let Some(one) = level.as_object_mut() {
        one.remove("colorMode");
        one.remove("label");
    }
    all.push(level);
    store_levels(drawing, list, all);
}

/// Takes the level at this place out of its list; the last one stays.
pub fn drop_level(drawing: &mut Drawing, list: &str, at: usize) {
    let mut all = level_values(drawing, list);
    if all.len() <= 1 || at >= all.len() {
        return;
    }
    all.remove(at);
    store_levels(drawing, list, all);
}
