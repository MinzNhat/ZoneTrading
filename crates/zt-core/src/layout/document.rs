//! The documents both apps share: a workspace owns one layout, a layout its charts. They stay
//! JSON here, so everything this app does not know yet survives a load and a save.
use super::arrangement::{Arrangement, Block, Shape, Tracks, MOST_CHARTS};
use crate::market::{ChartKind, Timeframe};
use serde_json::{json, Map, Value};

/// Longest workspace or template name, in characters.
pub const NAME_LIMIT: usize = 100;
/// `format` of a layout template file.
pub const TEMPLATE_FORMAT: &str = "zonetrading.layout-template";
/// Largest template file accepted, in bytes.
pub const LARGEST_TEMPLATE: usize = 5 * 1024 * 1024;
/// A chart holds its first symbol here. While it still shows that one, it follows the default.
const AUTO_SYMBOL: &str = "zonetrading.autoSymbol";
const DEFAULT_SYMBOL: &str = "XAUUSD";
/// The old app and Core take no more charts than this in `panes`.
const MOST_PANES: usize = 4;
const CHART_TYPES: [&str; 7] = [
    "candles",
    "heikin-ashi",
    "line",
    "area",
    "bars",
    "bubble",
    "footprint",
];
/// What may leave with a layout out of the old app's account preferences.
const TRAVELLING_PREFERENCES: [&str; 3] = [
    "chartSymbolContextPreferences",
    "activeIndicators",
    "sharedChartType",
];

/// Makes the ids of new documents, written like a random UUID.
#[derive(Clone, Debug)]
pub struct Ids(u64);

impl Ids {
    /// Ids starting from `seed`.
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn number(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    /// A new id.
    pub fn create(&mut self) -> String {
        let (high, low) = (self.number(), self.number());
        format!(
            "{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}",
            high >> 32,
            (high >> 16) & 0xffff,
            high & 0xfff,
            (low >> 48) & 0x3fff | 0x8000,
            low & 0xffff_ffff_ffff
        )
    }
}

/// A name trimmed and cut to [`NAME_LIMIT`] characters.
pub fn clean_name(name: &str) -> String {
    let name: String = name.trim().chars().take(NAME_LIMIT).collect();
    name.trim_end().to_string()
}

/// Equal content: Core may send `5.0` back for a `5`.
pub fn same(one: &Value, other: &Value) -> bool {
    match (one, other) {
        (Value::Number(one), Value::Number(other)) => {
            one == other || one.as_f64().is_some() && one.as_f64() == other.as_f64()
        }
        (Value::Array(one), Value::Array(other)) => {
            one.len() == other.len() && one.iter().zip(other).all(|(one, other)| same(one, other))
        }
        (Value::Object(one), Value::Object(other)) => {
            one.len() == other.len()
                && one
                    .iter()
                    .all(|(key, one)| other.get(key).is_some_and(|other| same(one, other)))
        }
        _ => one == other,
    }
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn is_chart(chart: &Value) -> bool {
    !text(chart, "id").is_empty()
        && !text(chart, "symbol").is_empty()
        && Timeframe::parse(text(chart, "timeframe")).is_some()
        && CHART_TYPES.contains(&text(chart, "chartType"))
}

/// `None` for what the old app would not open either.
fn read_layout(mut layout: Value) -> Option<Value> {
    let shown = Arrangement::parse(text(&layout, "arrangement"))?.count();
    let charts = layout.get("panes")?.as_array()?;
    let ids: Vec<&str> = charts.iter().map(|chart| text(chart, "id")).collect();
    let unique = (1..ids.len()).all(|index| !ids[..index].contains(&ids[index]));
    let fits = (shown..=MOST_PANES).contains(&charts.len());
    let known = layout.get("version")? == 1 && !text(&layout, "id").is_empty();
    if !(known && fits && unique && charts.iter().all(is_chart)) {
        return None;
    }
    if !ids[..shown].contains(&text(&layout, "activePaneId")) {
        layout["activePaneId"] = ids[0].into();
    }
    let name = match clean_name(layout.get("name")?.as_str()?).as_str() {
        "" => "Unnamed Layout".to_string(),
        name => name.to_string(),
    };
    layout["name"] = name.into();
    Some(layout)
}

/// A workspace document; the first version held its charts itself.
pub fn read_workspace(key: &str, mut document: Value) -> Option<Value> {
    let name = clean_name(document.get("name")?.as_str()?);
    if name.is_empty() {
        return None;
    }
    if document.get("version")? == 1 {
        let layout = json!({
            "version": 1,
            "id": format!("layout-{key}"),
            "name": name,
            "arrangement": document.get("layout")?,
            "panes": document.get("panes")?,
            "activePaneId": document.get("activePaneId").cloned().unwrap_or_default(),
        });
        let layout = read_layout(layout)?;
        return Some(json!({ "version": 2, "name": name, "layout": layout }));
    }
    let layout = read_layout(document.get_mut("layout")?.take())?;
    document["layout"] = layout;
    document["name"] = name.into();
    Some(document)
}

/// The document of a new workspace with one chart.
pub fn new_workspace(name: &str, timeframe: Timeframe, ids: &mut Ids) -> Value {
    let chart = ids.create();
    let layout = json!({
        "id": ids.create(),
        "version": 1,
        "name": name,
        "arrangement": "1",
        "activePaneId": chart,
        "panes": [{
            "id": chart,
            "symbol": DEFAULT_SYMBOL,
            "timeframe": timeframe.as_str(),
            "chartType": "candles",
            "showGrid": false,
            "settings": { "showBidLine": false, "showAskLine": false, "extensions": {} },
            "indicators": [],
            "drawings": [],
            "drawingSets": {},
            "viewport": null,
            "extensions": { AUTO_SYMBOL: DEFAULT_SYMBOL },
        }],
        "extensions": {},
    });
    with_layout(name, layout, ids)
}

/// A workspace around a copy of `layout`.
pub fn with_layout(name: &str, mut layout: Value, ids: &mut Ids) -> Value {
    layout["id"] = ids.create().into();
    json!({ "version": 2, "name": name, "layout": layout })
}

/// The charts of a layout, as stored.
pub fn charts(layout: &Value) -> &[Value] {
    let charts = layout.get("panes").and_then(Value::as_array);
    charts.map_or(&[], Vec::as_slice)
}

fn arrangement_of(layout: &Value) -> Arrangement {
    Arrangement::parse(text(layout, "arrangement")).unwrap_or_default()
}

/// A layout drawn on the board. `panes` holds its first four charts in an ordinary arrangement, so
/// the old app and Core still open it; the board and the other charts lie beside them.
const DRAWN: &str = "zonetrading.grid";

struct Drawn<'a> {
    stored: &'a Value,
    shape: Shape,
    more: &'a [Value],
}

/// The arrangement in `panes` for so many drawn charts.
fn base_of(count: usize) -> Arrangement {
    match count {
        0 | 1 => Arrangement::One,
        2 => Arrangement::TwoColumns,
        3 => Arrangement::ThreeColumns,
        _ => Arrangement::Four,
    }
}

/// `None` also when the old app has arranged the charts anew since.
fn drawn_of(layout: &Value) -> Option<Drawn<'_>> {
    let stored = layout.get("extensions")?.get(DRAWN)?;
    let block = |value: &Value| {
        let sides: Option<Vec<usize>> = value
            .as_array()?
            .iter()
            .map(|side| side.as_u64().map(|side| side as usize))
            .collect();
        match *sides?.as_slice() {
            [x, y, wide, tall] => Some(Block { x, y, wide, tall }),
            _ => None,
        }
    };
    let blocks = stored.get("blocks")?.as_array()?.iter().map(block);
    let shape = Shape::drawn(&blocks.collect::<Option<Vec<Block>>>()?)?;
    let more = stored.get("panes")?.as_array()?;
    let base = base_of(shape.count());
    let first = charts(layout).get(..base.count())?;
    let ids: Vec<&str> = first
        .iter()
        .chain(more)
        .map(|one| text(one, "id"))
        .collect();
    let unique = (1..ids.len()).all(|index| !ids[..index].contains(&ids[index]));
    let whole = ids.len() == shape.count() && unique && more.iter().all(is_chart);
    (whole && arrangement_of(layout) == base).then_some(Drawn {
        stored,
        shape,
        more,
    })
}

/// How the charts of a layout are arranged.
pub fn shape_of(layout: &Value) -> Shape {
    match drawn_of(layout) {
        Some(drawn) => drawn.shape,
        None => Shape::preset(arrangement_of(layout)),
    }
}

/// `None` for a layout someone drew.
pub fn preset_of(layout: &Value) -> Option<Arrangement> {
    drawn_of(layout).is_none().then(|| arrangement_of(layout))
}

/// The charts on screen, in the order of their places.
pub fn shown_charts(layout: &Value) -> Vec<&Value> {
    let drawn = drawn_of(layout);
    match (arrangement_of(layout), drawn) {
        (base, Some(drawn)) => {
            let first = charts(layout).iter().take(base.count());
            first.chain(drawn.more).collect()
        }
        (Arrangement::One, None) => vec![active_chart(layout)],
        (more, None) => charts(layout).iter().take(more.count()).collect(),
    }
}

fn active_id(layout: &Value) -> &str {
    let drawn = drawn_of(layout).map(|drawn| text(drawn.stored, "active"));
    match drawn {
        Some(active) if !active.is_empty() => active,
        _ => text(layout, "activePaneId"),
    }
}

fn set_active(layout: &mut Value, id: &str) -> bool {
    let changed = active_id(layout) != id;
    let count = match drawn_of(layout) {
        Some(drawn) => base_of(drawn.shape.count()).count(),
        None => MOST_PANES,
    };
    if drawn_of(layout).is_some() {
        layout["extensions"][DRAWN]["active"] = id.into();
    }
    // Core wants the active chart among the ones it knows to be shown.
    let mut known = charts(layout).iter().take(count);
    let id = if known.any(|chart| text(chart, "id") == id) {
        Value::from(id)
    } else {
        layout["panes"][0]["id"].clone()
    };
    layout["activePaneId"] = id;
    changed
}

/// The place of the active chart among the ones on screen.
pub fn active_place(layout: &Value) -> usize {
    let active = text(active_chart(layout), "id");
    let shown = shown_charts(layout);
    let found = shown.iter().position(|chart| text(chart, "id") == active);
    found.unwrap_or_default()
}

/// Makes the chart at `place` the active one. `false` when nothing changed.
pub fn activate(layout: &mut Value, place: usize) -> bool {
    let shown = shown_charts(layout);
    let Some(id) = shown.get(place).map(|chart| text(chart, "id").to_string()) else {
        return false;
    };
    set_active(layout, &id)
}

/// Further charts beside the first one start with these intervals.
const OTHER_TIMEFRAMES: [&str; 7] = ["5m", "1h", "4h", "1m", "30m", "1d", "15m"];

/// What the old app keeps for its terminal; made when it is not there.
fn terminal(layout: &mut Value) -> &mut Value {
    for path in ["", "/extensions", "/extensions/terminal"] {
        let (key, start) = match path {
            "" => ("extensions", json!({})),
            "/extensions" => ("terminal", json!({ "version": 1 })),
            _ => ("values", json!({})),
        };
        if let Some(parent) = layout.pointer_mut(path).and_then(Value::as_object_mut) {
            let one = parent.entry(key).or_insert(Value::Null);
            if !one.is_object() {
                *one = start;
            }
        }
    }
    &mut layout["extensions"]["terminal"]
}

/// Puts charts into new places, each `Some` the one that was shown there. Charts that leave the
/// screen wait in the archive of the old app and come back from there before new ones are made.
fn arrange(
    layout: &mut Value,
    places: &[Option<usize>],
    arrangement: Arrangement,
    blocks: Option<&[Block]>,
    ids: &mut Ids,
) {
    let active = active_chart(layout).clone();
    let mut shown: Vec<Option<Value>> = shown_charts(layout)
        .into_iter()
        .map(|chart| Some(chart.clone()))
        .collect();
    let mut placed: Vec<Option<Value>> = places
        .iter()
        .map(|place| place.and_then(|place| shown.get_mut(place)?.take()))
        .collect();
    let mut waiting: Vec<Value> = shown.into_iter().flatten().collect();
    let archive = layout.pointer("/extensions/terminal/paneArchive");
    let archive = archive.and_then(Value::as_array).into_iter().flatten();
    for chart in charts(layout).iter().chain(archive) {
        let mut known = placed.iter().flatten().chain(&waiting);
        if is_chart(chart) && !known.any(|one| one["id"] == chart["id"]) {
            waiting.push(chart.clone());
        }
    }
    let mut names = OTHER_TIMEFRAMES
        .iter()
        .cycle()
        .skip(placed.iter().flatten().count() + waiting.len() - 1);
    let mut waiting = waiting.into_iter();
    for place in placed.iter_mut().filter(|place| place.is_none()) {
        *place = waiting.next().or_else(|| {
            let mut chart = active.clone();
            chart["id"] = ids.create().into();
            chart["timeframe"] = (*names.next()?).into();
            chart["viewport"] = Value::Null;
            Some(chart)
        });
    }
    let mut placed: Vec<Value> = placed.into_iter().flatten().collect();
    let stays = placed.iter().any(|chart| chart["id"] == active["id"]);
    let active = if stays { &active } else { &placed[0] };
    let active = text(active, "id").to_string();

    let waiting: Vec<Value> = waiting.take(MOST_CHARTS).collect();
    terminal(layout)["paneArchive"] = waiting.into();
    let more = placed.split_off(arrangement.count().min(placed.len()));
    layout["panes"] = placed.into();
    layout["arrangement"] = arrangement.as_str().into();
    if let Some(blocks) = blocks {
        let blocks: Vec<[usize; 4]> = blocks
            .iter()
            .map(|one| [one.x, one.y, one.wide, one.tall])
            .collect();
        layout["extensions"][DRAWN] = json!({ "version": 1, "blocks": blocks, "panes": more });
    } else if let Some(all) = layout["extensions"].as_object_mut() {
        all.remove(DRAWN);
    }
    set_active(layout, &active);
}

/// Lays the charts out in this arrangement, adding or dropping charts. `false` when nothing changed.
pub fn set_arrangement(layout: &mut Value, arrangement: Arrangement, ids: &mut Ids) -> bool {
    if preset_of(layout) == Some(arrangement) {
        return false;
    }
    let places: Vec<Option<usize>> = match arrangement {
        Arrangement::One => vec![Some(active_place(layout))],
        more => (0..more.count()).map(Some).collect(),
    };
    arrange(layout, &places, arrangement, None, ids);
    true
}

/// Blocks drawn on the board, each with the place its chart had before, if it had one.
pub fn set_drawn(layout: &mut Value, drawn: &[(Block, Option<usize>)], ids: &mut Ids) -> bool {
    let (blocks, places): (Vec<Block>, Vec<Option<usize>>) = drawn.iter().copied().unzip();
    let stays = places.iter().enumerate().all(|(at, one)| *one == Some(at));
    let same = stays && shape_of(layout).blocks() == blocks;
    if same || Shape::drawn(&blocks).is_none() {
        return false;
    }
    let base = base_of(blocks.len());
    arrange(layout, &places, base, Some(&blocks), ids);
    true
}

/// The chart at a place on screen, to be changed.
fn shown_chart_mut(layout: &mut Value, place: usize) -> Option<&mut Value> {
    let shown = shown_charts(layout);
    let id = text(shown.get(place)?, "id").to_string();
    chart_mut(layout, &id)
}

fn chart_mut<'a>(layout: &'a mut Value, id: &str) -> Option<&'a mut Value> {
    let here = charts(layout).iter().any(|chart| text(chart, "id") == id);
    let all = if here {
        layout.get_mut("panes")?
    } else {
        layout
            .get_mut("extensions")?
            .get_mut(DRAWN)?
            .get_mut("panes")?
    };
    let mut all = all.as_array_mut()?.iter_mut();
    all.find(|chart| text(chart, "id") == id)
}

/// Two charts change places; every other one stays where it is.
pub fn swap_charts(layout: &mut Value, from: usize, to: usize) -> bool {
    let shown = shown_charts(layout);
    let (Some(one), Some(other)) = (shown.get(from), shown.get(to)) else {
        return false;
    };
    let (one, other) = ((*one).clone(), (*other).clone());
    if from == to {
        return false;
    }
    let active = active_id(layout).to_string();
    // Both are found before the first is written, while every id is still there once.
    if let Some(place) = shown_chart_mut(layout, from) {
        *place = Value::Null;
    }
    let other_id = text(&other, "id").to_string();
    if let Some(place) = chart_mut(layout, &other_id) {
        *place = one;
    }
    if let Some(place) = chart_mut(layout, "") {
        *place = other;
    }
    set_active(layout, &active);
    true
}

const TRACKS: &str = "multi-chart-layout-tracks";

fn stored_tracks(layout: &Value) -> &str {
    let values = layout.pointer("/extensions/terminal/values");
    values.map_or("", |values| text(values, TRACKS))
}

/// Sizes of the columns and rows of a layout.
pub fn tracks_of(layout: &Value) -> Tracks {
    let shape = shape_of(layout);
    let stored = match drawn_of(layout) {
        Some(drawn) => {
            let shares = |name: &str| -> Option<Vec<f64>> {
                let values = drawn.stored.get(name)?.as_array()?;
                values.iter().map(Value::as_f64).collect()
            };
            shares("columns")
                .zip(shares("rows"))
                .map(|(columns, rows)| Tracks { columns, rows })
                .filter(|tracks| tracks.fits(&shape))
        }
        None => Tracks::read(stored_tracks(layout), arrangement_of(layout)),
    };
    stored.unwrap_or_else(|| shape.tracks().clone())
}

/// Sets the sizes of the columns and rows. `false` when nothing changed.
pub fn set_tracks(layout: &mut Value, tracks: &Tracks) -> bool {
    if tracks_of(layout) == *tracks {
        return false;
    }
    if drawn_of(layout).is_some() {
        let stored = &mut layout["extensions"][DRAWN];
        stored["columns"] = json!(tracks.columns);
        stored["rows"] = json!(tracks.rows);
        return true;
    }
    let stored = tracks.write(stored_tracks(layout), arrangement_of(layout));
    terminal(layout)["values"][TRACKS] = stored.into();
    true
}

/// The active chart of a layout.
pub fn active_chart(layout: &Value) -> &Value {
    let active = active_id(layout);
    let more = drawn_of(layout).map_or(&[][..], |drawn| drawn.more);
    let mut all = charts(layout).iter().chain(more);
    let found = all.find(|chart| text(chart, "id") == active);
    found.or(charts(layout).first()).unwrap_or(&Value::Null)
}

fn active_chart_mut(layout: &mut Value) -> Option<&mut Map<String, Value>> {
    let active = active_id(layout).to_string();
    chart_mut(layout, &active)?.as_object_mut()
}

/// Empty while the chart follows the default symbol.
pub fn symbol_of(chart: &Value) -> &str {
    let symbol = text(chart, "symbol");
    let automatic = chart
        .get("extensions")
        .map_or("", |all| text(all, AUTO_SYMBOL));
    if symbol == automatic {
        ""
    } else {
        symbol
    }
}

/// Interval of a chart, when it has a known one.
pub fn timeframe_of(chart: &Value) -> Option<Timeframe> {
    Timeframe::parse(text(chart, "timeframe"))
}

/// The drawings kept with the chart at a place, and a name for that chart with its symbol.
pub fn drawings_at(layout: &Value, place: usize) -> Option<(String, &Value)> {
    let chart = *shown_charts(layout).get(place)?;
    let key = format!("{}/{}", text(chart, "id"), symbol_of(chart));
    Some((key, chart.get("drawings").unwrap_or(&Value::Null)))
}

/// The symbol and drawings of every chart on screen in a layout that has any.
pub fn all_drawings(layout: &Value) -> Vec<(String, Vec<Value>)> {
    shown_charts(layout)
        .into_iter()
        .filter_map(|chart| {
            let list = chart.get("drawings")?.as_array()?;
            (!list.is_empty()).then(|| (symbol_of(chart).to_string(), list.clone()))
        })
        .collect()
}

/// The indicators of the chart at this place, and whose they are.
pub fn indicators_at(layout: &Value, place: usize) -> Option<(&str, &Value)> {
    let chart = *shown_charts(layout).get(place)?;
    let indicators = chart.get("indicators").unwrap_or(&Value::Null);
    Some((text(chart, "id"), indicators))
}

/// Sets the indicators of the chart at `place`. `false` when nothing changed.
pub fn set_indicators(layout: &mut Value, place: usize, indicators: Vec<Value>) -> bool {
    let Some(chart) = shown_chart_mut(layout, place) else {
        return false;
    };
    let indicators = Value::Array(indicators);
    let changed = chart.get("indicators") != Some(&indicators);
    chart["indicators"] = indicators;
    changed
}

/// Sets the drawings of the chart at `place`. `false` when nothing changed.
pub fn set_drawings(layout: &mut Value, place: usize, drawings: Vec<Value>) -> bool {
    let Some(chart) = shown_chart_mut(layout, place) else {
        return false;
    };
    let drawings = Value::Array(drawings);
    let changed = !same(&chart["drawings"], &drawings);
    chart["drawings"] = drawings;
    changed
}

/// Each symbol keeps its own drawings; the view of the last one means nothing for the next.
pub fn set_symbol(layout: &mut Value, symbol: &str) -> bool {
    let Some(chart) = active_chart_mut(layout) else {
        return false;
    };
    let last = chart.get("symbol").and_then(Value::as_str);
    let last = last.unwrap_or_default().to_string();
    if last == symbol {
        return false;
    }
    let drawings = chart.remove("drawings").unwrap_or_else(|| json!([]));
    let sets = chart.entry("drawingSets").or_insert_with(|| json!({}));
    if !sets.is_object() {
        *sets = json!({});
    }
    sets[last] = drawings;
    let drawings = sets.get(symbol).cloned().unwrap_or_else(|| json!([]));
    chart.insert("drawings".into(), drawings);
    chart.insert("symbol".into(), symbol.into());
    chart.insert("viewport".into(), Value::Null);
    true
}

/// Sets the interval of the active chart. `false` when nothing changed.
pub fn set_timeframe(layout: &mut Value, timeframe: Timeframe) -> bool {
    let Some(chart) = active_chart_mut(layout) else {
        return false;
    };
    let name = Value::from(timeframe.as_str());
    chart.insert("timeframe".into(), name.clone()) != Some(name)
}

/// `None` for a kind this app cannot draw yet.
pub fn kind_of(chart: &Value) -> Option<ChartKind> {
    ChartKind::parse(text(chart, "chartType"))
}

/// Sets the chart type of the active chart. `false` when nothing changed.
pub fn set_kind(layout: &mut Value, kind: ChartKind) -> bool {
    let Some(chart) = active_chart_mut(layout) else {
        return false;
    };
    let name = Value::from(kind.as_str());
    chart.insert("chartType".into(), name.clone()) != Some(name)
}

/// The old app's account preferences and its one-click trading switch stay at home.
fn without_preferences(layout: &mut Value) {
    let values = layout.pointer_mut("/extensions/terminal/values");
    let Some(values) = values.and_then(Value::as_object_mut) else {
        return;
    };
    values.retain(|key, value| {
        if key.starts_with("opencharts:one-click:") {
            return false;
        }
        if key != "trader_prefs" && !key.starts_with("trader_prefs:") {
            return true;
        }
        let stored = value
            .as_str()
            .and_then(|text| serde_json::from_str(text).ok());
        let Some(Value::Object(mut stored)) = stored else {
            return false;
        };
        stored.retain(|name, _| TRAVELLING_PREFERENCES.contains(&name.as_str()));
        *value = Value::Object(stored.clone()).to_string().into();
        !stored.is_empty()
    });
}

/// A template of this layout, without the account's own preferences.
pub fn template(name: &str, layout: &Value) -> Value {
    let mut layout = layout.clone();
    without_preferences(&mut layout);
    json!({ "format": TEMPLATE_FORMAT, "version": 1, "name": clean_name(name), "layout": layout })
}

/// A template as it is kept; `None` unless it is a known format with a name.
pub fn read_template(value: Value) -> Option<Value> {
    let name = clean_name(value.get("name")?.as_str()?);
    let known = text(&value, "format") == TEMPLATE_FORMAT && value.get("version")? == 1;
    if !known || name.is_empty() {
        return None;
    }
    let layout = read_layout(value.get("layout")?.clone())?;
    Some(template(&name, &layout))
}

/// Why a template file was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileProblem {
    /// Larger than [`LARGEST_TEMPLATE`].
    TooLarge,
    /// Not a template this app reads.
    Invalid,
}

/// Reads a file of either app.
pub fn read_template_file(bytes: &[u8]) -> Result<Value, FileProblem> {
    if bytes.len() > LARGEST_TEMPLATE {
        return Err(FileProblem::TooLarge);
    }
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let value = serde_json::from_slice(bytes).ok();
    value.and_then(read_template).ok_or(FileProblem::Invalid)
}

/// A file name for a template of this name.
pub fn file_name(name: &str) -> String {
    let keep = |one: char| one.is_alphanumeric() || " _-".contains(one);
    let name: String = name
        .chars()
        .map(|one| if keep(one) { one } else { '_' })
        .collect();
    let name = if name.is_empty() { "layout" } else { &name };
    format!("{name}.zonetrading.json")
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::arrangement::Axis;
    use super::*;

    fn layout() -> Value {
        let mut ids = Ids::new(7);
        let timeframe = Timeframe::parse("15m").unwrap();
        new_workspace("One", timeframe, &mut ids)["layout"].take()
    }

    #[test]
    fn ids_look_random_and_never_repeat() {
        let mut ids = Ids::new(1);
        let (one, other) = (ids.create(), ids.create());
        assert_ne!(one, other);
        assert_eq!(one.len(), 36);
        assert_eq!(one.as_bytes()[14], b'4');
        assert!(b"89ab".contains(&one.as_bytes()[19]));
    }

    #[test]
    fn unknown_content_survives() {
        let mut document = json!({ "version": 2, "name": " One ", "later": 1, "layout": layout() });
        document["layout"]["panes"][0]["future"] = json!({ "a": [1, 2.5] });
        let read = read_workspace("k", document.clone()).unwrap();
        assert_eq!(read["name"], "One");
        assert_eq!(read["later"], 1);
        assert_eq!(read["layout"], document["layout"]);
    }

    #[test]
    fn the_first_version_is_lifted_and_broken_ones_are_refused() {
        let charts = layout()["panes"].clone();
        let old = json!({ "version": 1, "name": "Old", "layout": "1", "panes": charts });
        let read = read_workspace("k", old).unwrap();
        assert_eq!(read["layout"]["id"], "layout-k");
        assert_eq!(read["layout"]["activePaneId"], charts[0]["id"]);

        for (path, value) in [
            ("/arrangement", json!("4")),
            ("/panes/0/timeframe", json!("7m")),
            ("/panes/0/chartType", json!("cloud")),
            ("/version", json!(9)),
        ] {
            let mut broken = layout();
            *broken.pointer_mut(path).unwrap() = value;
            let document = json!({ "version": 2, "name": "One", "layout": broken });
            assert_eq!(read_workspace("k", document), None, "{path}");
        }
    }

    #[test]
    fn charts_come_back_after_one_was_shown_alone() {
        let mut ids = Ids::new(3);
        let mut layout = layout();
        let first = layout["panes"][0]["id"].clone();
        assert!(set_arrangement(
            &mut layout,
            Arrangement::ThreeLeft,
            &mut ids
        ));
        let names = |layout: &Value| -> Vec<String> {
            let shown = shown_charts(layout).into_iter();
            shown.map(|one| text(one, "timeframe").into()).collect()
        };
        assert_eq!(names(&layout), ["15m", "5m", "1h"]);
        assert_eq!(layout["activePaneId"], first);
        assert!(activate(&mut layout, 1) && !activate(&mut layout, 7));
        assert!(set_symbol(&mut layout, "binance:BTCUSDT"));

        assert!(set_arrangement(&mut layout, Arrangement::One, &mut ids));
        assert_eq!(names(&layout), ["5m"]);
        assert_eq!(charts(&layout).len(), 1);
        assert!(set_arrangement(&mut layout, Arrangement::Four, &mut ids));
        assert_eq!(names(&layout)[..3], ["5m", "15m", "1h"]);
        assert_eq!(symbol_of(shown_charts(&layout)[0]), "binance:BTCUSDT");

        assert!(swap_charts(&mut layout, 0, 2) && !swap_charts(&mut layout, 0, 4));
        assert_eq!(names(&layout)[..3], ["1h", "15m", "5m"]);
        assert_eq!(active_place(&layout), 2);

        let tracks = Tracks {
            columns: vec![2.0, 1.0],
            rows: vec![1.0, 1.0],
        };
        assert!(set_tracks(&mut layout, &tracks) && !set_tracks(&mut layout, &tracks));
        let document = json!({ "version": 2, "name": "One", "layout": layout });
        let read = read_workspace("k", document).unwrap();
        assert_eq!(tracks_of(&read["layout"]), tracks);
    }

    #[test]
    fn a_drawn_layout_stays_readable_for_the_old_app() {
        let mut ids = Ids::new(5);
        let mut layout = layout();
        let first = layout["panes"][0]["id"].clone();
        let block = |x| Block {
            x,
            y: 0,
            wide: 1,
            tall: 16,
        };
        let blocks: Vec<(Block, Option<usize>)> =
            (0..6).map(|x| (block(x), (x == 5).then_some(0))).collect();
        assert!(set_drawn(&mut layout, &blocks, &mut ids));
        let ids_of = |layout: &Value| -> Vec<Value> {
            let shown = shown_charts(layout).into_iter();
            shown.map(|one| one["id"].clone()).collect()
        };
        let before = ids_of(&layout);
        assert_eq!((before.len(), &before[5]), (6, &first));
        // What Core and the old app check.
        assert_eq!(charts(&layout).len(), 4);
        assert_eq!(layout["arrangement"], "4");
        assert_eq!(layout["activePaneId"], before[0]);
        assert_eq!((active_place(&layout), shape_of(&layout).count()), (5, 6));

        assert!(set_symbol(&mut layout, "binance:BTCUSDT"));
        assert_eq!(symbol_of(shown_charts(&layout)[5]), "binance:BTCUSDT");
        assert!(swap_charts(&mut layout, 5, 1));
        let after = ids_of(&layout);
        assert_eq!((&after[1], &after[5]), (&before[5], &before[1]));
        assert_eq!((&after[0], &after[2..5]), (&before[0], &before[2..5]));
        assert_eq!(
            (active_place(&layout), &layout["activePaneId"]),
            (1, &first)
        );

        let tracks = tracks_of(&layout).dragged(Axis::Columns, 0, 0.1);
        assert!(set_tracks(&mut layout, &tracks));
        let document = json!({ "version": 2, "name": "One", "layout": layout });
        let read = read_workspace("k", document).unwrap();
        assert_eq!(tracks_of(&read["layout"]), tracks);
        assert_eq!(preset_of(&read["layout"]), None);

        // Arranged by the old app since.
        let mut old = layout.clone();
        old["arrangement"] = "2-rows".into();
        assert_eq!(shown_charts(&old).len(), 2);

        assert!(set_arrangement(&mut layout, Arrangement::One, &mut ids));
        assert_eq!(ids_of(&layout), [first]);
        assert_eq!(preset_of(&layout), Some(Arrangement::One));
        assert!(set_drawn(&mut layout, &blocks, &mut ids));
        let mut back = ids_of(&layout);
        back.sort_by_key(Value::to_string);
        let mut all = before;
        all.sort_by_key(Value::to_string);
        assert_eq!(back, all);
    }

    #[test]
    fn a_symbol_keeps_its_drawings() {
        let mut layout = layout();
        assert_eq!(symbol_of(active_chart(&layout)), "");
        layout["panes"][0]["drawings"] = json!([{ "id": "a" }]);
        assert!(set_symbol(&mut layout, "binance:BTCUSDT"));
        assert!(!set_symbol(&mut layout, "binance:BTCUSDT"));
        assert_eq!(symbol_of(active_chart(&layout)), "binance:BTCUSDT");
        assert_eq!(layout["panes"][0]["drawings"], json!([]));
        assert!(set_symbol(&mut layout, DEFAULT_SYMBOL));
        assert_eq!(layout["panes"][0]["drawings"], json!([{ "id": "a" }]));
    }

    #[test]
    fn a_template_leaves_preferences_at_home() {
        let mut layout = layout();
        let stored = json!({ "theme": "dark", "activeIndicators": [1] }).to_string();
        layout["extensions"]["terminal"] = json!({ "values": {
            "opencharts:one-click:7": "1",
            "trader_prefs": "{\"theme\":\"dark\"}",
            "trader_prefs:7": stored,
            "other": "kept",
        }});
        let file = template("My view", &layout).to_string();
        let read = read_template_file(file.as_bytes()).unwrap();
        let values = &read["layout"]["extensions"]["terminal"]["values"];
        let kept = json!({ "trader_prefs:7": "{\"activeIndicators\":[1]}", "other": "kept" });
        assert_eq!(*values, kept);
        assert_eq!(read_template_file(b"{}"), Err(FileProblem::Invalid));
        let large = vec![b' '; LARGEST_TEMPLATE + 1];
        assert_eq!(read_template_file(&large), Err(FileProblem::TooLarge));
        assert_eq!(file_name("Vàng: 1/2"), "Vàng_ 1_2.zonetrading.json");
    }

    #[test]
    fn numbers_compare_by_value() {
        assert!(same(&json!({ "a": [5] }), &json!({ "a": [5.0] })));
        assert!(!same(&json!({ "a": 5 }), &json!({ "a": 5, "b": 1 })));
        // A price must come back from a load and a save to the last digit.
        for step in 1..2_000 {
            let price = 1.0 / f64::from(step) * 34_567.891;
            let read: Value = serde_json::from_str(&json!(price).to_string()).unwrap();
            assert_eq!(read.as_f64(), Some(price));
        }
    }
}
