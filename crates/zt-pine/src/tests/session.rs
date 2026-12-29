//! Running a script bar by bar in a session gives the plots a full run gives.
use super::candles;
use crate::{compile, run, Context, Session};
use serde_json::Map;

const CONTEXT: Context<'_> = Context {
    symbol: "TEST",
    period: "60",
    tick: 0.01,
};

/// Feeds the last bars one by one, each with two ticks first, like live prices.
fn live(source: &str) -> (crate::Output, crate::Output) {
    let all = candles();
    let script = compile(source).expect("compiles");
    let full = run(&script, &all, &Map::new(), CONTEXT).expect("runs");
    let mut session = Session::new(script, Map::new(), CONTEXT);
    for count in all.len() - 20..=all.len() {
        let mut bars = all[..count].to_vec();
        let last = bars.len() - 1;
        let real = bars[last];
        for nudge in [0.7, -0.3] {
            bars[last].close = real.close + nudge;
            bars[last].high = bars[last].high.max(bars[last].close);
            bars[last].low = bars[last].low.min(bars[last].close);
            session.update(&bars).expect("a tick runs");
        }
        bars[last] = real;
        session.update(&bars).expect("the bar runs");
    }
    let found = session.update(&all).expect("runs again");
    (full, found)
}

fn same_plots(full: &crate::Output, found: &crate::Output) {
    assert_eq!(full.plots.len(), found.plots.len());
    for (a, b) in full.plots.iter().zip(&found.plots) {
        assert_eq!(a.values.len(), b.values.len(), "{}", a.title);
        for (bar, (x, y)) in a.values.iter().zip(&b.values).enumerate() {
            let same = (x.is_nan() && y.is_nan()) || (x - y).abs() < 1e-9;
            assert!(same, "{} bar {bar}: {x} vs {y}", a.title);
        }
    }
}

#[test]
fn a_session_matches_a_full_run() {
    let (full, found) = live(
        "indicator(\"x\")
var total = 0.0
total += close
var list = array.new<float>()
array.push(list, close)
if array.size(list) > 5
    array.shift(list)
m = map.new<string, float>()
map.put(m, \"c\", close)
plot(ta.ema(close, 9))
plot(ta.rsi(close, 14))
plot(ta.cum(volume))
plot(total)
plot(array.avg(list))
plot(map.get(m, \"c\"))
plot(ta.vwap(hlc3))
plot(ta.obv)",
    );
    same_plots(&full, &found);
}

#[test]
fn a_session_rolls_drawings_and_trades_back() {
    let source = "strategy(\"x\")
if ta.crossover(ta.sma(close, 5), ta.sma(close, 20))
    strategy.entry(\"L\", strategy.long)
if ta.crossunder(ta.sma(close, 5), ta.sma(close, 20))
    strategy.close(\"L\")
var lines = array.new<line>()
if barstate.islast
    array.push(lines, line.new(bar_index - 5, close, bar_index, close))
label.new(bar_index, high, \"x\")
plot(strategy.netprofit)
plot(array.size(lines))";
    let (full, found) = live(source);
    same_plots(&full, &found);
    // One label a bar, and the islast line only once: ticks left nothing behind.
    assert_eq!(full.labels.len(), found.labels.len());
    assert_eq!(found.lines.iter().flatten().count(), 1);
}
