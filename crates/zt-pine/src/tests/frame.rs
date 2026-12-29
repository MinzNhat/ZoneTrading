//! `indicator(timeframe = …)`: the script on a higher timeframe, shown on chart bars.
use crate::{compile, run, Context, Session};
use serde_json::Map;
use zt_core::market::{Candle, UtcSeconds};

const CONTEXT: Context<'_> = Context {
    symbol: "TEST",
    period: "60",
    tick: 0.01,
};

/// Hourly bars from a whole day, closes 1, 2, 3…
fn hours(count: i64) -> Vec<Candle> {
    (0..count)
        .map(|at| {
            let close = 1.0 + at as f64;
            Candle {
                time: UtcSeconds::new(1_700_006_400 + at * 3600).unwrap(),
                open: close,
                high: close + 0.5,
                low: close - 0.5,
                close,
                volume: 1.0,
            }
        })
        .collect()
}

/// Plotted values with `na` as `None`, so they compare.
fn seen(values: Vec<f64>) -> Vec<Option<f64>> {
    values
        .into_iter()
        .map(|v| (!v.is_nan()).then_some(v))
        .collect()
}

fn plotted(source: &str, candles: &[Candle]) -> Vec<f64> {
    let script = compile(source).expect("compiles");
    run(&script, candles, &Map::new(), CONTEXT)
        .expect("runs")
        .plots[0]
        .values
        .clone()
}

#[test]
fn values_sit_where_the_higher_bar_closes() {
    let source =
        "//@version=6\nindicator(\"f\", timeframe = \"240\")\nplot(close)\nplot(bar_index)";
    let values = plotted(source, &hours(10));
    let shown: Vec<(usize, f64)> = values
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, v)| !v.is_nan())
        .collect();
    // 4-hour bars close at hours 3 and 7; the forming one shows on the last loaded bar.
    assert_eq!(shown, vec![(3, 4.0), (7, 8.0), (9, 10.0)]);
}

#[test]
fn without_gaps_the_last_closed_value_repeats() {
    let source =
        "//@version=6\nindicator(\"f\", timeframe = \"240\", timeframe_gaps = false)\nplot(close)";
    let values = plotted(source, &hours(10));
    assert!(values[0].is_nan());
    assert_eq!(&values[3..10], &[4.0, 4.0, 4.0, 4.0, 8.0, 8.0, 10.0]);
}

#[test]
fn a_lower_or_equal_timeframe_runs_on_the_chart() {
    let values = plotted(
        "//@version=6\nindicator(\"f\", timeframe = \"60\")\nplot(close)",
        &hours(5),
    );
    assert_eq!(values, vec![1.0, 2.0, 3.0, 4.0, 5.0]);
}

#[test]
fn a_session_follows_ticks_on_the_higher_frame() {
    let source = "//@version=6\nindicator(\"f\", timeframe = \"240\")\nplot(ta.sma(close, 2))";
    let mut session = Session::new(compile(source).unwrap(), Map::new(), CONTEXT);
    let mut candles = hours(9);
    let first = session.update(&candles).unwrap().plots[0].values.clone();
    assert_eq!(seen(first), seen(plotted(source, &candles)));
    candles.last_mut().unwrap().close = 50.0;
    let ticked = session.update(&candles).unwrap().plots[0].values.clone();
    assert_eq!(seen(ticked), seen(plotted(source, &candles)));
    candles.extend(hours(12).into_iter().skip(9));
    let more = session.update(&candles).unwrap().plots[0].values.clone();
    assert_eq!(seen(more), seen(plotted(source, &candles)));
}

#[test]
fn the_feed_gives_the_bars_before_the_chart() {
    // Chart: hours 8..12 only. Feed: the 4-hour bars from hour 0, so `bar_index` counts them.
    let all = hours(12);
    let feed: Vec<Candle> = all
        .chunks(4)
        .map(|four| Candle {
            time: four[0].time,
            open: four[0].open,
            high: four.iter().map(|c| c.high).fold(f64::MIN, f64::max),
            low: four.iter().map(|c| c.low).fold(f64::MAX, f64::min),
            close: four[3].close,
            volume: 4.0,
        })
        .collect();
    let source = "//@version=6\nindicator(\"f\", timeframe = \"240\")\nplot(bar_index)\nplot(ta.sma(close, 3))";
    let script = compile(source).expect("compiles");
    let mut session = Session::new(script, Map::new(), CONTEXT);
    let chart = &all[8..];
    let first = session.update(chart).expect("runs");
    assert!(first.wants.contains(&(String::new(), 14_400)));
    session.set_feeds(&[(String::new(), 14_400, feed)]);
    let out = session.update(chart).expect("runs");
    // Two feed bars come first: the chart's only higher bar is the third.
    assert_eq!(
        seen(out.plots[0].values.clone()),
        vec![None, None, None, Some(2.0)]
    );
    // SMA(3) of closes 4, 8 and 12 exists on the chart's first higher bar.
    assert_eq!(
        seen(out.plots[1].values.clone()),
        vec![None, None, None, Some(8.0)]
    );
}

/// Minute bars from `start` with a slow wave, so every interval has the same ticks.
fn minutes(start: i64, count: i64) -> Vec<Candle> {
    (0..count)
        .map(|at| {
            let close = 100.0 + (at as f64 / 37.0).sin() * 5.0 + at as f64 * 0.001;
            Candle {
                time: UtcSeconds::new(start + at * 60).unwrap(),
                open: close,
                high: close + 0.2,
                low: close - 0.2,
                close,
                volume: 1.0,
            }
        })
        .collect()
}

/// Groups minute bars into bars of `span` seconds whose edges sit `shift` past midnight UTC.
fn grouped(bars: &[Candle], span: i64, shift: i64) -> Vec<Candle> {
    let mut out: Vec<Candle> = Vec::new();
    for c in bars {
        let open = (c.time.value() - shift).div_euclid(span) * span + shift;
        match out.last_mut() {
            Some(last) if last.time.value() == open => {
                last.high = last.high.max(c.high);
                last.low = last.low.min(c.low);
                last.close = c.close;
                last.volume += c.volume;
            }
            _ => out.push(Candle {
                time: UtcSeconds::new(open).unwrap(),
                ..*c
            }),
        }
    }
    out
}

#[test]
fn every_chart_interval_builds_the_same_higher_series() {
    // A broker 4h feed on server time: its bars open at 01:00, 05:00… UTC.
    let day = 1_699_920_000; // a midnight UTC
    let ticks = minutes(day, 60 * 24 * 20);
    let feed = grouped(&ticks, 14_400, 3_600);
    let declaration = crate::Declaration {
        kind: "indicator".into(),
        timeframe: "240".into(),
        ..Default::default()
    };
    let mut series = Vec::new();
    for (period, span, depth) in [("1", 60, 3_000), ("5", 300, 2_000), ("15", 900, 900)] {
        let chart = grouped(&ticks, span, 0);
        let chart = &chart[chart.len() - depth..];
        let frame = crate::run::frame::frame_of(&declaration, period).expect("higher");
        let mapping = crate::run::frame::map(chart, &frame, period, Some(&feed));
        series.push(mapping.candles);
    }
    assert_eq!(series[0], series[1]);
    assert_eq!(series[1], series[2]);
    assert_eq!(series[0].len(), feed.len());
}
