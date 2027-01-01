//! Checks on what an AI asks to draw or change, before anything reaches the chart.
//!
//! A shape the chart cannot show correctly is refused with a reason the AI can act on, never
//! drawn half right or silently corrected.
use crate::analysis::DrawItem;
use serde_json::{Map, Value};
use zt_core::drawings::{Drawing, Kind};
use zt_core::market::Candle;

/// Prices more than this many times away from the loaded candles are refused as typos.
const PRICE_SPREAD: f64 = 3.0;
const FONT_SIZES: std::ops::RangeInclusive<f64> = 6.0..=48.0;
const WIDTHS: std::ops::RangeInclusive<f64> = 0.5..=10.0;
const LINE_STYLES: [&str; 4] = ["solid", "dashed", "dotted", "dash-dot"];
const TEXT_ALIGNS: [&str; 3] = ["left", "center", "right"];
const TEXT_POSITIONS: [&str; 8] = [
    "above", "middle", "below", "left", "center", "right", "top", "bottom",
];
const MOST_TEXT: usize = 200;
const MOST_FIB_LEVELS: usize = 32;
const MOST_POSITION_TARGETS: usize = 4;

/// The keys each kind of draw item takes; anything else is a mistake worth reporting.
fn item_keys(kind: &str) -> Option<&'static [&'static str]> {
    let own: &'static [&'static str] = match kind {
        "zone" | "rectangle" => &[
            "from_time",
            "to_time",
            "extend_right",
            "top",
            "bottom",
            "label",
            "opacity",
        ],
        "level" | "horizontal" | "horizontal-ray" => &["price", "from_time", "label", "style"],
        "trendline" => &["t1", "p1", "t2", "p2", "extend", "label"],
        "fib" | "fib-retracement" => &["t1", "p1", "t2", "p2", "levels"],
        "text" => &["time", "price", "text"],
        "position" | "long-position" | "short-position" => &[
            "side",
            "entry",
            "stop",
            "target",
            "from_time",
            "to_time",
            "targets",
            "partial_tps",
            "be_target",
            "beTarget",
            "profitColor",
            "profit_color",
            "lossColor",
            "loss_color",
            "entryLabel",
            "stopLabel",
            "targetLabel",
        ],
        "arrow" | "marker" => &["time", "price", "direction", "text"],
        "tool" => &["tool", "points", "text"],
        other if zt_core::drawings::Tool::of(other).is_some() => &["points", "text", "label"],
        _ => return None,
    };
    Some(own)
}

/// An alert is `true` or `false` and only goes on a level or trendline; its message is text.
/// Anything else is refused, not quietly dropped.
fn check_alert_fields(
    fields: &serde_json::Map<String, Value>,
    alertable: bool,
) -> Result<(), String> {
    for key in ["alert", "alertEnabled"] {
        let Some(value) = fields.get(key) else {
            continue;
        };
        let on = value
            .as_bool()
            .ok_or_else(|| format!("{key} must be true or false"))?;
        if on && !alertable {
            return Err(format!(
                "{key}: price alerts go only on a level (horizontal line) or a trendline"
            ));
        }
    }
    if let Some(message) = fields.get("alertMessage") {
        let Some(text) = message.as_str() else {
            return Err("alertMessage must be text".into());
        };
        let length = text.chars().count();
        if length > crate::analysis::ALERT_MESSAGE_MOST {
            return Err(format!(
                "alertMessage is {length} characters; keep it to {} or fewer",
                crate::analysis::ALERT_MESSAGE_MOST
            ));
        }
    }
    Ok(())
}

/// Unknown keys on a draw item, named so the AI can fix its call.
pub fn check_item_keys(item: &Value) -> Result<(), String> {
    let Some(map) = item.as_object() else {
        return Err("each item must be an object".into());
    };
    let kind = map
        .get("type")
        .or_else(|| map.get("kind"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let Some(own) = item_keys(&kind) else {
        return Ok(());
    };
    let common = [
        "type",
        "kind",
        "color",
        "fillColor",
        "fillOpacity",
        "lineStyle",
        "width",
        "extendRight",
        "extendLeft",
        "extendFromCurrent",
        "extendBars",
        "extend_bars",
        "textColor",
        "fontSize",
        "font_size",
        "textAlign",
        "textPosition",
        "visibleTimeframes",
        "timeframes",
        "fibLevels",
        "fibSettings",
        "toolOptions",
        "positionSettings",
        "rectangleSettings",
        "alert",
        "alertMessage",
    ];
    check_alert_fields(map, matches!(kind.as_str(), "level" | "trendline"))?;
    let unknown: Vec<&str> = map
        .keys()
        .map(String::as_str)
        .filter(|key| !own.contains(key) && !common.contains(key))
        .collect();
    if unknown.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{kind}: unknown field(s) {}; allowed: {}",
            unknown.join(", "),
            own.iter()
                .chain(common.iter().skip(2))
                .copied()
                .collect::<Vec<_>>()
                .join(", ")
        ))
    }
}

/// `#rrggbb` or `#rrggbbaa`.
pub fn is_hex_colour(text: &str) -> bool {
    text.strip_prefix('#').is_some_and(|digits| {
        matches!(digits.len(), 6 | 8) && digits.bytes().all(|byte| byte.is_ascii_hexdigit())
    })
}

fn colour(name: &str, value: Option<&String>) -> Result<(), String> {
    match value {
        Some(text) if !is_hex_colour(text) => Err(format!(
            "{name} `{text}` must be a hex colour such as #22c55e"
        )),
        _ => Ok(()),
    }
}

fn finite(name: &str, value: f64) -> Result<(), String> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(format!("{name} must be a finite number"))
    }
}

/// What a draw item says, on its own: ranges, sides and words it may use.
pub fn check_draw_item(item: &DrawItem) -> Result<(), String> {
    let font = match item {
        DrawItem::Zone { font_size, .. }
        | DrawItem::Level { font_size, .. }
        | DrawItem::Trendline { font_size, .. }
        | DrawItem::Fib { font_size, .. }
        | DrawItem::Text { font_size, .. }
        | DrawItem::Position { font_size, .. }
        | DrawItem::Arrow { font_size, .. }
        | DrawItem::Tool { font_size, .. } => *font_size,
    };
    if let Some(size) = font.filter(|size| !FONT_SIZES.contains(size)) {
        return Err(format!("font_size {size} must be between 6 and 48"));
    }
    check_style_fields(item.extras())?;
    match item {
        DrawItem::Zone {
            from_time,
            to_time,
            top,
            bottom,
            color,
            opacity,
            ..
        } => {
            finite("from_time", *from_time)?;
            if top <= bottom {
                return Err(format!("zone: top ({top}) must be above bottom ({bottom})"));
            }
            if let Some(to) = to_time {
                if to <= from_time {
                    return Err(format!(
                        "zone: to_time ({to}) must be after from_time ({from_time})"
                    ));
                }
            }
            if let Some(op) = opacity.filter(|op| !(0.0..=1.0).contains(op)) {
                return Err(format!("zone: opacity {op} must be between 0 and 1"));
            }
            colour("zone: color", color.as_ref())
        }
        DrawItem::Level { style, color, .. } => {
            if let Some(style) = style.as_deref().filter(|one| !LINE_STYLES.contains(one)) {
                return Err(format!(
                    "level: style `{style}` must be one of {}",
                    LINE_STYLES.join(", ")
                ));
            }
            colour("level: color", color.as_ref())
        }
        DrawItem::Trendline {
            t1,
            t2,
            extend,
            color,
            ..
        } => {
            if t1 == t2 {
                return Err("trendline: t1 and t2 must differ".into());
            }
            if let Some(extend) = extend
                .as_deref()
                .filter(|one| !["none", "left", "right", "both"].contains(one))
            {
                return Err(format!(
                    "trendline: extend `{extend}` must be none, left, right or both"
                ));
            }
            colour("trendline: color", color.as_ref())
        }
        DrawItem::Fib {
            t1,
            t2,
            p1,
            p2,
            color,
            ..
        } => {
            if t1 == t2 || p1 == p2 {
                return Err("fib: the two points must differ in time and price".into());
            }
            colour("fib: color", color.as_ref())
        }
        DrawItem::Text { text, color, .. } => {
            if text.chars().count() > MOST_TEXT {
                return Err(format!("text: at most {MOST_TEXT} characters"));
            }
            colour("text: color", color.as_ref())
        }
        DrawItem::Position {
            side,
            entry,
            stop,
            target,
            from_time,
            to_time,
            ..
        } => {
            match side.as_str() {
                "long" if !(stop < entry && entry < target) => {
                    return Err(format!(
                        "position: a long needs stop < entry < target (got stop {stop}, entry {entry}, target {target})"
                    ));
                }
                "short" if !(target < entry && entry < stop) => {
                    return Err(format!(
                        "position: a short needs target < entry < stop (got target {target}, entry {entry}, stop {stop})"
                    ));
                }
                "long" | "short" => {}
                other => return Err(format!("position: side `{other}` must be long or short")),
            }
            if let Some(to) = to_time {
                if to <= from_time {
                    return Err(format!(
                        "position: to_time ({to}) must be after from_time ({from_time})"
                    ));
                }
            }
            let check_lvl = |label: &str, obj: &Value, allow_pct: bool| -> Result<(), String> {
                let price = obj
                    .as_f64()
                    .or_else(|| obj.get("price").and_then(Value::as_f64))
                    .ok_or_else(|| format!("position: {label} needs a numeric `price`"))?;
                finite(label, price)?;
                let ok_side = if side == "short" {
                    price < *entry && price >= *target
                } else {
                    price > *entry && price <= *target
                };
                if !ok_side {
                    return Err(format!(
                        "position: {label} price ({price}) must lie between entry ({entry}) and target ({target})"
                    ));
                }
                if let Some(map) = obj.as_object() {
                    if allow_pct {
                        if let Some(pct) = map.get("percent").and_then(Value::as_f64) {
                            if !pct.is_finite() || !(1.0..=100.0).contains(&pct) {
                                return Err(format!(
                                    "position: {label} percent ({pct}) must be between 1 and 100"
                                ));
                            }
                        }
                    }
                    if let Some(w) = map.get("width").and_then(Value::as_f64) {
                        if !w.is_finite() || !(0.25..=10.0).contains(&w) {
                            return Err(format!(
                                "position: {label} width ({w}) must be between 0.25 and 10"
                            ));
                        }
                    }
                    if let Some(st) = map.get("style").and_then(Value::as_str) {
                        if !LINE_STYLES.contains(&st) {
                            return Err(format!(
                                "position: {label} style `{st}` must be solid, dashed, dotted or dash-dot"
                            ));
                        }
                    }
                    for ckey in ["color", "textColor", "text_color"] {
                        if let Some(c) = map.get(ckey).and_then(Value::as_str) {
                            if !is_hex_colour(c) {
                                return Err(format!(
                                    "position: {label} {ckey} `{c}` must be a hex colour"
                                ));
                            }
                        }
                    }
                    if let Some(fs) = map
                        .get("fontSize")
                        .or_else(|| map.get("font_size"))
                        .and_then(Value::as_f64)
                    {
                        if !fs.is_finite() || !FONT_SIZES.contains(&fs) {
                            return Err(format!(
                                "position: {label} fontSize ({fs}) must be between 6 and 48"
                            ));
                        }
                    }
                    for pkey in ["textPosition", "text_position"] {
                        if let Some(pos) = map.get(pkey).and_then(Value::as_str) {
                            if !["left", "center", "right"].contains(&pos) {
                                return Err(format!(
                                    "position: {label} {pkey} `{pos}` must be left, center or right"
                                ));
                            }
                        }
                    }
                }
                Ok(())
            };
            if let Some(be) = item
                .extras()
                .get("be_target")
                .or_else(|| item.extras().get("beTarget"))
                .filter(|v| !v.is_null())
            {
                check_lvl("be_target", be, false)?;
            }
            if let Some(arr) = item
                .extras()
                .get("targets")
                .or_else(|| item.extras().get("partial_tps"))
                .and_then(Value::as_array)
            {
                if arr.len() > MOST_POSITION_TARGETS {
                    return Err(format!(
                        "position: at most {MOST_POSITION_TARGETS} partial targets allowed (got {})",
                        arr.len()
                    ));
                }
                for (i, t) in arr.iter().enumerate() {
                    check_lvl(&format!("targets[{i}]"), t, true)?;
                }
            }
            Ok(())
        }
        DrawItem::Arrow {
            direction, color, ..
        } => {
            if !["up", "down"].contains(&direction.as_str()) {
                return Err(format!("arrow: direction `{direction}` must be up or down"));
            }
            colour("arrow: color", color.as_ref())
        }
        DrawItem::Tool { .. } => crate::analysis_tools::check_tool_item(item),
    }
}

/// The price band the loaded candles allow, wide enough for any real move.
pub fn price_band(candles: &[Candle]) -> Option<(f64, f64)> {
    let low = candles
        .iter()
        .map(|one| one.low)
        .fold(f64::INFINITY, f64::min);
    let high = candles
        .iter()
        .map(|one| one.high)
        .fold(f64::NEG_INFINITY, f64::max);
    (low.is_finite() && high.is_finite() && low > 0.0)
        .then_some((low / PRICE_SPREAD, high * PRICE_SPREAD))
}

/// A price far outside what the chart has ever shown is a typo, not a level.
pub fn check_price_in_band(name: &str, price: f64, band: Option<(f64, f64)>) -> Result<(), String> {
    finite(name, price)?;
    if price <= 0.0 {
        return Err(format!("{name} ({price}) must be above 0"));
    }
    match band {
        Some((low, high)) if price < low || price > high => Err(format!(
            "{name} ({price}) is far outside the chart's prices ({:.6} to {:.6})",
            low * PRICE_SPREAD,
            high / PRICE_SPREAD
        )),
        _ => Ok(()),
    }
}

/// Validates shared style, text, timeframe visibility, Fibonacci level, and tool option fields.
pub fn check_style_fields(fields: &Map<String, Value>) -> Result<(), String> {
    for (key, value) in fields {
        match key.as_str() {
            "color" | "fillColor" | "textColor" => {
                let text = value
                    .as_str()
                    .ok_or_else(|| format!("{key} must be a string"))?;
                if !is_hex_colour(text) {
                    return Err(format!(
                        "{key} `{text}` must be a hex colour such as #22c55e"
                    ));
                }
            }
            "fillOpacity" => {
                let opacity = value.as_f64().ok_or("fillOpacity must be a number")?;
                if !(0.0..=1.0).contains(&opacity) {
                    return Err(format!("fillOpacity {opacity} must be between 0 and 1"));
                }
            }
            "lineStyle" => {
                let style = value.as_str().ok_or("lineStyle must be a string")?;
                if !LINE_STYLES.contains(&style) {
                    return Err(format!(
                        "lineStyle `{style}` must be one of {}",
                        LINE_STYLES.join(", ")
                    ));
                }
            }
            "width" => {
                let width = value.as_f64().ok_or("width must be a number")?;
                if !WIDTHS.contains(&width) {
                    return Err(format!("width {width} must be between 0.5 and 10"));
                }
            }
            "fontSize" => {
                let size = value.as_f64().ok_or("fontSize must be a number")?;
                if !FONT_SIZES.contains(&size) {
                    return Err(format!("fontSize {size} must be between 6 and 48"));
                }
            }
            "textAlign" => {
                let align = value.as_str().ok_or("textAlign must be a string")?;
                if !TEXT_ALIGNS.contains(&align) {
                    return Err(format!(
                        "textAlign `{align}` must be one of {}",
                        TEXT_ALIGNS.join(", ")
                    ));
                }
            }
            "textPosition" => {
                let pos = value.as_str().ok_or("textPosition must be a string")?;
                if !TEXT_POSITIONS.contains(&pos) {
                    return Err(format!(
                        "textPosition `{pos}` must be one of {}",
                        TEXT_POSITIONS.join(", ")
                    ));
                }
            }
            "extendRight" | "extendLeft" | "extendFromCurrent" | "showLabel"
                if !value.is_boolean() =>
            {
                return Err(format!("{key} must be true or false"));
            }
            "extendBars" => match value.as_u64() {
                Some(n) if n <= 5_000 => {}
                _ => return Err("extendBars must be a whole number from 0 to 5000".into()),
            },
            "visibleTimeframes" => {
                if !value.is_null() {
                    let list = value
                        .as_array()
                        .ok_or("visibleTimeframes must be null or a list of timeframes")?;
                    for one in list {
                        let raw = one
                            .as_str()
                            .ok_or("each visibleTimeframes entry must be a string")?;
                        if zt_core::market::Timeframe::parse(raw).is_none() {
                            return Err(format!("unknown timeframe `{raw}` in visibleTimeframes"));
                        }
                    }
                }
            }
            "fibLevels" => check_fib_levels(value)?,
            "fibSettings" | "toolOptions" | "positionSettings" | "rectangleSettings" => {
                let obj = value
                    .as_object()
                    .ok_or_else(|| format!("{key} must be an object"))?;
                for (sub_k, sub_v) in obj {
                    if key == "fibSettings" && sub_k == "levels" {
                        check_fib_levels(sub_v)?;
                    } else if sub_k.to_ascii_lowercase().ends_with("color") {
                        if let Some(hex) = sub_v.as_str() {
                            if !is_hex_colour(hex) {
                                return Err(format!(
                                    "{key}.{sub_k} `{hex}` must be a hex colour such as #22c55e"
                                ));
                            }
                        } else if !sub_v.is_null() {
                            return Err(format!("{key}.{sub_k} must be a hex colour string"));
                        }
                    } else if let Some(n) = sub_v.as_f64() {
                        finite(&format!("{key}.{sub_k}"), n)?;
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn check_fib_levels(value: &Value) -> Result<(), String> {
    let arr = value
        .as_array()
        .ok_or("fibLevels must be a list of numbers or level objects")?;
    if arr.len() > MOST_FIB_LEVELS {
        return Err(format!("fibLevels: at most {MOST_FIB_LEVELS} levels"));
    }
    for (idx, item) in arr.iter().enumerate() {
        if let Some(num) = item.as_f64() {
            finite(&format!("fibLevels[{idx}]"), num)?;
        } else if let Some(obj) = item.as_object() {
            let val = obj
                .get("value")
                .and_then(Value::as_f64)
                .ok_or_else(|| format!("fibLevels[{idx}] requires numeric `value`"))?;
            finite(&format!("fibLevels[{idx}].value"), val)?;
            if let Some(col) = obj.get("color") {
                let hex = col
                    .as_str()
                    .ok_or_else(|| format!("fibLevels[{idx}].color must be a string"))?;
                if !is_hex_colour(hex) {
                    return Err(format!(
                        "fibLevels[{idx}].color `{hex}` must be a hex colour such as #f59e0b"
                    ));
                }
            }
            if let Some(style) = obj.get("lineStyle").and_then(Value::as_str) {
                if !LINE_STYLES.contains(&style) {
                    return Err(format!(
                        "fibLevels[{idx}].lineStyle `{style}` must be one of {}",
                        LINE_STYLES.join(", ")
                    ));
                }
            }
            if let Some(w) = obj.get("width").and_then(Value::as_f64) {
                if !WIDTHS.contains(&w) {
                    return Err(format!(
                        "fibLevels[{idx}].width {w} must be between 0.5 and 10"
                    ));
                }
            }
        } else {
            return Err(format!(
                "fibLevels[{idx}] must be a number or {{value, color?, visible?, lineStyle?, width?}}"
            ));
        }
    }
    Ok(())
}

/// The fields `update_drawing` may change, what each must be, and that the result still
/// makes sense (a box keeps its times in order, a position its stop and target on their sides).
pub fn check_update(
    drawing: &Drawing,
    fields: &Map<String, Value>,
    band: Option<(f64, f64)>,
    times: Option<(f64, f64)>,
) -> Result<(), String> {
    const ALLOWED: [&str; 41] = [
        "price",
        "price2",
        "time",
        "time2",
        "stopPrice",
        "targetPrice",
        "text",
        "color",
        "fillColor",
        "fillOpacity",
        "lineStyle",
        "width",
        "extendRight",
        "extendLeft",
        "extendFromCurrent",
        "extendBars",
        "textColor",
        "fontSize",
        "textAlign",
        "textPosition",
        "showLabel",
        "visibleTimeframes",
        "fibLevels",
        "fibSettings",
        "toolOptions",
        "positionSettings",
        "rectangleSettings",
        "targets",
        "partial_tps",
        "be_target",
        "beTarget",
        "profitColor",
        "profit_color",
        "lossColor",
        "loss_color",
        "entryLabel",
        "stopLabel",
        "targetLabel",
        "alert",
        "alertEnabled",
        "alertMessage",
    ];
    if fields.is_empty() {
        return Err("no fields to change".into());
    }
    let unknown: Vec<&str> = fields
        .keys()
        .map(String::as_str)
        .filter(|key| !ALLOWED.contains(key))
        .collect();
    if !unknown.is_empty() {
        return Err(format!(
            "unknown field(s) {}; allowed: {}",
            unknown.join(", "),
            ALLOWED.join(", ")
        ));
    }
    check_style_fields(fields)?;
    check_alert_fields(fields, zt_core::drawings::alerts::can_alert(drawing))?;
    let kind = drawing.kind();
    for (key, value) in fields {
        match key.as_str() {
            "price" | "price2" | "stopPrice" | "targetPrice" => {
                let price = value
                    .as_f64()
                    .ok_or_else(|| format!("{key} must be a number"))?;
                check_price_in_band(key, price, band)?;
                if matches!(key.as_str(), "stopPrice" | "targetPrice") && kind != Kind::Position {
                    return Err(format!("{key} only applies to a position"));
                }
            }
            "time" | "time2" => {
                let time = value
                    .as_f64()
                    .ok_or_else(|| format!("{key} must be a number (unix seconds)"))?;
                finite(key, time)?;
                if let Some((first, last)) = times {
                    if time < first || time > last {
                        return Err(format!(
                            "{key} ({time}) must be between {first} and {last} (the loaded candles and the allowed bars after them)"
                        ));
                    }
                }
            }
            "text" => {
                let text = value.as_str().ok_or("text must be a string")?;
                if kind == Kind::Text && text.trim().is_empty() {
                    return Err("a text drawing cannot have empty text; delete it instead".into());
                }
                if text.chars().count() > MOST_TEXT {
                    return Err(format!("text: at most {MOST_TEXT} characters"));
                }
            }
            _ => {}
        }
    }
    let number = |key: &str| {
        fields
            .get(key)
            .and_then(Value::as_f64)
            .or_else(|| drawing.number(key))
    };
    if matches!(kind, Kind::Rectangle | Kind::Position) {
        if let (Some(from), Some(to)) = (number("time"), number("time2")) {
            if to <= from {
                return Err(format!("time2 ({to}) must be after time ({from})"));
            }
        }
    }
    if kind == Kind::Position {
        if let (Some(entry), Some(stop), Some(target)) =
            (number("price"), number("stopPrice"), number("targetPrice"))
        {
            let long = target > entry;
            let fine = if long {
                stop < entry
            } else {
                target < entry && entry < stop
            };
            if !fine {
                return Err(format!(
                    "the stop must be on the other side of the entry from the target (entry {entry}, stop {stop}, target {target})"
                ));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use serde_json::json;

    fn position() -> Drawing {
        Drawing::read(&json!({
            "id": "p", "type": "position", "side": "long", "time": 100.0, "time2": 200.0,
            "price": 10.0, "stopPrice": 9.0, "targetPrice": 12.0,
        }))
        .unwrap()
    }

    fn fields(value: Value) -> Map<String, Value> {
        value.as_object().cloned().unwrap()
    }

    #[test]
    fn update_refuses_bad_values_and_unknown_fields() {
        let plan = position();
        let band = Some((3.0, 36.0));
        let times = Some((0.0, 1_000.0));
        for bad in [
            json!({ "price": "abc" }),
            json!({ "nonsense": 1 }),
            json!({}),
            json!({ "time": -5 }),
            json!({ "stopPrice": 13.0 }),
            json!({ "width": 999 }),
            json!({ "fillOpacity": 9 }),
            json!({ "color": "red" }),
            json!({ "lineStyle": "zigzag" }),
            json!({ "price": 1e12 }),
            json!({ "time2": 50.0 }),
        ] {
            assert!(
                check_update(&plan, &fields(bad.clone()), band, times).is_err(),
                "{bad}"
            );
        }
        assert!(check_update(&plan, &fields(json!({ "targetPrice": 13.0 })), band, times).is_ok());
    }

    #[test]
    fn draw_items_refuse_reversed_and_out_of_range_values() {
        let long = DrawItem::Position {
            side: "long".into(),
            entry: 10.0,
            stop: 11.0,
            target: 9.0,
            from_time: 1.0,
            to_time: None,
            extend_bars: None,
            font_size: None,
            extras: Map::new(),
        };
        assert!(check_draw_item(&long).is_err());
        let zone = DrawItem::Zone {
            from_time: 10.0,
            to_time: Some(5.0),
            extend_right: false,
            top: 1.0,
            bottom: 2.0,
            label: None,
            color: Some("red".into()),
            opacity: Some(5.0),
            extend_bars: None,
            font_size: None,
            extras: Map::new(),
        };
        assert!(check_draw_item(&zone).is_err());
        assert!(check_item_keys(&json!({ "type": "zone", "colour": "#fff" })).is_err());
        assert!(check_price_in_band("price", 1e12, Some((1.0, 100.0))).is_err());
    }

    #[test]
    fn alerts_are_refused_where_they_cannot_go() {
        let level = json!({ "type": "level", "price": 1.0, "alert": true, "alertMessage": "hi" });
        assert!(check_item_keys(&level).is_ok());
        let zone =
            json!({ "type": "zone", "from_time": 1.0, "top": 2.0, "bottom": 1.0, "alert": true });
        assert!(check_item_keys(&zone).is_err());
        let off =
            json!({ "type": "zone", "from_time": 1.0, "top": 2.0, "bottom": 1.0, "alert": false });
        assert!(check_item_keys(&off).is_ok());
        let word = json!({ "type": "trendline", "alert": "co" });
        assert!(check_item_keys(&word).is_err());
        let message = json!({ "type": "level", "price": 1.0, "alertMessage": 5 });
        assert!(check_item_keys(&message).is_err());
        let long = "x".repeat(crate::analysis::ALERT_MESSAGE_MOST + 1);
        let too_long = json!({ "type": "level", "price": 1.0, "alertMessage": long });
        let refused = check_item_keys(&too_long).unwrap_err();
        assert!(refused.contains("200"), "{refused}");
        let most = "x".repeat(crate::analysis::ALERT_MESSAGE_MOST);
        let fits = json!({ "type": "level", "price": 1.0, "alertMessage": most });
        assert!(check_item_keys(&fits).is_ok());
    }
}
