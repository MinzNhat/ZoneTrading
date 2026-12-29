//! The built-ins added for the full Pine library: `ta`, `array`, `str`, `matrix`,
//! `strategy` figures, chart points and table merges.
use super::{candles, output};
use crate::Output;

fn last(found: &Output, plot: usize) -> f64 {
    *found.plots[plot].values.last().expect("a value")
}

fn texts(found: &Output) -> Vec<String> {
    found
        .labels
        .iter()
        .flatten()
        .map(|one| one.text.clone())
        .collect()
}

#[test]
fn ta_studies_give_values_in_their_ranges() {
    let found = output(
        "indicator(\"x\")
plot(ta.wpr(14))
plot(ta.cmo(close, 9))
plot(ta.percentrank(close, 20))
plot(ta.range(close, 10) - (ta.highest(close, 10) - ta.lowest(close, 10)))
plot(ta.alma(close, 9, 0.85, 6))
plot(ta.sar(0.02, 0.02, 0.2))
[m, u, l] = ta.kc(close, 20, 1.5)
plot(u - m - (m - l))
plot(ta.tsi(close, 13, 25))
plot(ta.accdist)
plot(ta.obv)
plot(ta.mode(math.round(close), 10))",
    );
    let wpr = last(&found, 0);
    assert!((-100.0..=0.0).contains(&wpr), "wpr {wpr}");
    assert!((-100.0..=100.0).contains(&last(&found, 1)));
    assert!((0.0..=100.0).contains(&last(&found, 2)));
    assert!(last(&found, 3).abs() < 1e-9);
    let close = candles().last().unwrap().close;
    assert!((last(&found, 4) - close).abs() < 5.0);
    assert!(last(&found, 5).is_finite());
    assert!(
        last(&found, 6).abs() < 1e-9,
        "keltner bands are even around the middle"
    );
    for plot in 7..11 {
        assert!(last(&found, plot).is_finite(), "plot {plot}");
    }
}

#[test]
fn arrays_cover_statistics_and_searching() {
    let found = output(
        "indicator(\"x\")
a = array.from(5, 1, 4, 2, 3)
plot(array.median(a))
plot(array.range(a))
plot(array.percentrank(a, 2))
s = array.copy(a)
array.sort(s)
plot(array.binary_search(s, 4))
plot(array.lastindexof(array.from(1, 2, 1), 1))
plot(array.size(array.slice(a, 1, 3)))
plot(array.every(a) ? 1 : 0)
if barstate.islast
    label.new(bar_index, close, array.join(s, \"-\"))",
    );
    assert_eq!(last(&found, 0), 3.0);
    assert_eq!(last(&found, 1), 4.0);
    assert_eq!(last(&found, 3), 3.0);
    assert_eq!(last(&found, 4), 2.0);
    assert_eq!(last(&found, 5), 2.0);
    assert_eq!(last(&found, 6), 1.0);
    assert_eq!(texts(&found), vec!["1-2-3-4-5"]);
}

#[test]
fn strings_times_and_symbols() {
    let found = output(
        "indicator(\"x\")
if barstate.islast
    label.new(bar_index, close, str.format_time(1709647629000, \"yyyy-MM-dd HH:mm\", \"UTC\"))
    label.new(bar_index, close, str.match(\"EURUSD 1.0850\", \"[0-9]+\\\\.[0-9]+\"))
    label.new(bar_index, close, timeframe.from_seconds(3600))
    label.new(bar_index, close, syminfo.type)
plot(math.random(0, 10, 7))",
    );
    assert_eq!(
        texts(&found),
        vec!["2024-03-05 14:07", "1.0850", "60", "forex"]
    );
    assert!(found.plots[0]
        .values
        .iter()
        .all(|v| (0.0..10.0).contains(v)));
    // The same call on the same bar gives the same number every run.
    let again = output(
        "indicator(\"x\")
if barstate.islast
    label.new(bar_index, close, str.format_time(1709647629000, \"yyyy-MM-dd HH:mm\", \"UTC\"))
    label.new(bar_index, close, str.match(\"EURUSD 1.0850\", \"[0-9]+\\\\.[0-9]+\"))
    label.new(bar_index, close, timeframe.from_seconds(3600))
    label.new(bar_index, close, syminfo.type)
plot(math.random(0, 10, 7))",
    );
    assert_eq!(found.plots[0].values, again.plots[0].values);
}

#[test]
fn matrices_multiply_and_reshape() {
    let found = output(
        "indicator(\"x\")
m = matrix.new<float>(2, 2, 1)
matrix.set(m, 0, 1, 2)
p = matrix.mult(m, m)
plot(matrix.get(p, 0, 0))
r = matrix.reshape(p, 1, 4)
plot(matrix.columns(r))
plot(matrix.trace(m))
plot(matrix.get(matrix.sum(m, 1), 0, 1))",
    );
    assert_eq!(last(&found, 0), 3.0);
    assert_eq!(last(&found, 1), 4.0);
    assert_eq!(last(&found, 2), 2.0);
    assert_eq!(last(&found, 3), 3.0);
}

#[test]
fn strategy_figures_add_up() {
    let found = output(
        "strategy(\"x\")
if bar_index % 20 == 0
    strategy.entry(\"L\", strategy.long)
if bar_index % 20 == 10
    strategy.close(\"L\")
plot(strategy.grossprofit - strategy.grossloss - strategy.netprofit)
plot(strategy.max_drawdown)
plot(strategy.closedtrades - strategy.wintrades - strategy.losstrades - strategy.eventrades)
plot(strategy.max_contracts_held_long)",
    );
    assert!(last(&found, 0).abs() < 1e-6);
    assert!(last(&found, 1) >= 0.0);
    assert_eq!(last(&found, 2), 0.0);
    assert_eq!(last(&found, 3), 1.0);
}

#[test]
fn drawings_take_chart_points_and_tables_merge() {
    let found = output(
        "indicator(\"x\", overlay = true)
if barstate.islast
    p1 = chart.point.from_index(bar_index - 5, low)
    p2 = chart.point.from_index(bar_index, high)
    line.new(p1, p2)
    b = box.new(p1, p2)
    box.set_top_left_point(b, chart.point.from_index(bar_index - 8, high))
    t = table.new(position.top_right, 3, 2)
    table.cell(t, 0, 0, \"Title\")
    table.merge_cells(t, 0, 0, 2, 0)
    table.cell(t, 0, 1, \"a\")",
    );
    let line = found.lines.iter().flatten().next().expect("a line");
    let last_bar = (candles().len() - 1) as f64;
    assert_eq!((line.from.0, line.to.0), (last_bar - 5.0, last_bar));
    let one = found.boxes.iter().flatten().next().expect("a box");
    assert_eq!(one.left, last_bar - 8.0);
    let table = found.tables.iter().flatten().next().expect("a table");
    assert_eq!(table.merges, vec![(0, 0, 2, 0)]);
}

#[test]
fn stress_round_two_built_ins() {
    let found = output(
        "indicator(\"x\")
m = matrix.new<float>(2, 2, 0)
matrix.set(m, 0, 0, 4)
matrix.set(m, 0, 1, 7)
matrix.set(m, 1, 0, 2)
matrix.set(m, 1, 1, 6)
inv = matrix.inv(m)
plot(matrix.det(m))
plot(matrix.get(inv, 0, 0))
plot(matrix.rank(matrix.new<float>(3, 3, 1)))
plot(math.max(na, 1))
keys = array.from(\"b\", \"c\", \"a\")
array.sort(keys)
if barstate.islast
    label.new(bar_index, close, array.join(keys, \",\"))
    label.new(bar_index, close, str.format(\"{0,number,00}h {1,number,#.##} {2,number,0.00} {3}\", 7, 1.5, 2, \"x\"))
    label.new(bar_index, close, str.tostring(1234567.891, \"#,##0.0\"))
    label.new(bar_index, close, str.tostring(array.size(label.all)))",
    );
    assert!((last(&found, 0) - 10.0).abs() < 1e-9);
    assert!((last(&found, 1) - 0.6).abs() < 1e-9);
    assert!((last(&found, 2) - 1.0).abs() < 1e-9);
    assert!(last(&found, 3).is_nan());
    let words = texts(&found);
    assert_eq!(words[0], "a,b,c");
    assert_eq!(words[1], "07h 1.5 2.00 x");
    assert_eq!(words[2], "1,234,567.9");
    assert_eq!(words[3], "3");
}

#[test]
fn rci_pivot_levels_and_eigen() {
    let found = output(
        "indicator(\"x\")
plot(ta.rci(bar_index, 10))
lv = ta.pivot_point_levels(\"Traditional\", bar_index % 24 == 0)
plot(array.size(lv))
cam = ta.pivot_point_levels(\"Camarilla\", bar_index % 24 == 0)
plot(array.get(cam, 0))
s = matrix.new<float>(2, 2, 1)
matrix.set(s, 0, 0, 2)
matrix.set(s, 1, 1, 2)
v = matrix.eigenvalues(s)
plot(array.get(v, 0))
plot(array.get(v, 1))
g = matrix.new<float>(2, 2, 0)
matrix.set(g, 0, 0, 4)
matrix.set(g, 0, 1, 1)
matrix.set(g, 1, 0, 2)
matrix.set(g, 1, 1, 3)
w = matrix.eigenvalues(g)
plot(array.get(w, 0))
plot(array.get(w, 1))
e = matrix.eigenvectors(g)
plot(4 * matrix.get(e, 0, 0) + matrix.get(e, 1, 0) - 5 * matrix.get(e, 0, 0))",
    );
    assert!(
        (last(&found, 0) - 100.0).abs() < 1e-9,
        "rci {}",
        last(&found, 0)
    );
    assert_eq!(last(&found, 1), 11.0);
    assert!(last(&found, 2).is_finite());
    assert!((last(&found, 3) - 3.0).abs() < 1e-9);
    assert!((last(&found, 4) - 1.0).abs() < 1e-9);
    assert!((last(&found, 5) - 5.0).abs() < 1e-6, "{}", last(&found, 5));
    assert!((last(&found, 6) - 2.0).abs() < 1e-6);
    // The first column is the vector for 5: A·v = 5·v.
    assert!(last(&found, 7).abs() < 1e-6, "{}", last(&found, 7));
}

#[test]
fn all_time_max_and_min_follow_the_whole_history() {
    let found = output(
        "indicator(\"x\")
plot(ta.max(high) - ta.highest(high, bar_index + 1))
plot(ta.min(low) - ta.lowest(low, bar_index + 1))
plot(math.rphi * math.phi)",
    );
    assert!(last(&found, 0).abs() < 1e-9);
    assert!(last(&found, 1).abs() < 1e-9);
    assert!((last(&found, 2) - 1.0).abs() < 1e-12);
}

#[test]
fn force_overlay_parts_go_over_the_candles() {
    let found = output(
        "indicator(\"x\", overlay = false)
plot(ta.rsi(close, 14), \"rsi\")
plot(ta.sma(close, 20), \"ma\", force_overlay = true)
bgcolor(color.new(color.red, 80), force_overlay = true)
if barstate.islast
    label.new(bar_index, high, \"on price\", force_overlay = true)
    label.new(bar_index, 50, \"in pane\")",
    );
    assert!(found.has_forced());
    let pane = found.part(false);
    let price = found.part(true);
    assert!(pane.plots[0].shown && !pane.plots[1].shown);
    assert!(!price.plots[0].shown && price.plots[1].shown);
    assert_eq!(texts(&pane), vec!["in pane".to_string()]);
    assert_eq!(texts(&price), vec!["on price".to_string()]);
    assert!(price.backgrounds.iter().any(Option::is_some));
    assert!(pane.backgrounds.iter().all(Option::is_none));
    assert!(price.declaration.overlay);
}
