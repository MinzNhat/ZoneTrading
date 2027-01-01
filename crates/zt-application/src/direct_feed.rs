//! Where a chart's candles and prices come from when Core does not serve them itself.
//!
//! Binance is read by this device straight from Binance's public, keyless API, as an
//! exchange's own web page does; the host only lists the symbols. Prices of the user's own MT5
//! come through their connector, by the host's relay for that user alone.
use serde::Deserialize;
use serde_json::json;
use zt_core::market::Timeframe;

pub use zt_core::market::connector_ids::{connector_id, connector_symbol, CONNECTOR_PREFIX};

const CANDLES: &str = "/api/market/candles/";
const FOOTPRINT: &str = "/api/market/footprint/";

/// A Binance market.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Market {
    /// Spot.
    Spot,
    /// USDⓈ-M futures.
    Futures,
}

impl Market {
    fn of(source: &str) -> Option<Self> {
        match source {
            "binance" | "binance-spot" => Some(Self::Spot),
            "binance-futures" => Some(Self::Futures),
            _ => None,
        }
    }

    fn rest(self) -> &'static str {
        match self {
            Self::Spot => "https://api.binance.com/api/v3/klines",
            Self::Futures => "https://fapi.binance.com/fapi/v1/klines",
        }
    }

    fn agg_trades(self) -> &'static str {
        match self {
            Self::Spot => "https://api.binance.com/api/v3/aggTrades",
            Self::Futures => "https://fapi.binance.com/fapi/v1/aggTrades",
        }
    }

    /// The most klines one request may ask for.
    fn page(self) -> usize {
        match self {
            Self::Spot => 1_000,
            Self::Futures => 1_500,
        }
    }
}

/// A candle request answered by Binance itself, and how its klines become the chart's candles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Direct {
    /// Binance address of the klines.
    pub url: String,
    bucket_ms: i64,
    factor: usize,
    from_ms: Option<i64>,
    to_ms: Option<i64>,
    limit: usize,
}

/// A footprint request answered directly by Binance's public keyless `aggTrades` endpoint.
#[derive(Clone, Debug, PartialEq)]
pub struct DirectFootprint {
    /// Binance address of the aggregate trades window.
    pub url: String,
    /// Bar start, milliseconds since 1970.
    pub from_ms: i64,
    /// Bar end (exclusive), milliseconds since 1970.
    pub to_ms: i64,
    /// Price bucket step for aggregating trade rows.
    pub step: f64,
}

/// Where a candle or footprint request goes.
#[derive(Clone, Debug, PartialEq)]
pub enum Route {
    /// Asked of Core at this path.
    Core(String),
    /// Straight to Binance from this device for klines.
    Binance(Direct),
    /// Straight to Binance from this device for footprint `aggTrades`.
    BinanceFootprint(DirectFootprint),
    /// A Binance symbol at an interval Binance does not have (seconds on Futures).
    Missing,
}

/// `binance:BTCUSDT` as a market and the exchange's own code.
pub fn binance_symbol(id: &str) -> Option<(Market, &str)> {
    let (source, code) = id.split_once(':')?;
    let market = Market::of(source)?;
    let plain = (2..=30).contains(&code.len())
        && code
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit());
    plain.then_some((market, code))
}

/// Where a Core candle or footprint path is really asked.
pub fn route(core_path: &str) -> Route {
    let core = || Route::Core(core_path.to_string());
    if let Some(rest) = core_path.strip_prefix(FOOTPRINT) {
        let (escaped, query) = rest.split_once('?').unwrap_or((rest, ""));
        let Some(id) = unescape(escaped) else {
            return core();
        };
        let Some((market, code)) = binance_symbol(&id) else {
            return core();
        };
        let value = |key: &str| {
            query
                .split('&')
                .find_map(|pair| pair.strip_prefix(key)?.strip_prefix('='))
        };
        let (Some(from_ms), Some(to_ms), Some(step)) = (
            value("from").and_then(|v| v.parse::<i64>().ok()),
            value("to").and_then(|v| v.parse::<i64>().ok()),
            value("step").and_then(|v| v.parse::<f64>().ok()),
        ) else {
            return Route::Missing;
        };
        if to_ms <= from_ms || !step.is_finite() || step <= 0.0 {
            return Route::Missing;
        }
        // Binance `aggTrades` caps `endTime - startTime` at 1 hour (3_600_000 ms).
        let end_ms = to_ms.min(from_ms.saturating_add(3_600_000));
        let url = format!(
            "{}?symbol={code}&startTime={from_ms}&endTime={}&limit=1000",
            market.agg_trades(),
            end_ms.saturating_sub(1)
        );
        return Route::BinanceFootprint(DirectFootprint {
            url,
            from_ms,
            to_ms: end_ms,
            step,
        });
    }
    let Some(rest) = core_path.strip_prefix(CANDLES) else {
        return core();
    };
    let (escaped, query) = rest.split_once('?').unwrap_or((rest, ""));
    let Some(id) = unescape(escaped) else {
        return core();
    };
    if let Some((connector, code)) = connector_symbol(&id) {
        let mut path = format!("/api/connector/{connector}/market/candles/{}", escape(code));
        if !query.is_empty() {
            path.push('?');
            path.push_str(query);
        }
        return Route::Core(path);
    }
    let Some((market, code)) = binance_symbol(&id) else {
        return core();
    };
    let value = |key: &str| {
        query
            .split('&')
            .find_map(|pair| pair.strip_prefix(key)?.strip_prefix('='))
    };
    let number = |key: &str| value(key).and_then(|one| one.parse::<i64>().ok());
    let Some(timeframe) = value("timeframe").and_then(Timeframe::parse) else {
        return core();
    };
    let Some((interval, factor)) = interval(market, timeframe.as_str()) else {
        return Route::Missing;
    };
    let limit = number("limit").map_or(500, |one| one.clamp(1, 5_000) as usize);
    let to_ms = number("to");
    let wanted = (limit * factor + factor).min(market.page());
    let mut url = format!(
        "{}?symbol={code}&interval={interval}&limit={wanted}",
        market.rest()
    );
    if let Some(to) = to_ms {
        url.push_str(&format!("&endTime={}", to - 1));
    }
    Route::Binance(Direct {
        url,
        bucket_ms: timeframe.seconds() * 1_000,
        factor,
        from_ms: number("from"),
        to_ms,
        limit,
    })
}

/// Binance's interval for a chart timeframe, and how many of them make one candle.
fn interval(market: Market, timeframe: &str) -> Option<(&'static str, usize)> {
    const NATIVE: [&str; 13] = [
        "1m", "3m", "5m", "15m", "30m", "1h", "2h", "4h", "6h", "8h", "12h", "1d", "1w",
    ];
    if let Some(native) = NATIVE.iter().find(|one| **one == timeframe) {
        return Some((native, 1));
    }
    let derived = match timeframe {
        "2m" => ("1m", 2),
        "4m" => ("1m", 4),
        "6m" => ("3m", 2),
        "10m" => ("5m", 2),
        "12m" => ("3m", 4),
        "20m" => ("5m", 4),
        "3h" => ("1h", 3),
        // Only Spot has one-second klines.
        "1s" if market == Market::Spot => ("1s", 1),
        "5s" if market == Market::Spot => ("1s", 5),
        "15s" if market == Market::Spot => ("1s", 15),
        "30s" if market == Market::Spot => ("1s", 30),
        _ => return None,
    };
    Some(derived)
}

/// Binance's klines as the body Core would have answered: `{"candles": [...]}`.
pub fn candle_page(body: &[u8], direct: &Direct) -> Option<Vec<u8>> {
    let rows: Vec<Vec<serde_json::Value>> = serde_json::from_slice(body).ok()?;
    let mut candles: Vec<(i64, [f64; 5], usize)> = Vec::new();
    for row in rows {
        let open_ms = row.first()?.as_i64()?;
        let price = |at: usize| -> Option<f64> {
            let value = row.get(at)?;
            let number = match value {
                serde_json::Value::String(text) => text.parse().ok()?,
                other => other.as_f64()?,
            };
            number.is_finite().then_some(number)
        };
        let open = price(1)?;
        let raw_high = price(2)?;
        let raw_low = price(3)?;
        let close = price(4)?;
        let volume = price(5)?.max(0.0);
        let high = open.max(raw_high).max(raw_low).max(close);
        let low = open.min(raw_high).min(raw_low).min(close);
        let values = [open, high, low, close, volume];
        let start = open_ms.div_euclid(direct.bucket_ms) * direct.bucket_ms;
        match candles.last_mut() {
            Some((time, bar, count)) if *time == start => {
                bar[1] = bar[1].max(values[1]);
                bar[2] = bar[2].min(values[2]);
                bar[3] = values[3];
                bar[4] += values[4];
                *count += 1;
            }
            _ => candles.push((start, values, 1)),
        }
    }
    // A candle begun before the first kline asked for is not whole; older pages bring it.
    if direct.factor > 1 && candles.first().is_some_and(|one| one.2 < direct.factor) {
        candles.remove(0);
    }
    let inside = |time: &i64| {
        direct.from_ms.is_none_or(|from| *time >= from) && direct.to_ms.is_none_or(|to| *time < to)
    };
    let kept: Vec<_> = candles.into_iter().filter(|one| inside(&one.0)).collect();
    let skip = kept.len().saturating_sub(direct.limit);
    let wire: Vec<_> = kept[skip..]
        .iter()
        .map(|(time, bar, _)| {
            json!({
                "time": time / 1_000,
                "open": bar[0], "high": bar[1], "low": bar[2], "close": bar[3], "volume": bar[4],
            })
        })
        .collect();
    serde_json::to_vec(&json!({ "candles": wire })).ok()
}

#[derive(Deserialize)]
struct BinanceAggTrade {
    p: String,
    q: String,
    m: bool,
    #[serde(rename = "T")]
    time_ms: i64,
}

/// Aggregates Binance `aggTrades` JSON into the exact `FootprintBlock` JSON Core returns.
/// `m == true` means buyer is maker (market sell hit bid → `sell`), `m == false` means
/// aggressive buy lifted ask (`buy`). Unrecorded/empty windows stay `"empty"`.
pub fn footprint_block(body: &[u8], direct: &DirectFootprint) -> Option<Vec<u8>> {
    let trades: Vec<BinanceAggTrade> = serde_json::from_slice(body).ok()?;
    let step = direct.step;
    if !step.is_finite() || step <= 0.0 {
        return None;
    }
    let mut buckets: std::collections::BTreeMap<i64, (f64, f64)> =
        std::collections::BTreeMap::new();
    let mut count: u64 = 0;
    for trade in trades {
        if trade.time_ms < direct.from_ms || trade.time_ms >= direct.to_ms {
            continue;
        }
        let Ok(price) = trade.p.parse::<f64>() else {
            continue;
        };
        let Ok(qty) = trade.q.parse::<f64>() else {
            continue;
        };
        if !price.is_finite() || !qty.is_finite() || qty <= 0.0 {
            continue;
        }
        let key = (price / step).round() as i64;
        let entry = buckets.entry(key).or_insert((0.0, 0.0));
        if trade.m {
            entry.0 += qty;
        } else {
            entry.1 += qty;
        }
        count += 1;
    }
    let rows: Vec<_> = buckets
        .into_iter()
        .map(|(key, (sell, buy))| {
            let price = ((key as f64) * step * 1e8).round() / 1e8;
            json!({
                "price": price,
                "sell": sell,
                "buy": buy,
                "neutral": 0.0,
            })
        })
        .collect();
    let source = if count > 0 { "trades" } else { "empty" };
    serde_json::to_vec(&json!({
        "from": direct.from_ms,
        "to": direct.to_ms,
        "step": step,
        "source": source,
        "count": count,
        "rows": rows,
    }))
    .ok()
}

/// Binance's own symbol lists, read by this device: small once compressed (about 60 KB each).
pub const SPOT_SYMBOLS: &str =
    "https://api.binance.com/api/v3/exchangeInfo?permissions=SPOT&showPermissionSets=false&symbolStatus=TRADING";
/// Binance's futures symbol list.
pub const FUTURES_SYMBOLS: &str = "https://fapi.binance.com/fapi/v1/exchangeInfo";
const LOGO: &str = "https://www.google.com/s2/favicons?domain=binance.com&sz=64";
const METALS: [&str; 5] = ["XAU", "XAG", "XPT", "XPD", "COPPER"];

/// `exchangeInfo` as the rows of `GET /api/market/symbols`, in the shape Core gives them.
pub fn binance_symbol_rows(body: &[u8], market: Market) -> Option<Vec<u8>> {
    let info: serde_json::Value = serde_json::from_slice(body).ok()?;
    let rows = info["symbols"].as_array()?;
    let (source, label, kind) = match market {
        Market::Spot => ("binance", "Binance Spot", "spot"),
        Market::Futures => ("binance-futures", "Binance Futures", "perpetual"),
    };
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let text = |key: &str| row[key].as_str().unwrap_or_default();
        let code = text("symbol");
        if text("status") != "TRADING" || binance_symbol(&format!("{source}:{code}")).is_none() {
            continue;
        }
        let (base, quote) = (text("baseAsset"), text("quoteAsset"));
        let (display, category, mut tags) = match market {
            Market::Spot => (format!("{base} / {quote}"), "Crypto", vec![json!("spot")]),
            Market::Futures => {
                if !text("contractType").ends_with("PERPETUAL") {
                    continue;
                }
                let underlying = text("underlyingType").to_uppercase();
                let category = match underlying.as_str() {
                    "COMMODITY" if METALS.contains(&base.to_uppercase().as_str()) => "Metals",
                    "COMMODITY" => "Energy",
                    "FX" => "Forex",
                    kind if kind.ends_with("EQUITY") || kind == "PREMARKET" => "Stocks",
                    _ => "Crypto",
                };
                (
                    format!("{base} / {quote} Perpetual"),
                    category,
                    vec![json!("perpetual")],
                )
            }
        };
        if let Some(sectors) = row["underlyingSubType"].as_array() {
            let named = sectors.iter().filter_map(|one| one.as_str());
            tags.extend(
                named
                    .filter(|one| !one.is_empty() && *one != "Crypto")
                    .take(4)
                    .map(|one| json!(one)),
            );
        }
        let tick = row["filters"]
            .as_array()
            .and_then(|all| all.iter().find(|one| one["filterType"] == "PRICE_FILTER"))
            .and_then(|one| one["tickSize"].as_str())
            .unwrap_or("0");
        let size: f64 = tick.parse().unwrap_or(0.0);
        // One lot is one coin: paper orders size by the exchange's own quantity rules.
        let lot = row["filters"]
            .as_array()
            .and_then(|all| all.iter().find(|one| one["filterType"] == "LOT_SIZE"));
        let lot_value = |key: &str| {
            lot.and_then(|one| one[key].as_str())
                .and_then(|one| one.parse::<f64>().ok())
                .filter(|one| *one > 0.0)
        };
        let trimmed = tick.trim_end_matches('0');
        let digits = trimmed.split_once('.').map_or(0, |(_, after)| after.len());
        out.push(json!({
            "id": format!("{source}:{code}"), "name": code, "code": code, "source": source,
            "sourceLabel": label, "market": kind, "displayName": display, "category": category,
            "tags": tags, "tickSize": (size > 0.0).then_some(size),
            "digits": (size > 0.0).then_some(digits), "logoUrl": LOGO, "contractSize": 1.0,
            "volumeKind": "real", "tradable": false,
            "volumeMin": lot_value("minQty"), "volumeStep": lot_value("stepSize"),
            "volumeMax": lot_value("maxQty"),
        }));
    }
    serde_json::to_vec(&out).ok()
}

/// Binance's best bid and ask once, asked of Binance itself (the watch list, paper prices).
pub fn book_ticker_url(id: &str) -> Option<String> {
    let (market, code) = binance_symbol(id)?;
    Some(match market {
        Market::Spot => format!("https://api.binance.com/api/v3/ticker/bookTicker?symbol={code}"),
        Market::Futures => {
            format!("https://fapi.binance.com/fapi/v1/ticker/bookTicker?symbol={code}")
        }
    })
}

/// Depth levels requested per side from Binance's public REST order book.
pub const DEPTH_LIMIT: usize = 20;
/// Initial REST snapshot depth seeded once before WebSocket `@depth` diffs take over
/// (500 levels/side on Futures = weight 10; 1000 levels/side on Spot = weight 50).
/// WebSocket diffs then accumulate up to 20,000 levels/side with zero REST weight.
pub const HEATMAP_DEPTH_LIMIT: usize = 500;

/// Public keyless Binance REST URL for the one-time initial Liquidity Heatmap snapshot.
pub fn heatmap_depth_url(symbol: &str) -> Option<String> {
    let (market, _) = binance_symbol(symbol)?;
    let limit = match market {
        Market::Spot => 1000,
        Market::Futures => HEATMAP_DEPTH_LIMIT,
    };
    depth_url(symbol, limit)
}

/// Binance's public REST order-book snapshot URL, asked directly from this device.
pub fn depth_url(id: &str, limit: usize) -> Option<String> {
    let (market, code) = binance_symbol(id)?;
    let sizes: &[usize] = match market {
        Market::Spot => &[5, 10, 20, 50, 100, 500, 1000, 5000],
        Market::Futures => &[5, 10, 20, 50, 100, 500, 1000],
    };
    let limit = sizes
        .iter()
        .copied()
        .find(|size| *size >= limit)
        .unwrap_or(*sizes.last().unwrap_or(&1000));
    Some(match market {
        Market::Spot => format!("https://api.binance.com/api/v3/depth?symbol={code}&limit={limit}"),
        Market::Futures => {
            format!("https://fapi.binance.com/fapi/v1/depth?symbol={code}&limit={limit}")
        }
    })
}

/// Parses Binance's `/depth` JSON (`{"bids":[["price","qty"],...],"asks":[...]}`) into sorted DOM levels.
pub fn read_binance_depth(body: &[u8]) -> Vec<crate::panels::Level> {
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(body) else {
        return Vec::new();
    };
    let parse_num = |cell: &serde_json::Value| -> Option<f64> {
        cell.as_str()
            .and_then(|text| text.parse::<f64>().ok())
            .or_else(|| cell.as_f64())
            .filter(|num| num.is_finite() && *num > 0.0)
    };
    let mut levels = Vec::new();
    for (key, ask) in [("asks", true), ("bids", false)] {
        let Some(rows) = value.get(key).and_then(serde_json::Value::as_array) else {
            continue;
        };
        for row in rows {
            let Some(pair) = row.as_array() else {
                continue;
            };
            if pair.len() < 2 {
                continue;
            }
            if let (Some(price), Some(volume)) = (parse_num(&pair[0]), parse_num(&pair[1])) {
                levels.push(crate::panels::Level { price, volume, ask });
            }
        }
    }
    levels.sort_by(|a, b| b.price.total_cmp(&a.price));
    levels
}

/// `{"bidPrice": "…", "askPrice": "…"}` as a bid and an ask.
pub fn book_ticker(body: &[u8]) -> Option<(f64, f64)> {
    let value: serde_json::Value = serde_json::from_slice(body).ok()?;
    let price = |key: &str| {
        value[key]
            .as_str()?
            .parse::<f64>()
            .ok()
            .filter(|one| *one > 0.0)
    };
    Some((price("bidPrice")?, price("askPrice")?))
}

/// Combined WebSocket URL for Binance best bid/ask (`@bookTicker`) + live order-book
/// diff depth (`@depth@500ms` on Futures, `@depth@1000ms` on Spot) so all Binance coins
/// accumulate a deep local order book beyond the REST 1000-level limit with zero REST polling.
/// `depth`: the order book's changes come too, only while a liquidity heatmap shows the
/// symbol; parsing one or two books a second costs a weak phone for nothing otherwise.
pub fn stream_url(id: &str, depth: bool) -> Option<String> {
    let (market, code) = binance_symbol(id)?;
    let code = code.to_ascii_lowercase();
    let book = |every: &str| match depth {
        true => format!("/{code}@depth@{every}"),
        false => String::new(),
    };
    Some(match market {
        Market::Spot => format!(
            "wss://stream.binance.com:9443/stream?streams={code}@bookTicker{}",
            book("1000ms")
        ),
        Market::Futures => format!(
            "wss://fstream.binance.com/stream?streams={code}@bookTicker{}",
            book("500ms")
        ),
    })
}

#[derive(Deserialize)]
struct Book {
    b: String,
    a: String,
    #[serde(rename = "T")]
    time: Option<i64>,
}

/// Unwraps Binance combined-stream envelope `{"stream":"...","data":{...}}` if present.
fn unwrap_stream_data(val: &serde_json::Value) -> &serde_json::Value {
    val.get("data").unwrap_or(val)
}

/// One bookTicker message (raw or combined-stream) as the price message of Core's own stream.
/// Spot sends no time, so the device's clock, `now_ms`, stands in.
pub fn tick_text(message: &str, symbol: &str, now_ms: i64) -> Option<String> {
    let raw: serde_json::Value = serde_json::from_str(message).ok()?;
    let data = unwrap_stream_data(&raw);
    // Ignore depthUpdate frames here (they have array `b`/`a` instead of scalar strings).
    if data.get("e").and_then(|v| v.as_str()) == Some("depthUpdate") {
        return None;
    }
    let book: Book = serde_json::from_value(data.clone()).ok()?;
    let bid: f64 = book.b.parse().ok()?;
    let ask: f64 = book.a.parse().ok()?;
    (bid.is_finite() && bid > 0.0).then(|| {
        json!({
            "symbol": symbol, "bid": bid, "ask": ask,
            "occurredAt": book.time.filter(|one| *one > 0).unwrap_or(now_ms),
        })
        .to_string()
    })
}

/// `(bids, asks)` delta pairs `(price, quantity)` from a Binance WebSocket `depthUpdate`.
pub type DepthDiff = (Vec<(f64, f64)>, Vec<(f64, f64)>);

/// Parses a Binance WebSocket `depthUpdate` frame (raw or combined-stream) into
/// `(bids, asks)` delta pairs `(price, quantity)`. `quantity == 0.0` removes a level.
pub fn parse_depth_diff(message: &str) -> Option<DepthDiff> {
    if !message.contains("\"depthUpdate\"") {
        return None;
    }
    let raw: serde_json::Value = serde_json::from_str(message).ok()?;
    let data = unwrap_stream_data(&raw);
    if data.get("e").and_then(|v| v.as_str()) != Some("depthUpdate") {
        return None;
    }
    let parse_side = |key: &str| -> Vec<(f64, f64)> {
        data.get(key)
            .and_then(|v| v.as_array())
            .map(|rows| {
                rows.iter()
                    .filter_map(|row| {
                        let arr = row.as_array()?;
                        let p = arr.first()?.as_str()?.parse::<f64>().ok()?;
                        let q = arr.get(1)?.as_str()?.parse::<f64>().ok()?;
                        (p.is_finite() && q.is_finite() && p > 0.0 && q >= 0.0).then_some((p, q))
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    let bids = parse_side("b");
    let asks = parse_side("a");
    if bids.is_empty() && asks.is_empty() {
        None
    } else {
        Some((bids, asks))
    }
}

/// The path of a connector's latest price of its own symbol.
pub fn connector_tick_path(id: &str) -> Option<String> {
    let (connector, code) = connector_symbol(id)?;
    Some(format!(
        "/api/connector/{connector}/market/tick/{}",
        escape(code)
    ))
}

/// The HTTP tick endpoint for any Core-served symbol (host MT5, VN stock, or connector).
pub fn tick_path(id: &str) -> String {
    connector_tick_path(id).unwrap_or_else(|| format!("/api/market/tick/{}", escape(id)))
}

/// A Core or connector tick answer as the price message of Core's own stream.
pub fn connector_tick_text(body: &[u8], symbol: &str) -> Option<String> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Wire {
        bid: f64,
        ask: Option<f64>,
        occurred_at: Option<i64>,
        time_msc: Option<i64>,
        time: Option<i64>,
    }
    let wire: Wire = serde_json::from_slice(body).ok()?;
    let millis = wire
        .occurred_at
        .filter(|one| *one > 0)
        .or_else(|| wire.time_msc.filter(|one| *one > 0))
        .or(wire.time.map(|one| one * 1_000))?;
    (wire.bid.is_finite() && wire.bid > 0.0).then(|| {
        json!({
            "symbol": symbol, "bid": wire.bid, "ask": wire.ask.unwrap_or(0.0),
            "occurredAt": millis,
        })
        .to_string()
    })
}

fn escape(text: &str) -> String {
    let mut result = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                result.push(char::from(byte))
            }
            _ => result.push_str(&format!("%{byte:02X}")),
        }
    }
    result
}

fn unescape(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'%' {
            let hex = text.get(at + 1..at + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn direct(path: &str) -> Direct {
        match route(path) {
            Route::Binance(direct) => direct,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn binance_candles_are_asked_of_binance() {
        let one =
            direct("/api/market/candles/binance%3ABTCUSDT?timeframe=1h&limit=1500&strict=true");
        assert_eq!(
            one.url,
            "https://api.binance.com/api/v3/klines?symbol=BTCUSDT&interval=1h&limit=1000"
        );
        let older = direct(
            "/api/market/candles/binance-futures%3AXAUUSDT?timeframe=4m&limit=300&strict=true&from=1000&to=9000000",
        );
        assert_eq!(
            older.url,
            "https://fapi.binance.com/fapi/v1/klines?symbol=XAUUSDT&interval=1m&limit=1204&endTime=8999999"
        );
        // Futures have no one-second klines: nobody is asked for them.
        assert_eq!(
            route("/api/market/candles/binance-futures%3AXAUUSDT?timeframe=5s&limit=10"),
            Route::Missing
        );
    }

    #[test]
    fn other_sources_stay_with_core_and_connectors_go_through_the_relay() {
        let path = "/api/market/candles/XAUUSD?timeframe=1h&limit=10&strict=true";
        assert_eq!(route(path), Route::Core(path.into()));
        assert_eq!(
            route("/api/market/candles/conn-abc123%3AXAUUSD.r?timeframe=1h&limit=10&strict=true"),
            Route::Core(
                "/api/connector/abc123/market/candles/XAUUSD.r?timeframe=1h&limit=10&strict=true"
                    .into()
            )
        );
        assert_eq!(connector_symbol("conn-abc:EUR/USD"), None);
        assert_eq!(connector_id("abc", "XAUUSD"), "conn-abc:XAUUSD");
        assert_eq!(
            connector_tick_path("conn-abc:US 30"),
            None,
            "spaces never reach the relay"
        );
    }

    #[test]
    fn klines_become_whole_candles() {
        let one = direct("/api/market/candles/binance%3ABTCUSDT?timeframe=2m&limit=10");
        // 00:01 belongs to a 2m candle begun before the first kline: it is left out.
        let body = br#"[[60000,"1","2","0.5","1.5","10"],[120000,"1.5","3","1","2","5"],[180000,"2","2.5","1.8","2.2","1"],[240000,"2.2","2.4","2","2.3","2"]]"#;
        let page: serde_json::Value =
            serde_json::from_slice(&candle_page(body, &one).unwrap()).unwrap();
        let candles = page["candles"].as_array().unwrap();
        assert_eq!(candles.len(), 2);
        assert_eq!(candles[0]["time"], 120);
        assert_eq!(candles[0]["open"], 1.5);
        assert_eq!(candles[0]["high"], 3.0);
        assert_eq!(candles[0]["close"], 2.2);
        assert_eq!(candles[0]["volume"], 6.0);
        assert_eq!(candles[1]["time"], 240);
    }

    #[test]
    fn one_book_ticker() {
        assert_eq!(
            book_ticker_url("binance-futures:XAUUSDT").as_deref(),
            Some("https://fapi.binance.com/fapi/v1/ticker/bookTicker?symbol=XAUUSDT")
        );
        let body = br#"{"symbol":"BTCUSDT","bidPrice":"64000.10","bidQty":"1","askPrice":"64000.20","askQty":"2"}"#;
        assert_eq!(book_ticker(body), Some((64000.10, 64000.20)));
        assert_eq!(book_ticker(b"{}"), None);
    }

    #[test]
    fn exchange_info_becomes_symbols() {
        let info = br#"{"symbols":[
            {"symbol":"XAUUSDT","status":"TRADING","baseAsset":"XAU","quoteAsset":"USDT","contractType":"PERPETUAL","underlyingType":"COMMODITY","underlyingSubType":["Metals"],"filters":[{"filterType":"PRICE_FILTER","tickSize":"0.01"},{"filterType":"LOT_SIZE","minQty":"0.001","maxQty":"500","stepSize":"0.001"}]},
            {"symbol":"BTCUSDT_261225","status":"TRADING","baseAsset":"BTC","quoteAsset":"USDT","contractType":"CURRENT_QUARTER"},
            {"symbol":"OLDUSDT","status":"BREAK","baseAsset":"OLD","quoteAsset":"USDT","contractType":"PERPETUAL"}]}"#;
        let rows = binance_symbol_rows(info, Market::Futures).unwrap();
        let symbols = zt_core::market::symbols::decode(&rows).unwrap();
        assert_eq!(symbols.len(), 1);
        assert_eq!(symbols[0].id, "binance-futures:XAUUSDT");
        assert_eq!(symbols[0].digits, Some(2));
        assert_eq!(symbols[0].category.as_deref(), Some("Metals"));
        assert_eq!(symbols[0].volume_kind.as_deref(), Some("real"));
        assert_eq!(symbols[0].tradable, Some(false));
        assert_eq!(symbols[0].volume_step, Some(0.001));
        assert_eq!(symbols[0].contract_size, Some(1.0));
    }

    #[test]
    fn book_tickers_become_prices() {
        let spot = r#"{"u":1,"s":"BTCUSDT","b":"49409.77","B":"1","a":"49409.78","A":"5"}"#;
        let text = tick_text(spot, "binance:BTCUSDT", 1_700).unwrap();
        let wire: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(wire["symbol"], "binance:BTCUSDT");
        assert_eq!(wire["bid"], 49409.77);
        assert_eq!(wire["occurredAt"], 1_700);
        let futures =
            r#"{"e":"bookTicker","s":"XAUUSDT","b":"3653.01","a":"3653.02","T":1798124898031}"#;
        let text = tick_text(futures, "binance-futures:XAUUSDT", 1).unwrap();
        assert!(text.contains("1798124898031"));
        assert_eq!(
            stream_url("binance-futures:XAUUSDT", false).unwrap(),
            "wss://fstream.binance.com/stream?streams=xauusdt@bookTicker"
        );
        assert_eq!(
            stream_url("binance-futures:XAUUSDT", true).unwrap(),
            "wss://fstream.binance.com/stream?streams=xauusdt@bookTicker/xauusdt@depth@500ms"
        );
        let mt5 = br#"{"symbol":"XAUUSD","bid":3650.1,"ask":3650.4,"time":1700,"timeMsc":1700123}"#;
        let text = connector_tick_text(mt5, "conn-a:XAUUSD").unwrap();
        assert!(text.contains("1700123") && text.contains("conn-a:XAUUSD"));
    }

    #[test]
    fn binance_depth_url_and_snapshot_parse_spot_and_futures() {
        assert_eq!(
            depth_url("binance:BTCUSDT", DEPTH_LIMIT).as_deref(),
            Some("https://api.binance.com/api/v3/depth?symbol=BTCUSDT&limit=20")
        );
        assert_eq!(
            depth_url("binance-spot:ETHUSDT", 10).as_deref(),
            Some("https://api.binance.com/api/v3/depth?symbol=ETHUSDT&limit=10")
        );
        assert_eq!(
            depth_url("binance-futures:XAUUSDT", DEPTH_LIMIT).as_deref(),
            Some("https://fapi.binance.com/fapi/v1/depth?symbol=XAUUSDT&limit=20")
        );
        assert_eq!(
            depth_url("binance-futures:BTCUSDT", 30).as_deref(),
            Some("https://fapi.binance.com/fapi/v1/depth?symbol=BTCUSDT&limit=50")
        );
        assert_eq!(depth_url("XAUUSD", DEPTH_LIMIT), None);
        assert_eq!(depth_url("conn-abc:XAUUSD", DEPTH_LIMIT), None);

        let spot = br#"{"lastUpdateId":1027024,"bids":[["64000.10","1.50"],["63999.50","0.00"]],"asks":[["64000.20","2.25"],["64001.00","0.75"]]}"#;
        let levels = read_binance_depth(spot);
        assert_eq!(levels.len(), 3);
        assert_eq!(levels[0].price, 64001.0);
        assert!(levels[0].ask);
        assert_eq!(levels[0].volume, 0.75);
        assert_eq!(levels[1].price, 64000.2);
        assert!(levels[1].ask);
        assert_eq!(levels[2].price, 64000.1);
        assert!(!levels[2].ask);
        assert_eq!(levels[2].volume, 1.5);

        let futures = br#"{"lastUpdateId":500,"E":1700,"T":1700,"bids":[["3650.10","12.5"]],"asks":[["3650.25","8.0"],["bad","1.0"]]}"#;
        let fut_levels = read_binance_depth(futures);
        assert_eq!(fut_levels.len(), 2);
        assert_eq!(fut_levels[0].price, 3650.25);
        assert!(fut_levels[0].ask);
        assert_eq!(fut_levels[1].price, 3650.1);
        assert!(!fut_levels[1].ask);
        assert!(read_binance_depth(b"not-json").is_empty());
    }

    #[test]
    fn binance_footprint_route_and_agg_trades_aggregation() {
        let Route::BinanceFootprint(fp) = route(
            "/api/market/footprint/binance-futures%3AXAUUSDT?from=1700000000000&to=1700000300000&step=0.5",
        ) else {
            panic!("expected BinanceFootprint route");
        };
        assert_eq!(
            fp.url,
            "https://fapi.binance.com/fapi/v1/aggTrades?symbol=XAUUSDT&startTime=1700000000000&endTime=1700000299999&limit=1000"
        );
        let Route::BinanceFootprint(spot_fp) = route(
            "/api/market/footprint/binance%3ABTCUSDT?from=1700000000000&to=1700000060000&step=1.0",
        ) else {
            panic!("expected Spot BinanceFootprint route");
        };
        assert!(spot_fp
            .url
            .starts_with("https://api.binance.com/api/v3/aggTrades?symbol=BTCUSDT"));

        let sample = br#"[
            {"a":1,"p":"3650.10","q":"2.5","f":1,"l":1,"T":1700000010000,"m":true},
            {"a":2,"p":"3650.20","q":"4.0","f":2,"l":2,"T":1700000020000,"m":false},
            {"a":3,"p":"3650.60","q":"1.5","f":3,"l":3,"T":1700000030000,"m":false},
            {"a":4,"p":"3650.10","q":"9.0","f":4,"l":4,"T":1700000999999,"m":true}
        ]"#;
        let encoded = footprint_block(sample, &fp).expect("encoded block");
        let parsed: serde_json::Value = serde_json::from_slice(&encoded).unwrap();
        assert_eq!(parsed["source"], "trades");
        assert_eq!(parsed["count"], 3);
        let rows = parsed["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["price"], 3650.0);
        assert_eq!(rows[0]["sell"], 2.5);
        assert_eq!(rows[0]["buy"], 4.0);
        assert_eq!(rows[1]["price"], 3650.5);
        assert_eq!(rows[1]["buy"], 1.5);

        let empty = footprint_block(b"[]", &fp).expect("empty block");
        let parsed_empty: serde_json::Value = serde_json::from_slice(&empty).unwrap();
        assert_eq!(parsed_empty["source"], "empty");
        assert_eq!(parsed_empty["count"], 0);
    }
}
