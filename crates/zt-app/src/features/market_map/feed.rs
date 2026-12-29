//! Client-direct Market Map feeds: Binance Crypto Futures & Spot, VN Stocks (VNDirect),
//! and US Stocks (NYSE/NASDAQ).
use super::treemap::MapTile;
use crate::adapters::transport::HttpCall;
use makepad_widgets::HttpMethod;
use std::time::Duration;

const MAX_FEED_BYTES: usize = 6 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MapMarket {
    #[default]
    CryptoFutures,
    CryptoSpot,
    VnStocks,
    UsStocks,
}

impl MapMarket {
    pub const ALL: [Self; 4] = [
        Self::CryptoFutures,
        Self::CryptoSpot,
        Self::VnStocks,
        Self::UsStocks,
    ];

    pub fn build_call(self) -> HttpCall {
        match self {
            Self::CryptoFutures => HttpCall::get(
                "https://fapi.binance.com/fapi/v1/ticker/24hr".to_string(),
                MAX_FEED_BYTES,
            ),
            Self::CryptoSpot => HttpCall::get(
                "https://api.binance.com/api/v3/ticker/24hr".to_string(),
                MAX_FEED_BYTES,
            ),
            Self::VnStocks => {
                // Uses the same CORS-enabled scanner endpoint as US Stocks (works reliably on
                // Desktop, Android, and Web WASM without WAF 403 or preflight issues).
                let body = br#"{"columns":["name","close","change","Value.Traded","sector"],"filter":[{"left":"exchange","operation":"in_range","right":["HOSE","HNX"]}],"sort":{"sortBy":"Value.Traded","sortOrder":"desc"},"range":[0,200]}"#;
                HttpCall {
                    method: HttpMethod::POST,
                    url: "https://scanner.tradingview.com/vietnam/scan".to_string(),
                    headers: vec![("Content-Type", "text/plain".to_string())],
                    body: body.to_vec(),
                    max_body: MAX_FEED_BYTES,
                    idle: Duration::from_secs(30),
                }
            }
            Self::UsStocks => {
                let body = br#"{"columns":["name","close","change","market_cap_basic","sector"],"filter":[{"left":"exchange","operation":"in_range","right":["NASDAQ","NYSE"]},{"left":"type","operation":"in_range","right":["stock","dr"]}],"sort":{"sortBy":"market_cap_basic","sortOrder":"desc"},"range":[0,200]}"#;
                // `text/plain` avoids browser CORS preflight while accepted by the scanner endpoint.
                HttpCall {
                    method: HttpMethod::POST,
                    url: "https://scanner.tradingview.com/america/scan".to_string(),
                    headers: vec![("Content-Type", "text/plain".to_string())],
                    body: body.to_vec(),
                    max_body: MAX_FEED_BYTES,
                    idle: Duration::from_secs(30),
                }
            }
        }
    }

    pub fn parse(self, body: &[u8]) -> Vec<MapTile> {
        match self {
            Self::CryptoFutures | Self::CryptoSpot => parse_binance_24hr(body, self),
            Self::VnStocks => parse_vn_stocks(body),
            Self::UsStocks => parse_us_stocks(body),
        }
    }

    pub fn symbol_prefix(self) -> &'static str {
        match self {
            Self::CryptoFutures => "binance-futures",
            Self::CryptoSpot => "binance-spot",
            Self::VnStocks => "vn-stock",
            Self::UsStocks => "",
        }
    }

    pub fn is_vnd(self) -> bool {
        self == Self::VnStocks
    }
}

/// Parses Binance's `/ticker/24hr` JSON array into sorted [`MapTile`]s.
pub fn parse_binance_24hr(body: &[u8], market: MapMarket) -> Vec<MapTile> {
    let Ok(serde_json::Value::Array(rows)) = serde_json::from_slice(body) else {
        return Vec::new();
    };
    let prefix = market.symbol_prefix();
    let mut tiles = Vec::with_capacity(256);
    for row in rows {
        let Some(sym) = row.get("symbol").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(base) = sym.strip_suffix("USDT") else {
            continue;
        };
        if base.is_empty() || is_stable_or_leveraged(base) {
            continue;
        }
        let price = parse_num(row.get("lastPrice"));
        let change_pct = parse_num(row.get("priceChangePercent"));
        let quote_vol = parse_num(row.get("quoteVolume"));
        if price <= 0.0 || quote_vol < 100_000.0 || !change_pct.is_finite() {
            continue;
        }
        tiles.push(MapTile {
            symbol_id: format!("{prefix}:{sym}"),
            ticker: base.to_string(),
            sector: classify_crypto_sector(base),
            price,
            change_pct,
            weight: quote_vol,
        });
    }
    tiles.sort_by(|a, b| b.weight.total_cmp(&a.weight));
    tiles
}

/// Parses Vietnam Stocks scanner JSON (`name`, `close`, `change`, `Value.Traded`, `sector`).
pub fn parse_vn_stocks(body: &[u8]) -> Vec<MapTile> {
    let Ok(root) = serde_json::from_slice::<serde_json::Value>(body) else {
        return Vec::new();
    };
    let Some(rows) = root.get("data").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    let mut seen = std::collections::HashSet::new();
    let mut tiles = Vec::with_capacity(rows.len());
    for row in rows {
        let Some(d) = row.get("d").and_then(|v| v.as_array()) else {
            continue;
        };
        if d.len() < 5 {
            continue;
        }
        let Some(code) = d[0].as_str() else {
            continue;
        };
        if code.len() != 3 || !seen.insert(code.to_string()) {
            continue;
        }
        let price = parse_num(Some(&d[1]));
        let pct = parse_num(Some(&d[2]));
        let traded = parse_num(Some(&d[3]));
        let raw_sector = d[4].as_str().unwrap_or("");
        if price <= 0.0 || traded <= 0.0 || !pct.is_finite() {
            continue;
        }
        let sector = match classify_vn_sector(code) {
            "Other" => normalize_us_sector(raw_sector),
            known => known,
        };
        tiles.push(MapTile {
            symbol_id: format!("vn-stock:{code}"),
            ticker: code.to_string(),
            sector,
            price,
            change_pct: pct,
            weight: traded,
        });
    }
    tiles.sort_by(|a, b| b.weight.total_cmp(&a.weight));
    tiles
}

/// Parses US Stocks scanner JSON (`name`, `close`, `change`, `market_cap_basic`, `sector`).
pub fn parse_us_stocks(body: &[u8]) -> Vec<MapTile> {
    let Ok(root) = serde_json::from_slice::<serde_json::Value>(body) else {
        return Vec::new();
    };
    let Some(rows) = root.get("data").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    let mut seen = std::collections::HashSet::new();
    let mut tiles = Vec::with_capacity(rows.len());
    for row in rows {
        let Some(d) = row.get("d").and_then(|v| v.as_array()) else {
            continue;
        };
        if d.len() < 5 {
            continue;
        }
        let Some(sym) = d[0].as_str() else {
            continue;
        };
        if !seen.insert(sym.to_string()) {
            continue;
        }
        let price = parse_num(Some(&d[1]));
        let pct = parse_num(Some(&d[2]));
        let mcap = parse_num(Some(&d[3]));
        let raw_sector = d[4].as_str().unwrap_or("");
        if price <= 0.0 || mcap <= 0.0 || !pct.is_finite() {
            continue;
        }
        tiles.push(MapTile {
            symbol_id: sym.to_string(),
            ticker: sym.to_string(),
            sector: normalize_us_sector(raw_sector),
            price,
            change_pct: pct,
            weight: mcap,
        });
    }
    tiles.sort_by(|a, b| b.weight.total_cmp(&a.weight));
    tiles
}

fn parse_num(v: Option<&serde_json::Value>) -> f64 {
    match v {
        Some(serde_json::Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(serde_json::Value::String(s)) => s.parse::<f64>().unwrap_or(0.0),
        _ => 0.0,
    }
}

fn is_stable_or_leveraged(base: &str) -> bool {
    matches!(
        base,
        "USDC"
            | "FDUSD"
            | "TUSD"
            | "USDP"
            | "BUSD"
            | "DAI"
            | "EUR"
            | "AEUR"
            | "EURI"
            | "USDE"
            | "PYUSD"
            | "BFUSD"
            | "USD1"
            | "RLUSD"
            | "USTC"
    ) || base.ends_with("UP")
        || base.ends_with("DOWN")
        || base.ends_with("BULL")
        || base.ends_with("BEAR")
}

/// Classifies a crypto base ticker into a trader-friendly market sector.
pub fn classify_crypto_sector(base: &str) -> &'static str {
    let clean = base.strip_prefix("1000").unwrap_or(base);
    match clean {
        "BTC" | "ETH" | "SOL" | "BNB" | "XRP" | "ADA" | "AVAX" | "TRX" | "TON" | "SUI" | "APT"
        | "NEAR" | "DOT" | "ATOM" | "HBAR" | "ICP" | "ALGO" | "SEI" | "INJ" | "FTM" | "S"
        | "KAS" | "LTC" | "BCH" | "ETC" | "XLM" | "VET" | "EGLD" | "MINA" | "KAVA" | "FLOW"
        | "XTZ" | "EOS" | "NEO" | "ZIL" | "QTUM" | "IOTA" | "ONE" | "CELO" | "ROSE" | "ASTR"
        | "CFX" | "CKB" | "KSM" | "STX" | "TIA" | "DYM" | "OSMO" | "BERA" | "IP" | "MOVE"
        | "ZEC" | "DASH" | "XMR" | "INIT" | "SOMI" => "Layer 1",

        "ARB" | "OP" | "POL" | "MATIC" | "STRK" | "ZK" | "MANTA" | "METIS" | "IMX" | "LRC"
        | "SKL" | "ALT" | "BLAST" | "SCR" | "LINEA" | "LINK" | "PYTH" | "API3" | "BAND" | "FIL"
        | "AR" | "THETA" | "HNT" | "AKT" | "QNT" | "ENS" | "W" | "ZRO" | "AXL" | "LAYER"
        | "EIGEN" | "BICO" | "ANKR" | "COTI" | "WCT" => "Layer 2 & Infra",

        "UNI" | "AAVE" | "MKR" | "SKY" | "LDO" | "CRV" | "SNX" | "COMP" | "SUSHI" | "CAKE"
        | "JUP" | "RAY" | "ORCA" | "ENA" | "PENDLE" | "DYDX" | "GMX" | "1INCH" | "YFI" | "BAL"
        | "FXS" | "CVX" | "RPL" | "ETHFI" | "JTO" | "KMNO" | "AERO" | "MORPHO" | "COW" | "RUNE"
        | "SSV" | "LQTY" | "KNC" | "ZRX" | "BANANA" | "CETUS" | "DRIFT" | "HYPE" | "HYPER"
        | "THE" | "VELODROME" | "SYRUP" | "LISTA" => "DeFi",

        "TAO" | "FET" | "RENDER" | "RNDR" | "WLD" | "ARKM" | "IO" | "GRT" | "OCEAN" | "AGIX"
        | "NMR" | "RLC" | "PHB" | "NFP" | "AI" | "CGPT" | "AIXBT" | "VIRTUAL" | "COOKIE"
        | "KAITO" | "SHELL" | "GRASS" | "TRAC" | "VANA" | "SAHARA" | "PLUME" => "AI & Data",

        "DOGE" | "SHIB" | "PEPE" | "WIF" | "BONK" | "FLOKI" | "BOME" | "MEME" | "PEOPLE"
        | "NEIRO" | "TURBO" | "PNUT" | "ACT" | "TRUMP" | "MELANIA" | "SATS" | "ORDI" | "NOT"
        | "DOGS" | "HMSTR" | "CATI" | "PENGU" | "FARTCOIN" | "SPX" | "MOODENG" | "POPCAT"
        | "BRETT" | "MOG" | "BABYDOGE" | "CAT" | "TST" | "BROCCOLI714" | "GOAT" | "CHILLGUY"
        | "MUBARAK" | "TUT" | "BANANAS31" | "VINE" | "CHEEMS" | "RATS" | "LUNC" => "Meme",

        "AXS" | "SAND" | "MANA" | "GALA" | "ILV" | "BEAMX" | "PIXEL" | "PORTAL" | "XAI"
        | "RONIN" | "SUPER" | "YGG" | "ENJ" | "CHR" | "MAGIC" | "PRIME" | "BIGTIME" | "ACE"
        | "TLM" | "ALICE" | "SLP" | "GMT" | "APE" | "BLUR" | "NOTCOIN" | "GUN" => "Gaming",

        "PAXG" | "XAU" | "XAG" | "ONDO" | "OM" | "POLYX" | "TRU" | "CFG" | "RSR" | "USUAL" => {
            "RWA & Metals"
        }

        _ => "Other",
    }
}

/// Classifies major Vietnamese stocks into core ICB sectors.
pub fn classify_vn_sector(code: &str) -> &'static str {
    match code {
        "VCB" | "BID" | "CTG" | "TCB" | "VPB" | "MBB" | "ACB" | "STB" | "HDB" | "TPB" | "VIB"
        | "SHB" | "LPB" | "EIB" | "SSB" | "MSB" | "OCB" | "NAB" | "BAB" | "NVB" => "Banking",
        "VIC" | "VHM" | "VRE" | "NVL" | "PDR" | "DIG" | "DXG" | "KDH" | "NLG" | "CEO" | "KBC"
        | "IDC" | "SZC" | "VGC" | "BCM" | "TCH" | "HDG" | "HDC" | "DXS" | "SCR" | "CII" | "NTL"
        | "AGG" => "Real Estate",
        "SSI" | "VND" | "VCI" | "HCM" | "SHS" | "MBS" | "FTS" | "BSI" | "CTS" | "ORS" | "AGR"
        | "VIX" | "BVS" | "TVS" | "VDS" | "DSE" => "Securities",
        "HPG" | "HSG" | "NKG" | "TLH" | "SMC" | "VGS" | "DGC" | "DCM" | "DPM" | "CSV" | "LAS"
        | "BFC" | "HT1" | "BCC" | "KSB" | "CTD" | "VCG" | "HHV" | "FCN" | "LCG" => {
            "Steel & Materials"
        }
        "GAS" | "PLX" | "PVD" | "PVS" | "PVT" | "BSR" | "OIL" | "PVC" | "POW" | "NT2" | "REE"
        | "PC1" | "GEG" | "GEX" | "BWE" | "TDM" => "Energy & Utilities",
        "MWG" | "FRT" | "DGW" | "PNJ" | "MSN" | "VNM" | "SAB" | "DBC" | "BAF" | "HAG" | "VHC"
        | "ANV" | "IDI" | "PAN" | "SBT" | "KDC" | "MCH" | "PET" => "Retail & Consumer",
        "FPT" | "CMG" | "ELC" | "CTR" | "VGI" | "FOX" | "ITD" | "SAM" => "Tech & Telecom",
        "HVN" | "VJC" | "GMD" | "HAH" | "VOS" | "VSC" | "ACV" | "PVT_LOG" => "Transport",
        _ => "Other",
    }
}

fn normalize_us_sector(raw: &str) -> &'static str {
    match raw {
        "Electronic Technology" => "Hardware & Chips",
        "Technology Services" => "Software & Cloud",
        "Finance" => "Finance",
        "Health Technology" | "Health Services" => "Healthcare",
        "Retail Trade" => "Retail",
        "Consumer Non-Durables" | "Consumer Durables" | "Consumer Services" => "Consumer",
        "Energy Minerals" | "Utilities" => "Energy & Utilities",
        "Producer Manufacturing" | "Industrial Services" | "Transportation" => "Industrials",
        "Communications" => "Communications",
        "Process Industries" | "Non-Energy Minerals" | "Commercial Services" => "Materials",
        _ => "Other",
    }
}

pub fn format_price(price: f64, is_vnd: bool) -> String {
    if is_vnd {
        format!("{price:.0}đ")
    } else if price >= 1000.0 {
        format!("${price:.1}")
    } else if price >= 1.0 {
        format!("${price:.2}")
    } else if price >= 0.01 {
        format!("${price:.4}")
    } else {
        format!("${price:.6}")
    }
}

pub fn format_volume(vol: f64, is_vnd: bool) -> String {
    if is_vnd {
        if vol >= 1_000_000_000.0 {
            format!("{:.1}B đ", vol / 1_000_000_000.0)
        } else {
            format!("{:.0}M đ", vol / 1_000_000.0)
        }
    } else if vol >= 1_000_000_000_000.0 {
        format!("${:.2}T", vol / 1_000_000_000_000.0)
    } else if vol >= 1_000_000_000.0 {
        format!("${:.2}B", vol / 1_000_000_000.0)
    } else if vol >= 1_000_000.0 {
        format!("${:.1}M", vol / 1_000_000.0)
    } else if vol >= 1_000.0 {
        format!("${:.0}K", vol / 1_000.0)
    } else {
        format!("${vol:.0}")
    }
}

pub fn format_pct(pct: f64) -> String {
    if pct > 0.0 {
        format!("+{pct:.2}%")
    } else {
        format!("{pct:.2}%")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_filters_and_classifies_binance_tickers() {
        let raw = br#"[
            {"symbol":"BTCUSDT","lastPrice":"95000.5","priceChangePercent":"3.45","quoteVolume":"2500000000"},
            {"symbol":"USDCUSDT","lastPrice":"1.0001","priceChangePercent":"0.01","quoteVolume":"900000000"},
            {"symbol":"1000PEPEUSDT","lastPrice":"0.0123","priceChangePercent":"-4.2","quoteVolume":"450000000"},
            {"symbol":"TINYUSDT","lastPrice":"0.5","priceChangePercent":"1.0","quoteVolume":"5000"}
        ]"#;
        let tiles = parse_binance_24hr(raw, MapMarket::CryptoFutures);
        assert_eq!(tiles.len(), 2);
        assert_eq!(tiles[0].ticker, "BTC");
        assert_eq!(tiles[0].sector, "Layer 1");
        assert_eq!(tiles[0].symbol_id, "binance-futures:BTCUSDT");
        assert_eq!(tiles[1].ticker, "1000PEPE");
        assert_eq!(tiles[1].sector, "Meme");
    }

    #[test]
    fn parses_vn_and_us_stock_feeds() {
        let vn_raw = br#"{"data":[
            {"s":"HOSE:HPG","d":["HPG",26400,4.35,5722987525000,"Non-Energy Minerals"]},
            {"s":"HOSE:FPT","d":["FPT",142000,1.2,1200000000000,"Technology Services"]}
        ]}"#;
        let vn = parse_vn_stocks(vn_raw);
        assert_eq!(vn.len(), 2);
        assert_eq!(vn[0].ticker, "HPG");
        assert_eq!(vn[0].sector, "Steel & Materials");
        assert_eq!(vn[0].symbol_id, "vn-stock:HPG");

        let us_raw = br#"{"data":[
            {"s":"NASDAQ:AAPL","d":["AAPL",345.67,0.95,5023339422849,"Electronic Technology"]},
            {"s":"NASDAQ:GOOG","d":["GOOG",289.2,-1.1,3559733851990,"Technology Services"]}
        ]}"#;
        let us = parse_us_stocks(us_raw);
        assert_eq!(us.len(), 2);
        assert_eq!(us[0].ticker, "AAPL");
        assert_eq!(us[0].sector, "Hardware & Chips");
        assert_eq!(us[1].sector, "Software & Cloud");
    }
}
