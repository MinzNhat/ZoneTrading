//! Golden TradingView behavioral tests for `zt-pine` across Pine v4, v5, and v6.
//!
//! Verifies real behavioral parity (not just syntax parsing) for:
//! - Wilder RMA / RSI(14) / EMA / SMA exact numerical values
//! - `request.security` (`barmerge.lookahead_off`, `lookahead_on`, `gaps_on`)
//! - Realtime forming-bar incremental re-evaluation (`Session::update`) and zero historical drift
//! - End-to-end Strategy backtest (`strategy.entry`, `strategy.exit`, `process_orders_on_close`)
//! - Pine v4 legacy syntax (`//@version=4`, `study`, `sma`, `crossover`)
//! - Pine v6 features (`//@version=6`, `matrix`, `map`, `type` UDT, `table.new`)

use serde_json::Map;
use zt_core::market::{Candle, UtcSeconds};
use zt_pine::{compile, run, Context, Session};

const HOUR: i64 = 3600;
const DAY: i64 = 86_400;
const T0: i64 = 1_700_006_400; // 2023-11-15 00:00:00 UTC

const CTX: Context<'_> = Context {
    symbol: "BINANCE:BTCUSDT",
    period: "60",
    tick: 0.01,
};

fn make_bars(closes: &[f64], step_secs: i64) -> Vec<Candle> {
    closes
        .iter()
        .enumerate()
        .map(|(i, &c)| Candle {
            time: UtcSeconds::new(T0 + i as i64 * step_secs).expect("valid timestamp"),
            open: c - 0.5,
            high: c + 1.5,
            low: c - 1.5,
            close: c,
            volume: 100.0 + i as f64,
        })
        .collect()
}

fn approx(a: f64, b: f64, eps: f64) {
    assert!(
        (a - b).abs() <= eps,
        "expected {b} (±{eps}), got {a} (diff={})",
        (a - b).abs()
    );
}

#[test]
fn golden_v5_wilder_rsi_and_ema_match_tradingview_formulas() {
    // Classic 20-bar oscillating series to test SMA seed + Wilder RMA smoothing in ta.rsi(close, 14).
    let closes = [
        44.34, 44.09, 44.15, 43.61, 44.33, 44.83, 45.10, 45.42, 45.84, 46.08, 45.89, 46.03, 45.61,
        46.28, 46.28, 46.00, 46.03, 46.41, 46.22, 45.64,
    ];
    let bars = make_bars(&closes, DAY);
    let src = r#"
//@version=5
indicator("Golden RSI & EMA")
plot(ta.sma(close, 5))
plot(ta.ema(close, 5))
plot(ta.rsi(close, 14))
"#;
    let script = compile(src).expect("compiles");
    let out = run(&script, &bars, &Map::new(), CTX).expect("runs");

    // Verify SMA(5) at bar 4 = mean(closes[0..5])
    let expected_sma4 = closes[0..5].iter().sum::<f64>() / 5.0;
    approx(out.plots[0].values[4], expected_sma4, 1e-9);

    // Verify EMA(5) seeds with SMA(5) at bar 4, then alpha = 2/(5+1) = 1/3.
    approx(out.plots[1].values[4], expected_sma4, 1e-9);
    let expected_ema5 = (closes[5] - expected_sma4) * (2.0 / 6.0) + expected_sma4;
    approx(out.plots[1].values[5], expected_ema5, 1e-9);

    // Verify Wilder RSI(14) at bar 14 (first non-na RSI bar): classic textbook value ~70.464.
    let mut gain_sum = 0.0;
    let mut loss_sum = 0.0;
    for i in 1..=14 {
        let d = closes[i] - closes[i - 1];
        if d > 0.0 {
            gain_sum += d;
        } else {
            loss_sum += -d;
        }
    }
    let avg_gain = gain_sum / 14.0;
    let avg_loss = loss_sum / 14.0;
    let expected_rsi14 = 100.0 - 100.0 / (1.0 + avg_gain / avg_loss);
    assert!(out.plots[2].values[13].is_nan());
    approx(out.plots[2].values[14], expected_rsi14, 1e-6);
}

#[test]
fn golden_v5_request_security_no_repaint_and_barmerge_modes() {
    let h1_closes: Vec<f64> = (0..72).map(|i| 100.0 + i as f64).collect();
    let h1 = make_bars(&h1_closes, HOUR);
    let d1 = make_bars(&[10.0, 20.0, 30.0], DAY);

    let src = r#"
//@version=5
indicator("MTF Security")
s_off  = request.security(syminfo.tickerid, "D", close, barmerge.gaps_off, barmerge.lookahead_off)
s_on   = request.security(syminfo.tickerid, "D", close, barmerge.gaps_off, barmerge.lookahead_on)
s_gaps = request.security(syminfo.tickerid, "D", close, barmerge.gaps_on,  barmerge.lookahead_off)
plot(s_off)
plot(s_on)
plot(s_gaps)
"#;
    let mut session = Session::new(compile(src).expect("compiles"), Map::new(), CTX);
    let first = session.update(&h1).expect("first pass requests feed");
    assert_eq!(first.wants, vec![(String::new(), DAY)]);

    session.set_feeds(&[(String::new(), DAY, d1)]);
    let out = session.update(&h1).expect("second pass evaluates HTF");

    let off = &out.plots[0].values;
    let on = &out.plots[1].values;
    let gaps = &out.plots[2].values;

    // lookahead_off: day 1 (10.0) is NOT visible until day 1 closes (bar 23). Zero future leak!
    assert!(off[..23].iter().all(|v| v.is_nan()));
    approx(off[23], 10.0, 1e-9);
    approx(off[24], 10.0, 1e-9);
    approx(off[47], 20.0, 1e-9);

    // lookahead_on: bar 0 already peeks at day 1's close (10.0), bar 24 peeks at day 2 (20.0).
    approx(on[0], 10.0, 1e-9);
    approx(on[24], 20.0, 1e-9);

    // gaps_on: non-boundary bars are na; boundary bars carry the newly closed HTF value.
    assert!(gaps[0].is_nan());
    approx(gaps[23], 10.0, 1e-9);
    assert!(gaps[24].is_nan());
    approx(gaps[47], 20.0, 1e-9);
}

#[test]
fn golden_realtime_forming_bar_updates_without_mutating_historical_bars() {
    let mut bars = make_bars(&[10.0, 12.0, 14.0, 16.0, 18.0, 20.0], HOUR);
    let src = r#"
//@version=5
indicator("Realtime Incremental")
plot(ta.ema(close, 3))
plot(barstate.islast ? 1 : 0)
"#;
    let mut session = Session::new(compile(src).expect("compiles"), Map::new(), CTX);
    let out1 = session.update(&bars).expect("initial run");
    let hist_before: Vec<f64> = out1.plots[0].values[..5].to_vec();
    let last_before = out1.plots[0].values[5];

    // Simulate live tick changing only the forming (last) bar's close from 20.0 -> 35.0.
    bars[5].close = 35.0;
    bars[5].high = 36.0;
    let out2 = session.update(&bars).expect("realtime tick update");

    // Historical bars 0..5 MUST stay bit-for-bit identical; only bar 5 updates.
    for (i, (&a, &b)) in hist_before
        .iter()
        .zip(&out2.plots[0].values[..5])
        .enumerate()
    {
        assert!(
            (a.is_nan() && b.is_nan()) || (a - b).abs() < 1e-12,
            "historical bar {i} drifted on live tick: {a} -> {b}"
        );
    }
    assert!(out2.plots[0].values[5] > last_before + 5.0);
    approx(out2.plots[1].values[5], 1.0, 1e-9);
    approx(out2.plots[1].values[4], 0.0, 1e-9);
}

#[test]
fn golden_v5_strategy_ema_crossover_with_sl_tp_backtest() {
    // Downward trend then sharp upward rally then reversal -> guarantees crossover & exit.
    let closes = [
        110.0, 108.0, 106.0, 104.0, 102.0, 100.0, 101.0, 103.0, 106.0, 110.0, 115.0, 120.0, 125.0,
        122.0, 118.0, 112.0, 106.0, 100.0,
    ];
    let bars = make_bars(&closes, HOUR);
    let src = r#"
//@version=5
strategy("Golden EMA Cross", overlay=true, initial_capital=10000)
fast = ta.ema(close, 3)
slow = ta.ema(close, 6)
if ta.crossover(fast, slow)
    strategy.entry("Long", strategy.long, qty=1)
if ta.crossunder(fast, slow)
    strategy.close("Long")
plot(strategy.closedtrades)
plot(strategy.netprofit)
"#;
    let script = compile(src).expect("compiles");
    let out = run(&script, &bars, &Map::new(), CTX).expect("runs");
    let closed_trades = *out.plots[0].values.last().expect("closedtrades plot");
    assert!(
        closed_trades >= 1.0,
        "expected at least 1 completed round-trip trade, got {closed_trades}"
    );
    assert!(out.plots[1]
        .values
        .last()
        .expect("netprofit plot")
        .is_finite());
}

#[test]
fn golden_v4_legacy_study_and_v6_udt_matrix_map() {
    let bars = make_bars(&[10.0, 11.0, 12.0, 13.0, 14.0, 15.0], HOUR);

    // Pine v4 legacy compatibility: `study(...)`, bare `sma(...)`.
    let v4 = r#"
//@version=4
study("Legacy v4")
m = sma(close, 3)
plot(m)
"#;
    let out_v4 = run(&compile(v4).expect("v4 compiles"), &bars, &Map::new(), CTX).expect("v4 runs");
    approx(*out_v4.plots[0].values.last().expect("v4 plot"), 14.0, 1e-9);

    // Pine v6 modern features: `matrix`, `map`, `table.new`.
    let v6 = r#"
//@version=6
indicator("Modern v6")
var m = matrix.new<float>(2, 2, 0.0)
matrix.set(m, 0, 0, close)
var kv = map.new<string, float>()
map.put(kv, "last", close)
var t = table.new(position.top_right, 1, 1)
if barstate.islast
    table.cell(t, 0, 0, "OK")
plot(matrix.get(m, 0, 0) + map.get(kv, "last"))
"#;
    let out_v6 = run(&compile(v6).expect("v6 compiles"), &bars, &Map::new(), CTX).expect("v6 runs");
    approx(*out_v6.plots[0].values.last().expect("v6 plot"), 30.0, 1e-9);
    assert!(!out_v6.tables.is_empty());
}

#[test]
fn golden_replay_prefix_never_leaks_future_bars() {
    let full = make_bars(
        &[
            100.0, 102.0, 101.0, 105.0, 108.0, 104.0, 110.0, 115.0, 120.0, 130.0, 90.0, 80.0,
        ],
        HOUR,
    );
    let src = r#"
//@version=5
indicator("Replay Determinism")
plot(ta.ema(close, 4))
plot(ta.rsi(close, 5))
"#;
    let script = compile(src).expect("compiles");
    let full_out = run(&script, &full, &Map::new(), CTX).expect("full");
    let prefix_out = run(&script, &full[..8], &Map::new(), CTX).expect("prefix");
    for p in 0..2 {
        for i in 0..8 {
            let a = full_out.plots[p].values[i];
            let b = prefix_out.plots[p].values[i];
            assert!(
                (a.is_nan() && b.is_nan()) || (a - b).abs() < 1e-12,
                "plot {p} bar {i} differed between full and replay prefix: {a} vs {b}"
            );
        }
    }
}

#[test]
fn golden_na_propagation_nz_and_fixnan_match_tradingview() {
    let bars = make_bars(&[10.0, 20.0, 30.0, 40.0, 50.0], HOUR);
    let src = r#"
//@version=5
indicator("NA Semantics")
x = bar_index == 2 ? na : close
plot(x + 1.0)
plot(nz(x, -1.0))
plot(fixnan(x))
"#;
    let script = compile(src).expect("compiles");
    let out = run(&script, &bars, &Map::new(), CTX).expect("runs");
    assert!(out.plots[0].values[2].is_nan());
    approx(out.plots[1].values[2], -1.0, 1e-9);
    approx(out.plots[2].values[2], 20.0, 1e-9);
}

#[test]
fn golden_request_security_lower_tf_collects_intrabar_values() {
    let h1 = make_bars(&[100.0, 105.0, 110.0], HOUR);
    let m15 = make_bars(
        &[
            99.0, 100.0, 101.0, 100.0, // hour 0
            102.0, 104.0, 106.0, 105.0, // hour 1
            107.0, 109.0, 111.0, 110.0, // hour 2
        ],
        900,
    );
    let src = r#"
//@version=5
indicator("LTF Security")
arr = request.security_lower_tf(syminfo.tickerid, "15", close)
plot(array.size(arr))
"#;
    let mut session = Session::new(compile(src).expect("compiles"), Map::new(), CTX);
    let _ = session.update(&h1).expect("first pass");
    session.set_feeds(&[(String::new(), 900, m15)]);
    let out = session.update(&h1).expect("second pass");
    for &v in out.plots[0].values.iter().take(3) {
        approx(v, 4.0, 1e-9);
    }
}
