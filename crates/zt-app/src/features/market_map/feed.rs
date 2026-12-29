//! Market Map feeds: Binance Crypto Futures & Spot (direct public API),
//! VN Stocks (SSI public market board via Core/Worker), and US Stocks (Yahoo Finance via Core/Worker).
use super::treemap::MapTile;
use crate::adapters::transport::HttpCall;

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
    pub fn build_call(self, api_base: &str, bearer: Option<&str>) -> HttpCall {
        let base = api_base.trim_end_matches('/');
        let mut call = match self {
            Self::CryptoFutures => HttpCall::get(
                "https://fapi.binance.com/fapi/v1/ticker/24hr".to_string(),
                MAX_FEED_BYTES,
            ),
            Self::CryptoSpot => HttpCall::get(
                "https://api.binance.com/api/v3/ticker/24hr".to_string(),
                MAX_FEED_BYTES,
            ),
            Self::VnStocks => HttpCall::get(format!("{base}/api/market/map/vn"), MAX_FEED_BYTES),
            Self::UsStocks => HttpCall::get(format!("{base}/api/market/map/us"), MAX_FEED_BYTES),
        };
        if matches!(self, Self::VnStocks | Self::UsStocks) {
            if let Some(tok) = bearer.filter(|t| !t.is_empty()) {
                call.headers
                    .push(("Authorization", format!("Bearer {tok}")));
            }
        }
        call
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
            Self::UsStocks => "us-stock",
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

/// Parses normalized Vietnam Stocks JSON (`{"tiles": [...]}`) from `/api/market/map/vn`.
pub fn parse_vn_stocks(body: &[u8]) -> Vec<MapTile> {
    let Ok(root) = serde_json::from_slice::<serde_json::Value>(body) else {
        return Vec::new();
    };
    let Some(rows) = root.get("tiles").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    let mut seen = std::collections::HashSet::new();
    let mut tiles = Vec::with_capacity(rows.len());
    for row in rows {
        let Some(code) = row.get("ticker").and_then(|v| v.as_str()) else {
            continue;
        };
        if code.len() != 3 || !seen.insert(code.to_string()) {
            continue;
        }
        let price = parse_num(row.get("price"));
        let pct = parse_num(row.get("change_pct"));
        let traded = parse_num(row.get("weight"));
        let raw_sector = row.get("sector").and_then(|v| v.as_str()).unwrap_or("");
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

/// Parses normalized US Stocks JSON (`{"tiles": [...]}`) from `/api/market/map/us`.
pub fn parse_us_stocks(body: &[u8]) -> Vec<MapTile> {
    let Ok(root) = serde_json::from_slice::<serde_json::Value>(body) else {
        return Vec::new();
    };
    let Some(rows) = root.get("tiles").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    let mut seen = std::collections::HashSet::new();
    let mut tiles = Vec::with_capacity(rows.len());
    for row in rows {
        let Some(sym) = row.get("ticker").and_then(|v| v.as_str()) else {
            continue;
        };
        if !seen.insert(sym.to_string()) {
            continue;
        }
        let price = parse_num(row.get("price"));
        let pct = parse_num(row.get("change_pct"));
        let mcap = parse_num(row.get("weight"));
        let raw_sector = row.get("sector").and_then(|v| v.as_str()).unwrap_or("");
        if price <= 0.0 || mcap <= 0.0 || !pct.is_finite() {
            continue;
        }
        let sector = match classify_us_sector(sym) {
            "Other" => normalize_us_sector(raw_sector),
            known => known,
        };
        tiles.push(MapTile {
            symbol_id: format!("us-stock:{sym}"),
            ticker: sym.to_string(),
            sector,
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

fn classify_us_sector(sym: &str) -> &'static str {
    match sym {
        "NVDA" | "AAPL" | "AVGO" | "TSM" | "AMD" | "INTC" | "QCOM" | "TXN" | "MU" | "AMAT"
        | "LRCX" | "ASML" | "ARM" | "MRVL" | "SMCI" | "DELL" | "HPQ" | "CSCO" | "ANET" => {
            "Hardware & Chips"
        }
        "MSFT" | "GOOG" | "GOOGL" | "ORCL" | "CRM" | "ADBE" | "NOW" | "INTU" | "PLTR" | "SNOW"
        | "PANW" | "CRWD" | "IBM" | "ACN" | "SHOP" | "UBER" | "APP" | "MSTR" | "COIN" => {
            "Software & Cloud"
        }
        "META" | "NFLX" | "DIS" | "TMUS" | "VZ" | "T" | "CMCSA" | "SPOT" | "RBLX" | "SNAP" => {
            "Communications"
        }
        "AMZN" | "WMT" | "COST" | "HD" | "LOW" | "TGT" | "TJX" | "BABA" | "PDD" | "JD" => "Retail",
        "TSLA" | "KO" | "PEP" | "PG" | "MCD" | "NKE" | "SBUX" | "PM" | "MO" | "F" | "GM"
        | "RIVN" | "LCID" => "Consumer",
        "BRK-B" | "JPM" | "V" | "MA" | "BAC" | "WFC" | "GS" | "MS" | "C" | "BLK" | "SCHW"
        | "AXP" | "PYPL" | "SQ" | "SOFI" | "HOOD" | "USB" | "PNC" | "TFC" => "Finance",
        "LLY" | "UNH" | "JNJ" | "ABBV" | "MRK" | "PFE" | "TMO" | "ABT" | "DHR" | "BMY" | "AMGN"
        | "GILD" | "ISRG" | "VRTX" | "CVS" | "NVO" | "HIMS" => "Healthcare",
        "XOM" | "CVX" | "COP" | "SLB" | "EOG" | "OXY" | "NEE" | "DUK" | "SO" | "VST" | "CEG" => {
            "Energy & Utilities"
        }
        "GE" | "CAT" | "RTX" | "UNP" | "HON" | "BA" | "LMT" | "DE" | "UPS" | "FDX" | "AAL"
        | "DAL" | "UAL" => "Industrials",
        "LIN" | "FCX" | "NEM" | "GOLD" | "VALE" | "RIO" | "BHP" | "AA" | "CLF" | "NUE" => {
            "Materials"
        }
        _ => "Other",
    }
}

fn normalize_us_sector(raw: &str) -> &'static str {
    match raw {
        "Technology" | "Electronic Technology" => "Hardware & Chips",
        "Technology Services" => "Software & Cloud",
        "Financial Services" | "Finance" => "Finance",
        "Healthcare" | "Health Technology" | "Health Services" => "Healthcare",
        "Retail Trade" => "Retail",
        "Consumer Cyclical"
        | "Consumer Defensive"
        | "Consumer Non-Durables"
        | "Consumer Durables"
        | "Consumer Services" => "Consumer",
        "Energy" | "Utilities" | "Energy Minerals" => "Energy & Utilities",
        "Industrials" | "Producer Manufacturing" | "Industrial Services" | "Transportation" => {
            "Industrials"
        }
        "Communication Services" | "Communications" => "Communications",
        "Basic Materials"
        | "Process Industries"
        | "Non-Energy Minerals"
        | "Commercial Services" => "Materials",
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
        let vn_raw = br#"{"market":"vn","tiles":[
            {"symbol_id":"vn-stock:HPG","ticker":"HPG","price":26400,"change_pct":4.35,"weight":5722987525000,"sector":""},
            {"symbol_id":"vn-stock:FPT","ticker":"FPT","price":142000,"change_pct":1.2,"weight":1200000000000,"sector":""}
        ]}"#;
        let vn = parse_vn_stocks(vn_raw);
        assert_eq!(vn.len(), 2);
        assert_eq!(vn[0].ticker, "HPG");
        assert_eq!(vn[0].sector, "Steel & Materials");
        assert_eq!(vn[0].symbol_id, "vn-stock:HPG");

        let us_raw = br#"{"market":"us","tiles":[
            {"symbol_id":"AAPL","ticker":"AAPL","price":345.67,"change_pct":0.95,"weight":5023339422849,"sector":""},
            {"symbol_id":"GOOG","ticker":"GOOG","price":289.2,"change_pct":-1.1,"weight":3559733851990,"sector":""}
        ]}"#;
        let us = parse_us_stocks(us_raw);
        assert_eq!(us.len(), 2);
        assert_eq!(us[0].ticker, "AAPL");
        assert_eq!(us[0].symbol_id, "us-stock:AAPL");
        assert_eq!(us[0].sector, "Hardware & Chips");
        assert_eq!(us[1].sector, "Software & Cloud");

        let us_call = MapMarket::UsStocks.build_call("http://127.0.0.1:3020", Some("tok123"));
        assert!(us_call
            .headers
            .iter()
            .any(|(k, v)| *k == "Authorization" && v == "Bearer tok123"));
        let bin_call = MapMarket::CryptoFutures.build_call("http://127.0.0.1:3020", Some("tok123"));
        assert!(bin_call.headers.is_empty());
    }
}
