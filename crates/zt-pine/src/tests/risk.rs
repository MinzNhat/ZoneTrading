//! `strategy.risk.*`: limits that close the trades and keep new orders out.
use crate::{run, Context, Output};
use serde_json::Map;
use zt_core::market::{Candle, UtcSeconds};

const CONTEXT: Context<'_> = Context {
    symbol: "TEST",
    period: "60",
    tick: 1.0,
};

/// Hourly bars from closes, starting at midnight UTC, so 24 bars make a day.
fn bars(closes: &[f64]) -> Vec<Candle> {
    closes
        .iter()
        .enumerate()
        .map(|(at, &close)| Candle {
            time: UtcSeconds::new(1_700_006_400 + at as i64 * 3600).unwrap(),
            open: close,
            high: close + 0.5,
            low: close - 0.5,
            close,
            volume: 1.0,
        })
        .collect()
}

fn ran(source: &str, candles: &[Candle]) -> Output {
    let script = crate::compile(source).expect("compiles");
    run(&script, candles, &Map::new(), CONTEXT).expect("runs")
}

fn size_at(out: &Output, bar: usize) -> f64 {
    out.plots[0].values[bar]
}

#[test]
fn the_position_never_grows_past_its_size_limit() {
    let out = ran(
        "strategy(\"s\", pyramiding = 10)
strategy.risk.max_position_size(3)
strategy.entry(\"L\", strategy.long, qty = 2)
plot(strategy.position_size)",
        &bars(&[100.0; 10]),
    );
    assert_eq!(size_at(&out, 9), 3.0);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
}

#[test]
fn enough_fills_in_a_day_stop_trading_until_the_next_one() {
    let out = ran(
        "strategy(\"s\", pyramiding = 10)
strategy.risk.max_intraday_filled_orders(3)
strategy.entry(\"L\", strategy.long, qty = 1)
plot(strategy.position_size)",
        &bars(&[100.0; 30]),
    );
    assert_eq!(size_at(&out, 2), 2.0);
    assert_eq!(size_at(&out, 10), 0.0, "closed and kept out for the day");
    assert_eq!(size_at(&out, 23), 0.0);
    assert_eq!(size_at(&out, 25), 2.0, "trading again the next day");
    assert_eq!(size_at(&out, 27), 0.0, "until its third fill");
}

#[test]
fn a_drawdown_past_its_limit_stops_trading_for_good() {
    let mut closes = vec![100.0; 5];
    closes.extend([94.0; 40]);
    let out = ran(
        "strategy(\"s\")
strategy.risk.max_drawdown(5, strategy.cash)
strategy.entry(\"L\", strategy.long, qty = 1)
plot(strategy.position_size)
plot(strategy.closedtrades)",
        &bars(&closes),
    );
    assert_eq!(size_at(&out, 3), 1.0);
    assert_eq!(size_at(&out, 6), 0.0);
    assert_eq!(size_at(&out, 44), 0.0, "still out on a later day");
    assert_eq!(*out.plots[1].values.last().unwrap(), 1.0);
}

#[test]
fn a_day_loss_in_percent_stops_trading_for_that_day() {
    let mut closes = vec![100.0; 5];
    closes.extend([80.0; 30]);
    let out = ran(
        "strategy(\"s\", initial_capital = 1000)
strategy.risk.max_intraday_loss(1, strategy.percent_of_equity)
strategy.entry(\"L\", strategy.long, qty = 1)
plot(strategy.position_size)",
        &bars(&closes),
    );
    assert_eq!(size_at(&out, 3), 1.0);
    assert_eq!(size_at(&out, 10), 0.0);
    assert!(size_at(&out, 30) > 0.0, "trading again the next day");
}

#[test]
fn losing_days_in_a_row_stop_trading_for_good() {
    let mut closes = vec![100.0; 5];
    closes.extend([99.0; 19]);
    closes.extend([99.0; 24]);
    let out = ran(
        "strategy(\"s\")
strategy.risk.max_cons_loss_days(1)
strategy.entry(\"L\", strategy.long, qty = 1)
plot(strategy.position_size)",
        &bars(&closes),
    );
    assert_eq!(size_at(&out, 10), 1.0);
    assert_eq!(size_at(&out, 30), 0.0, "the losing day ended trading");
    assert_eq!(size_at(&out, 47), 0.0);
}
