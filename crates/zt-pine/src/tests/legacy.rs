//! Pine v1–v4 scripts and chat-style text upgraded or repaired before compiling.
use crate::{
    compile, run,
    source::{legacy, repair},
    Context, Output,
};
use serde_json::Map;
use zt_core::market::{Candle, UtcSeconds};

const CONTEXT: Context<'_> = Context {
    symbol: "TEST",
    period: "60",
    tick: 0.01,
};

fn candles() -> Vec<Candle> {
    (0..60)
        .map(|at| {
            let close = 100.0 + (at as f64 * 0.7).sin() * 5.0 + at as f64 * 0.1;
            Candle {
                time: UtcSeconds::new(1_700_000_000 + at * 3600).unwrap(),
                open: close - 0.3,
                high: close + 1.0,
                low: close - 1.0,
                close,
                volume: 10.0 + at as f64,
            }
        })
        .collect()
}

fn output(source: &str) -> Output {
    let script =
        compile(source).unwrap_or_else(|p| panic!("compiles: {} (line {})", p.message, p.line));
    run(&script, &candles(), &Map::new(), CONTEXT).expect("runs")
}

fn plot(source: &str) -> Vec<f64> {
    output(source).plots[0].values.clone()
}

fn same(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(x, y)| (x.is_nan() && y.is_nan()) || (x - y).abs() < 1e-9)
}

#[test]
fn v4_names_run_as_their_v5_namespaces() {
    let v4 = "//@version=4\nstudy(\"a\")\nlen = input(5, type=input.integer)\nplot(sma(close, len) + rsi(close, 3) - max(open, close))";
    let v5 = "//@version=5\nindicator(\"a\")\nlen = input.int(5)\nplot(ta.sma(close, len) + ta.rsi(close, 3) - math.max(open, close))";
    assert!(same(&plot(v4), &plot(v5)));
    assert!(!compile(v4).unwrap().notes.is_empty());
}

#[test]
fn iff_becomes_a_conditional_and_own_names_stay() {
    let v4 = "//@version=4\nstudy(\"a\")\nsma(x, n) => x * n\nplot(iff(close > open, 1, 2) + sma(close, 2))";
    let v5 = "//@version=5\nindicator(\"a\")\nf(x, n) => x * n\nplot((close > open ? 1 : 2) + f(close, 2))";
    assert!(same(&plot(v4), &plot(v5)));
}

#[test]
fn transp_goes_into_the_colour() {
    let (text, _) = legacy::upgrade(
        "//@version=4\nstudy(\"a\")\nplot(close, color=color.red, transp=40)",
        false,
    );
    assert!(text.contains("color=color.new(color.red, 40)"), "{text}");
    assert!(!text.contains("transp"));
    // v4 filled backgrounds without a transparency at 90.
    let (text, _) = legacy::upgrade("//@version=4\nstudy(\"a\")\nbgcolor(color.red)", false);
    assert!(text.contains("color.new(color.red, 90)"), "{text}");
}

#[test]
fn v2_bare_values_and_versionless_scripts() {
    let (text, _) = legacy::upgrade(
        "//@version=2\nstudy(\"a\")\nplot(close, color=red, style=histogram)",
        false,
    );
    assert!(
        text.contains("color=color.red") && text.contains("style=plot.style_histogram"),
        "{text}"
    );
    assert_eq!(legacy::legacy_version("study(\"x\")\nplot(close)"), Some(1));
    assert_eq!(
        legacy::legacy_version("indicator(\"x\")\nplot(ta.sma(close, 2))"),
        None
    );
    assert!(same(
        &plot("study(\"x\")\nplot(ema(close, 4))"),
        &plot("//@version=5\nindicator(\"x\")\nplot(ta.ema(close, 4))")
    ));
}

#[test]
fn when_skips_the_order_on_false_bars() {
    let (text, _) = legacy::upgrade(
        "//@version=5\nstrategy(\"s\")\nstrategy.entry(\"L\", strategy.long, when = close > open)",
        false,
    );
    assert!(
        text.contains("(close > open) ? strategy.entry(\"L\", strategy.long) : na"),
        "{text}"
    );
}

#[test]
fn chat_style_text_is_repaired_and_keeps_its_lines() {
    let source = "```pine\n//@version=5\nindicator(“c”)\na = close > open && volume > 0 || false;\nb = !a\n/* note\nmore */\nif b\n  x = None\nplot(a ? 1 : 0)\n```";
    let script = compile(source).expect("repaired");
    assert!(script.notes.len() >= 4, "{:?}", script.notes);
    let wanted = plot(
        "//@version=5\nindicator(\"c\")\na = close > open and volume > 0 or false\nplot(a ? 1 : 0)",
    );
    assert!(same(&output(source).plots[0].values, &wanted));
    let (clean, _) = repair::transport(source);
    let (fixed, _) = repair::c_style(&clean).unwrap();
    assert_eq!(fixed.split('\n').count(), source.split('\n').count());
}

#[test]
fn escaped_single_line_source_is_unescaped() {
    let (text, notes) = repair::transport("//@version=5\\nindicator(\\\"e\\\")\\nplot(close)");
    assert_eq!(text, "//@version=5\nindicator(\"e\")\nplot(close)");
    assert_eq!(notes.len(), 1);
}

#[test]
fn a_valid_v6_script_is_left_alone() {
    let source = "//@version=6\nindicator(\"v6\")\nlen = input.int(5)\nplot(ta.sma(close, len))";
    let script = compile(source).unwrap();
    assert!(script.notes.is_empty(), "{:?}", script.notes);
    // `!=` and strings with `&&` are not C operators.
    let (text, _) = repair::c_style("a = close != open\ns = \"a && b\"\nb = !a").unwrap();
    assert_eq!(text, "a = close != open\ns = \"a && b\"\nb = not a");
}

#[test]
fn limits_stop_huge_arrays_and_sources() {
    let script = compile("//@version=6\nindicator(\"a\")\nvar a = array.new<float>()\nfor i = 0 to 2000\n    array.push(a, i)\nplot(close)").unwrap();
    let problem = run(&script, &candles(), &Map::new(), CONTEXT).unwrap_err();
    assert!(problem.message.contains("100,000"), "{}", problem.message);
    let long = format!(
        "//@version=6\nindicator(\"a\")\nplot(close)\n{}",
        "// x\n".repeat(50_000)
    );
    assert!(compile(&long).is_err());
}

#[test]
fn a_problem_on_the_last_line_names_it() {
    let problem =
        compile("//@version=6\nindicator(\"a\")\nplot(close)\nx = ta.crossover(").unwrap_err();
    assert_eq!(problem.line, 4, "{}", problem.message);
}
