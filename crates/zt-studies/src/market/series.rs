//! Swings and the average true range as the studies use them.
use zt_core::market::Candle;

/// Up or down.
pub type Direction = i8;

/// A swing high or low.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pivot {
    /// Index of the swing candle.
    pub index: usize,
    /// Price of the swing: the high or the low.
    pub price: f64,
    /// The candle that showed it was a swing.
    pub confirmed_at: usize,
}

/// A swing high (`side` 1) or low (-1) whose middle is `length` candles before `at`. Equal
/// candles on its left side do not spoil it, so the newest of equal swings counts.
pub fn confirmed_pivot(
    candles: &[Candle],
    at: usize,
    length: usize,
    side: Direction,
) -> Option<Pivot> {
    let center = at.checked_sub(length)?;
    if center < length || at >= candles.len() {
        return None;
    }
    let value = |one: &Candle| if side == 1 { one.high } else { one.low };
    let price = value(&candles[center]);
    for offset in 1..=length {
        let (left, right) = (
            value(&candles[center - offset]),
            value(&candles[center + offset]),
        );
        let beaten = match side {
            1 => price < left || price <= right,
            _ => price > left || price >= right,
        };
        if beaten {
            return None;
        }
    }
    Some(Pivot {
        index: center,
        price,
        confirmed_at: at,
    })
}

/// Wilder's average of the true range, as Pine's `ta.atr`; the first candles average what there is.
pub fn atr(candles: &[Candle], length: usize) -> Vec<f64> {
    let (mut sum, mut last) = (0.0, 0.0);
    let mut out = Vec::with_capacity(candles.len());
    for (index, one) in candles.iter().enumerate() {
        let close = index
            .checked_sub(1)
            .map_or(one.close, |at| candles[at].close);
        let range = (one.high - one.low)
            .max((one.high - close).abs())
            .max((one.low - close).abs());
        sum += range;
        last = if index < length {
            sum / (index + 1) as f64
        } else {
            (last * (length - 1) as f64 + range) / length as f64
        };
        out.push(last);
    }
    out
}
