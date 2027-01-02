//! Multi-market, multi-source live news feed parsers and smart symbol-matching logic.
//! Fetches directly from free, keyless public feeds (CORS-enabled for Web/Desktop/Android):
//! - Tree News (`news.treeofalpha.com/api/news`): real-time Crypto + Breaking Macro/SEC/Listings
//! - FinancialJuice (`financialjuice.com/feed.ashx?xy=rss`): Breaking Forex, Gold, Oil, Central Banks
//! - MarketWatch (`feeds.content.dowjones.io/public/rss/mw_topstories`): US Stocks & Macro
//! - VnExpress Kinh doanh (`vnexpress.net/rss/kinh-doanh.rss`): VN Stocks & Economy (native)
use serde_json::Value;

pub const TREE_NEWS_URL: &str = "https://news.treeofalpha.com/api/news?limit=60";
pub const FINANCIAL_JUICE_URL: &str = "https://www.financialjuice.com/feed.ashx?xy=rss";
// `mw_realtimeheadlines` stopped updating in 2025; the top stories feed is kept current.
pub const MARKETWATCH_URL: &str = "https://feeds.content.dowjones.io/public/rss/mw_topstories";
pub const VNEXPRESS_URL: &str = "https://vnexpress.net/rss/kinh-doanh.rss";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NewsCategory {
    #[default]
    All,
    Breaking,
    Crypto,
    Macro,
    Stocks,
    Vn,
}

impl NewsCategory {
    pub const ALL: [Self; 6] = [
        Self::All,
        Self::Breaking,
        Self::Crypto,
        Self::Macro,
        Self::Stocks,
        Self::Vn,
    ];

    pub fn label(self, vi: bool) -> &'static str {
        match (self, vi) {
            (Self::All, true) => "Tất cả thị trường",
            (Self::All, false) => "All Markets",
            (Self::Breaking, true) => "Tin nóng",
            (Self::Breaking, false) => "Breaking",
            (Self::Crypto, _) => "Crypto",
            (Self::Macro, true) => "Forex & Vĩ mô",
            (Self::Macro, false) => "Forex & Macro",
            (Self::Stocks, true) => "Chứng khoán Mỹ",
            (Self::Stocks, false) => "US Stocks",
            (Self::Vn, true) => "Thị trường VN",
            (Self::Vn, false) => "VN Market",
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            Self::All => "ALL",
            Self::Breaking => "BREAKING",
            Self::Crypto => "CRYPTO",
            Self::Macro => "MACRO",
            Self::Stocks => "STOCKS",
            Self::Vn => "VN",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NewsSource {
    #[default]
    All,
    TreeNews,
    FinancialJuice,
    MarketWatch,
    VnExpress,
}

impl NewsSource {
    pub const FILTERS: [Self; 5] = [
        Self::All,
        Self::TreeNews,
        Self::FinancialJuice,
        Self::MarketWatch,
        Self::VnExpress,
    ];

    #[cfg(not(target_arch = "wasm32"))]
    pub const FEEDS: [Self; 4] = [
        Self::TreeNews,
        Self::FinancialJuice,
        Self::MarketWatch,
        Self::VnExpress,
    ];

    pub fn url(self) -> &'static str {
        match self {
            Self::All | Self::TreeNews => TREE_NEWS_URL,
            Self::FinancialJuice => FINANCIAL_JUICE_URL,
            Self::MarketWatch => MARKETWATCH_URL,
            Self::VnExpress => VNEXPRESS_URL,
        }
    }

    pub fn label(self, vi: bool) -> &'static str {
        match (self, vi) {
            (Self::All, true) => "Tất cả nguồn",
            (Self::All, false) => "All Sources",
            (Self::TreeNews, _) => "Tree News",
            (Self::FinancialJuice, _) => "FinancialJuice",
            (Self::MarketWatch, _) => "MarketWatch",
            (Self::VnExpress, _) => "VnExpress",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewsItem {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub url: String,
    pub source: NewsSource,
    pub source_label: String,
    pub category: NewsCategory,
    pub breaking: bool,
    pub tickers: Vec<String>,
    pub published_secs: i64,
    /// The article's picture as the feed gives it (`https://` only); empty when none.
    pub image: String,
}

/// Parses Tree News (`news.treeofalpha.com/api/news`) JSON array.
pub fn parse_tree_news(body: &[u8]) -> Vec<NewsItem> {
    let Ok(Value::Array(items)) = serde_json::from_slice::<Value>(body) else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(items.len());
    for raw in items {
        let title = raw
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim();
        let body_text = raw
            .get("body")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim();
        let headline = if !title.is_empty() { title } else { body_text };
        if headline.is_empty() {
            continue;
        }
        let summary = if !title.is_empty() && !body_text.is_empty() && body_text != title {
            collapse_ws(body_text)
        } else {
            String::new()
        };
        let raw_url = raw
            .get("url")
            .or_else(|| raw.get("link"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        let url = sanitize_news_url(raw_url);
        let src_name = raw
            .get("sourceName")
            .or_else(|| raw.get("source"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Tree News")
            .to_string();
        let image = ["image", "imageUrl", "icon"]
            .iter()
            .find_map(|key| raw.get(*key).and_then(Value::as_str))
            .map(sanitize_image_url)
            .unwrap_or_default();
        let time_ms = raw.get("time").and_then(Value::as_i64).unwrap_or(0);
        let published_secs = if time_ms > 10_000_000_000 {
            time_ms / 1000
        } else {
            time_ms
        };
        let mut tickers: Vec<String> = Vec::new();
        if let Some(coin) = raw.get("coin").and_then(Value::as_str) {
            let c = coin.trim().to_ascii_uppercase();
            if !c.is_empty() && !tickers.contains(&c) {
                tickers.push(c);
            }
        }
        if let Some(sugs) = raw.get("suggestions").and_then(Value::as_array) {
            for sug in sugs {
                if let Some(c) = sug.get("coin").and_then(Value::as_str) {
                    let c = c.trim().to_ascii_uppercase();
                    if !c.is_empty() && !tickers.contains(&c) && tickers.len() < 4 {
                        tickers.push(c);
                    }
                }
            }
        }
        let clean_title = collapse_ws(headline);
        if tickers.is_empty() {
            tickers = extract_tickers(&clean_title);
        }
        let breaking = is_breaking_headline(&clean_title, &src_name);
        let category = classify_category(&clean_title, &tickers, NewsSource::TreeNews);
        let id = raw
            .get("_id")
            .and_then(Value::as_str)
            .map(|s| format!("tree:{s}"))
            .unwrap_or_else(|| format!("tree:{published_secs}:{}", clean_title.len()));
        out.push(NewsItem {
            id,
            title: clean_title,
            summary,
            url,
            source: NewsSource::TreeNews,
            source_label: src_name,
            category,
            breaking,
            tickers,
            published_secs,
            image,
        });
    }
    out
}

/// Parses standard RSS 2.0 XML feeds (FinancialJuice, MarketWatch, VnExpress).
pub fn parse_rss(body: &[u8], source: NewsSource) -> Vec<NewsItem> {
    let text = String::from_utf8_lossy(body);
    let mut out = Vec::new();
    let mut rest = text.as_ref();
    while let Some(start) = rest.find("<item") {
        let after = &rest[start..];
        let Some(end) = after.find("</item>") else {
            break;
        };
        let block = &after[..end];
        rest = &after[end + 7..];

        let raw_title = extract_xml_tag(block, "title").unwrap_or_default();
        let title = collapse_ws(&strip_html(&decode_entities(&raw_title)));
        if title.is_empty() {
            continue;
        }
        let raw_desc = extract_xml_tag(block, "description").unwrap_or_default();
        let summary = collapse_ws(&strip_html(&decode_entities(&raw_desc)));
        let summary = if summary == title {
            String::new()
        } else {
            truncate_chars(&summary, 220)
        };
        let url = extract_xml_tag(block, "link")
            .map(|s| sanitize_news_url(&decode_entities(s.trim())))
            .unwrap_or_default();
        let image = rss_image(block, &raw_desc);
        let pub_date = extract_xml_tag(block, "pubDate").unwrap_or_default();
        let published_secs = parse_rfc2822(&pub_date).unwrap_or(0);
        let guid = extract_xml_tag(block, "guid").unwrap_or_else(|| url.clone());
        let tickers = extract_tickers(&title);
        let source_label = source.label(false).to_string();
        let breaking = is_breaking_headline(&title, &source_label);
        let category = classify_category(&title, &tickers, source);
        let id = if guid.is_empty() {
            format!("{source_label}:{published_secs}:{}", title.len())
        } else {
            format!("{source_label}:{guid}")
        };
        out.push(NewsItem {
            id,
            title,
            summary,
            url,
            source,
            source_label,
            category,
            breaking,
            tickers,
            published_secs,
            image,
        });
        if out.len() >= 60 {
            break;
        }
    }
    out
}

/// Allows only safe `https://` or `http://` external article URLs from untrusted feeds,
/// stripping `javascript:`, `file:`, `data:`, custom OS protocol handlers, and control bytes.
pub fn sanitize_news_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 {
        return String::new();
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return String::new();
    }
    let lower = trimmed.to_ascii_lowercase();
    if (lower.starts_with("https://") && trimmed.len() > 8)
        || (lower.starts_with("http://") && trimmed.len() > 7)
    {
        trimmed.to_string()
    } else {
        String::new()
    }
}

/// Maps a trading symbol (Forex, Gold/Oil/Indices, Crypto, VN Stocks) to the Economic Calendar
/// currencies that directly drive it. Returns an empty slice when the symbol has no Forex
/// calendar mapping (e.g. VN stocks).
pub fn calendar_currencies_for_symbol(symbol: &str) -> Vec<&'static str> {
    let raw = symbol.trim();
    if raw.is_empty() {
        return Vec::new();
    }
    let lower = raw.to_ascii_lowercase();
    if lower.starts_with("vn-stock:") || lower.starts_with("vn:") {
        return Vec::new();
    }
    if lower.starts_with("us-stock:") || lower.starts_with("us:") {
        return vec!["USD"];
    }
    // Strip source prefix (`mt5:1:`, `binance-futures:`, `binance-spot:`, etc.).
    let code = raw.rsplit(':').next().unwrap_or(raw);
    let clean: String = code
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_uppercase();
    if clean.is_empty() {
        return Vec::new();
    }

    // Commodities, US indices, and Crypto pairs are all USD macro-driven.
    const USD_DRIVEN: [&str; 18] = [
        "XAU", "XAG", "GOLD", "SILVER", "USOIL", "WTI", "UKOIL", "BRENT", "USTEC", "NAS100", "NDX",
        "US30", "DJI", "SPX", "US500", "DXY", "BTC", "ETH",
    ];
    if USD_DRIVEN.iter().any(|p| clean.starts_with(p))
        || clean.ends_with("USDT")
        || clean.ends_with("USDC")
        || clean.ends_with("BUSD")
    {
        return vec!["USD"];
    }
    if clean.starts_with("DE40") || clean.starts_with("GER40") || clean.starts_with("DAX") {
        return vec!["EUR"];
    }
    if clean.starts_with("UK100") || clean.starts_with("FTSE") {
        return vec!["GBP"];
    }
    if clean.starts_with("JP225") || clean.starts_with("NIKKEI") {
        return vec!["JPY"];
    }
    if clean.starts_with("AU200") || clean.starts_with("ASX") {
        return vec!["AUD"];
    }
    if clean.starts_with("HK50") || clean.starts_with("CN50") {
        return vec!["CNY", "USD"];
    }

    // Standard 6-char Forex pairs (with optional broker suffix like EURUSDm / EURUSDc / EURUSDpro).
    const FX: [&str; 8] = ["USD", "EUR", "GBP", "JPY", "AUD", "NZD", "CAD", "CHF"];
    if clean.len() >= 6 {
        let base = &clean[0..3];
        let quote = &clean[3..6];
        let mut out = Vec::with_capacity(2);
        if let Some(&b) = FX.iter().find(|&&c| c == base) {
            out.push(b);
        }
        if let Some(&q) = FX.iter().find(|&&c| c == quote) {
            if !out.contains(&q) {
                out.push(q);
            }
        }
        if !out.is_empty() {
            return out;
        }
    }
    // Fallback for single-currency / unknown equities: USD macro.
    vec!["USD"]
}

/// Formats relative age for display (`Just now`, `5m ago`, `2h ago`, `1d ago`).
pub fn relative_time(published_secs: i64, now_secs: i64, vi: bool) -> String {
    if published_secs <= 0 || now_secs <= 0 {
        return String::new();
    }
    let diff = (now_secs - published_secs).max(0);
    if diff < 60 {
        return if vi { "Vừa xong" } else { "Just now" }.to_string();
    }
    if diff < 3600 {
        let m = diff / 60;
        return if vi {
            format!("{m}p trước")
        } else {
            format!("{m}m ago")
        };
    }
    if diff < 86_400 {
        let h = diff / 3600;
        return if vi {
            format!("{h}g trước")
        } else {
            format!("{h}h ago")
        };
    }
    let d = diff / 86_400;
    if vi {
        format!("{d}n trước")
    } else {
        format!("{d}d ago")
    }
}

fn is_breaking_headline(title: &str, source: &str) -> bool {
    let up = title.to_ascii_uppercase();
    if up.contains("BREAKING")
        || up.contains("JUST IN")
        || up.contains("ALERT:")
        || up.starts_with("RED:")
        || up.contains("URGENT")
        || up.contains("*FED ")
        || up.contains("FOMC")
        || up.contains("RATE DECISION")
        || up.contains("CPI ")
        || up.contains("NFP")
        || up.contains("NONFARM")
        || up.contains("TARIFF")
        || up.contains("WILL LIST")
        || up.contains("DELIST")
        || up.contains("EXPLOIT")
        || up.contains("HACKED")
        || up.contains("SEC APPROVES")
        || up.contains("EMERGENCY")
    {
        return true;
    }
    source.eq_ignore_ascii_case("FinancialJuice")
        && (up.contains("POWELL")
            || up.contains("TRUMP")
            || up.contains("ECB")
            || up.contains("BOJ"))
}

fn classify_category(title: &str, tickers: &[String], source: NewsSource) -> NewsCategory {
    if source == NewsSource::VnExpress {
        return NewsCategory::Vn;
    }
    let up = title.to_ascii_uppercase();
    const CRYPTO_WORDS: [&str; 14] = [
        "BITCOIN", "BTC", "ETHEREUM", "ETH", "SOLANA", "CRYPTO", "BINANCE", "COINBASE", "UPBIT",
        "BYBIT", "OKX", "TETHER", "USDT", "ALTCOIN",
    ];
    if source == NewsSource::TreeNews
        || CRYPTO_WORDS.iter().any(|w| up.contains(w))
        || tickers
            .iter()
            .any(|t| matches!(t.as_str(), "BTC" | "ETH" | "SOL" | "BNB" | "XRP" | "DOGE"))
    {
        return NewsCategory::Crypto;
    }
    if source == NewsSource::FinancialJuice
        || up.contains("FED")
        || up.contains("FOMC")
        || up.contains("ECB")
        || up.contains("BOJ")
        || up.contains("CPI")
        || up.contains("GOLD")
        || up.contains("OIL")
        || up.contains("FOREX")
        || up.contains("DOLLAR")
        || up.contains("TREASURY")
    {
        return NewsCategory::Macro;
    }
    NewsCategory::Stocks
}

fn extract_tickers(title: &str) -> Vec<String> {
    let up = title.to_ascii_uppercase();
    const KNOWN: [(&str, &str); 16] = [
        ("BITCOIN", "BTC"),
        ("BTC", "BTC"),
        ("ETHEREUM", "ETH"),
        ("SOLANA", "SOL"),
        ("GOLD", "XAU"),
        ("XAU", "XAU"),
        ("CRUDE", "OIL"),
        ("FOMC", "FED"),
        ("POWELL", "FED"),
        ("NASDAQ", "NDX"),
        ("S&P 500", "SPX"),
        ("NVIDIA", "NVDA"),
        ("APPLE", "AAPL"),
        ("TESLA", "TSLA"),
        ("ECB", "EUR"),
        ("BOJ", "JPY"),
    ];
    let mut out = Vec::new();
    for (needle, tag) in KNOWN {
        if up.contains(needle) && !out.iter().any(|t| t == tag) {
            out.push(tag.to_string());
            if out.len() >= 3 {
                break;
            }
        }
    }
    out
}

/// Only an `https://` picture address from an untrusted feed, at most 1000 characters.
pub fn sanitize_image_url(raw: &str) -> String {
    let url = decode_entities(raw.trim());
    let ok = url.len() <= 1000
        && url.starts_with("https://")
        && !url
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '"' || c == '<');
    if ok {
        url
    } else {
        String::new()
    }
}

/// The `url="..."` of the first tag named `tag` in `block`.
fn tag_url(block: &str, tag: &str) -> Option<String> {
    let start = block.find(&format!("<{tag}"))?;
    let rest = &block[start..];
    let end = rest.find('>').unwrap_or(rest.len());
    let head = &rest[..end];
    let at = head.find("url=")?;
    let quoted = &head[at + 4..];
    let quote = quoted.chars().next().filter(|c| *c == '"' || *c == '\'')?;
    let inner = &quoted[1..];
    let close = inner.find(quote)?;
    Some(inner[..close].to_string())
}

/// A feed item's picture: media content or thumbnail, an image enclosure, or the first
/// picture of its description.
fn rss_image(block: &str, raw_desc: &str) -> String {
    let enclosure = block.find("<enclosure").and_then(|at| {
        let head = &block[at..];
        let head = &head[..head.find('>').unwrap_or(head.len())];
        head.contains("image/")
            .then(|| tag_url(head, "enclosure"))
            .flatten()
    });
    let from_desc = || {
        let desc = decode_entities(raw_desc);
        let at = desc.find("<img")?;
        let rest = &desc[at..];
        let src = rest.find("src=")?;
        let quoted = &rest[src + 4..];
        let quote = quoted.chars().next().filter(|c| *c == '"' || *c == '\'')?;
        let inner = &quoted[1..];
        let close = inner.find(quote)?;
        Some(inner[..close].to_string())
    };
    tag_url(block, "media:content")
        .or_else(|| tag_url(block, "media:thumbnail"))
        .or(enclosure)
        .or_else(from_desc)
        .map(|url| sanitize_image_url(&url))
        .unwrap_or_default()
}

fn extract_xml_tag(block: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}");
    let start = block.find(&open)?;
    let after_open = &block[start + open.len()..];
    let gt = after_open.find('>')?;
    let content_start = &after_open[gt + 1..];
    let close = format!("</{tag}>");
    let end = content_start.find(&close)?;
    let mut raw = content_start[..end].trim();
    if let Some(inner) = raw.strip_prefix("<![CDATA[") {
        if let Some(stripped) = inner.strip_suffix("]]>") {
            raw = stripped.trim();
        }
    }
    Some(raw.to_string())
}

/// Decodes HTML entities: the common named ones and every numeric one (`&#8217;`,
/// `&#x2018;`). Feeds often encode twice (`&amp;#x2018;`), so a second pass runs when the
/// first one left an entity behind.
fn decode_entities(s: &str) -> String {
    let once = decode_entities_once(s);
    if once.contains('&') && once != s {
        decode_entities_once(&once)
    } else {
        once
    }
}

fn decode_entities_once(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        let end = tail[1..].find(';').map(|i| i + 1).filter(|&i| i <= 10);
        let decoded = end.and_then(|end| {
            let name = &tail[1..end];
            let ch = match name {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                "hellip" => Some('…'),
                "ndash" => Some('–'),
                "mdash" => Some('—'),
                "lsquo" => Some('‘'),
                "rsquo" => Some('’'),
                "ldquo" => Some('“'),
                "rdquo" => Some('”'),
                _ => {
                    let code = if let Some(hex) =
                        name.strip_prefix("#x").or_else(|| name.strip_prefix("#X"))
                    {
                        u32::from_str_radix(hex, 16).ok()
                    } else {
                        name.strip_prefix('#')
                            .and_then(|dec| dec.parse::<u32>().ok())
                    };
                    code.and_then(char::from_u32)
                        .filter(|c| !c.is_control() || *c == '\n')
                }
            };
            ch.map(|c| (c, end))
        });
        match decoded {
            Some((c, end)) => {
                out.push(c);
                rest = &tail[end + 1..];
            }
            None => {
                out.push('&');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn strip_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

fn collapse_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// Parses common RFC 2822 RSS dates (`Mon, 28 Dec 2026 14:30:00 GMT` or `+0700`) into Unix seconds.
pub fn parse_rfc2822(input: &str) -> Option<i64> {
    let s = input.trim();
    let after_comma = s.split_once(',').map(|(_, r)| r.trim()).unwrap_or(s);
    let parts: Vec<&str> = after_comma.split_whitespace().collect();
    if parts.len() < 4 {
        return None;
    }
    let day: i64 = parts[0].parse().ok()?;
    let month: i64 = match parts[1].to_ascii_lowercase().as_str() {
        "jan" => 1,
        "feb" => 2,
        "mar" => 3,
        "apr" => 4,
        "may" => 5,
        "jun" => 6,
        "jul" => 7,
        "aug" => 8,
        "sep" => 9,
        "oct" => 10,
        "nov" => 11,
        "dec" => 12,
        _ => return None,
    };
    let year: i64 = parts[2].parse().ok()?;
    let hms: Vec<&str> = parts[3].split(':').collect();
    if hms.len() < 2 {
        return None;
    }
    let hour: i64 = hms[0].parse().ok()?;
    let min: i64 = hms[1].parse().ok()?;
    let sec: i64 = hms.get(2).and_then(|v| v.parse().ok()).unwrap_or(0);
    let tz_offset_secs = parts.get(4).and_then(|tz| parse_tz_offset(tz)).unwrap_or(0);
    let days = days_from_civil(year, month, day);
    Some(days * 86_400 + hour * 3600 + min * 60 + sec - tz_offset_secs)
}

fn parse_tz_offset(tz: &str) -> Option<i64> {
    let t = tz.trim();
    if t.eq_ignore_ascii_case("GMT") || t.eq_ignore_ascii_case("UTC") {
        return Some(0);
    }
    if t.is_ascii() && t.len() == 5 && (t.starts_with('+') || t.starts_with('-')) {
        let sign = if t.starts_with('-') { -1 } else { 1 };
        let hh: i64 = t[1..3].parse().ok()?;
        let mm: i64 = t[3..5].parse().ok()?;
        return Some(sign * (hh * 3600 + mm * 60));
    }
    match t.to_ascii_uppercase().as_str() {
        "EST" => Some(-5 * 3600),
        "EDT" => Some(-4 * 3600),
        "CST" => Some(-6 * 3600),
        "CDT" => Some(-5 * 3600),
        "PST" => Some(-8 * 3600),
        "PDT" => Some(-7 * 3600),
        _ => None,
    }
}

/// Howard Hinnant's civil-to-days algorithm (days since 1970-01-01).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tree_news_and_detects_breaking() {
        let raw = br#"[
            {"_id":"1","title":"BREAKING: Binance Will List XYZ","source":"Binance","url":"https://binance.com/1","time":1798470000000,"coin":"BTC"}
        ]"#;
        let items = parse_tree_news(raw);
        assert_eq!(items.len(), 1);
        assert!(items[0].breaking);
        assert_eq!(items[0].category, NewsCategory::Crypto);
        assert_eq!(items[0].tickers, vec!["BTC"]);
        assert_eq!(items[0].published_secs, 1798470000);
    }

    #[test]
    fn parses_rss_with_cdata_and_rfc2822() {
        let raw = br#"<rss><channel><item>
            <title><![CDATA[Fed Powell: Inflation cooling faster than expected]]></title>
            <link>https://www.financialjuice.com/news/1</link>
            <description><![CDATA[<p>Markets rally on dovish remarks.</p>]]></description>
            <pubDate>Mon, 28 Dec 2026 14:30:00 GMT</pubDate>
        </item></channel></rss>"#;
        let items = parse_rss(raw, NewsSource::FinancialJuice);
        assert_eq!(items.len(), 1);
        assert!(items[0].breaking);
        assert_eq!(items[0].category, NewsCategory::Macro);
        assert!(items[0].published_secs > 1_700_000_000);
    }

    #[test]
    fn entities_decode_named_numeric_and_twice_encoded() {
        assert_eq!(
            decode_entities("posts &amp;#x2018;went too far&amp;#x2019; &#8212; AT&amp;T"),
            "posts ‘went too far’ — AT&T"
        );
        assert_eq!(decode_entities("R&D &x; &#xZZ; &"), "R&D &x; &#xZZ; &");
        assert_eq!(
            decode_entities("a &lt;b&gt; &quot;c&quot; &#39;d&#39;"),
            "a <b> \"c\" 'd'"
        );
    }

    #[test]
    fn maps_symbols_to_calendar_currencies() {
        assert_eq!(calendar_currencies_for_symbol("EURUSD"), vec!["EUR", "USD"]);
        assert_eq!(
            calendar_currencies_for_symbol("mt5:1:GBPJPYm"),
            vec!["GBP", "JPY"]
        );
        assert_eq!(calendar_currencies_for_symbol("XAUUSD"), vec!["USD"]);
        assert_eq!(
            calendar_currencies_for_symbol("binance-futures:BTCUSDT"),
            vec!["USD"]
        );
        assert_eq!(calendar_currencies_for_symbol("DE40"), vec!["EUR"]);
        assert!(calendar_currencies_for_symbol("vn-stock:FPT").is_empty());
    }

    #[test]
    fn a_feed_item_picture_is_read_and_only_https_kept() {
        let item = r#"<item><title>Gold up</title><media:content url="https://img.example/a.jpg" medium="image"/></item>"#;
        assert_eq!(rss_image(item, ""), "https://img.example/a.jpg");
        let enclosure =
            r#"<item><enclosure url='https://img.example/b.png' type='image/png'/></item>"#;
        assert_eq!(rss_image(enclosure, ""), "https://img.example/b.png");
        let desc = r#"&lt;img src="https://img.example/c.webp"&gt; text"#;
        assert_eq!(
            rss_image("<item></item>", desc),
            "https://img.example/c.webp"
        );
        let plain = r#"<item><media:thumbnail url="http://img.example/d.jpg"/></item>"#;
        assert_eq!(rss_image(plain, ""), "");
        assert_eq!(sanitize_image_url("javascript:alert(1)"), "");
    }

    #[test]
    fn sanitizes_untrusted_news_urls() {
        assert_eq!(
            sanitize_news_url(" https://example.com/news?id=1 "),
            "https://example.com/news?id=1"
        );
        assert_eq!(
            sanitize_news_url("http://example.com/a"),
            "http://example.com/a"
        );
        assert_eq!(sanitize_news_url("javascript:alert(1)"), "");
        assert_eq!(sanitize_news_url("file:///C:/Windows/System32/cmd.exe"), "");
        assert_eq!(sanitize_news_url("ms-msdt:/id PCWDiagnostic"), "");
        assert_eq!(
            sanitize_news_url("data:text/html,<script>alert(1)</script>"),
            ""
        );
        assert_eq!(sanitize_news_url("https://example.com/bad\r\nheader"), "");
        assert_eq!(sanitize_news_url("https://"), "");
    }

    #[test]
    fn parse_tz_offset_handles_non_ascii_safely() {
        assert_eq!(parse_tz_offset("+0700"), Some(7 * 3600));
        assert_eq!(parse_tz_offset("-0530"), Some(-(5 * 3600 + 30 * 60)));
        // 5 UTF-8 bytes starting with '+' where byte 3 falls inside a multi-byte char.
        assert_eq!(parse_tz_offset("+éé"), None);
    }
}
