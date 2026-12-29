//! In-memory rolling Liquidity Heatmap recorder for live order-book snapshots.
//!
//! Snapshots come strictly from real broker/exchange order-book reads (never estimated or
//! fabricated). Replay filters out any snapshot recorded after its cursor timestamp.

use std::collections::{BTreeMap, VecDeque};

/// Maximum snapshots retained per chart (~60 min at 2s cadence; < 2 MB RAM).
pub const MAX_HEATMAP_SNAPSHOTS: usize = 1_800;
/// Maximum live resting order-book levels retained per side in the local WebSocket book
/// (up to 40,000 total levels across Bids & Asks — covers wide ±5%..±20% BTC/altcoin depth).
pub const MAX_BOOK_LEVELS: usize = 20_000;

/// Aggregated resting liquidity at one price bucket inside a snapshot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DepthBin {
    /// Bucket price.
    pub price: f64,
    /// Resting bid volume at this bucket.
    pub bid: f64,
    /// Resting ask volume at this bucket.
    pub ask: f64,
}

impl DepthBin {
    /// Total resting volume (bid + ask) at this bucket.
    pub fn total(self) -> f64 {
        self.bid + self.ask
    }
}

/// One time-stamped order-book depth snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct DepthSnapshot {
    /// Unix timestamp in seconds when the snapshot was recorded.
    pub time_secs: i64,
    /// Price bucket step used when aggregating this snapshot.
    pub step: f64,
    /// Sorted ascending by price.
    pub bins: Vec<DepthBin>,
}

/// Bounded ring buffer of live order-book snapshots + local WebSocket diff order book
/// for a single chart symbol.
#[derive(Clone, Debug, Default)]
pub struct LiquidityHeatmap {
    snapshots: VecDeque<DepthSnapshot>,
    /// Local order book accumulated from initial REST snapshot + live `@depth` WebSocket diffs.
    book_bids: BTreeMap<i64, f64>,
    book_asks: BTreeMap<i64, f64>,
    book_step: f64,
    last_diff_secs: i64,
}

impl LiquidityHeatmap {
    /// Clears all recorded snapshots and local book state (e.g. when switching symbols).
    pub fn clear(&mut self) {
        self.snapshots.clear();
        self.book_bids.clear();
        self.book_asks.clear();
        self.book_step = 0.0;
        self.last_diff_secs = 0;
    }

    /// Whether the local WebSocket order book has received recent diffs.
    pub fn has_live_book(&self) -> bool {
        !self.book_bids.is_empty() || !self.book_asks.is_empty()
    }

    /// Timestamp (seconds) of the latest WebSocket diff applied.
    pub fn last_diff_secs(&self) -> i64 {
        self.last_diff_secs
    }

    /// Number of recorded snapshots currently held.
    pub fn len(&self) -> usize {
        self.snapshots.len()
    }

    /// Whether no snapshots have been recorded yet.
    pub fn is_empty(&self) -> bool {
        self.snapshots.is_empty()
    }

    /// Iterates over snapshots in chronological order, optionally bounded by a replay cursor.
    pub fn iter(&self, max_time_secs: Option<i64>) -> impl Iterator<Item = &DepthSnapshot> {
        self.snapshots
            .iter()
            .filter(move |snap| max_time_secs.is_none_or(|cut| snap.time_secs <= cut))
    }

    /// Records a real order-book snapshot `(price, volume, is_ask)` bucketed by `step`,
    /// also seeding/merging into the local WebSocket order book.
    pub fn record(&mut self, time_secs: i64, levels: &[(f64, f64, bool)], step: f64) {
        if !step.is_finite() || step <= 0.0 || levels.is_empty() {
            return;
        }
        if (self.book_step - step).abs() > 1e-12 {
            self.book_bids.clear();
            self.book_asks.clear();
            self.book_step = step;
        }
        let mut map: BTreeMap<i64, (f64, f64)> = BTreeMap::new();
        for &(price, vol, is_ask) in levels {
            if !price.is_finite() || !vol.is_finite() || vol <= 0.0 {
                continue;
            }
            let key = (price / step).round() as i64;
            let entry = map.entry(key).or_insert((0.0, 0.0));
            if is_ask {
                entry.1 += vol;
            } else {
                entry.0 += vol;
            }
        }
        if map.is_empty() {
            return;
        }
        for (&key, &(bid, ask)) in &map {
            if bid > 0.0 {
                self.book_bids.insert(key, bid);
            }
            if ask > 0.0 {
                self.book_asks.insert(key, ask);
            }
        }
        self.trim_book();
        self.push_book_snapshot(time_secs);
    }

    /// Applies a live WebSocket `@depth` diff (`bids: [(price, qty)]`, `asks: [(price, qty)]`)
    /// into the local `BTreeMap` order book (removing `qty == 0` levels, accumulating far-away
    /// resting walls beyond the REST 1000-level limit) and emits a 1 Hz snapshot.
    pub fn apply_diff(
        &mut self,
        time_secs: i64,
        bids: &[(f64, f64)],
        asks: &[(f64, f64)],
        step: f64,
    ) -> bool {
        if !step.is_finite() || step <= 0.0 || (bids.is_empty() && asks.is_empty()) {
            return false;
        }
        if (self.book_step - step).abs() > 1e-12 {
            self.book_bids.clear();
            self.book_asks.clear();
            self.book_step = step;
        }
        for &(price, vol) in bids {
            if !price.is_finite() || !vol.is_finite() || price <= 0.0 {
                continue;
            }
            let key = (price / step).round() as i64;
            if vol <= 0.0 {
                self.book_bids.remove(&key);
            } else {
                self.book_bids.insert(key, vol);
            }
        }
        for &(price, vol) in asks {
            if !price.is_finite() || !vol.is_finite() || price <= 0.0 {
                continue;
            }
            let key = (price / step).round() as i64;
            if vol <= 0.0 {
                self.book_asks.remove(&key);
            } else {
                self.book_asks.insert(key, vol);
            }
        }
        self.trim_book();
        self.last_diff_secs = time_secs;
        // Record a snapshot at most once per second so the ring buffer stays clean.
        let should_push = self
            .snapshots
            .back()
            .is_none_or(|last| time_secs > last.time_secs);
        if should_push {
            self.push_book_snapshot(time_secs);
            true
        } else {
            false
        }
    }

    fn trim_book(&mut self) {
        while self.book_bids.len() > MAX_BOOK_LEVELS {
            // Drop the lowest (furthest) bid.
            if let Some(&first) = self.book_bids.keys().next() {
                self.book_bids.remove(&first);
            } else {
                break;
            }
        }
        while self.book_asks.len() > MAX_BOOK_LEVELS {
            // Drop the highest (furthest) ask.
            if let Some(&last) = self.book_asks.keys().next_back() {
                self.book_asks.remove(&last);
            } else {
                break;
            }
        }
    }

    fn push_book_snapshot(&mut self, time_secs: i64) {
        let step = self.book_step;
        if step <= 0.0 || (self.book_bids.is_empty() && self.book_asks.is_empty()) {
            return;
        }
        let mut combined: BTreeMap<i64, (f64, f64)> = BTreeMap::new();
        for (&k, &b) in &self.book_bids {
            combined.entry(k).or_insert((0.0, 0.0)).0 = b;
        }
        for (&k, &a) in &self.book_asks {
            combined.entry(k).or_insert((0.0, 0.0)).1 = a;
        }
        let bins: Vec<DepthBin> = combined
            .into_iter()
            .map(|(key, (bid, ask))| DepthBin {
                price: ((key as f64) * step * 1e8).round() / 1e8,
                bid,
                ask,
            })
            .collect();
        let snap = DepthSnapshot {
            time_secs,
            step,
            bins,
        };
        if let Some(last) = self.snapshots.back_mut() {
            if last.time_secs == time_secs {
                *last = snap;
                return;
            }
            if time_secs < last.time_secs {
                return;
            }
        }
        if self.snapshots.len() >= MAX_HEATMAP_SNAPSHOTS {
            self.snapshots.pop_front();
        }
        self.snapshots.push_back(snap);
    }

    /// Computes a robust normalization ceiling (95th percentile) for visible resting volumes
    /// so medium liquidity walls stay visible even when a single huge outlier wall exists.
    pub fn norm_volume(
        &self,
        from_secs: i64,
        to_secs: i64,
        low: f64,
        high: f64,
        max_time_secs: Option<i64>,
    ) -> f64 {
        let mut vols: Vec<f64> = Vec::new();
        for snap in self.iter(max_time_secs) {
            if snap.time_secs < from_secs || snap.time_secs > to_secs {
                continue;
            }
            for bin in &snap.bins {
                if bin.price >= low && bin.price <= high {
                    let v = bin.total();
                    if v > 0.0 {
                        vols.push(v);
                    }
                }
            }
        }
        if vols.is_empty() {
            return 0.0;
        }
        vols.sort_by(f64::total_cmp);
        let idx = ((vols.len() - 1) as f64 * 0.95).round() as usize;
        vols[idx.min(vols.len() - 1)]
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn heatmap_buckets_caps_and_respects_replay_cursor() {
        let mut hm = LiquidityHeatmap::default();
        hm.record(
            100,
            &[
                (100.1, 5.0, false),
                (100.2, 3.0, false),
                (101.0, 12.0, true),
            ],
            0.5,
        );
        hm.record(102, &[(100.0, 9.0, false), (101.0, 4.0, true)], 0.5);
        assert_eq!(hm.len(), 2);
        let first = hm.iter(None).next().unwrap();
        assert_eq!(first.bins.len(), 2);
        assert_eq!(first.bins[0].price, 100.0);
        assert_eq!(first.bins[0].bid, 8.0);
        assert_eq!(first.bins[1].price, 101.0);
        assert_eq!(first.bins[1].ask, 12.0);

        // Replay cursor at 100 hides snapshot at 102.
        assert_eq!(hm.iter(Some(100)).count(), 1);
        assert!(hm.norm_volume(90, 110, 99.0, 102.0, None) > 0.0);
    }

    #[test]
    fn heatmap_overwrites_same_second_and_caps_buffer() {
        let mut hm = LiquidityHeatmap::default();
        for t in 0..(MAX_HEATMAP_SNAPSHOTS as i64 + 25) {
            hm.record(t, &[(50.0, 1.0, false)], 1.0);
        }
        assert_eq!(hm.len(), MAX_HEATMAP_SNAPSHOTS);
        let last_t = MAX_HEATMAP_SNAPSHOTS as i64 + 24;
        hm.record(last_t, &[(50.0, 99.0, false)], 1.0);
        assert_eq!(hm.len(), MAX_HEATMAP_SNAPSHOTS);
        assert_eq!(hm.iter(None).last().unwrap().bins[0].bid, 99.0);
    }
}
