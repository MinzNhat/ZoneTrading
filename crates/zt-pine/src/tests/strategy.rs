//! The simulated broker: when and at what price orders fill, exits, pyramiding, reversals,
//! partial closes, trailing stops, commission and the marks of filled orders.
use crate::{run, Context, Output};
use serde_json::Map;
use zt_core::market::{Candle, UtcSeconds};

const CONTEXT: Context<'_> = Context {
    symbol: "TEST",
    period: "60",
    tick: 1.0,
};

/// Bars from (open, high, low, close).
fn bars(list: &[(f64, f64, f64, f64)]) -> Vec<Candle> {
    list.iter()
        .enumerate()
        .map(|(at, &(open, high, low, close))| Candle {
            time: UtcSeconds::new(1_700_006_400 + at as i64 * 3600).unwrap(),
            open,
            high,
            low,
            close,
            volume: 1.0,
        })
        .collect()
}

fn flat(count: usize) -> Vec<(f64, f64, f64, f64)> {
    vec![(100.0, 101.0, 99.0, 100.0); count]
}

fn ran(source: &str, candles: &[Candle]) -> Output {
    let script = crate::compile(source).expect("compiles");
    run(&script, candles, &Map::new(), CONTEXT).expect("runs")
}

/// The last value of each plot.
fn last(out: &Output) -> Vec<f64> {
    out.plots
        .iter()
        .map(|one| *one.values.last().unwrap())
        .collect()
}

fn same(found: f64, wanted: f64) {
    assert!((found - wanted).abs() < 1e-9, "{found} instead of {wanted}");
}

#[test]
fn a_market_entry_fills_at_the_next_open() {
    let mut list = flat(4);
    list[2] = (105.0, 106.0, 104.0, 105.5);
    let out = ran(
        "strategy(\"s\", overlay = true)
if bar_index == 1
    strategy.entry(\"L\", strategy.long, qty = 2)
plot(strategy.position_avg_price)
plot(strategy.position_size)
plot(strategy.opentrades.entry_bar_index(0))",
        &bars(&list),
    );
    let values = last(&out);
    same(values[0], 105.0);
    same(values[1], 2.0);
    same(values[2], 2.0);
}

#[test]
fn orders_on_close_fill_at_the_close() {
    let out = ran(
        "strategy(\"s\", process_orders_on_close = true)
if bar_index == 1
    strategy.entry(\"L\", strategy.long)
plot(strategy.position_avg_price)",
        &bars(&flat(3)),
    );
    // Filled at bar 1's close of 100, after its script: bar 2 shows it.
    assert!(out.plots[0].values[1].is_nan());
    same(out.plots[0].values[2], 100.0);
}

#[test]
fn limits_fill_at_their_price_or_the_better_open() {
    let mut list = flat(5);
    list[2] = (100.0, 100.5, 97.0, 98.0);
    list[4] = (90.0, 91.0, 89.0, 90.0);
    let out = ran(
        "strategy(\"s\")
if bar_index == 1
    strategy.entry(\"A\", strategy.long, limit = 98)
if bar_index == 3
    strategy.entry(\"B\", strategy.short, limit = 95)
plot(strategy.closedtrades.exit_price(0))
plot(strategy.opentrades.entry_price(0))",
        &bars(&list),
    );
    let values = last(&out);
    // A filled at 98 on bar 2. B's sell limit fills only when the price rises to 95, which
    // bar 4 never did: A is still open, nothing closed.
    same(values[1], 98.0);
    assert!(values[0].is_nan());
    let out = ran(
        "strategy(\"s\")
if bar_index == 1
    strategy.entry(\"A\", strategy.long, limit = 95)
plot(strategy.position_avg_price)",
        &bars(&list),
    );
    // Bar 4 opened at 90, under the limit: it fills at the open.
    same(*out.plots[0].values.last().unwrap(), 90.0);
}

#[test]
fn exits_follow_the_path_through_the_bar() {
    // Bar 2 opens at 100 and goes to its high 104 (nearer) before its low 95.
    let mut list = flat(4);
    list[2] = (100.0, 104.0, 95.0, 99.0);
    let out = ran(
        "strategy(\"s\")
if bar_index == 0
    strategy.entry(\"L\", strategy.long)
strategy.exit(\"X\", \"L\", profit = 3, loss = 3)
plot(strategy.closedtrades.exit_price(0))
plot(strategy.netprofit)",
        &bars(&list),
    );
    let values = last(&out);
    // Entered at bar 1's open, 100: the take-profit at 103 comes before the stop at 97.
    same(values[0], 103.0);
    same(values[1], 3.0);
}

#[test]
fn pyramiding_limits_entries_and_reversals_close_first() {
    let out = ran(
        "strategy(\"s\", pyramiding = 2)
if bar_index <= 2
    strategy.entry(\"L\" + str.tostring(bar_index), strategy.long)
if bar_index == 5
    strategy.entry(\"S\", strategy.short, qty = 3)
plot(strategy.position_size)
plot(strategy.closedtrades)",
        &bars(&flat(8)),
    );
    // Two longs of the three; then the short closes both and opens 3.
    same(out.plots[0].values[4], 2.0);
    let values = last(&out);
    same(values[0], -3.0);
    same(values[1], 2.0);
}

#[test]
fn partial_closes_and_commission() {
    let out = ran(
        "strategy(\"s\", commission_type = strategy.commission.cash_per_order, commission_value = 1)
if bar_index == 0
    strategy.entry(\"L\", strategy.long, qty = 4)
if bar_index == 2
    strategy.close(\"L\", qty_percent = 25)
plot(strategy.position_size)
plot(strategy.closedtrades.commission(0))",
        &bars(&flat(5)),
    );
    let values = last(&out);
    same(values[0], 3.0);
    // A quarter of the entry's commission and the whole of the exit's.
    same(values[1], 0.25 + 1.0);
}

#[test]
fn a_trailing_stop_follows_the_best_price() {
    let list = vec![
        (100.0, 101.0, 99.0, 100.0),
        (100.0, 101.0, 99.0, 100.0),
        (100.0, 110.0, 100.0, 109.0),
        (109.0, 109.5, 103.0, 104.0),
        (104.0, 105.0, 103.0, 104.0),
    ];
    let out = ran(
        "strategy(\"s\")
if bar_index == 0
    strategy.entry(\"L\", strategy.long)
strategy.exit(\"T\", \"L\", trail_points = 5, trail_offset = 4)
plot(strategy.closedtrades.exit_price(0))",
        &bars(&list),
    );
    // Active from 105, best 110 on bar 2; bar 3 falls through 106.
    same(*out.plots[0].values.last().unwrap(), 106.0);
}

#[test]
fn filled_orders_are_marked() {
    let out = ran(
        "strategy(\"s\", overlay = true)
if bar_index == 0
    strategy.entry(\"Buy\", strategy.long, qty = 2)
if bar_index == 2
    strategy.close_all(comment = \"Out\")",
        &bars(&flat(5)),
    );
    assert_eq!(out.orders.len(), 2);
    let (entry, exit) = (&out.orders[0], &out.orders[1]);
    assert!(entry.entry && entry.buy && entry.bar == 1 && entry.signal == "Buy");
    assert!(!exit.entry && !exit.buy && exit.bar == 3 && exit.signal == "Out");
    same(exit.qty, 2.0);
}

#[test]
fn when_false_skips_and_v4_long_false_sells() {
    let out = ran(
        "strategy(\"s\")
strategy.entry(\"A\", true, when = false)
if bar_index == 0
    strategy.entry(\"B\", false)
plot(strategy.position_size)",
        &bars(&flat(3)),
    );
    same(*out.plots[0].values.last().unwrap(), -1.0);
}
