//! `request.security`, `request.security_lower_tf` and `request.currency_rate` on candles of
//! other symbols and intervals handed over as feeds.
use crate::{compile, Context, Output, Session};
use serde_json::Map;
use zt_core::market::{Candle, UtcSeconds};

const HOUR: i64 = 3600;
const START: i64 = 1_700_006_400; // a whole day: 2023-11-15 00:00 UTC

const CONTEXT: Context<'_> = Context {
    symbol: "binance:BTCUSDT",
    period: "60",
    tick: 0.01,
};

fn bars(count: i64, seconds: i64, from: f64) -> Vec<Candle> {
    (0..count)
        .map(|at| {
            let close = from + at as f64;
            Candle {
                time: UtcSeconds::new(START + at * seconds).unwrap(),
                open: close - 0.5,
                high: close + 1.0,
                low: close - 1.0,
                close,
                volume: 10.0,
            }
        })
        .collect()
}

fn session(source: &str) -> Session {
    Session::new(compile(source).expect("compiles"), Map::new(), CONTEXT)
}

fn plot(out: &Output, at: usize) -> Vec<f64> {
    out.plots[at].values.clone()
}

fn same(found: f64, wanted: f64) -> bool {
    (found.is_nan() && wanted.is_nan()) || (found - wanted).abs() < 1e-9
}

#[test]
fn another_symbol_is_asked_for_then_read() {
    let chart = bars(48, HOUR, 100.0);
    let mut run =
        session("indicator(\"x\")\nplot(request.security(\"OANDA:EURUSD\", \"\", close))");
    let first = run.update(&chart).expect("runs");
    assert_eq!(first.wants, vec![("OANDA:EURUSD".to_string(), HOUR)]);
    assert!(plot(&first, 0).iter().all(|one| one.is_nan()));
    // Its candles start later than the chart's: before them the value is na.
    let other: Vec<Candle> = bars(48, HOUR, 1.0).into_iter().skip(6).collect();
    run.set_feeds(&[("OANDA:EURUSD".into(), HOUR, other)]);
    let read = run.update(&chart).expect("runs");
    assert_eq!(read.wants, first.wants);
    let values = plot(&read, 0);
    assert!(values[..6].iter().all(|one| one.is_nan()));
    for (at, value) in values.iter().enumerate().skip(6) {
        assert!(same(*value, 1.0 + at as f64), "bar {at}: {value}");
    }
}

#[test]
fn a_higher_interval_does_not_look_ahead_unless_asked() {
    let chart = bars(72, HOUR, 100.0);
    // Three days whose closes are 10, 20 and 30.
    let days: Vec<Candle> = bars(3, 86_400, 0.0)
        .into_iter()
        .enumerate()
        .map(|(at, mut day)| {
            day.close = 10.0 * (at + 1) as f64;
            day
        })
        .collect();
    let mut run = session(
        "indicator(\"x\")
plot(request.security(syminfo.tickerid, \"D\", close))
plot(request.security(syminfo.tickerid, \"D\", close, lookahead = barmerge.lookahead_on))
plot(request.security(syminfo.tickerid, \"D\", close, barmerge.gaps_on))",
    );
    let asked = run.update(&chart).expect("runs");
    assert_eq!(asked.wants, vec![(String::new(), 86_400)]);
    run.set_feeds(&[(String::new(), 86_400, days)]);
    let out = run.update(&chart).expect("runs");
    let (off, on, gaps) = (plot(&out, 0), plot(&out, 1), plot(&out, 2));
    // Day one is unknown until its last hour closes; then each day shows the one before.
    assert!(off[..23].iter().all(|one| one.is_nan()));
    assert!(same(off[23], 10.0) && same(off[24], 10.0) && same(off[47], 20.0));
    // The newest bar sees the day still forming.
    assert!(same(off[71], 30.0) && same(off[70], 20.0));
    // Lookahead shows each day's own close from its first hour.
    assert!(same(on[0], 10.0) && same(on[24], 20.0) && same(on[48], 30.0));
    // Gaps: only the bar where a new day is seen has a value.
    assert!(same(gaps[23], 10.0) && gaps[24].is_nan() && same(gaps[47], 20.0));
}

#[test]
fn the_chart_is_grouped_while_the_interval_has_not_come() {
    let chart = bars(48, HOUR, 100.0);
    let mut run =
        session("indicator(\"x\")\nplot(request.security(syminfo.tickerid, \"D\", high))");
    let out = run.update(&chart).expect("runs");
    let values = plot(&out, 0);
    // The first day closes on its 24th hour: the highest high of its hours.
    assert!(same(values[23], 100.0 + 23.0 + 1.0));
}

#[test]
fn lower_interval_bars_are_grouped_per_chart_bar() {
    let chart = bars(4, HOUR, 100.0);
    let minutes = bars(4 * 4, 900, 0.0);
    let mut run = session(
        "indicator(\"x\")
closes = request.security_lower_tf(syminfo.tickerid, \"15\", close)
plot(array.size(closes))
plot(array.sum(closes))",
    );
    let asked = run.update(&chart).expect("runs");
    assert_eq!(asked.wants, vec![(String::new(), 900)]);
    run.set_feeds(&[(String::new(), 900, minutes)]);
    let out = run.update(&chart).expect("runs");
    assert!(plot(&out, 0).iter().all(|one| same(*one, 4.0)));
    // The second hour holds the quarters 4..7.
    assert!(same(plot(&out, 1)[1], 4.0 + 5.0 + 6.0 + 7.0));
}

#[test]
fn lower_interval_tuples_stay_tuples_on_bars_without_finer_bars() {
    let chart = bars(4, HOUR, 100.0);
    // Only the first hour has quarter bars; the others hold none.
    let minutes = bars(4, 900, 0.0);
    let mut run = session(
        "indicator(\"x\")
[o, c] = request.security_lower_tf(syminfo.tickerid, \"15\", [open, close])
plot(array.size(c))",
    );
    run.update(&chart).expect("runs");
    run.set_feeds(&[(String::new(), 900, minutes)]);
    let out = run.update(&chart).expect("runs");
    let sizes = plot(&out, 0);
    assert!(same(sizes[0], 4.0));
    assert!(same(sizes[3], 0.0));
}

#[test]
fn vwap_with_bands_answers_three_values() {
    let chart = bars(30, HOUR, 100.0);
    let mut run = session(
        "indicator(\"x\")
[mid, up, dn] = ta.vwap(hlc3, timeframe.change(\"D\"), 2)
plot(mid)
plot(up)
plot(dn)
plot(ta.vwap(hlc3))",
    );
    let out = run.update(&chart).expect("runs");
    let (mid, up, dn) = (plot(&out, 0), plot(&out, 1), plot(&out, 2));
    assert!(up[10] >= mid[10] && mid[10] >= dn[10]);
    assert!(up[10] > dn[10]);
    assert!(!plot(&out, 3)[10].is_nan());
}

#[test]
fn currency_rates_read_the_pair_or_its_inverse() {
    let chart = bars(5, HOUR, 100.0);
    let mut run = session(
        "indicator(\"x\")
plot(request.currency_rate(\"EUR\", \"USD\"))
plot(request.currency_rate(\"USD\", \"JPY\"))
plot(request.currency_rate(\"USD\", \"USD\"))",
    );
    let asked = run.update(&chart).expect("runs");
    assert!(asked.wants.contains(&("EURUSD".to_string(), HOUR)));
    let pair = |close: f64| {
        let mut all = bars(5, HOUR, 0.0);
        all.iter_mut().for_each(|one| one.close = close);
        all
    };
    run.set_feeds(&[
        ("EURUSD".into(), HOUR, pair(1.25)),
        ("USDEUR".into(), HOUR, Vec::new()),
        ("USDJPY".into(), HOUR, Vec::new()),
        ("JPYUSD".into(), HOUR, pair(0.01)),
    ]);
    let out = run.update(&chart).expect("runs");
    assert!(same(plot(&out, 0)[4], 1.25));
    assert!(same(plot(&out, 1)[4], 100.0));
    assert!(same(plot(&out, 2)[4], 1.0));
}

#[test]
fn newer_feed_candles_keep_the_closed_bars() {
    let chart = bars(10, HOUR, 100.0);
    let mut run = session("indicator(\"x\")\nplot(request.security(\"X:ETH\", \"\", close))");
    run.update(&chart).expect("runs");
    run.set_feeds(&[("X:ETH".into(), HOUR, bars(10, HOUR, 0.0))]);
    let before = plot(&run.update(&chart).expect("runs"), 0);
    let mut moved = bars(10, HOUR, 0.0);
    moved[9].close = 55.0;
    run.set_feeds(&[("X:ETH".into(), HOUR, moved)]);
    let after = plot(&run.update(&chart).expect("runs"), 0);
    assert!(same(before[9], 9.0) && same(after[9], 55.0));
    assert!(same(after[5], before[5]));
}

#[test]
fn timeframe_change_follows_the_feeds_bar_edges() {
    // A broker's 4h bars open at 01:00, 05:00… UTC, not at midnight.
    let chart = bars(24, HOUR, 100.0);
    let mut run = session("indicator(\"x\")\nplot(timeframe.change(\"240\") ? 1 : 0)");
    let asked = run.update(&chart).expect("runs");
    assert_eq!(asked.wants, vec![(String::new(), 4 * HOUR)]);
    let feed: Vec<Candle> = (0..6)
        .map(|at| Candle {
            time: UtcSeconds::new(START - 3 * HOUR + at * 4 * HOUR).unwrap(),
            ..chart[0]
        })
        .collect();
    run.set_feeds(&[(String::new(), 4 * HOUR, feed)]);
    let out = run.update(&chart).expect("runs");
    let changes: Vec<usize> = plot(&out, 0)
        .iter()
        .enumerate()
        .filter(|(_, v)| **v == 1.0)
        .map(|(at, _)| at)
        .collect();
    assert_eq!(changes, vec![0, 1, 5, 9, 13, 17, 21]);
}
