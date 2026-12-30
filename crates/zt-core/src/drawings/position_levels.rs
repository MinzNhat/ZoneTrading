//! Multi-target partial take-profit (`TP1`, `TP2`, ...) and break-even (`BE`) levels
//! attached to a Long/Short Position drawing plan.
//!
//! Stored under `positionSettings.targets` (array, up to 4 levels) and
//! `positionSettings.beTarget` (object). Each level carries its own price, optional volume
//! percentage (for partial TPs), line styling (color, width, style), and label styling
//! (label text, text color, horizontal text position).

use super::{
    faded,
    geometry::pt,
    number, position, read_colour,
    shape::{Align, Builder, Grip, Label, Pen, PriceKey, WHITE},
    Colour, Dash, Drawing,
};
use crate::market::Candle;
use serde_json::{json, Value};

/// Maximum number of partial TP levels on one Position plan (matches `TradeTicket` slots).
pub const MAX_PARTIAL_TARGETS: usize = 4;

/// Default colour palette for newly added partial TP levels.
pub const TARGET_COLOURS: [&str; 4] = ["#00bcd4", "#22c55e", "#3b82f6", "#a855f7"];

/// Default colour for the break-even trigger level.
pub const DEFAULT_BE_COLOUR: &str = "#f59e0b";

/// One parsed partial TP or break-even level on a Position plan.
#[derive(Clone, Debug, PartialEq)]
pub struct PositionLevel {
    /// Whether this level is active and drawn on the chart.
    pub enabled: bool,
    /// Trigger price of the level.
    pub price: f64,
    /// Volume percentage (`1..=100`) to close at this level (`None` for BE target).
    pub percent: Option<f64>,
    /// Label text (e.g. `"TP1"`, `"TP2"`, `"BE"`).
    pub label: String,
    /// Line colour.
    pub color: Colour,
    /// Line colour hex string.
    pub color_hex: String,
    /// Line stroke width in pixels.
    pub width: f64,
    /// Line dash style.
    pub style: Dash,
    /// Label text colour.
    pub text_color: Colour,
    /// Label font size in pixels (default 7.0).
    pub font_size: f64,
    /// Horizontal label alignment along the position span: `"left"`, `"center"`, or `"right"`.
    pub text_position: String,
}

/// Which extra levels on a Position plan have been touched by price after entry filled.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LevelHits {
    /// True once price touched the BE trigger after entry filled (before exit).
    pub be_hit: bool,
    /// Per-target hit flags, aligned with `positionSettings/targets`.
    pub targets_hit: Vec<bool>,
}

fn sign_of(drawing: &Drawing) -> f64 {
    if position::is_short(drawing) {
        -1.0
    } else {
        1.0
    }
}

fn setting(name: &str) -> String {
    format!("positionSettings/{name}")
}

fn parse_level(
    raw: &Value,
    default_label: String,
    default_color: &str,
    default_style: &str,
    default_text_pos: &str,
    is_partial_tp: bool,
) -> Option<PositionLevel> {
    let obj = raw.as_object()?;
    let price = obj.get("price").and_then(Value::as_f64)?;
    if !price.is_finite() {
        return None;
    }
    let enabled = obj.get("enabled").and_then(Value::as_bool).unwrap_or(true);
    let percent = if is_partial_tp {
        Some(
            obj.get("percent")
                .and_then(Value::as_f64)
                .unwrap_or(30.0)
                .clamp(1.0, 100.0),
        )
    } else {
        None
    };
    let label = obj
        .get("label")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or(default_label);
    let color_hex = obj
        .get("color")
        .and_then(Value::as_str)
        .filter(|s| read_colour(s).is_some())
        .unwrap_or(default_color)
        .to_string();
    let color = read_colour(&color_hex).unwrap_or(WHITE);
    let width = obj
        .get("width")
        .and_then(Value::as_f64)
        .unwrap_or(0.5)
        .clamp(0.25, 10.0);
    let style = Dash::of(obj.get("style").and_then(Value::as_str))
        .or_else(|| Dash::of(Some(default_style)))
        .unwrap_or(Dash::Solid);
    let text_color = obj
        .get("textColor")
        .and_then(Value::as_str)
        .and_then(read_colour)
        .unwrap_or(color);
    let font_size = obj
        .get("fontSize")
        .and_then(Value::as_f64)
        .unwrap_or(7.0)
        .clamp(6.0, 48.0);
    let text_position = match obj.get("textPosition").and_then(Value::as_str) {
        Some(pos @ ("left" | "center" | "right")) => pos.to_string(),
        _ => default_text_pos.to_string(),
    };
    Some(PositionLevel {
        enabled,
        price,
        percent,
        label,
        color,
        color_hex,
        width,
        style,
        text_color,
        font_size,
        text_position,
    })
}

/// Reads all stored partial TP levels from `positionSettings/targets`.
pub fn targets(drawing: &Drawing) -> Vec<PositionLevel> {
    let default_pos = drawing
        .word(&setting("textPosition"))
        .filter(|s| matches!(*s, "left" | "center" | "right"))
        .unwrap_or("right");
    let Some(arr) = drawing.get(&setting("targets")).and_then(Value::as_array) else {
        return Vec::new();
    };
    arr.iter()
        .take(MAX_PARTIAL_TARGETS)
        .enumerate()
        .filter_map(|(i, raw)| {
            let colour = TARGET_COLOURS[i % TARGET_COLOURS.len()];
            parse_level(
                raw,
                format!("TP{}", i + 1),
                colour,
                "solid",
                default_pos,
                true,
            )
        })
        .collect()
}

/// Reads the optional break-even trigger level from `positionSettings/beTarget`.
pub fn be_target(drawing: &Drawing) -> Option<PositionLevel> {
    let default_pos = drawing
        .word(&setting("textPosition"))
        .filter(|s| matches!(*s, "left" | "center" | "right"))
        .unwrap_or("right");
    let raw = drawing.get(&setting("beTarget"))?;
    parse_level(
        raw,
        "BE".to_string(),
        DEFAULT_BE_COLOUR,
        "solid",
        default_pos,
        false,
    )
}

/// Default JSON object for `positionSettings/beTarget` when not yet stored.
pub fn default_be_json(drawing: &Drawing) -> Value {
    let entry = drawing.number("price").unwrap_or(0.0);
    let target = drawing.number("targetPrice").unwrap_or(entry);
    let price = entry + (target - entry) * 0.35;
    let text_pos = drawing
        .word(&setting("textPosition"))
        .filter(|s| matches!(*s, "left" | "center" | "right"))
        .unwrap_or("right");
    json!({
        "enabled": false,
        "price": number(price),
        "label": "BE",
        "color": DEFAULT_BE_COLOUR,
        "width": 0.5,
        "style": "solid",
        "textColor": DEFAULT_BE_COLOUR,
        "fontSize": 7.0,
        "textPosition": text_pos,
    })
}

/// Default JSON object for a newly added partial TP target at `index`.
pub fn default_target_json(drawing: &Drawing, index: usize) -> Value {
    let entry = drawing.number("price").unwrap_or(0.0);
    let target = drawing.number("targetPrice").unwrap_or(entry);
    let frac = ((index + 1) as f64 / (index + 2) as f64).clamp(0.2, 0.85);
    let price = entry + (target - entry) * frac;
    let colour = TARGET_COLOURS[index % TARGET_COLOURS.len()];
    let text_pos = drawing
        .word(&setting("textPosition"))
        .filter(|s| matches!(*s, "left" | "center" | "right"))
        .unwrap_or("right");
    json!({
        "enabled": true,
        "price": number(price),
        "percent": 30.0,
        "label": format!("TP{}", index + 1),
        "color": colour,
        "width": 0.5,
        "style": "solid",
        "textColor": colour,
        "fontSize": 7.0,
        "textPosition": text_pos,
    })
}

/// Shifts `beTarget.price` and every `targets[i].price` by `delta`.
pub fn shift_levels(drawing: &mut Drawing, delta: f64) {
    if delta == 0.0 || !delta.is_finite() {
        return;
    }
    let mut whole = drawing.value();
    let Some(ps) = whole
        .get_mut("positionSettings")
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    let mut changed = false;
    if let Some(be) = ps.get_mut("beTarget").and_then(Value::as_object_mut) {
        if let Some(old) = be.get("price").and_then(Value::as_f64) {
            be.insert("price".into(), number(old + delta));
            changed = true;
        }
    }
    if let Some(arr) = ps.get_mut("targets").and_then(Value::as_array_mut) {
        for item in arr.iter_mut() {
            if let Some(obj) = item.as_object_mut() {
                if let Some(old) = obj.get("price").and_then(Value::as_f64) {
                    obj.insert("price".into(), number(old + delta));
                    changed = true;
                }
            }
        }
    }
    if changed {
        if let Some(next) = Drawing::read(&whole) {
            *drawing = next;
        }
    }
}

/// Clamps a profit-side level price so it stays on the profit side of `entry` (and at or
/// inside `targetPrice` when `targetPrice` is set).
fn clamp_profit_side(drawing: &Drawing, price: f64) -> f64 {
    let (Some(entry), Some(target)) = (drawing.number("price"), drawing.number("targetPrice"))
    else {
        return price;
    };
    let tick = drawing.number("tickSize").filter(|one| *one > 0.0);
    let gap = tick.unwrap_or(f64::EPSILON * entry.abs().max(1.0));
    if (target - entry).abs() <= gap {
        return price;
    }
    let sign = sign_of(drawing);
    let min_away = gap;
    let max_away = ((target - entry) * sign).max(min_away);
    let away = ((price - entry) * sign).clamp(min_away, max_away);
    entry + sign * away
}

/// Keeps stored `beTarget` and `targets` on the profit side of `entry`.
pub fn settle_levels(drawing: &mut Drawing) {
    let mut whole = drawing.value();
    let Some(ps) = whole
        .get_mut("positionSettings")
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    let mut changed = false;
    if let Some(be) = ps.get_mut("beTarget").and_then(Value::as_object_mut) {
        if let Some(old) = be.get("price").and_then(Value::as_f64) {
            let clamped = clamp_profit_side(drawing, old);
            if (clamped - old).abs() > 1e-12 {
                be.insert("price".into(), number(clamped));
                changed = true;
            }
        }
    }
    if let Some(arr) = ps.get_mut("targets").and_then(Value::as_array_mut) {
        for item in arr.iter_mut() {
            if let Some(obj) = item.as_object_mut() {
                if let Some(old) = obj.get("price").and_then(Value::as_f64) {
                    let clamped = clamp_profit_side(drawing, old);
                    if (clamped - old).abs() > 1e-12 {
                        obj.insert("price".into(), number(clamped));
                        changed = true;
                    }
                }
            }
        }
    }
    if changed {
        if let Some(next) = Drawing::read(&whole) {
            *drawing = next;
        }
    }
}

/// Moves the break-even trigger price on a Position drawing.
pub fn move_be_target(drawing: &mut Drawing, price: f64) {
    let clamped = clamp_profit_side(drawing, price);
    let mut whole = drawing.value();
    let ps = whole
        .as_object_mut()
        .map(|root| root.entry("positionSettings").or_insert_with(|| json!({})))
        .and_then(Value::as_object_mut);
    if let Some(ps) = ps {
        let be = ps
            .entry("beTarget")
            .or_insert_with(|| default_be_json(drawing));
        if let Some(obj) = be.as_object_mut() {
            obj.insert("price".into(), number(clamped));
        }
    }
    if let Some(next) = Drawing::read(&whole) {
        *drawing = next;
    }
}

/// Moves the `index`-th partial TP target price on a Position drawing.
pub fn move_partial_target(drawing: &mut Drawing, index: usize, price: f64) {
    let clamped = clamp_profit_side(drawing, price);
    let mut whole = drawing.value();
    if let Some(arr) = whole
        .get_mut("positionSettings")
        .and_then(|v| v.get_mut("targets"))
        .and_then(Value::as_array_mut)
    {
        if let Some(obj) = arr.get_mut(index).and_then(Value::as_object_mut) {
            obj.insert("price".into(), number(clamped));
        }
    }
    if let Some(next) = Drawing::read(&whole) {
        *drawing = next;
    }
}

/// Determines which extra levels (`beTarget` and `targets`) have been touched by price
/// after entry fills and before the position exits at SL or final TP.
pub fn level_hits(drawing: &Drawing, candles: &[Candle]) -> LevelHits {
    let tps = targets(drawing);
    let be = be_target(drawing).filter(|l| l.enabled);
    let mut hits = LevelHits {
        be_hit: false,
        targets_hit: vec![false; tps.len()],
    };
    if be.is_none() && tps.iter().all(|t| !t.enabled) {
        return hits;
    }
    let (Some(entry), Some(one), Some(other)) = (
        drawing.number("price"),
        drawing.number("time"),
        drawing.number("time2"),
    ) else {
        return hits;
    };
    let long = !position::is_short(drawing);
    let end = if drawing.flag("extendFromCurrent", false) {
        f64::INFINITY
    } else {
        one.max(other)
    };
    let time = |c: &Candle| c.time.value() as f64;
    let from = candles.partition_point(|c| time(c) < one.min(other));
    let target = drawing
        .number("targetPrice")
        .filter(|p| *p != entry && (*p > entry) == long);
    let stop = drawing
        .number("stopPrice")
        .filter(|p| *p != entry && (*p < entry) == long);
    let between = |a: f64, b: f64, p: f64| (a.min(b)..=a.max(b)).contains(&p);
    let reached = |p: f64, a: f64, b: f64| {
        between(a, b, p) || (long && a.max(b) >= p) || (!long && a.min(b) <= p)
    };
    let mut filled = false;
    for candle in candles[from..].iter().take_while(|c| time(c) <= end) {
        if filled {
            let beyond = |p: f64, above: bool| {
                if above {
                    candle.open >= p
                } else {
                    candle.open <= p
                }
            };
            if stop.is_some_and(|s| beyond(s, !long)) {
                return hits;
            }
            if target.is_some_and(|t| beyond(t, long)) {
                if let Some(ref b) = be {
                    if beyond(b.price, long) {
                        hits.be_hit = true;
                    }
                }
                for (i, tp) in tps.iter().enumerate() {
                    if tp.enabled && beyond(tp.price, long) {
                        hits.targets_hit[i] = true;
                    }
                }
                return hits;
            }
        }
        let up = (candle.open - candle.high).abs() < (candle.open - candle.low).abs();
        let path = if up {
            [candle.open, candle.high, candle.low, candle.close]
        } else {
            [candle.open, candle.low, candle.high, candle.close]
        };
        for way in path.windows(2) {
            let (mut a, b) = (way[0], way[1]);
            if !filled && between(a, b, entry) {
                filled = true;
                a = entry;
            }
            if !filled {
                continue;
            }
            if let Some(ref be_lvl) = be {
                if !hits.be_hit && reached(be_lvl.price, a, b) {
                    hits.be_hit = true;
                }
            }
            for (i, tp) in tps.iter().enumerate() {
                if tp.enabled && !hits.targets_hit[i] && reached(tp.price, a, b) {
                    hits.targets_hit[i] = true;
                }
            }
            if stop.is_some_and(|s| between(a, b, s)) || target.is_some_and(|t| between(a, b, t)) {
                return hits;
            }
        }
    }
    hits
}

/// Fits a Position level label strictly inside `max_width` pixels so it never overflows the box.
/// First drops trailing optional segments (price -> R:R -> % vol), and if even the label alone
/// is wider than `max_width`, truncates it with an ellipsis (`…`). Returns `None` if nothing fits.
pub fn fit_level_label(
    parts: &[String],
    max_width: f64,
    mut measure: impl FnMut(&str) -> f64,
) -> Option<String> {
    if max_width < 8.0 || parts.is_empty() {
        return None;
    }
    for take in (1..=parts.len()).rev() {
        let candidate = parts[..take].join(" · ");
        if measure(&candidate) <= max_width {
            return Some(candidate);
        }
    }
    // Even the base label alone is too wide: truncate character-by-character with `…`.
    let base = &parts[0];
    let ellipsis = "…";
    if measure(ellipsis) > max_width {
        return None;
    }
    let chars: Vec<char> = base.chars().collect();
    for len in (1..chars.len()).rev() {
        let mut candidate: String = chars[..len].iter().collect();
        candidate.push('…');
        if measure(&candidate) <= max_width {
            return Some(candidate);
        }
    }
    Some(ellipsis.to_string())
}

/// Renders the break-even and partial TP lines, draggable knobs, labels, and optional axis tags.
pub fn draw_levels(
    b: &mut Builder<'_, '_>,
    left: f64,
    right: f64,
    entry: f64,
    stop_dist: f64,
    hits: &LevelHits,
    tagged: bool,
) {
    let show_prices = b.drawing.flag(&setting("showLevelPrices"), true);
    let show_pct = b.drawing.flag(&setting("showLevelPercent"), true);
    let show_rr = b.drawing.flag(&setting("showLevelRr"), true);
    let show_hit = b.drawing.flag(&setting("showLevelHit"), true);
    let middle = (left + right) * 0.5;
    let sign = sign_of(b.drawing);
    let max_label_width = (right - left - 12.0).max(0.0);

    let be = be_target(b.drawing);
    let tps = targets(b.drawing);

    let mut draw_one = |lvl: &PositionLevel, grip: Grip, hit: bool| {
        if !lvl.enabled {
            return;
        }
        let y = b.plane.y_of(lvl.price);
        let pen = Pen {
            colour: faded(lvl.color, 0.92),
            width: lvl.width,
            dash: lvl.style,
        };
        b.trace(&[pt(left, y), pt(right, y)], pen, true);
        b.knob(grip, pt(middle, y));
        if tagged {
            b.tag(lvl.price, lvl.color);
        }

        let mut parts = Vec::new();
        let title = if hit && show_hit {
            format!("{} ✓", lvl.label)
        } else {
            lvl.label.clone()
        };
        parts.push(title);
        if let Some(pct) = lvl.percent.filter(|_| show_pct) {
            if (pct - pct.round()).abs() < 0.05 {
                parts.push(format!("{:.0}%", pct));
            } else {
                parts.push(format!("{pct:.1}%"));
            }
        }
        if show_rr && stop_dist > 1e-12 {
            let rr = ((lvl.price - entry) * sign) / stop_dist;
            if rr.is_finite() && rr > 0.0 {
                parts.push(format!("{rr:.1}R"));
            }
        }
        if show_prices {
            parts.push(b.plane.price_text(lvl.price));
        }
        let bold = hit && show_hit;
        let Some(text) = fit_level_label(&parts, max_label_width, |s| {
            (b.measure)(s, lvl.font_size, bold)
        }) else {
            return;
        };
        let (x, h_align) = match lvl.text_position.as_str() {
            "left" => (left + 6.0, Align::Start),
            "center" => (middle, Align::Middle),
            _ => (right - 6.0, Align::End),
        };
        b.label(Label {
            text: &text,
            at: pt(x, y - 3.0),
            align: (h_align, Align::End),
            size: lvl.font_size,
            bold,
            colour: lvl.text_color,
            card: None,
        });
    };

    if let Some(be) = be.as_ref() {
        draw_one(
            be,
            Grip::Point(None, Some(PriceKey::BreakEven)),
            hits.be_hit,
        );
    }
    for (i, tp) in tps.iter().enumerate() {
        let hit = hits.targets_hit.get(i).copied().unwrap_or(false);
        draw_one(tp, Grip::Point(None, Some(PriceKey::PartialTarget(i))), hit);
    }
}
