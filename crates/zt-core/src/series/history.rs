//! Ordered candle history. Ported from market-data/{normalizeCandles,mergeCandles}.ts.
use crate::market::Candle;

/// A candle with an impossible value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidCandle;

/// `[from, to)` in UTC milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MillisRange {
    /// Start, included.
    pub from: i64,
    /// End, not included.
    pub to: i64,
}

/// Sorts by time and lets the last duplicate win. One invalid candle rejects the page.
pub fn normalize(
    mut input: Vec<Candle>,
    range: Option<MillisRange>,
) -> Result<Vec<Candle>, InvalidCandle> {
    if !input.iter().all(|candle| candle.is_valid()) {
        return Err(InvalidCandle);
    }
    if let Some(range) = range {
        input.retain(|candle| {
            candle
                .time
                .checked_millis()
                .is_some_and(|time| time.value() >= range.from && time.value() < range.to)
        });
    }
    // Stable sort keeps wire order inside one timestamp, so the last one is the winner.
    input.sort_by_key(|candle| candle.time);
    let mut result: Vec<Candle> = Vec::with_capacity(input.len());
    for candle in input {
        match result.last_mut() {
            Some(last) if last.time == candle.time => *last = candle,
            _ => result.push(candle),
        }
    }
    Ok(result)
}

/// Heikin Ashi: every candle averaged with the one before it. Times and volumes stay.
pub fn smooth(candles: &[Candle]) -> Vec<Candle> {
    let mut last: Option<(f64, f64)> = None;
    let averaged = candles.iter().map(|candle| {
        let close = (candle.open + candle.high + candle.low + candle.close) / 4.0;
        let (open, before) = last.unwrap_or((candle.open, candle.close));
        let open = (open + before) / 2.0;
        last = Some((open, close));
        Candle {
            open,
            close,
            high: candle.high.max(open).max(close),
            low: candle.low.min(open).min(close),
            ..*candle
        }
    });
    averaged.collect()
}

/// Linear merge of two normalized lists; on overlap the existing candle stays.
pub fn merge_history(existing: &[Candle], incoming: &[Candle]) -> Vec<Candle> {
    let mut result = Vec::with_capacity(existing.len() + incoming.len());
    let (mut left, mut right) = (0, 0);
    while left < existing.len() || right < incoming.len() {
        match (existing.get(left), incoming.get(right)) {
            (Some(a), Some(b)) if b.time < a.time => {
                result.push(*b);
                right += 1;
            }
            (Some(a), other) => {
                result.push(*a);
                left += 1;
                if other.is_some_and(|b| b.time == a.time) {
                    right += 1;
                }
            }
            (None, Some(b)) => {
                result.push(*b);
                right += 1;
            }
            (None, None) => break,
        }
    }
    result
}

/// How far the bar at `index` moved, so a viewport can stay on the same candles.
pub fn index_shift(before: &[Candle], after: &[Candle], index: usize) -> i64 {
    let Some(anchor) = before.get(index.min(before.len().saturating_sub(1))) else {
        return 0;
    };
    let index = index.min(before.len() - 1);
    match after.binary_search_by_key(&anchor.time, |candle| candle.time) {
        Ok(found) => found as i64 - index as i64,
        Err(_) => 0,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::market::UtcSeconds;

    fn candle(time: i64, close: f64) -> Candle {
        Candle {
            time: UtcSeconds::new(time).unwrap(),
            open: close,
            high: close + 1.0,
            low: close - 1.0,
            close,
            volume: 1.0,
        }
    }
    fn times(list: &[Candle]) -> Vec<i64> {
        list.iter().map(|candle| candle.time.value()).collect()
    }

    #[test]
    fn normalize_sorts_filters_and_keeps_the_last_duplicate() {
        let input = vec![
            candle(3, 1.0),
            candle(1, 1.0),
            candle(3, 2.0),
            candle(5, 1.0),
        ];
        let range = MillisRange {
            from: 1_000,
            to: 5_000,
        };
        let result = normalize(input, Some(range)).unwrap();
        assert_eq!(times(&result), [1, 3]);
        assert_eq!(result[1].close, 2.0);
    }

    #[test]
    fn one_invalid_candle_rejects_the_page() {
        let mut bad = candle(2, 1.0);
        bad.high = 0.0;
        assert_eq!(
            normalize(vec![candle(1, 1.0), bad], None),
            Err(InvalidCandle)
        );
    }

    #[test]
    fn merge_keeps_existing_values_without_duplicates_or_loss() {
        let before = [candle(3, 3.0), candle(4, 4.0)];
        let incoming = [candle(1, 9.0), candle(3, 9.0), candle(5, 9.0)];
        let merged = merge_history(&before, &incoming);
        assert_eq!(times(&merged), [1, 3, 4, 5]);
        assert_eq!(merged[1].close, 3.0);
        assert_eq!(merge_history(&[], &incoming).len(), 3);
        assert_eq!(merge_history(&before, &[]).len(), 2);
    }

    #[test]
    fn index_shift_follows_the_same_candle() {
        let before = [candle(3, 3.0), candle(4, 4.0)];
        let after = merge_history(&before, &[candle(1, 1.0), candle(2, 1.0)]);
        assert_eq!(index_shift(&before, &after, 1), 2);
        assert_eq!(index_shift(&before, &after, 99), 2);
        assert_eq!(index_shift(&[], &after, 0), 0);
    }
}
