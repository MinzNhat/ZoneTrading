//! Pure chart analysis helpers for Zoni AI (both MCP and BYOK modes):
//! - Market structure on closed candles (swings, BOS/CHoCH, unfilled FVG, nearest OB, EQH/EQL, PDH/PDL)
//! - Compact multi-timeframe OHLCV bundle encoding within a 40 KB payload budget
//! - Strict replay filtering (never leaks candles past the replay cursor or incomplete HTF bars)
//! - 60-second page-memory candle cache with in-flight deduplication (saves Cloudflare Worker requests)
//! - Validation and construction of Zoni-authored read-write chart drawings (`zonetrading.author: "zoni"`)
//!
//! Pure domain module: no UI, no storage, no network, and never places orders.
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use zt_core::{
    drawings::{Drawing, Mutation},
    market::{Candle, Timeframe},
};

mod drawings;
mod structure;
#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests;

pub use drawings::*;
pub use structure::*;

/// Extension key & value tagging drawings created by Zoni AI.
pub const ZONI_AUTHOR_KEY: &str = "zonetrading.author";
/// Value of [`ZONI_AUTHOR_KEY`] on a drawing Zoni made.
pub const ZONI_AUTHOR_VALUE: &str = "zoni";
/// Extension key naming the analysis a Zoni drawing belongs to.
pub const ZONI_GROUP_KEY: &str = "zonetrading.zoniGroup";
/// Longest group name kept.
pub const ZONI_GROUP_MOST: usize = 64;
/// The longest price alert message kept; a longer one is refused, never cut quietly.
pub const ALERT_MESSAGE_MOST: usize = 200;
/// Hard serialized payload ceiling for `get_candles` responses (~40 KB).
pub const CANDLES_BUDGET_BYTES: usize = 40_000;
/// Maximum items in a single `draw` command.
pub const MAX_DRAW_ITEMS: usize = 20;
/// Cache lifetime for fetched analysis candles (seconds) to avoid redundant Worker requests.
pub const ANALYSIS_CACHE_TTL_SECS: f64 = 60.0;
/// Default Zoni font size (px) for text tools and drawing labels.
pub const DEFAULT_ZONI_FONT_SIZE: f64 = 8.0;
/// Default "Extend from current bar" offset for Zoni drawings that support it.
pub const DEFAULT_ZONI_EXTEND_BARS: u32 = 15;
/// Maximum future bars beyond the newest candle that Zoni may anchor to.
/// Maximum bars beyond the last candle a standard drawing anchor may project when not in Replay.
pub const MAX_FUTURE_BARS: i64 = 120;
/// Minimum future time horizon (seconds) for standard drawings (7 days) so HTF drawings work on LTF charts.
pub const MAX_FUTURE_SECS_STANDARD: f64 = 7.0 * 86_400.0;
/// Future time horizon (seconds) for projection tools (Elliott waves, path, fib/gann/channels, rays): 45 days.
pub const MAX_FUTURE_SECS_PROJECTION: f64 = 45.0 * 86_400.0;

/// Latest allowed anchor timestamp: strictly `replay_now` during Replay, otherwise flexible enough
/// for HTF projections even when the open chart is on a lower timeframe.
pub fn max_future_time(last_t: f64, bar: f64, replay_now: Option<i64>, is_projection: bool) -> f64 {
    match replay_now {
        Some(r) => r as f64,
        None => {
            let min_secs = if is_projection {
                MAX_FUTURE_SECS_PROJECTION
            } else {
                MAX_FUTURE_SECS_STANDARD
            };
            last_t + (bar * MAX_FUTURE_BARS as f64).max(min_secs)
        }
    }
}

/// Whether `tool` is a forward-projecting analysis tool (Elliott waves, path, patterns, fibs, rays, channels).
pub fn is_projection_tool(tool: &str) -> bool {
    tool.starts_with("elliott")
        || tool.starts_with("fib")
        || tool.starts_with("gann")
        || tool.starts_with("pitchfork")
        || matches!(
            tool,
            "path"
                | "ray"
                | "extended"
                | "horizontal-ray"
                | "trendline"
                | "parallel-channel"
                | "regression-trend"
                | "xabcd"
                | "cypher"
                | "head-and-shoulders"
                | "abcd"
                | "triangle"
                | "three-drives"
        )
}

/// The analysis group a Zoni drawing belongs to, if any.
pub fn zoni_group(drawing: &Drawing) -> Option<String> {
    drawing
        .value()
        .get("extensions")
        .and_then(|ext| ext.get(ZONI_GROUP_KEY))
        .and_then(Value::as_str)
        .map(str::to_string)
}

/// Puts a Zoni drawing in an analysis group; `None` leaves it as it is.
pub fn with_zoni_group(drawing: Drawing, group: Option<&str>) -> Drawing {
    let Some(group) = group else {
        return drawing;
    };
    let mut value = drawing.value();
    if !value["extensions"].is_object() {
        value["extensions"] = Value::Object(serde_json::Map::new());
    }
    value["extensions"][ZONI_GROUP_KEY] = Value::String(group.to_string());
    Drawing::read(&value).unwrap_or(drawing)
}

/// Returns `true` if `drawing` was created by Zoni AI.
pub fn is_zoni_drawing(drawing: &Drawing) -> bool {
    drawing
        .value()
        .get("extensions")
        .and_then(|ext| ext.get(ZONI_AUTHOR_KEY))
        .and_then(Value::as_str)
        == Some(ZONI_AUTHOR_VALUE)
}

/// Checks whether Zoni is allowed to modify or delete `drawing`.
/// User drawings and locked drawings are always rejected with a clear reason.
pub fn can_zoni_modify(drawing: &Drawing) -> Result<(), &'static str> {
    if !is_zoni_drawing(drawing) {
        return Err("Refused: drawing belongs to the user, not Zoni.");
    }
    if drawing.is_locked() {
        return Err("Refused: drawing is locked.");
    }
    Ok(())
}

/// Rounds a price to the nearest tick step (or returns unchanged when tick <= 0).
pub fn round_tick(price: f64, tick: f64) -> f64 {
    if !price.is_finite() || !tick.is_finite() || tick <= 0.0 {
        return price;
    }
    let scaled = (price / tick).round() * tick;
    let decimals = (-tick.log10().floor()).clamp(0.0, 8.0) as i32;
    let factor = 10f64.powi(decimals);
    (scaled * factor).round() / factor
}

/// Filters candles for replay mode:
/// - Drops any candle whose start time is after `replay_now`.
/// - For higher timeframes (`tf_seconds > chart_tf_seconds`), also drops any candle whose
///   close time (`time + tf_seconds`) is after `replay_now` so incomplete HTF bars never leak.
pub fn filter_replay_candles(
    candles: &[Candle],
    tf_seconds: i64,
    chart_tf_seconds: i64,
    replay_now: Option<i64>,
) -> Vec<Candle> {
    let Some(now) = replay_now else {
        return candles.to_vec();
    };
    let htf = tf_seconds > chart_tf_seconds.max(1);
    candles
        .iter()
        .copied()
        .filter(|c| {
            let t = c.time.value();
            if htf {
                t + tf_seconds <= now
            } else {
                t <= now
            }
        })
        .collect()
}

/// Input frame for [`encode_candles_bundle`].
#[derive(Clone, Debug)]
pub struct CandleFrameInput {
    /// Interval of the candles, such as `1h`.
    pub timeframe: String,
    /// Ticker of the symbol.
    pub symbol: String,
    /// Data source the candles came from.
    pub source: String,
    /// Time zone the chart shows times in.
    pub timezone: String,
    /// Least price step of the symbol.
    pub tick_size: f64,
    /// The newest candle has closed.
    pub last_closed: bool,
    /// The newest candle is older than the market clock allows: the data may have stopped.
    pub stale: bool,
    /// The market clock (unix seconds) the frame was judged against, when known.
    pub as_of: Option<i64>,
    /// The candles, oldest first.
    pub candles: Vec<Candle>,
}

/// Encodes one or more timeframes into a single compact JSON table response bounded to
/// [`CANDLES_BUDGET_BYTES`] (~40 KB). If oversized, reduces row count evenly across frames
/// and marks `truncated: true`.
pub fn encode_candles_bundle(
    frames: &[CandleFrameInput],
    max_per_frame: usize,
    budget_bytes: usize,
) -> Value {
    let cap = max_per_frame.clamp(1, 500);
    let mut limit = cap;
    let mut truncated = false;
    loop {
        let mut items = Vec::with_capacity(frames.len());
        let mut any_trimmed = false;
        for f in frames {
            let available = f.candles.len();
            let take = available.min(limit);
            let start = available.saturating_sub(take);
            if take < available.min(cap) {
                any_trimmed = true;
            }
            let rows: Vec<Value> = f.candles[start..]
                .iter()
                .map(|c| {
                    json!([
                        c.time.value(),
                        round_tick(c.open, f.tick_size),
                        round_tick(c.high, f.tick_size),
                        round_tick(c.low, f.tick_size),
                        round_tick(c.close, f.tick_size),
                        (c.volume * 100.0).round() / 100.0,
                    ])
                })
                .collect();
            items.push(json!({
                "timeframe": f.timeframe,
                "symbol": f.symbol,
                "source": f.source,
                "timezone": f.timezone,
                "tick_size": f.tick_size,
                "last_closed": f.last_closed,
                "stale": f.stale,
                "as_of": f.as_of,
                "count": rows.len(),
                "truncated": truncated || take < available.min(cap),
                "columns": ["t", "o", "h", "l", "c", "v"],
                "rows": rows,
            }));
        }
        let mut payload = json!({
            "frames": items,
            "truncated": truncated || any_trimmed,
        });
        if truncated || any_trimmed {
            payload["note"] = json!(format!(
                "Trimmed evenly across timeframes to fit the {budget_bytes}-byte payload budget."
            ));
        }
        let size = payload.to_string().len();
        if size <= budget_bytes || limit <= 10 {
            return payload;
        }
        truncated = true;
        // Shrink proportionally toward budget with a 10% safety margin.
        let ratio = (budget_bytes as f64 / size as f64) * 0.88;
        let next = ((limit as f64 * ratio).floor() as usize).max(10);
        limit = if next >= limit {
            (limit / 2).max(10)
        } else {
            next
        };
    }
}

/// Page-memory candle cache for AI analysis calls (60-second TTL, in-flight deduplication,
/// zero periodic polling). Keyed by `(symbol, timeframe)`.
#[derive(Default)]
pub struct AnalysisCandleCache {
    entries: HashMap<(String, &'static str), CachedCandles>,
    in_flight: HashSet<(String, &'static str)>,
}

#[derive(Clone, Debug)]
struct CachedCandles {
    last_closed_time: Option<i64>,
    fetched_at: f64,
    candles: Vec<Candle>,
}

impl AnalysisCandleCache {
    /// Returns cached candles if fresh (within 60s TTL) and matching `expected_last_closed`
    /// when known.
    pub fn get(
        &self,
        symbol: &str,
        tf: Timeframe,
        now: f64,
        expected_last_closed: Option<i64>,
    ) -> Option<&[Candle]> {
        let entry = self.entries.get(&(symbol.to_string(), tf.as_str()))?;
        if now - entry.fetched_at >= ANALYSIS_CACHE_TTL_SECS {
            return None;
        }
        if let (Some(exp), Some(have)) = (expected_last_closed, entry.last_closed_time) {
            if exp > have {
                return None;
            }
        }
        Some(&entry.candles)
    }

    /// Stores fetched candles and clears their in-flight marker.
    pub fn put(&mut self, symbol: &str, tf: Timeframe, candles: Vec<Candle>, now: f64) {
        let last_closed_time = candles.last().map(|c| c.time.value());
        let key = (symbol.to_string(), tf.as_str());
        self.in_flight.remove(&key);
        self.entries.insert(
            key,
            CachedCandles {
                last_closed_time,
                fetched_at: now,
                candles,
            },
        );
    }

    /// Marks `(symbol, tf)` as in-flight; returns `true` if caller should dispatch a new fetch,
    /// or `false` if a duplicate fetch is already pending (caller shares the pending fetch).
    pub fn begin_fetch(&mut self, symbol: &str, tf: Timeframe) -> bool {
        self.in_flight.insert((symbol.to_string(), tf.as_str()))
    }

    /// Cancels an in-flight marker (e.g. on timeout or user stop).
    pub fn cancel_fetch(&mut self, symbol: &str, tf: Timeframe) {
        self.in_flight.remove(&(symbol.to_string(), tf.as_str()));
    }

    /// Forgets every cached frame and every request in flight.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.in_flight.clear();
    }
}
