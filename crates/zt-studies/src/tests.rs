//! Crate-level registry and indicator tests.

use crate::*;
use serde_json::json;
use zt_core::{
    drawings::read_colour,
    layout::Ids,
    market::{Candle, UtcSeconds},
};

fn candles(count: i64) -> Vec<Candle> {
    let one = |at: i64| Candle {
        time: UtcSeconds::new(60 + at * 60).unwrap(),
        open: at as f64,
        high: at as f64 + 2.0,
        low: at as f64 - 1.0,
        close: at as f64 + 1.0,
        volume: 1.0,
    };
    (0..count).map(one).collect()
}

#[test]
fn every_indicator_draws_its_lines_for_each_candle() {
    let (mut ids, candles) = (Ids::new(1), candles(80));
    for definition in ALL.iter().filter(|one| one.kind == Kind::Lines) {
        let plots = Indicator::new(definition, &mut ids).plots(&candles);
        assert_eq!(plots.len(), definition.lines.len(), "{}", definition.id);
        for plot in plots {
            assert_eq!(plot.values.len(), candles.len());
            // The lagging line of Ichimoku is the close of candles still to come.
            if plot.name != "lagging" {
                assert!(plot.values[79].is_finite(), "{}", definition.id);
            }
        }
    }
}

#[test]
fn unknown_and_newer_ones_are_kept_and_draw_nothing() {
    let saved = json!([
        { "id": "a", "definitionId": "ict.fvg", "version": 1, "inputs": { "x": [1] }, "style": {} },
        { "id": "b", "definitionId": "builtin.sma", "version": 9, "inputs": {}, "style": {} },
    ]);
    let all = read_all(&saved);
    for (one, kept) in all.iter().zip(saved.as_array().unwrap()) {
        assert!(one.plots(&candles(30)).is_empty());
        assert_eq!(one.value(), *kept);
    }
}

#[test]
fn a_change_leaves_the_others_alone() {
    let mut ids = Ids::new(1);
    let list = json!(["RSI 14", { "id": "a", "definitionId": "x", "version": 1 }]);
    let all = change(&list, Change::Add(&ALL[0]), &mut ids);
    let all = change(&all.into(), Change::Enable("a".into(), false), &mut ids);
    assert_eq!((all.len(), &all[0]), (3, &json!("RSI 14")));
    assert_eq!(all[1]["enabled"], json!(false));
    let mine = all[2]["id"].as_str().unwrap().to_string();
    let all = change(&all.into(), Change::Remove(mine), &mut ids);
    assert_eq!(all.len(), 2);
}

#[test]
fn intervals_are_stored_as_in_the_old_app() {
    let mut one = Indicator::new(&ALL[0], &mut Ids::new(1));
    assert!(one.is_shown("M5"));
    one.show_on(Some(vec!["H1"]));
    assert!(one.is_shown("H1") && !one.is_shown("M5"));
    one.show_on(Some(Vec::new()));
    assert_eq!(
        one.value().pointer("/extensions/visibility/timeframes"),
        Some(&json!(["none"]))
    );
    assert!(!one.is_shown("H1"));
    one.show_on(None);
    assert_eq!(one.value()["extensions"], json!({}));
    one.enable(false);
    assert!(!one.is_shown("H1"));
}

#[test]
fn the_signal_keeps_its_colour() {
    let mut one = Indicator::new(definition("builtin.macd").unwrap(), &mut Ids::new(1));
    one.put("style", "color", "#ff0000".into());
    let plots = one.plots(&candles(60));
    assert_eq!(plots[0].colour, plots[2].colour);
    assert_eq!(Some(plots[1].colour), read_colour("#f59e0b"));
}
