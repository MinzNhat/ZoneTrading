//! Deterministic made-up candles for offline work. Screens must label them as sample data.
use zt_core::market::{Candle, Timeframe, UtcSeconds};

/// 2026-12-01T00:00:00Z, so every run and platform draws the same chart.
const END: i64 = 1_796_083_200;

/// `page` 0 is the newest; older pages continue directly before it.
pub fn page(timeframe: Timeframe, page: usize, size: usize) -> Vec<Candle> {
    let step = timeframe.seconds();
    (0..size)
        .filter_map(|offset| {
            let back = (page * size + size - offset) as i64;
            let time = UtcSeconds::new(END - back * step)?;
            let (open, close) = (price(-back), price(-back + 1));
            let wick = 0.4 + noise(-back, 7) * 1.6;
            Some(Candle {
                time,
                open,
                high: open.max(close) + wick,
                low: open.min(close) - wick * noise(-back, 11),
                close,
                volume: 200.0 + noise(-back, 13) * 1_800.0,
            })
        })
        .collect()
}

fn price(index: i64) -> f64 {
    let x = index as f64;
    4_200.0
        + (x / 310.0).sin() * 60.0
        + (x / 47.0).sin() * 14.0
        + (x / 9.0).sin() * 4.0
        + noise(index, 3) * 3.0
}

/// Integer hash to 0..1; no platform maths, so it cannot differ between targets.
fn noise(index: i64, salt: u64) -> f64 {
    let mut value = (index as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (salt << 32);
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((value ^ (value >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use zt_core::series::{merge_history, normalize};

    #[test]
    fn pages_are_valid_and_join_without_gap_or_overlap() {
        let timeframe = Timeframe::parse("5m").unwrap();
        let newest = normalize(page(timeframe, 0, 300), None).unwrap();
        let older = normalize(page(timeframe, 1, 300), None).unwrap();
        let all = merge_history(&newest, &older);
        assert_eq!(all.len(), 600);
        assert!(all
            .windows(2)
            .all(|pair| pair[1].time.value() - pair[0].time.value() == 300
                && pair[0].close == pair[1].open));
        assert_eq!(page(timeframe, 1, 300), older);
    }
}
