//! Pine engine test suite.

mod builtins;
mod drawing;
mod frame;
mod legacy;
mod risk;
mod samples;
mod security;
mod session;
mod strategy;
mod warnings;

use super::*;
use zt_core::market::UtcSeconds;

pub(crate) fn candles() -> Vec<Candle> {
    candles_of(300)
}

fn candles_of(count: i64) -> Vec<Candle> {
    (0..count)
        .map(|at| {
            let x = at as f64;
            let close = 100.0 + (x / 7.0).sin() * 5.0 + x * 0.05;
            Candle {
                time: UtcSeconds::new(1_700_000_000 + at * 3600).unwrap(),
                open: close - 0.4,
                high: close + 1.0 + (x / 3.0).cos().abs(),
                low: close - 1.0 - (x / 5.0).sin().abs(),
                close,
                volume: 1000.0 + (x * 13.0) % 77.0,
            }
        })
        .collect()
}

pub(super) fn output(source: &str) -> Output {
    let context = Context {
        symbol: "TEST",
        period: "60",
        tick: 0.01,
    };
    let script = compile(source).expect("compiles");
    run(&script, &candles(), &Map::new(), context).expect("runs")
}

#[test]
fn history_var_functions_and_blocks() {
    let source = "//@version=5
indicator(\"t\", overlay=false)
var count = 0
count += 1
twice(x) =>
    y = x * 2
    y - y[1]
step = if close > close[1]
    1
else
    -1
[m, s, h] = ta.macd(close, 12, 26, 9)
plot(count)
plot(twice(close))
plot(step)
plot(h)
";
    let found = output(source);
    let all = candles();
    assert_eq!(found.plots[0].values[299], 300.0);
    let change = 2.0 * (all[10].close - all[9].close);
    assert!((found.plots[1].values[10] - change).abs() < 1e-9);
    assert!(found.plots[1].values[0].is_nan());
    let up = if all[5].close > all[4].close {
        1.0
    } else {
        -1.0
    };
    assert_eq!(found.plots[2].values[5], up);
    assert!(!found.plots[3].values[299].is_nan());
}

#[test]
fn shapes_lines_and_problems() {
    let source = "indicator(\"s\", overlay=true)
plotshape(ta.crossover(close, ta.sma(close, 10)), style=shape.triangleup, location=location.belowbar, color=color.green)
if barstate.islast
    line.new(bar_index - 10, low, bar_index, high, color=color.red)
hline(50, \"Middle\")
";
    let found = output(source);
    assert!(!found.shapes.is_empty());
    assert_eq!(found.shapes[0].place, "belowbar");
    assert_eq!(found.lines.iter().flatten().count(), 1);
    assert_eq!(found.hlines.len(), 1);
    let broken = compile("plot(close +)").expect_err("fails");
    assert_eq!(broken.line, 1);
    let context = Context {
        symbol: "T",
        period: "60",
        tick: 0.01,
    };
    let script = compile("plot(nosuch(close))").expect("parses");
    let problem = run(&script, &candles(), &Map::new(), context).expect_err("fails");
    assert!(problem.message.contains("nosuch"));
}

#[test]
fn confluence_profile_v6_compiles_and_runs() {
    let source = r##"
//@version=6
indicator("Confluence Profile", overlay = true, max_bars_back = 2050, max_boxes_count = 500, max_labels_count = 500, max_lines_count = 200)

atrLen = input.int(14, "ATR length", minval = 1)
tolAtr = input.float(0.15, "Tolerance (ATR)", minval = 0.01, step = 0.01)
colBull = input.color(#1D9E75, "Bull")
colBear = input.color(#E24B4A, "Bear")
colTxt = chart.fg_color
colTxtBg = color.new(chart.bg_color, 25)
atrV = ta.atr(atrLen)

type Zone
    float top
    float bot
    int   leftIdx
    bool  isBull
    bool  isFvg
    float ce
    float top0
    float bot0
    bool  armed     = false
    bool  touching  = false
    bool  epConf    = false
    bool  confirmed = false
    int   tests     = 0

var array<Zone> obZones = array.new<Zone>()
var array<box> mBoxes = array.new<box>()
var array<label> mLabels = array.new<label>()
var array<line> mLines = array.new<line>()

f_extreme(int o1, int o2, bool hi) =>
    float p = na
    int   i = na
    int   a = math.max(0, o1)
    int   b = math.min(o2, math.min(bar_index, 200))
    if a <= b
        for off = a to b
            float v = hi ? high[off] : low[off]
            if na(p) or (hi ? v > p : v < p)
                p := v
                i := bar_index - off
    [p, i]

f_addZone(array<Zone> zs, float t, float b, int leftIdx, bool isBull, bool isFvg) =>
    if zs.size() >= 300
        zs.shift()
    zs.push(Zone.new(t, b, leftIdx, isBull, isFvg, (t + b) / 2, t, b))

f_track(array<Zone> zs) =>
    bool bUp = false
    if zs.size() > 0
        for i = zs.size() - 1 to 0
            Zone z = zs.get(i)
            if z.isBull and close < z.bot
                zs.remove(i)
                bUp := true
                continue
            bool touch = low <= z.top and high >= z.bot
            if not z.armed
                if not touch
                    z.armed := true
    bUp

[hp, hi] = f_extreme(0, 5, true)
if barstate.isconfirmed and bar_index == 20
    f_addZone(obZones, high, low, bar_index, true, false)
if barstate.isconfirmed
    _ = f_track(obZones)

heatCol(float v) =>
    v < 0.5 ? color.from_gradient(v, 0.0, 0.5, #378ADD, #EF9F27) : color.from_gradient(v, 0.5, 1.0, #EF9F27, #E24B4A)

float cumVol = ta.cum(nz(volume))
var table wm = table.new(position.bottom_right, 1, 1)
if barstate.isfirst
    table.cell(wm, 0, 0, "Confluence", text_color = color.new(color.gray, 70), text_size = size.large)

if barstate.islast and not na(atrV)
    hs = array.from(high, high, high)
    vProf = array.new<float>()
    prof = array.new<float>(5, 1.0)
    raw = prof.copy()
    vProf.concat(raw)
    float pMax = vProf.max()
    for z in obZones
        if z.isBull
            mBoxes.push(box.new(z.leftIdx, z.top, bar_index, z.bot, border_color = heatCol(0.6), border_width = 1, bgcolor = color(na)))
    mLines.push(line.new(bar_index - 5, close, bar_index, close, color = colTxt, style = line.style_dotted, width = 1))
    mLabels.push(label.new(bar_index, high, str.tostring(pMax, format.mintick) + " " + str.tostring(cumVol, "#.#"), color = colTxtBg, textcolor = colTxt, size = size.small))
"##;
    let found = output(source);
    assert_eq!(found.declaration.title, "Confluence Profile");
    assert!(!found.lines.is_empty());
    assert!(!found.labels.is_empty());
    assert!(!found.tables.is_empty());
}
