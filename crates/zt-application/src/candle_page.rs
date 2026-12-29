//! Decodes `GET /api/market/candles/{symbol}` bodies. Size is checked before parsing.
use serde::Deserialize;
use zt_core::market::{Candle, UtcSeconds};
use zt_core::series::{normalize, MillisRange};

/// Core answers at most this many candles per page (`limit=1500`).
pub const PAGE_LIMIT: usize = 1_500;

/// Why a page of candles was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageError {
    /// Larger than a page may be.
    Oversized,
    /// Not the JSON a page has.
    Malformed,
    /// A candle with an impossible value.
    InvalidCandle,
}

#[derive(Deserialize)]
struct WirePage {
    candles: Vec<WireCandle>,
}

#[derive(Deserialize)]
struct WireCandle {
    time: i64,
    open: f64,
    high: f64,
    low: f64,
    close: f64,
    volume: f64,
}

/// Reads a page of candles from Core's answer.
pub fn decode(
    body: &[u8],
    max_bytes: usize,
    range: Option<MillisRange>,
) -> Result<Vec<Candle>, PageError> {
    if body.len() > max_bytes {
        return Err(PageError::Oversized);
    }
    let page: WirePage = serde_json::from_slice(body).map_err(|_| PageError::Malformed)?;
    let candles = page
        .candles
        .into_iter()
        .map(|wire| {
            Some(Candle {
                time: UtcSeconds::new(wire.time)?,
                open: wire.open,
                high: wire.high,
                low: wire.low,
                close: wire.close,
                volume: wire.volume,
            })
        })
        .collect::<Option<Vec<_>>>()
        .ok_or(PageError::InvalidCandle)?;
    normalize(candles, range).map_err(|_| PageError::InvalidCandle)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const ROW: &str = r#"{"time":60,"open":1,"high":2.5,"low":0.5,"close":2,"volume":3}"#;

    #[test]
    fn accepts_integers_floats_and_unknown_fields() {
        let body = format!(r#"{{"candles":[{ROW}],"source":"mt5","more":[1]}}"#);
        let page = decode(body.as_bytes(), 1_024, None).unwrap();
        assert_eq!(page.len(), 1);
        assert_eq!(page[0].high, 2.5);
    }

    #[test]
    fn rejects_oversized_malformed_and_invalid_pages() {
        let body = format!(r#"{{"candles":[{ROW}]}}"#);
        assert_eq!(decode(body.as_bytes(), 10, None), Err(PageError::Oversized));
        for text in ["", "{}", "<html>524</html>", r#"{"candles":[{"time":60}]}"#] {
            assert_eq!(
                decode(text.as_bytes(), 1_024, None),
                Err(PageError::Malformed)
            );
        }
        for bad in [
            body.replace("60", "0"),
            body.replace("2.5", "1.5"),
            body.replace("\"volume\":3", "\"volume\":-3"),
        ] {
            assert_eq!(
                decode(bad.as_bytes(), 1_024, None),
                Err(PageError::InvalidCandle)
            );
        }
        let deep = "[".repeat(100_000);
        assert_eq!(
            decode(deep.as_bytes(), 1 << 20, None),
            Err(PageError::Malformed)
        );
    }
}
