//! Liquidity bubbles of the old app's `calculations/bubbles.ts` (a port of CalculateTF's raid
//! lifecycle): a close beyond a swing makes a source block, and a later wick through that block
//! that closes back marks a bubble sized by its volume. Source blocks are state, never drawn.
use zt_core::market::Candle;

/// A bubble: a wick through a source block that closed back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bubble {
    /// Index of the candle.
    pub index: usize,
    /// Price at its wick: the low for a swept low, the high for a swept high.
    pub price: f64,
    /// 1 below a swept low, -1 above a swept high.
    pub direction: i8,
    /// Volume of the candle.
    pub volume: f64,
    /// Its volume against the largest of the last 200 candles.
    pub normalized: f64,
    source: u64,
}

/// Settings of the bubble finder.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules {
    /// Candles on each side that make a swing, 1 to 25.
    pub pivot_length: usize,
    /// Source blocks kept at once, 1 to 100.
    pub source_limit: usize,
    /// Bubbles stay after their source block is closed through.
    pub keep_history: bool,
    /// At most one bubble per side on a candle.
    pub dedupe: bool,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            pivot_length: 3,
            source_limit: 15,
            keep_history: true,
            dedupe: true,
        }
    }
}

struct Source {
    id: u64,
    top: f64,
    bottom: f64,
    direction: i8,
}

/// A swing whose middle is `length` candles before `at`; an equal candle spoils it.
fn pivot(bars: &[Candle], at: usize, length: usize, side: i8) -> Option<(usize, f64)> {
    let center = at.checked_sub(length)?;
    if center < length || at >= bars.len() {
        return None;
    }
    let value = |one: &Candle| if side == 1 { one.high } else { one.low };
    let price = value(&bars[center]);
    for offset in 1..=length {
        let (left, right) = (value(&bars[center - offset]), value(&bars[center + offset]));
        let spoilt = if side == 1 {
            price <= left || price <= right
        } else {
            price >= left || price >= right
        };
        if spoilt {
            return None;
        }
    }
    Some((center, price))
}

/// Pixels across a bubble of this size.
pub fn diameter(normalized: f64, scale: f64) -> f64 {
    let size = match normalized {
        one if one > 0.8 => 28.0,
        one if one > 0.6 => 22.0,
        one if one > 0.4 => 16.0,
        one if one > 0.2 => 12.0,
        _ => 8.0,
    };
    (size * scale).round().max(4.0)
}

/// Bubbles of these candles, oldest first.
pub fn bubbles(bars: &[Candle], rules: &Rules) -> Vec<Bubble> {
    let length = rules.pivot_length.clamp(1, 25);
    let limit = rules.source_limit.clamp(1, 100);
    let (mut high, mut low) = (None, None);
    let mut next = 0;
    let mut sources: Vec<Source> = Vec::new();
    let mut marks: Vec<Bubble> = Vec::new();
    let mut maxima: std::collections::VecDeque<usize> = Default::default();
    for (index, bar) in bars.iter().enumerate() {
        high = pivot(bars, index, length, 1).or(high);
        low = pivot(bars, index, length, -1).or(low);
        while maxima.front().is_some_and(|one| *one + 199 < index) {
            maxima.pop_front();
        }
        while maxima
            .back()
            .is_some_and(|one| bars[*one].volume <= bar.volume)
        {
            maxima.pop_back();
        }
        maxima.push_back(index);
        let largest = bars[maxima[0]].volume.max(1.0);
        let normalized = bar.volume.max(0.0) / largest;
        let mut marked = [false; 2];
        let mut at = sources.len();
        while at > 0 {
            at -= 1;
            let source = &sources[at];
            let up = source.direction == 1;
            let mitigated = if up {
                bar.close < source.bottom
            } else {
                bar.close > source.top
            };
            if mitigated {
                let gone = sources.remove(at);
                if !rules.keep_history {
                    marks.retain(|one| one.source != gone.id);
                }
                continue;
            }
            let raid = if up {
                bar.low < source.bottom && bar.close >= source.bottom
            } else {
                bar.high > source.top && bar.close <= source.top
            };
            let side = usize::from(!up);
            if raid && (!rules.dedupe || !marked[side]) {
                marks.push(Bubble {
                    index,
                    price: if up { bar.low } else { bar.high },
                    direction: source.direction,
                    volume: bar.volume.max(0.0),
                    normalized,
                    source: source.id,
                });
                marked[side] = true;
            }
        }
        let Some(previous) = index.checked_sub(1).map(|at| &bars[at]) else {
            continue;
        };
        let up = high.filter(|one: &(usize, f64)| previous.close <= one.1 && bar.close > one.1);
        let down = low.filter(|one: &(usize, f64)| previous.close >= one.1 && bar.close < one.1);
        if let Some((anchor, _)) = up.or(down) {
            let anchor = &bars[anchor];
            next += 1;
            sources.push(Source {
                id: next,
                top: anchor.high,
                bottom: anchor.low,
                direction: if up.is_some() { 1 } else { -1 },
            });
            if sources.len() > limit {
                let gone = sources.remove(0);
                if !rules.keep_history {
                    marks.retain(|one| one.source != gone.id);
                }
            }
            if up.is_some() {
                high = None;
            } else {
                low = None;
            }
        }
    }
    marks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::market::waves;

    #[test]
    fn the_bubbles_are_those_of_the_old_app() {
        let found = bubbles(&waves(), &Rules::default());
        let words: Vec<String> = found
            .iter()
            .map(|one| format!("{}:{}:{:.3}", one.index, one.direction, one.normalized))
            .collect();
        assert_eq!(words.join(" "), include_str!("bubbles.expected").trim());
        assert_eq!(diameter(0.9, 1.0), 28.0);
        assert_eq!(diameter(0.1, 0.25), 4.0);
    }
}
