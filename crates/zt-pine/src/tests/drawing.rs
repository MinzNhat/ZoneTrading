//! Pure Pine drawing and `zt.position` tests (scene and pine_view tests live in `zt-studies`).
use super::{candles, output};

#[test]
fn week_of_year_and_trading_day() {
    let found = output(
        "indicator(\"x\")
plot(weekofyear)
plot(time_tradingday)
plot(weekofyear(timestamp(2021, 1, 3, 12, 0)))
plot(weekofyear(timestamp(2024, 12, 30, 12, 0)))",
    );
    let at = |plot: usize| *found.plots[plot].values.last().expect("a value");
    assert!((1.0..=53.0).contains(&at(0)));
    assert_eq!(at(1) % 86_400_000.0, 0.0);
    // 3 Jan 2021 belongs to ISO week 53 of 2020, 30 Dec 2024 to week 1 of 2025.
    assert_eq!(at(2), 53.0);
    assert_eq!(at(3), 1.0);
}

#[test]
fn zt_position_infers_side_and_computes_target_from_reward_risk() {
    let found = output(
        "//@version=6
indicator(\"rr\", overlay = true)
if barstate.islast
    zt.position.new(entry = 100.0, stop = 90.0, reward_risk = 2.5)
    zt.position.new(entry = 100.0, stop = 115.0, reward_risk = 3.0)",
    );
    let items: Vec<_> = found.positions.iter().flatten().collect();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].side, "long");
    assert!((items[0].target - 125.0).abs() < 1e-9);
    assert_eq!(items[1].side, "short");
    assert!((items[1].target - 55.0).abs() < 1e-9);
}

#[test]
fn zt_position_setters_getters_copy_delete_and_all() {
    let found = output(
        "//@version=6
indicator(\"ops\", overlay = true)
var zt.position p = na
var array<zt.position> list = array.new<zt.position>()
if barstate.islast
    p := zt.position.new(entry = 100.0, stop = 95.0, target = 110.0, x1 = bar_index - 10, x2 = bar_index)
    zt.position.set_entry(p, 102.0)
    zt.position.set_stop(p, 97.0)
    zt.position.set_target(p, 117.0)
    zt.position.set_x1(p, bar_index - 12)
    zt.position.set_x2(p, bar_index + 5)
    zt.position.set_side(p, \"long\")
    zt.position.set_colors(p, #00ff00, #ff0000)
    c = zt.position.copy(p)
    array.push(list, p)
    array.push(list, c)
    zt.position.delete(c)
plot(zt.position.get_entry(p))
plot(zt.position.get_stop(p))
plot(zt.position.get_target(p))
plot(zt.position.get_reward_risk(p))
plot(array.size(zt.position.all))",
    );
    let last = |idx: usize| *found.plots[idx].values.last().unwrap();
    assert!((last(0) - 102.0).abs() < 1e-9);
    assert!((last(1) - 97.0).abs() < 1e-9);
    assert!((last(2) - 117.0).abs() < 1e-9);
    assert!((last(3) - 3.0).abs() < 1e-9);
    assert!((last(4) - 1.0).abs() < 1e-9);
    let active: Vec<_> = found.positions.iter().flatten().collect();
    assert_eq!(active.len(), 1);
    assert_eq!(active[0].profit_color, 0x00ff00ff);
    assert_eq!(active[0].loss_color, 0xff0000ff);
}

#[test]
fn zt_position_max_positions_count_evicts_oldest() {
    let found = output(
        "//@version=6
indicator(\"cap\", overlay = true, max_positions_count = 3)
if barstate.islast
    for i = 0 to 4
        zt.position.new(entry = 100.0 + i, stop = 90.0 + i)",
    );
    let entries: Vec<f64> = found.positions.iter().flatten().map(|p| p.entry).collect();
    assert_eq!(entries, vec![102.0, 103.0, 104.0]);
}

#[test]
fn zt_position_rejects_bad_types_missing_args_and_unknown_functions() {
    let context = crate::Context {
        symbol: "TEST",
        period: "60",
        tick: 0.01,
    };
    let bars = &candles()[..10];
    let run_src = |src: &str| {
        let script = crate::compile(src)?;
        crate::run(&script, bars, &serde_json::Map::new(), context)
    };
    // Missing required stop
    let err = run_src("indicator(\"e\")\nzt.position.new(entry = 100.0)").unwrap_err();
    assert!(err.message.contains("stop"), "{}", err.message);
    // Wrong type for entry
    let err =
        run_src("indicator(\"e\")\nzt.position.new(entry = \"bad\", stop = 90.0)").unwrap_err();
    assert!(err.message.contains("number"), "{}", err.message);
    // Wrong id type in setter
    let err = run_src("indicator(\"e\")\nzt.position.set_entry(123, 100.0)").unwrap_err();
    assert!(err.message.contains("zt.position"), "{}", err.message);
    // Unknown function
    let err = run_src("indicator(\"e\")\nzt.position.does_not_exist()").unwrap_err();
    assert!(err.message.contains("Unknown function"), "{}", err.message);
}
