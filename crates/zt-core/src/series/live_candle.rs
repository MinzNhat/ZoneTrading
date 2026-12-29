//! What a price tick does to the newest candle. Ported from market-data/useMarketCandles.ts.
use crate::market::{Candle, UtcSeconds};
use serde::Deserialize;

/// One price update.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tick {
    /// Bid price.
    pub bid: f64,
    /// Ask price.
    pub ask: f64,
    /// When it came, milliseconds since 1970.
    pub millis: i64,
}

/// What a tick does to the newest candle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    /// Nothing to draw.
    Same,
    /// The newest candle, changed or begun.
    Newest(Candle),
    /// Candles are missing in between; they have to be asked for, never made up.
    Gap,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Wire {
    symbol: Option<String>,
    requested_symbol: Option<String>,
    bid: Option<f64>,
    ask: Option<f64>,
    occurred_at: Option<i64>,
}

/// What `/ws/market` wants to hear to send the prices of `symbol`.
pub fn subscription(symbol: &str) -> String {
    let symbols = [symbol];
    serde_json::json!({
        "action": "subscribe", "symbols": symbols, "chartSymbols": symbols
    })
    .to_string()
}

/// One message of `/ws/market`, if it is a price of `symbol`.
pub fn decode_tick(message: &str, symbol: &str) -> Option<Tick> {
    let wire: Wire = serde_json::from_str(message).ok()?;
    let named = wire.requested_symbol.or(wire.symbol)?;
    let bid = wire.bid.filter(|bid| bid.is_finite() && *bid > 0.0)?;
    (named == symbol).then_some(Tick {
        bid,
        ask: wire.ask.filter(|ask| ask.is_finite()).unwrap_or(0.0),
        millis: wire.occurred_at?,
    })
}

/// Counts from the newest candle, so days and weeks follow the source's own clock.
pub fn follow(last: &Candle, tick: Tick, seconds: i64) -> Outcome {
    let after = tick.millis.div_euclid(1_000) - last.time.value();
    match after.div_euclid(seconds) {
        i64::MIN..=-1 => Outcome::Same,
        0 if last.close == tick.bid => Outcome::Same,
        0 => Outcome::Newest(Candle {
            high: last.high.max(tick.bid),
            low: last.low.min(tick.bid),
            close: tick.bid,
            ..*last
        }),
        1 => match UtcSeconds::new(last.time.value() + seconds) {
            Some(time) => Outcome::Newest(Candle {
                time,
                open: tick.bid,
                high: tick.bid,
                low: tick.bid,
                close: tick.bid,
                volume: 0.0,
            }),
            None => Outcome::Same,
        },
        _ => Outcome::Gap,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn last() -> Candle {
        Candle {
            time: UtcSeconds::new(600).unwrap(),
            open: 10.0,
            high: 12.0,
            low: 9.0,
            close: 11.0,
            volume: 5.0,
        }
    }

    fn at(second: i64, bid: f64) -> Outcome {
        let millis = second * 1_000;
        follow(
            &last(),
            Tick {
                bid,
                ask: 0.0,
                millis,
            },
            60,
        )
    }

    #[test]
    fn ticks_change_begin_or_miss_candles() {
        assert_eq!(at(599, 50.0), Outcome::Same);
        assert_eq!(at(610, 11.0), Outcome::Same);
        let Outcome::Newest(changed) = at(659, 13.0) else {
            panic!()
        };
        assert_eq!(
            (changed.high, changed.close, changed.volume),
            (13.0, 13.0, 5.0)
        );
        let Outcome::Newest(begun) = at(660, 8.0) else {
            panic!()
        };
        assert_eq!(
            (begun.time.value(), begun.open, begun.volume),
            (660, 8.0, 0.0)
        );
        assert_eq!(at(720, 8.0), Outcome::Gap);
    }

    #[test]
    fn only_prices_of_the_open_symbol_count() {
        let tick = r#"{"eventType":"MarketTick","symbol":"XAUUSDc","requestedSymbol":"XAUUSD","bid":3686.62,"ask":3686.7,"occurredAt":1797508013765}"#;
        assert_eq!(decode_tick(tick, "XAUUSD").unwrap().bid, 3686.62);
        assert_eq!(decode_tick(tick, "XAUUSDc"), None);
        assert_eq!(
            decode_tick(r#"{"eventType":"MarketHeartbeat"}"#, "XAUUSD"),
            None
        );
    }
}
