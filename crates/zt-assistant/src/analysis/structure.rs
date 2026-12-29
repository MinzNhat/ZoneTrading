//! Market structure analysis (swings, BOS/CHoCH, Order Blocks, FVGs, liquidity, PDH/PDL).
use super::*;

/// A swing high or low on closed candles.
#[derive(Clone, Debug, PartialEq)]
pub struct StructureSwing {
    /// Index of the swing candle.
    pub index: usize,
    /// Time of the candle, seconds since 1970.
    pub time: i64,
    /// Price of the swing.
    pub price: f64,
    /// A swing high; otherwise a swing low.
    pub high: bool,
}

/// A close beyond a swing: a break of structure or a change of character.
#[derive(Clone, Debug, PartialEq)]
pub struct StructureEvent {
    /// Time of the candle that closed beyond the swing, seconds since 1970.
    pub time: i64,
    /// Price of the swing it broke.
    pub price: f64,
    /// `"bullish"` or `"bearish"`.
    pub direction: &'static str,
    /// `"BOS"` or `"CHoCH"`.
    pub kind: &'static str,
}

/// A fair value gap: three candles that leave a price range untraded.
#[derive(Clone, Debug, PartialEq)]
pub struct StructureGap {
    /// Time of the middle candle, seconds since 1970.
    pub time: i64,
    /// Top of the gap.
    pub top: f64,
    /// Bottom of the gap.
    pub bottom: f64,
    /// `bullish` or `bearish`.
    pub direction: &'static str,
}

/// An order block: the last opposite candle before a break.
#[derive(Clone, Debug, PartialEq)]
pub struct StructureBlock {
    /// Time of the candle, seconds since 1970.
    pub time: i64,
    /// Top of the block.
    pub top: f64,
    /// Bottom of the block.
    pub bottom: f64,
    /// `bullish` or `bearish`.
    pub direction: &'static str,
}

/// Equal highs or lows: liquidity resting at one price.
#[derive(Clone, Debug, PartialEq)]
pub struct LiquidityPool {
    /// Price of the pool.
    pub price: f64,
    /// Which ends run on: `none`, `left`, `right` or `both`.
    pub touches: usize,
    /// Times of those swings, seconds since 1970.
    pub times: Vec<i64>,
    /// `"equal_highs"` or `"equal_lows"`.
    pub kind: &'static str,
}

/// Market structure computed strictly on closed candles (raw factual data only).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MarketStructure {
    /// Swing highs and lows, oldest first.
    pub swings: Vec<StructureSwing>,
    /// Breaks of structure and changes of character, oldest first.
    pub events: Vec<StructureEvent>,
    /// Fair value gaps.
    pub fvgs: Vec<StructureGap>,
    /// Order blocks.
    pub order_blocks: Vec<StructureBlock>,
    /// Equal highs and lows.
    pub liquidity: Vec<LiquidityPool>,
    /// Previous day high, when the candles reach back that far.
    pub pdh: Option<f64>,
    /// Previous day low, when the candles reach back that far.
    pub pdl: Option<f64>,
}

impl MarketStructure {
    /// The structure as compact JSON for the model, prices rounded to `tick`.
    pub fn to_json(&self, tick: f64) -> Value {
        let r = |p: f64| round_tick(p, tick);
        json!({
            "disclaimer": "Raw factual structure on closed candles only; not trading advice.",
            "swings": self.swings.iter().rev().take(16).rev().map(|s| json!({
                "time": s.time,
                "price": r(s.price),
                "kind": if s.high { "high" } else { "low" },
            })).collect::<Vec<_>>(),
            "events": self.events.iter().rev().take(12).rev().map(|e| json!({
                "time": e.time,
                "price": r(e.price),
                "direction": e.direction,
                "kind": e.kind,
            })).collect::<Vec<_>>(),
            "unfilled_fvgs": self.fvgs.iter().rev().take(8).rev().map(|g| json!({
                "time": g.time,
                "top": r(g.top),
                "bottom": r(g.bottom),
                "direction": g.direction,
            })).collect::<Vec<_>>(),
            "order_blocks": self.order_blocks.iter().map(|b| json!({
                "time": b.time,
                "top": r(b.top),
                "bottom": r(b.bottom),
                "direction": b.direction,
            })).collect::<Vec<_>>(),
            "liquidity_pools": self.liquidity.iter().take(8).map(|p| json!({
                "kind": p.kind,
                "price": r(p.price),
                "touches": p.touches,
                "times": p.times,
            })).collect::<Vec<_>>(),
            "pdh": self.pdh.map(r),
            "pdl": self.pdl.map(r),
        })
    }
}

/// Computes market structure strictly on closed `candles`.
/// - Swings: confirmed pivot highs/lows with `(pivot_left, pivot_right)`.
/// - BOS / CHoCH: closing price breaking the last confirmed swing high/low.
/// - Unfilled FVGs: 3-candle gaps not yet mitigated by subsequent closed candles.
/// - Nearest bullish/bearish Order Blocks: last opposite candle before a BOS/CHoCH move.
/// - Liquidity pools: equal highs / equal lows within `0.15 * ATR(14)`.
/// - PDH / PDL: previous UTC day high and low.
pub fn market_structure(
    candles: &[Candle],
    pivot_left: usize,
    pivot_right: usize,
) -> MarketStructure {
    let mut out = MarketStructure::default();
    let n = candles.len();
    if n < 3 {
        return out;
    }
    let left = pivot_left.clamp(1, 20);
    let right = pivot_right.clamp(1, 20);

    // 1. ATR(14) for equal-high/low tolerance.
    let atr = atr14(candles);
    // 2. Confirmed swing highs & lows.
    out.swings = confirmed_swings(candles, left, right);
    // 3. BOS / CHoCH by closing price & Order Blocks.
    let (events, order_blocks) = structure_breaks_and_obs(candles, &out.swings, right);
    out.events = events;
    out.order_blocks = order_blocks;
    // 4. Unfilled FVGs (3-candle imbalances).
    out.fvgs = unfilled_fvgs(candles);
    // 5. Equal Highs / Equal Lows liquidity pools within 0.15 * ATR.
    out.liquidity = liquidity_pools(&out.swings, atr * 0.15);
    // 6. PDH / PDL (previous UTC day high & low).
    let (pdh, pdl) = previous_day_range(candles);
    out.pdh = pdh;
    out.pdl = pdl;

    out
}

/// Computes ATR(14) over the trailing candles for equal-high/low tolerance.
fn atr14(candles: &[Candle]) -> f64 {
    let n = candles.len();
    let mut tr_sum = 0.0;
    let mut tr_cnt = 0usize;
    for i in 1..n {
        let c = candles[i];
        let prev = candles[i - 1].close;
        let tr = (c.high - c.low)
            .max((c.high - prev).abs())
            .max((c.low - prev).abs());
        if i + 14 >= n {
            tr_sum += tr;
            tr_cnt += 1;
        }
    }
    if tr_cnt > 0 {
        (tr_sum / tr_cnt as f64).max(1e-9)
    } else {
        (candles[n - 1].high - candles[n - 1].low).max(1e-9)
    }
}

/// Collects confirmed swing highs and lows using `left`/`right` pivot lookback.
fn confirmed_swings(candles: &[Candle], left: usize, right: usize) -> Vec<StructureSwing> {
    let n = candles.len();
    let mut swings = Vec::new();
    for i in left..n.saturating_sub(right) {
        let hi = candles[i].high;
        let lo = candles[i].low;
        let is_high = (i - left..i).all(|j| candles[j].high <= hi)
            && (i + 1..=i + right).all(|j| candles[j].high < hi);
        let is_low = (i - left..i).all(|j| candles[j].low >= lo)
            && (i + 1..=i + right).all(|j| candles[j].low > lo);
        if is_high {
            swings.push(StructureSwing {
                index: i,
                time: candles[i].time.value(),
                price: hi,
                high: true,
            });
        }
        if is_low {
            swings.push(StructureSwing {
                index: i,
                time: candles[i].time.value(),
                price: lo,
                high: false,
            });
        }
    }
    swings
}

/// Detects BOS/CHoCH structure breaks by close and returns the nearest unmitigated Order Blocks.
fn structure_breaks_and_obs(
    candles: &[Candle],
    swings: &[StructureSwing],
    right: usize,
) -> (Vec<StructureEvent>, Vec<StructureBlock>) {
    let mut events = Vec::new();
    let mut order_blocks = Vec::new();
    let mut trend: i8 = 0; // 1 = bullish, -1 = bearish
    let mut last_high: Option<StructureSwing> = None;
    let mut last_low: Option<StructureSwing> = None;
    let mut used_high = HashSet::new();
    let mut used_low = HashSet::new();
    let mut swing_cursor = 0usize;
    let mut raw_obs: Vec<(usize, StructureBlock)> = Vec::new();

    for (i, bar) in candles.iter().enumerate() {
        while swing_cursor < swings.len() && swings[swing_cursor].index + right <= i {
            let s = swings[swing_cursor].clone();
            if s.high {
                last_high = Some(s);
            } else {
                last_low = Some(s);
            }
            swing_cursor += 1;
        }
        if let Some(sh) = &last_high {
            if bar.close > sh.price && used_high.insert(sh.index) {
                let kind = if trend == -1 { "CHoCH" } else { "BOS" };
                trend = 1;
                events.push(StructureEvent {
                    time: bar.time.value(),
                    price: sh.price,
                    direction: "bullish",
                    kind,
                });
                // Last bearish candle before the bullish break = bullish OB.
                if let Some((ob_i, ob_bar)) = candles[..i]
                    .iter()
                    .enumerate()
                    .rev()
                    .take(12)
                    .find(|(_, c)| c.close < c.open)
                {
                    raw_obs.push((
                        ob_i,
                        StructureBlock {
                            time: ob_bar.time.value(),
                            top: ob_bar.high,
                            bottom: ob_bar.low,
                            direction: "bullish",
                        },
                    ));
                }
            }
        }
        if let Some(sl) = &last_low {
            if bar.close < sl.price && used_low.insert(sl.index) {
                let kind = if trend == 1 { "CHoCH" } else { "BOS" };
                trend = -1;
                events.push(StructureEvent {
                    time: bar.time.value(),
                    price: sl.price,
                    direction: "bearish",
                    kind,
                });
                // Last bullish candle before the bearish break = bearish OB.
                if let Some((ob_i, ob_bar)) = candles[..i]
                    .iter()
                    .enumerate()
                    .rev()
                    .take(12)
                    .find(|(_, c)| c.close > c.open)
                {
                    raw_obs.push((
                        ob_i,
                        StructureBlock {
                            time: ob_bar.time.value(),
                            top: ob_bar.high,
                            bottom: ob_bar.low,
                            direction: "bearish",
                        },
                    ));
                }
            }
        }
    }

    // Keep nearest unmitigated OB on each side.
    let mut best_bull: Option<StructureBlock> = None;
    let mut best_bear: Option<StructureBlock> = None;
    for (ob_i, ob) in raw_obs.into_iter().rev() {
        let broken = candles[ob_i + 1..].iter().any(|c| {
            if ob.direction == "bullish" {
                c.close < ob.bottom
            } else {
                c.close > ob.top
            }
        });
        if broken {
            continue;
        }
        if ob.direction == "bullish" && best_bull.is_none() {
            best_bull = Some(ob);
        } else if ob.direction == "bearish" && best_bear.is_none() {
            best_bear = Some(ob);
        }
        if best_bull.is_some() && best_bear.is_some() {
            break;
        }
    }
    if let Some(b) = best_bull {
        order_blocks.push(b);
    }
    if let Some(b) = best_bear {
        order_blocks.push(b);
    }
    (events, order_blocks)
}

/// Finds 3-candle Fair Value Gaps not yet mitigated by subsequent candles.
fn unfilled_fvgs(candles: &[Candle]) -> Vec<StructureGap> {
    let n = candles.len();
    let mut fvgs = Vec::new();
    for i in 2..n {
        let (a, c) = (candles[i - 2], candles[i]);
        if c.low > a.high {
            let (bottom, top) = (a.high, c.low);
            let filled = candles[i + 1..].iter().any(|later| later.low <= bottom);
            if !filled {
                fvgs.push(StructureGap {
                    time: candles[i - 1].time.value(),
                    top,
                    bottom,
                    direction: "bullish",
                });
            }
        } else if c.high < a.low {
            let (bottom, top) = (c.high, a.low);
            let filled = candles[i + 1..].iter().any(|later| later.high >= top);
            if !filled {
                fvgs.push(StructureGap {
                    time: candles[i - 1].time.value(),
                    top,
                    bottom,
                    direction: "bearish",
                });
            }
        }
    }
    fvgs
}

/// Groups equal swing highs and lows within `tol` into liquidity pools.
fn liquidity_pools(swings: &[StructureSwing], tol: f64) -> Vec<LiquidityPool> {
    let mut liquidity = Vec::new();
    for high_side in [true, false] {
        let side_swings: Vec<&StructureSwing> =
            swings.iter().filter(|s| s.high == high_side).collect();
        let mut used = vec![false; side_swings.len()];
        for i in 0..side_swings.len() {
            if used[i] {
                continue;
            }
            let mut sum = side_swings[i].price;
            let mut times = vec![side_swings[i].time];
            for j in (i + 1)..side_swings.len() {
                if !used[j] && (side_swings[j].price - side_swings[i].price).abs() <= tol {
                    used[j] = true;
                    sum += side_swings[j].price;
                    times.push(side_swings[j].time);
                }
            }
            if times.len() >= 2 {
                used[i] = true;
                liquidity.push(LiquidityPool {
                    price: sum / times.len() as f64,
                    touches: times.len(),
                    times,
                    kind: if high_side {
                        "equal_highs"
                    } else {
                        "equal_lows"
                    },
                });
            }
        }
    }
    liquidity
}

/// Computes the previous UTC day's high and low (PDH / PDL) from the loaded candles.
fn previous_day_range(candles: &[Candle]) -> (Option<f64>, Option<f64>) {
    let n = candles.len();
    let last_day = candles[n - 1].time.value().div_euclid(86_400);
    let mut prev_day: Option<i64> = None;
    for c in candles.iter().rev() {
        let d = c.time.value().div_euclid(86_400);
        if d < last_day {
            prev_day = Some(d);
            break;
        }
    }
    if let Some(pd) = prev_day {
        let mut hi = f64::MIN;
        let mut lo = f64::MAX;
        for c in candles {
            if c.time.value().div_euclid(86_400) == pd {
                hi = hi.max(c.high);
                lo = lo.min(c.low);
            }
        }
        if hi > f64::MIN && lo < f64::MAX {
            return (Some(hi), Some(lo));
        }
    }
    (None, None)
}
