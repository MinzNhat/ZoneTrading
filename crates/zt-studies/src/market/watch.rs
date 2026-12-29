//! Volume Watch of the old app: for each chosen interval, the last structure break on closed
//! candles and the last liquidity bubble, with its volume, age and whether its candle closed.
use super::{
    bubbles::{bubbles, Rules as BubbleRules},
    colour, list,
    structure::{breaks, Rules},
    switch, Scene, Table, DETECTION, VISUALS,
};
use crate::{Definition, Indicator, Input, Kind, Place, Setting};
use zt_core::market::Candle;

/// The intervals the old app can watch, by name and seconds.
pub const FRAMES: [(&str, i64); 24] = [
    ("S1", 1),
    ("S5", 5),
    ("S15", 15),
    ("S30", 30),
    ("M1", 60),
    ("M2", 120),
    ("M3", 180),
    ("M4", 240),
    ("M5", 300),
    ("M6", 360),
    ("M10", 600),
    ("M12", 720),
    ("M15", 900),
    ("M20", 1200),
    ("M30", 1800),
    ("H1", 3600),
    ("H2", 7200),
    ("H3", 10_800),
    ("H4", 14_400),
    ("H6", 21_600),
    ("H8", 28_800),
    ("H12", 43_200),
    ("D1", 86_400),
    ("W1", 604_800),
];

const USUAL_FRAMES: &str = "M1,M2,M3,M5,M6,M10,M15,M30,H1,H4,D1";

/// The watched intervals in the order written; unknown names are left out.
pub fn frames(one: &Indicator) -> Vec<(&'static str, i64)> {
    let text = one.word("timeframes").to_uppercase();
    let mut chosen = Vec::new();
    for name in text
        .split([',', ';', ' ', '\t'])
        .filter(|one| !one.is_empty())
    {
        if let Some(found) = FRAMES.iter().find(|one| one.0 == name) {
            if !chosen.contains(found) {
                chosen.push(*found);
            }
        }
    }
    chosen
}

const CORNERS: (&[&str], &[&str]) = (
    &["top-left", "top-right", "bottom-left", "bottom-right"],
    &[
        "studyTopLeft",
        "studyTopRight",
        "studyBottomLeft",
        "studyBottomRight",
    ],
);

const fn whole(key: &'static str, label: &'static str, usual: f64, most: f64) -> Input {
    Input {
        key,
        label,
        group: DETECTION,
        setting: Setting::Number {
            usual,
            least: 0.0,
            most,
            whole: true,
        },
    }
}

/// The volume watch study.
pub const DEFINITION: Definition = Definition {
    id: "zonetrading.volume-watch",
    name: "Volume Watch · Multi-timeframe",
    version: 1,
    place: Place::Chart,
    kind: Kind::Watch,
    lines: &[],
    alone: true,
    inputs: &[
        whole("pivotLength", "studyPivotLength", 3.0, 25.0),
        whole("sourceLimit", "studySourceLimit", 15.0, 100.0),
        switch("keepHistory", "studyKeepBubbles", true, DETECTION),
        switch("dedupePerBar", "studyDedupe", true, DETECTION),
        whole("historyBars", "studyHistoryBars", 550.0, 2000.0),
        whole("freshBars", "studyFreshBars", 2.0, 50.0),
        switch("confirmedOnly", "studyConfirmedOnly", false, DETECTION),
        switch("notify", "studyWatchNotify", false, VISUALS),
        Input {
            key: "timeframes",
            label: "studyTimeframes",
            group: DETECTION,
            setting: Setting::Words(USUAL_FRAMES),
        },
        colour("bullColor", "studyBullColor", "#089981"),
        colour("bearColor", "studyBearColor", "#f23645"),
        list("position", "studyPosition", "top-left", CORNERS, VISUALS),
    ],
};

/// A volume in few characters, as `Intl.NumberFormat` writes it compactly.
pub fn compact(value: f64) -> String {
    let (number, unit) = match value {
        one if one >= 1e9 => (one / 1e9, "B"),
        one if one >= 1e6 => (one / 1e6, "M"),
        one if one >= 1e3 => (one / 1e3, "K"),
        one => (one, ""),
    };
    let rounded = (number * 10.0).round() / 10.0;
    format!("{rounded}{unit}")
}

/// One row: the candles of an interval up to `now`.
fn row(history: &[Candle], seconds: i64, now: i64, one: &Indicator) -> (Vec<(String, i32)>, bool) {
    let keep = one.number("historyBars").max(120.0) as usize;
    let history = &history[history.len().saturating_sub(keep)..];
    let visible: Vec<Candle> = history
        .iter()
        .filter(|bar| bar.time.value() <= now)
        .copied()
        .collect();
    let open = visible
        .last()
        .is_some_and(|bar| bar.time.value() + seconds > now);
    let confirmed = &visible[..visible.len() - usize::from(open)];
    let bars = if one.flag("confirmedOnly") {
        confirmed
    } else {
        &visible[..]
    };
    let length = one.number("pivotLength").clamp(1.0, 25.0) as usize;
    let rules = BubbleRules {
        pivot_length: length,
        source_limit: one.number("sourceLimit").clamp(1.0, 100.0) as usize,
        keep_history: one.flag("keepHistory"),
        dedupe: one.flag("dedupePerBar"),
    };
    let bubble = bubbles(bars, &rules).last().copied();
    let structure = Rules {
        length,
        buffer: 0.05,
        body: 0.6,
        ratio: 0.55,
        sweep_window: 20,
        require_sweep: false,
        internal: false,
        displacement: true,
    };
    let last = breaks(confirmed, &structure).last().copied();
    let none = || ("—".to_string(), 0);
    let structure = last.map_or_else(none, |one| {
        let arrow = if one.direction == 1 { '↑' } else { '↓' };
        let kind = if one.turn { "MSS" } else { "MSB" };
        (format!("{arrow} {kind}"), i32::from(one.direction))
    });
    let Some(bubble) = bubble else {
        return (vec![structure, none(), none(), none(), none()], false);
    };
    let direction = i32::from(bubble.direction);
    let age = visible.len().saturating_sub(1 + bubble.index);
    let closed = bars[bubble.index].time.value() + seconds <= now;
    let word = if direction == 1 {
        "studyBull"
    } else {
        "studyBear"
    };
    let cells = vec![
        structure,
        (word.to_string(), direction),
        (compact(bubble.volume), direction),
        (age.to_string(), 0),
        ((if closed { "✓" } else { "studyLive" }).to_string(), 0),
    ];
    (cells, age as f64 <= one.number("freshBars"))
}

/// The table over the fetched candles of each interval; one not fetched yet says so.
pub fn scene(one: &Indicator, symbol: &str, frames: &[(i64, Vec<Candle>)], now: i64) -> Scene {
    let chosen = self::frames(one);
    let mut table = Table {
        corner: one.word("position").to_string(),
        title: vec!["studyWatchTitle".into(), symbol.to_string()],
        head: [
            "TF",
            "studyStructure",
            "studyBubble",
            "studyVolume",
            "studyAge",
            "studyClosed",
        ]
        .map(String::from)
        .to_vec(),
        rows: Vec::new(),
        fresh: Vec::new(),
        grid: None,
    };
    if chosen.is_empty() {
        table.rows.push(vec![("studyInvalidTimeframes".into(), 0)]);
        table.fresh.push(false);
    }
    for (name, seconds) in chosen {
        let found = frames.iter().find(|one| one.0 == seconds);
        let (cells, fresh) = match found {
            Some((_, history)) if !history.is_empty() => row(history, seconds, now, one),
            _ => (vec![("studyLoading".into(), 0)], false),
        };
        let mut all = vec![(name.to_string(), 0)];
        all.extend(cells);
        table.rows.push(all);
        table.fresh.push(fresh);
    }
    Scene {
        table: Some(table),
        ..Scene::default()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::market::waves;
    use zt_core::layout::Ids;

    #[test]
    fn each_watched_interval_has_a_row() {
        let one = Indicator::new(&DEFINITION, &mut Ids::new(1));
        assert_eq!(frames(&one).len(), 11);
        let candles = waves();
        let now = candles.last().unwrap().time.value() + 60;
        let scene = scene(&one, "X", &[(60, candles)], now);
        let table = scene.table.unwrap();
        assert_eq!(table.rows.len(), 11);
        assert_eq!(table.rows[0].len(), 6);
        assert_eq!(table.rows[1][1].0, "studyLoading");
        assert_eq!(compact(2_753.0), "2.8K");
    }
}
