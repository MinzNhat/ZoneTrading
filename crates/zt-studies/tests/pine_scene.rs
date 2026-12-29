//! Integration tests verifying Pine outputs against native indicators and `pine_view` scenes.
#![allow(clippy::unwrap_used)]

use serde_json::Map;
use zt_core::drawings::Kind;
use zt_core::layout::Ids;
use zt_core::market::{Candle, UtcSeconds};
use zt_pine::{compile, run, Context, Output, Session, DEFAULT_SOURCE};
use zt_studies::averages;
use zt_studies::pine::view::{plots, scene};
use zt_studies::Indicator;

fn candles() -> Vec<Candle> {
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

fn output(source: &str) -> Output {
    let context = Context {
        symbol: "TEST",
        period: "60",
        tick: 0.01,
    };
    let script = compile(source).expect("compiles");
    run(&script, &candles(), &Map::new(), context).expect("runs")
}

fn close_enough(a: &[f64], b: &[f64]) {
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(b) {
        assert!(
            (x.is_nan() && y.is_nan()) || (x - y).abs() < 1e-9,
            "{x} != {y}"
        );
    }
}

#[test]
fn the_default_script_is_the_simple_mean() {
    let found = output(DEFAULT_SOURCE);
    assert!(found.declaration.overlay);
    assert_eq!(found.inputs[0].id, "int:Period:0");
    let closes = averages::closes(&candles());
    close_enough(&found.plots[0].values, &averages::mean(&closes, 20));
}

#[test]
fn ema_and_rsi_match_the_built_in_indicators() {
    let found = output(
        "indicator(\"x\")\nplot(ta.ema(close, 14))\nplot(ta.rsi(close, 14))\nrange = bar_index == 0 ? na : math.max(high - low, math.max(math.abs(high - close[1]), math.abs(low - close[1])))\nplot(ta.rma(range, 14))",
    );
    let all = candles();
    close_enough(
        &found.plots[0].values,
        &averages::exponential(&averages::closes(&all), 14),
    );
    close_enough(&found.plots[1].values, &averages::rsi(&all, 14));
    close_enough(&found.plots[2].values, &averages::atr(&all, 14));
}

/// Runs the script at `ZT_PINE_FILE` on the test candles: a local check for scripts users send.
#[test]
#[ignore]
fn external_pine_script() {
    let Ok(path) = std::env::var("ZT_PINE_FILE") else {
        return;
    };
    let source = std::fs::read_to_string(path).expect("reads");
    // Probes split by `//----` lines each run alone, and only their outcome is printed.
    if source.contains("\n//----") {
        let context = Context {
            symbol: "TEST",
            period: "60",
            tick: 0.01,
        };
        for part in source.split("\n//----") {
            let name = part
                .lines()
                .find(|l| l.starts_with("// "))
                .unwrap_or("")
                .to_string();
            let outcome = match compile(part) {
                Err(problem) => format!("COMPILE {}", problem.message),
                Ok(script) => match run(&script, &candles(), &Map::new(), context) {
                    Err(problem) => format!("RUN {}", problem.message),
                    Ok(_) => "ok".into(),
                },
            };
            if outcome != "ok" {
                println!("{name} => {outcome}");
            }
        }
        return;
    }
    let script = match compile(&source) {
        Ok(one) => one,
        Err(problem) => panic!("compile: line {} {}", problem.line, problem.message),
    };
    let context = Context {
        symbol: "TEST",
        period: "60",
        tick: 0.01,
    };
    // ZT_PINE_BARS asks for a longer history, to time a heavy script.
    let count = std::env::var("ZT_PINE_BARS")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(300);
    let mut bars = candles_of(count);
    // ZT_PINE_BASE moves the made-up prices, e.g. to gold's level.
    if let Some(base) = std::env::var("ZT_PINE_BASE")
        .ok()
        .and_then(|n| n.parse::<f64>().ok())
    {
        for one in &mut bars {
            one.open += base;
            one.high += base;
            one.low += base;
            one.close += base;
        }
    }
    // ZT_PINE_SAVED runs with the input values a newly added chart indicator keeps.
    let saved = match std::env::var("ZT_PINE_SAVED") {
        Ok(_) => {
            let probe = Indicator::probe(&source).expect("probes");
            let mut ids = Ids::new(7);
            Indicator::pine_with(&source, &probe, &mut ids).pine_values()
        }
        Err(_) => Map::new(),
    };
    // ZT_PINE_STEP sets the seconds between bars (and the chart period in minutes).
    let step: i64 = std::env::var("ZT_PINE_STEP")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(3600);
    for (at, one) in bars.iter_mut().enumerate() {
        one.time = UtcSeconds::new(1_700_000_000 + at as i64 * step).unwrap();
    }
    let period = (step / 60).max(1).to_string();
    let context = Context {
        period: &period,
        ..context
    };
    println!("saved inputs {saved:?}");
    let started = std::time::Instant::now();
    let output = match run(&script, &bars, &saved, context) {
        Ok(one) => one,
        Err(problem) => panic!("run: line {} {}", problem.line, problem.message),
    };
    for input in &output.inputs {
        println!(
            "input {} kind={} usual={} options={:?}",
            input.id, input.kind, input.usual, input.options
        );
    }
    println!("bars={} ran in {:?}", bars.len(), started.elapsed());
    if std::env::var("ZT_PINE_LIVE").is_ok() {
        // A session: the history once, then a new bar and a tick on it.
        let mut session = Session::new(script.clone(), saved.clone(), context);
        let started = std::time::Instant::now();
        session.update(&bars[..bars.len() - 1]).expect("history");
        println!("live: history {:?}", started.elapsed());
        let started = std::time::Instant::now();
        session.update(&bars).expect("new bar");
        println!("live: new bar {:?}", started.elapsed());
        let mut moved = bars.clone();
        if let Some(last) = moved.last_mut() {
            last.close += 0.5;
            last.high = last.high.max(last.close);
        }
        let started = std::time::Instant::now();
        session.update(&moved).expect("tick");
        println!("live: tick {:?}", started.elapsed());
    }
    for (at, plot) in output.plots.iter().enumerate() {
        let shown = plot.values.iter().filter(|v| v.is_finite()).count();
        let last = plot.values.last().copied().unwrap_or(f64::NAN);
        let low = plot
            .values
            .iter()
            .copied()
            .filter(|v| v.is_finite())
            .fold(f64::MAX, f64::min);
        println!(
            "plot {at} {:?} values={shown} last={last:.4} low={low:.4}",
            plot.title
        );
    }
    for label in output.labels.iter().flatten() {
        println!("label @{} {:?}", label.bar, label.text);
    }
    let lines = output.lines.iter().flatten().count();
    let boxes = output.boxes.iter().flatten().count();
    let polylines = output.polylines.iter().flatten().count();
    println!(
        "lines={lines} boxes={boxes} polylines={polylines} shapes={}",
        output.shapes.len()
    );
    let scene = scene(&output, &bars);
    println!(
        "overlay={} plots={} tables={}",
        output.declaration.overlay,
        output.plots.len(),
        output.tables.iter().flatten().count()
    );
    if let Some(table) = &scene.table {
        println!(
            "table corner={} title={:?} head={:?}",
            table.corner, table.title, table.head
        );
        for row in &table.rows {
            println!("  {row:?}");
        }
    }
}

#[test]
fn tables_keep_cells_merges_and_tooltips() {
    let found = output(
        "indicator(\"x\", overlay = true)
var t = table.new(position.top_right, 3, 3)
var u = table.new(position.bottom_left, 1, 1)
if barstate.islast
    t.cell(0, 0, \"Title\")
    t.merge_cells(0, 0, 2, 0)
    t.cell(0, 1, \"a\", bgcolor = color.green, text_halign = text.align_left, tooltip = \"tip a\")
    t.cell(1, 1, \"b\")
    t.merge_cells(1, 1, 2, 2)
    t.cell(0, 2, \"c\", text_size = size.large)
    u.cell(0, 0, \"second\")",
    );
    let bars = candles();
    let scene = scene(&found, &bars);
    let first = scene.table.expect("a table");
    assert_eq!(first.title, vec!["Title".to_string()]);
    let grid = first.grid.expect("cells");
    assert_eq!((grid.columns, grid.rows), (3, 2));
    assert_eq!(grid.cells[0].text, "a");
    assert_eq!(grid.cells[0].align, 0.0);
    assert_eq!(grid.cells[0].tooltip, "tip a");
    assert!(grid.cells[0].back.is_some());
    assert_eq!(grid.cells[3].size, 13.0);
    assert_eq!(grid.spans, vec![(1, 0, 2, 1)]);
    assert_eq!(scene.more_tables.len(), 1);
}

#[test]
fn styled_plots_draw_in_the_scene_and_stay_in_the_legend() {
    let found = output(
        "indicator(\"x\")
plot(close, \"cols\", color.teal, style = plot.style_columns)
plot(close - open, \"hist\", color.red, style = plot.style_histogram)
plot(close, \"area\", color.blue, style = plot.style_area)
plot(close, \"step\", color.orange, style = plot.style_stepline)",
    );
    let drawn = scene(&found, &candles());
    // Columns and areas fill, histograms and steps draw lines.
    assert!(drawn.fields.len() > 10, "fields {}", drawn.fields.len());
    assert!(drawn.lines.len() > 10, "lines {}", drawn.lines.len());
    // The legend still lists every plot, with no colour of its own on the chart.
    let listed = plots(&found);
    assert_eq!(listed.len(), 4);
}

#[test]
fn barcolor_and_plotcandle_draw_candles() {
    let bars = candles();
    let found = output(
        "indicator(\"x\", overlay = true)
barcolor(close > open ? color.yellow : na)
plotcandle(open, high, low, close, \"own\", color.purple)
plotbar(open, high, low, close, \"bars\", color.gray)",
    );
    assert_eq!(found.candle_plots.len(), 2);
    assert!(found.candle_plots[1].as_bars);
    let coloured = found.bar_colours.iter().flatten().count();
    let up = bars.iter().filter(|one| one.close > one.open).count();
    assert_eq!(coloured, up);
    let drawn = scene(&found, &bars);
    // A body field per candle drawn, recoloured or the script's own.
    assert!(
        drawn.fields.len() >= up + bars.len(),
        "fields {}",
        drawn.fields.len()
    );
}

#[test]
fn linefills_boxes_and_label_marks_reach_the_scene() {
    let found = output(
        "indicator(\"x\", overlay = true)
if barstate.islast
    a = line.new(bar_index - 10, high, bar_index, high, color = color.green)
    b = line.new(bar_index - 10, low, bar_index, low, color = color.green, style = line.style_arrow_right)
    linefill.new(a, b, color.new(color.green, 80))
    box.new(bar_index - 5, high, bar_index, low, extend = extend.right, text = \"box\", text_halign = text.align_left, text_valign = text.align_top)
    label.new(bar_index, high, \"\", style = label.style_triangleup)
    label.new(bar_index, low, \"left\", style = label.style_label_left)",
    );
    assert_eq!(found.linefills.iter().flatten().count(), 1);
    let one = found.boxes.iter().flatten().next().expect("a box");
    assert_eq!(one.extend, "right");
    assert_eq!(one.text_halign.trim_start_matches("align_"), "left");
    assert_eq!(one.text_valign.trim_start_matches("align_"), "top");
    let drawn = scene(&found, &candles());
    // Two lines, an arrow head, the box border; the fill and box body are fields.
    assert!(drawn.lines.len() >= 4, "lines {}", drawn.lines.len());
    assert!(drawn.fields.len() >= 2, "fields {}", drawn.fields.len());
    // The triangle label is a glyph, the left label its words.
    let words: Vec<&str> = drawn.words.iter().map(|one| one.text.as_str()).collect();
    assert!(words.contains(&"left"), "{words:?}");
    assert!(words.iter().any(|one| one.contains('▲')), "{words:?}");
}

#[test]
fn zt_position_docs_example_compiles_runs_and_converts_to_drawings() {
    let bars = candles();
    let found = output(
        "//@version=6
indicator(\"EMA Cross Position\", overlay = true, max_positions_count = 20)
fast = ta.ema(close, 9)
slow = ta.ema(close, 21)
atr = ta.atr(14)
plot(fast, \"EMA 9\", color = #2962ff)
plot(slow, \"EMA 21\", color = #ff9800)
if ta.crossover(fast, slow)
    zt.position.new(
        entry = close,
        stop = close - atr * 1.5,
        reward_risk = 2.0,
        x1 = bar_index,
        x2 = bar_index + 24,
        profit_color = #10b981,
        loss_color = #ef4444,
        show_ticks = false,
        show_cash = false,
        show_quantity = false
    )",
    );
    let active: Vec<_> = found.positions.iter().flatten().collect();
    assert!(
        !active.is_empty(),
        "expected at least one EMA crossover position"
    );
    let first = active[0];
    assert_eq!(first.side, "long");
    assert_eq!(first.profit_color, 0x10b981ff);
    assert_eq!(first.loss_color, 0xef4444ff);
    assert!(!first.show_ticks);
    assert!(!first.show_cash);
    assert!(!first.show_quantity);
    let drawn = scene(&found, &bars);
    assert_eq!(drawn.drawings.len(), active.len());
    assert_eq!(drawn.drawings[0].kind(), Kind::Position);
    // Replay guard: slicing candles before the last position's start hides it.
    let last_bar = active.last().unwrap().x1 as usize;
    if last_bar > 5 {
        let replayed = scene(&found, &bars[..last_bar]);
        assert!(replayed.drawings.len() < active.len());
    }
}

#[test]
fn zt_position_showcase_sample_runs_cleanly() {
    let source = include_str!("../../zt-pine/src/editor/samples/zt_position_showcase.pine");
    let found = output(source);
    assert!(found.warnings.is_empty(), "{:?}", found.warnings);
    let active = found.positions.iter().flatten().count();
    assert!(active > 0 && active <= 15, "active={active}");
    let drawn = scene(&found, &candles());
    assert_eq!(drawn.drawings.len(), active);
}
