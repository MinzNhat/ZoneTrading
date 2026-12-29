//! How alike a chart symbol and a broker symbol are, for pairing a data source with an MT5
//! account. Brokers name the same market differently (OANDA's NAS100_USD, IC Markets' USTEC,
//! another's US100.cash), so names are compared by what they stand for, not letter by letter.

/// Names that stand for the same market, each group written the way brokers do.
const SAME: &[&[&str]] = &[
    &[
        "NAS100", "USTEC", "US100", "NDX", "NASDAQ", "NQ", "NSDQ", "USTECH", "TECH100",
    ],
    &["US30", "DJ30", "DJI", "DOW", "WS30", "YM", "DJIA", "USA30"],
    &[
        "US500",
        "SPX500",
        "SP500",
        "SPX",
        "ES",
        "SPX500USD",
        "USA500",
    ],
    &["US2000", "RUSSELL", "RUT", "RTY", "US2K"],
    &["GER40", "DE40", "DAX", "GER30", "DE30", "DAX40", "FDAX"],
    &["UK100", "FTSE", "FTSE100", "UKX"],
    &["JP225", "JPN225", "NIKKEI", "NIK225", "JAP225", "NI225"],
    &["HK50", "HSI", "HANGSENG", "HK33"],
    &["AUS200", "ASX200", "AU200", "XJO"],
    &["FRA40", "CAC", "CAC40", "FR40", "F40"],
    &["EU50", "STOXX50", "EUSTX50", "SX5E", "ESTX50"],
    &["ES35", "SPA35", "IBEX", "IBEX35"],
    &["XAUUSD", "GOLD", "XAU"],
    &["XAGUSD", "SILVER", "XAG"],
    &["XTIUSD", "WTI", "USOIL", "CL", "OILUSD", "WTIUSD", "CRUDE"],
    &["XBRUSD", "BRENT", "UKOIL", "BRN", "BRENTUSD"],
    &["XNGUSD", "NATGAS", "NGAS", "NG"],
    &["BTCUSD", "BTC", "BITCOIN", "XBTUSD"],
    &["ETHUSD", "ETH", "ETHEREUM"],
    &["VIX", "VOLX", "VIXX"],
    &["USDX", "DXY", "DX", "USDINDEX"],
];

/// The bare name of a symbol: no source (`oanda:`), no broker ending (`.cash`, `.r`, `#`,
/// `-ECN`, `m`), no separators, and a stablecoin quote read as dollars.
pub fn bare(name: &str) -> String {
    let short = name.rsplit(':').next().unwrap_or(name).trim();
    let mut up: String = short
        .to_ascii_uppercase()
        .split(['.', '#', '!', ' '])
        .next()
        .unwrap_or_default()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    for ending in ["CASH", "SPOT", "ECN", "PRO", "RAW", "STD", "MINI", "MICRO"] {
        if up.len() > ending.len() + 2 {
            if let Some(rest) = up.strip_suffix(ending) {
                up = rest.to_string();
            }
        }
    }
    for quote in ["USDT", "USDC", "BUSD"] {
        if let Some(rest) = up.strip_suffix(quote) {
            up = format!("{rest}USD");
            break;
        }
    }
    up
}

/// Which group of names a bare name belongs to; a futures month after a group name
/// (NQ1, ESZ25) still counts.
fn group(bare: &str) -> Option<usize> {
    // A continuous future: NQ1, ES1.
    let undated = bare.trim_end_matches(|c: char| c.is_ascii_digit());
    let undated = if undated.len() >= 2 { undated } else { bare };
    let exact = SAME
        .iter()
        .position(|names| names.contains(&bare) || names.contains(&undated));
    exact.or_else(|| {
        SAME.iter().position(|names| {
            names.iter().any(|name| {
                name.len() >= 4
                    && bare.starts_with(name)
                    && bare[name.len()..]
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric())
                    && bare.len() <= name.len() + 4
            })
        })
    })
}

/// How alike two symbols are: 0 the same name, 1 the same market by another name, 2 one
/// name starts the other (EURUSD and EURUSDm), 3 not alike. Lower is closer.
pub fn likeness(a: &str, b: &str) -> u8 {
    let (a, b) = (bare(a), bare(b));
    if a.is_empty() || b.is_empty() {
        return 3;
    }
    if a == b {
        return 0;
    }
    if let (Some(x), Some(y)) = (group(&a), group(&b)) {
        if x == y {
            return 1;
        }
    }
    let short = a.len().min(b.len());
    if short >= 3 && (a.starts_with(&b) || b.starts_with(&a)) {
        return 2;
    }
    3
}

/// The broker symbol most like `wanted`, when one is alike at all.
pub fn best<'a>(wanted: &str, offered: &'a [String]) -> Option<&'a String> {
    offered
        .iter()
        .map(|one| (likeness(wanted, one), one.len(), one))
        .filter(|(near, _, _)| *near < 3)
        .min_by_key(|(near, len, _)| (*near, *len))
        .map(|(_, _, one)| one)
}

#[cfg(test)]
mod tests {
    use super::{bare, best, likeness};

    #[test]
    fn names_lose_their_source_and_broker_endings() {
        assert_eq!(bare("oanda:NAS100_USD"), "NAS100USD");
        assert_eq!(bare("US100.cash"), "US100");
        assert_eq!(bare("binance-futures:BTCUSDT"), "BTCUSD");
        assert_eq!(bare("XAUUSD#"), "XAUUSD");
        assert_eq!(bare("EURUSD-ECN"), "EURUSD");
    }

    #[test]
    fn the_same_market_by_another_name_is_close() {
        assert_eq!(likeness("NAS100", "USTEC"), 1);
        assert_eq!(likeness("oanda:US30_USD", "US30"), 1);
        assert_eq!(likeness("GER40", "DE40.cash"), 1);
        assert_eq!(likeness("XAUUSD", "GOLD"), 1);
        assert_eq!(likeness("NQ1!", "USTEC"), 1);
        assert_eq!(likeness("EURUSD", "EURUSDm"), 2);
        assert_eq!(likeness("EURUSD", "GBPUSD"), 3);
        assert_eq!(likeness("NAS100", "US30"), 3);
    }

    #[test]
    fn the_closest_offered_name_wins() {
        let offered: Vec<String> = ["US30", "USTEC", "US500", "XAUUSD", "XAUUSD.r"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(best("NAS100", &offered).map(String::as_str), Some("USTEC"));
        assert_eq!(
            best("oanda:XAU_USD", &offered).map(String::as_str),
            Some("XAUUSD")
        );
        assert_eq!(best("SPX500", &offered).map(String::as_str), Some("US500"));
        assert_eq!(best("EURJPY", &offered), None);
    }
}
