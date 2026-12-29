//! Reproducible release-mode benchmark suite for ZoneTrading v1.0.0.
//!
//! Measures all 7 core performance dimensions:
//! 1. Multi-chart scaling: 1 / 4 / 8 / 16 charts
//! 2. 15-20 indicators running simultaneously on one chart
//! 3. Heavy MTF Pine Script (4,000 bars Web cap & 20,000 bars Native cap)
//! 4. Footprint & Liquidity Heatmap under high tick/depth volume
//! 5. High-speed Replay stepping with live indicator + Pine updates
//! 6. WebSocket reconnect + 300-bar gap backfill merge/dedup
//! 7. Sustained continuous run (wall time, throughput, and process RSS memory)
//!
//! Run with:
//!   cargo run --release -p zt-studies --example bench_suite

use serde_json::Map;
use std::time::Instant;
use zt_core::layout::Ids;
use zt_core::market::{Candle, UtcSeconds};
use zt_pine::{compile, Context, Session};
use zt_studies::market::footprint::{group_rows, imbalances, summary, FootprintRow};
use zt_studies::market::heatmap::LiquidityHeatmap;
use zt_studies::{Indicator, ALL};

const HOUR: i64 = 3600;
const DAY: i64 = 86_400;
const T0: i64 = 1_700_006_400;

const CTX: Context<'_> = Context {
    symbol: "BINANCE:BTCUSDT",
    period: "60",
    tick: 0.01,
};

const HEAVY_PINE: &str = r#"
//@version=5
indicator("Bench Heavy MTF Suite", overlay=true)
fast = ta.ema(close, 9)
slow = ta.ema(close, 21)
trend = ta.ema(close, 200)
rsi = ta.rsi(close, 14)
atr = ta.atr(14)
[m, s, h] = ta.macd(close, 12, 26, 9)
htf = request.security(syminfo.tickerid, "D", close, barmerge.gaps_off, barmerge.lookahead_off)
upper = fast + atr * 2.0
lower = fast - atr * 2.0
plot(fast)
plot(slow)
plot(trend)
plot(htf)
plot(upper)
plot(lower)
plot(rsi + m + s + h)
"#;

fn synth_bars(count: usize, step: i64) -> Vec<Candle> {
    let mut out = Vec::with_capacity(count);
    let mut price = 50_000.0_f64;
    for i in 0..count {
        let wave = ((i as f64) * 0.07).sin() * 120.0 + ((i as f64) * 0.013).cos() * 45.0;
        let open = price;
        let close = (50_000.0 + wave + (i as f64) * 0.15).max(100.0);
        let high = open.max(close) + 35.0;
        let low = (open.min(close) - 35.0).max(50.0);
        out.push(Candle {
            time: UtcSeconds::new(T0 + i as i64 * step).expect("valid timestamp"),
            open,
            high,
            low,
            close,
            volume: 100.0 + (i % 50) as f64 * 3.5,
        });
        price = close;
    }
    out
}

fn bench_pine(name: &str, bar_count: usize, ticks: usize) {
    let mut bars = synth_bars(bar_count, HOUR);
    let d1_count = (bar_count / 24).max(2) + 1;
    let d1 = synth_bars(d1_count, DAY);
    let script = compile(HEAVY_PINE).expect("compiles");

    let t_full = Instant::now();
    let mut session = Session::new(script, Map::new(), CTX);
    session.set_feeds(&[(String::new(), DAY, d1)]);
    let out = session.update(&bars).expect("full run");
    let full_ms = t_full.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(out.plots[0].values.len(), bar_count);

    let mut tick_times = Vec::with_capacity(ticks);
    for t in 0..ticks {
        let last = bars.last_mut().expect("non-empty bars");
        last.close += if t % 2 == 0 { 1.25 } else { -1.10 };
        last.high = last.high.max(last.close);
        last.low = last.low.min(last.close);
        let start = Instant::now();
        let _ = session.update(&bars).expect("tick update");
        tick_times.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    tick_times.sort_by(|a, b| a.total_cmp(b));
    let avg_tick = tick_times.iter().sum::<f64>() / tick_times.len() as f64;
    let p99_tick = tick_times[(tick_times.len() * 99 / 100).min(tick_times.len() - 1)];
    println!(
        "{name:38} | full: {full_ms:7.2} ms | live tick avg: {avg_tick:6.3} ms | p99: {p99_tick:6.3} ms"
    );
}

fn bench_multi_pane(panes: usize, bars_per_pane: usize) {
    let script = compile(HEAVY_PINE).expect("compiles");
    let d1 = synth_bars((bars_per_pane / 24).max(2) + 1, DAY);
    let mut sessions: Vec<(Session, Vec<Candle>)> = (0..panes)
        .map(|_| {
            let mut s = Session::new(script.clone(), Map::new(), CTX);
            s.set_feeds(&[(String::new(), DAY, d1.clone())]);
            (s, synth_bars(bars_per_pane, HOUR))
        })
        .collect();

    let t_cold = Instant::now();
    for (s, bars) in &mut sessions {
        let _ = s.update(bars).expect("cold pane");
    }
    let cold_ms = t_cold.elapsed().as_secs_f64() * 1000.0;

    let t_tick = Instant::now();
    for (s, bars) in &mut sessions {
        bars.last_mut().expect("non-empty pane bars").close += 0.75;
        let _ = s.update(bars).expect("tick pane");
    }
    let tick_ms = t_tick.elapsed().as_secs_f64() * 1000.0;
    println!(
        "Multi-chart ({panes:2} panes x {bars_per_pane} bars)      | cold: {cold_ms:7.2} ms ({:5.2}/p) | 1 tick all: {tick_ms:6.2} ms",
        cold_ms / panes as f64
    );
}

fn bench_many_indicators(count: usize, bar_count: usize) {
    let bars = synth_bars(bar_count, HOUR);
    let mut ids = Ids::new(1);
    let plot_defs: Vec<_> = ALL.iter().filter(|d| !d.id.starts_with("pine")).collect();
    let indicators: Vec<Indicator> = (0..count)
        .map(|i| Indicator::new(plot_defs[i % plot_defs.len()], &mut ids))
        .collect();

    let t0 = Instant::now();
    let mut total_plots = 0usize;
    for ind in &indicators {
        total_plots += ind.plots(&bars).len();
    }
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    println!(
        "Simultaneous indicators ({count:2} x {bar_count} b) | total: {elapsed_ms:6.2} ms | plots emitted: {total_plots}"
    );
}

fn bench_orderflow(footprint_rows: usize, heatmap_diffs: usize) {
    let rows: Vec<FootprintRow> = (0..footprint_rows)
        .map(|i| FootprintRow {
            price: 50_000.0 + (i % 400) as f64 * 0.5,
            sell: 1.5 + (i % 17) as f64,
            buy: 2.0 + (i % 19) as f64,
            neutral: 0.25,
        })
        .collect();
    let t_fp = Instant::now();
    let grouped = group_rows(&rows, 5.0);
    let sum = summary(&grouped);
    let imb = imbalances(&grouped, 5.0, 300.0);
    let fp_ms = t_fp.elapsed().as_secs_f64() * 1000.0;

    let mut hm = LiquidityHeatmap::default();
    let bids: Vec<(f64, f64)> = (0..200)
        .map(|i| (49_990.0 - i as f64 * 5.0, 10.0 + (i % 30) as f64))
        .collect();
    let asks: Vec<(f64, f64)> = (0..200)
        .map(|i| (50_010.0 + i as f64 * 5.0, 10.0 + (i % 25) as f64))
        .collect();
    let t_hm = Instant::now();
    for step in 0..heatmap_diffs {
        hm.apply_diff(T0 + step as i64 * 2, &bids, &asks, 5.0);
    }
    let hm_ms = t_hm.elapsed().as_secs_f64() * 1000.0;
    println!(
        "Footprint ({footprint_rows} rows) + Heatmap ({heatmap_diffs} diffs) | fp: {fp_ms:6.2} ms (imb:{}) | hm: {hm_ms:6.2} ms (snaps:{}, vol:{:.0})",
        imb.buy.len() + imb.sell.len(),
        hm.len(),
        sum.total
    );
}

fn bench_replay(history_bars: usize, replay_steps: usize) {
    let all = synth_bars(history_bars + replay_steps, HOUR);
    let script = compile(
        r#"
//@version=5
indicator("Replay EMA+RSI")
plot(ta.ema(close, 21))
plot(ta.rsi(close, 14))
"#,
    )
    .expect("compiles");
    let mut session = Session::new(script, Map::new(), CTX);
    let _ = session.update(&all[..history_bars]).expect("seed");

    let t0 = Instant::now();
    for step in 1..=replay_steps {
        let _ = session.update(&all[..history_bars + step]).expect("step");
    }
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let steps_per_sec = (replay_steps as f64) / (elapsed_ms / 1000.0).max(1e-9);
    println!(
        "High-speed Replay ({replay_steps} steps @ {history_bars}b)  | total: {elapsed_ms:6.2} ms ({:.3} ms/bar, {steps_per_sec:.0} bars/s)",
        elapsed_ms / replay_steps as f64
    );
}

fn bench_reconnect_backfill(existing_bars: usize, gap_bars: usize) {
    let mut series = synth_bars(existing_bars, HOUR);
    let tail_start = existing_bars.saturating_sub(50);
    let refresh = synth_bars(existing_bars + gap_bars, HOUR)[tail_start..].to_vec();

    let t0 = Instant::now();
    let cut = refresh[0].time;
    let keep = series.partition_point(|c| c.time < cut);
    series.truncate(keep);
    series.extend_from_slice(&refresh);
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(series.len(), existing_bars + gap_bars);
    println!(
        "WS Reconnect + {gap_bars}-bar gap backfill     | merge into {existing_bars} bars: {elapsed_ms:6.3} ms"
    );
}

fn bench_sustained_stream(duration_secs: f64) {
    let mut bars = synth_bars(4_000, HOUR);
    let mut hm = LiquidityHeatmap::default();
    let bids: Vec<(f64, f64)> = (0..100)
        .map(|i| (49_990.0 - i as f64 * 5.0, 12.0))
        .collect();
    let asks: Vec<(f64, f64)> = (0..100)
        .map(|i| (50_010.0 + i as f64 * 5.0, 12.0))
        .collect();
    let script = compile(HEAVY_PINE).expect("compiles");
    let mut session = Session::new(script, Map::new(), CTX);
    let d1 = synth_bars(170, DAY);
    session.set_feeds(&[(String::new(), DAY, d1)]);
    let _ = session.update(&bars).expect("seed");

    let rss_start = current_rss_mb();
    let start = Instant::now();
    let mut cycles = 0usize;
    while start.elapsed().as_secs_f64() < duration_secs {
        let last = bars.last_mut().expect("non-empty bars");
        last.close += if cycles.is_multiple_of(2) { 0.5 } else { -0.45 };
        let _ = session.update(&bars).expect("tick");
        hm.apply_diff(T0 + cycles as i64 * 2, &bids, &asks, 5.0);
        cycles += 1;
    }
    let elapsed = start.elapsed().as_secs_f64();
    let rss_end = current_rss_mb();
    println!(
        "Sustained continuous ({elapsed:.2}s)          | {cycles} full Pine+Heatmap cycles ({:.1}/s) | RSS: {rss_start:.1} -> {rss_end:.1} MB",
        cycles as f64 / elapsed
    );
}

fn current_rss_mb() -> f64 {
    let pid = std::process::id();
    #[cfg(target_os = "windows")]
    {
        if let Ok(out) = std::process::Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"])
            .output()
        {
            let text = String::from_utf8_lossy(&out.stdout);
            if let Some(last_col) = text.trim().rsplit("\",\"").next() {
                let digits: String = last_col.chars().filter(|c| c.is_ascii_digit()).collect();
                if let Ok(kb) = digits.parse::<f64>() {
                    return kb / 1024.0;
                }
            }
        }
        0.0
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = pid;
        if let Ok(statm) = std::fs::read_to_string("/proc/self/statm") {
            if let Some(pages) = statm
                .split_whitespace()
                .nth(1)
                .and_then(|s| s.parse::<f64>().ok())
            {
                return pages * 4096.0 / (1024.0 * 1024.0);
            }
        }
        0.0
    }
}

fn main() {
    println!("=== ZoneTrading v1.0.0 Extended Release Benchmark Suite ===");
    bench_multi_pane(1, 4_000);
    bench_multi_pane(4, 4_000);
    bench_multi_pane(8, 4_000);
    bench_multi_pane(16, 4_000);
    bench_many_indicators(20, 4_000);
    bench_pine("Heavy MTF Pine (4,000 bars / Web)", 4_000, 100);
    bench_pine("Heavy MTF Pine (20,000 bars / Nat)", 20_000, 100);
    bench_orderflow(50_000, 600);
    bench_replay(2_000, 500);
    bench_reconnect_backfill(30_000, 300);
    bench_sustained_stream(3.0);
}
