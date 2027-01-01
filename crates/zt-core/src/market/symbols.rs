//! Instruments of every price source: decoding, tags, and the search behind the symbol picker.
//! Ported from market-data/{source,symbolTags}.ts and symbol-search-popup/searchModel.ts.
use serde::Deserialize;
use std::collections::HashMap;

/// Source name of the MT5 terminals of the host.
pub const MT5: &str = "mt5";
/// Source name of Vietnamese stocks.
pub const VN_STOCK: &str = "vn-stock";
/// Source name of US stocks.
pub const US_STOCK: &str = "us-stock";
/// Shown first when the MT5 of this host offers it.
pub const DEFAULT_MT5: &str = "XAUUSD";
/// What a new chart opens when the host's MT5 does not offer [`DEFAULT_MT5`].
pub const DEFAULT_OPEN: &str = "binance-futures:XAUUSDT";
const MOST_SECTORS: usize = 8;

/// One instrument, as Core lists it.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Symbol {
    /// What requests name: bare for MT5, `<source>:<code>` for everything else.
    pub id: String,
    /// Its name, as the source gives it.
    pub name: String,
    /// A friendlier name, when the source gives one.
    pub display_name: Option<String>,
    /// Market it belongs to, such as `Forex`.
    pub category: Option<String>,
    /// Source it comes from, such as `mt5` or `binance`.
    pub source: String,
    /// Broker server of an MT5 symbol.
    pub server: Option<String>,
    /// Name of the source, as the picker shows it.
    pub source_label: Option<String>,
    /// Address of its logo.
    pub logo_url: Option<String>,
    /// The broker's own code of it.
    pub code: Option<String>,
    /// Digits after the decimal point of its prices.
    pub digits: Option<u8>,
    /// `spot` or `perpetual` on an exchange.
    pub market: Option<String>,
    /// The contract, for sizing orders: MT5 symbols carry it, exchange symbols mostly not.
    pub tick_size: Option<f64>,
    /// Account money per lot for a move of one tick.
    pub tick_value: Option<f64>,
    /// Units per lot.
    pub contract_size: Option<f64>,
    /// Fewest lots an order may have.
    pub volume_min: Option<f64>,
    /// Most lots an order may have.
    pub volume_max: Option<f64>,
    /// Step between lot sizes.
    pub volume_step: Option<f64>,
    /// Whether volume counts ticks (`tick`) or real traded units (`real`).
    pub volume_kind: Option<String>,
    /// Whether orders may be placed on this instrument (`false` for read-only feeds such as VN Stocks).
    pub tradable: Option<bool>,
    tags: Option<Vec<String>>,
    /// Lower case, everything a search looks at.
    #[serde(skip)]
    haystack: String,
    #[serde(skip)]
    marks: Vec<Tag>,
}

/// A market tag of the symbol picker.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Tag {
    /// Gold, silver and other metals.
    Metals,
    /// Currency pairs.
    Forex,
    /// Cryptocurrencies.
    Crypto,
    /// Stock indices.
    Indices,
    /// Oil, gas and other energy.
    Energy,
    /// Shares.
    Stocks,
    /// Other commodities.
    Commodities,
    /// Contracts for difference.
    Cfd,
    /// Exchange spot markets.
    Spot,
    /// Exchange perpetual futures.
    Perpetual,
    /// A broker's own folder.
    Folder(String),
    /// What the exchange calls it, such as `Meme`.
    Sector(String),
}

/// One button of the source row; several terminals on one broker server are one source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceChoice {
    /// Key the source row tells sources apart by.
    pub key: String,
    /// Empty for the sources the app names itself ([`MT5`], [`VN_STOCK`]).
    pub label: String,
    /// Source it chooses.
    pub source: String,
    /// Broker server name for MT5 terminals (including connectors), used for logo & brand mark.
    pub broker: String,
}

/// Brand monogram and colour for a connected broker source (empty mark means use vector icon).
pub fn broker_mark(source: &str, label: &str) -> (String, u32) {
    if source == VN_STOCK || label.eq_ignore_ascii_case("VN Stocks") {
        return (String::new(), 0xe0453a);
    }
    if source == US_STOCK || label.eq_ignore_ascii_case("US Stocks") {
        return (String::new(), 0x7e22ce);
    }
    if source.starts_with("binance") {
        return (String::new(), 0xf0b90b);
    }
    let id: String = label
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    let known: &[(&str, &str, u32)] = &[
        ("icmarkets", "IC", 0x00c853),
        ("rawtrading", "IC", 0x00c853),
        ("exness", "EX", 0xeab308),
        ("oanda", "OA", 0x00b140),
        ("pepperstone", "PS", 0xe11d48),
        ("ftmo", "FT", 0x2563eb),
        ("fundednext", "FN", 0x6366f1),
        ("xmglobal", "XM", 0xdc2626),
        ("roboforex", "RF", 0x0ea5e9),
        ("tickmill", "TM", 0xdc2626),
        ("forextime", "FX", 0xf97316),
        ("fxtm", "FX", 0xf97316),
        ("vantage", "VT", 0xf97316),
        ("admiral", "AD", 0x2563eb),
        ("fusion", "FM", 0x06b6d4),
        ("eightcap", "8C", 0x6366f1),
        ("thinkmarkets", "TH", 0x0284c7),
        ("axi", "AX", 0xe11d48),
        ("hfmarkets", "HF", 0xdc2626),
        ("hfm", "HF", 0xdc2626),
        ("fbs", "FB", 0x16a34a),
        ("alpari", "AL", 0x2563eb),
        ("deriv", "DV", 0xe11d48),
        ("fpmarkets", "FP", 0x0284c7),
        ("xtb", "XT", 0x16a34a),
        ("iggroup", "IG", 0xdc2626),
        ("igmarkets", "IG", 0xdc2626),
        ("metaquotes", "MQ", 0x3b8eea),
    ];
    for &(needle, mark, colour) in known {
        if id.contains(needle) {
            return (mark.to_string(), colour);
        }
    }
    let letters: String = label
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(2)
        .map(|c| c.to_ascii_uppercase())
        .collect();
    if letters.is_empty() {
        return (String::new(), 0x3b8eea);
    }
    const PALETTE: [u32; 8] = [
        0x3b82f6, 0x10b981, 0xf59e0b, 0xef4444, 0x8b5cf6, 0x06b6d4, 0xec4899, 0x6366f1,
    ];
    let hash = id.bytes().fold(0usize, |acc, b| {
        acc.wrapping_mul(31).wrapping_add(b as usize)
    });
    (letters, PALETTE[hash % PALETTE.len()])
}

/// Asset icon badge for a symbol; returns `None` to fall back to the connected broker's icon.
pub fn symbol_mark(name: &str) -> Option<(&'static str, u32)> {
    let base = display_name(name).to_ascii_uppercase();
    if base.starts_with("XAU") || base == "GOLD" {
        return Some(("Au", 0xeab308));
    }
    if base.starts_with("XAG") || base == "SILVER" {
        return Some(("Ag", 0x94a3b8));
    }
    if base.starts_with("XPT") {
        return Some(("Pt", 0x94a3b8));
    }
    if base.starts_with("XPD") {
        return Some(("Pd", 0x94a3b8));
    }
    if base.starts_with("BTC") {
        return Some(("BTC", 0xf7931a));
    }
    if base.starts_with("ETH") {
        return Some(("ETH", 0x627eea));
    }
    if base.starts_with("SOL") {
        return Some(("SOL", 0x9945ff));
    }
    if base.starts_with("XRP") {
        return Some(("XRP", 0x00aae4));
    }
    if base.starts_with("BNB") {
        return Some(("BNB", 0xf0b90b));
    }
    if base.starts_with("DOGE") {
        return Some(("DOG", 0xc2a633));
    }
    if matches!(
        base.as_str(),
        "USOIL" | "UKOIL" | "WTI" | "BRENT" | "XTIUSD" | "XBRUSD" | "XNGUSD"
    ) {
        return Some(("OIL", 0xf97316));
    }
    if base.starts_with("US30")
        || base.starts_with("US100")
        || base.starts_with("USTEC")
        || base.starts_with("NAS100")
        || base.starts_with("US500")
        || base.starts_with("SPX")
        || base.starts_with("GER40")
        || base.starts_with("DE40")
        || base.starts_with("UK100")
        || base.starts_with("JP225")
        || base.starts_with("HK50")
        || base.starts_with("VN30")
    {
        return Some(("IDX", 0x3b82f6));
    }
    if base.len() == 6 && base.chars().all(|c| c.is_ascii_uppercase()) {
        return match &base[..3] {
            "EUR" => Some(("EUR", 0x2563eb)),
            "GBP" => Some(("GBP", 0x7c3aed)),
            "USD" => Some(("USD", 0x22c55e)),
            "AUD" => Some(("AUD", 0x10b981)),
            "NZD" => Some(("NZD", 0x0ea5e9)),
            "CAD" => Some(("CAD", 0xef4444)),
            "CHF" => Some(("CHF", 0xdc2626)),
            "JPY" => Some(("JPY", 0xef4444)),
            _ => None,
        };
    }
    None
}

/// Whether a source is an MT5 terminal.
pub fn is_terminal(source: &str) -> bool {
    is_mt5(source)
}

fn is_mt5(source: &str) -> bool {
    source == MT5 || source.starts_with("mt5-")
}

/// The name a person reads for an id: without the inner prefix of an MT5 terminal.
pub fn short_name(id: &str) -> &str {
    match id.split_once(':') {
        Some((source, code)) if !code.is_empty() && !source.contains(' ') => code,
        _ => id,
    }
}

/// Compact chart/search label only. Broker suffixes remain part of the instrument identity.
pub fn display_name(id: &str) -> &str {
    let code = short_name(id);
    if is_mt5(source_of(id)) {
        if let Some((name, _)) = code.split_once('.') {
            if !name.is_empty() {
                return name;
            }
        }
    }
    code
}

/// Source of a symbol id: the part before `:`, or [`MT5`] for a bare id.
pub fn source_of(id: &str) -> &str {
    match id.split_once(':') {
        Some((source, _)) if !source.contains(' ') => source,
        _ => MT5,
    }
}

impl Symbol {
    fn prepare(mut self) -> Option<Self> {
        if self.name.is_empty() {
            return None;
        }
        if self.source.is_empty() {
            self.source = MT5.into();
        }
        if self.id.is_empty() {
            self.id = self.name.clone();
        }
        self.marks = self.find_tags();
        let parts = [
            Some(&self.name),
            self.display_name.as_ref(),
            self.category.as_ref(),
            Some(&self.source),
            self.server.as_ref(),
            self.source_label.as_ref(),
        ];
        let sectors = self.tags.iter().flatten();
        let words: Vec<String> = parts
            .into_iter()
            .flatten()
            .chain(sectors)
            .map(|part| part.to_lowercase())
            .collect();
        self.haystack = words.join(" ");
        Some(self)
    }

    /// Whether it comes from an MT5 terminal (host or user connector).
    pub fn is_terminal(&self) -> bool {
        is_mt5(&self.source)
            || (self
                .source
                .starts_with(crate::market::connector_ids::CONNECTOR_PREFIX)
                && self
                    .server
                    .as_deref()
                    .is_some_and(|server| !server.trim().is_empty()))
    }

    /// Whether this instrument belongs to the Vietnamese stocks/indices feed (direct or via connector).
    pub fn is_vn_stock(&self) -> bool {
        self.source == VN_STOCK
            || self
                .source_label
                .as_deref()
                .is_some_and(|label| label.eq_ignore_ascii_case("VN Stocks"))
            || self
                .logo_url
                .as_deref()
                .is_some_and(|url| url.contains("dnse.com.vn"))
    }

    /// Whether this instrument belongs to the US stocks feed.
    pub fn is_us_stock(&self) -> bool {
        self.source == US_STOCK
            || self
                .source_label
                .as_deref()
                .is_some_and(|label| label.eq_ignore_ascii_case("US Stocks"))
    }

    /// The name of the source as the server gives it, if it has one worth showing.
    pub fn source_name(&self) -> &str {
        if self
            .source
            .starts_with(crate::market::connector_ids::CONNECTOR_PREFIX)
        {
            let label = self.source_label.as_deref().unwrap_or_default().trim();
            if !label.is_empty() {
                return label;
            }
            return self.server.as_deref().unwrap_or_default().trim();
        }
        let server = self.server.as_deref().unwrap_or_default().trim();
        if !server.is_empty() {
            return server;
        }
        let label = self.source_label.as_deref().unwrap_or_default().trim();
        let inner = label.eq_ignore_ascii_case("default") || label.starts_with("mt5-");
        if self.source == VN_STOCK || self.source == US_STOCK || is_mt5(&self.source) && inner {
            ""
        } else {
            label
        }
    }

    fn source_key(&self) -> String {
        if self
            .source
            .starts_with(crate::market::connector_ids::CONNECTOR_PREFIX)
        {
            return format!("source:{}", self.source);
        }
        match self.server.as_deref().map(str::trim) {
            Some(server) if !server.is_empty() => format!("server:{}", server.to_lowercase()),
            _ => format!("source:{}", self.source),
        }
    }

    fn find_tags(&self) -> Vec<Tag> {
        let mut marks = Vec::new();
        marks.extend(asset_class(
            self.category.as_deref().unwrap_or_default().trim(),
            &self.name,
        ));
        match self.market.as_deref() {
            Some("spot") => marks.push(Tag::Spot),
            Some("perpetual") => marks.push(Tag::Perpetual),
            _ if self.is_terminal() => marks.push(Tag::Cfd),
            _ => {}
        }
        let known = [
            "metals",
            "forex",
            "crypto",
            "indices",
            "energy",
            "stocks",
            "commodities",
            "cfd",
            "spot",
            "perpetual",
        ];
        for sector in self.tags.iter().flatten() {
            let sector = sector.trim();
            if !sector.is_empty() && !known.contains(&sector.to_lowercase().as_str()) {
                marks.push(Tag::Sector(sector.to_string()));
            }
        }
        marks
    }

    /// Its market tags, as the picker filters by them.
    pub fn tags(&self) -> &[Tag] {
        &self.marks
    }
}

fn asset_class(category: &str, name: &str) -> Option<Tag> {
    let category = category.to_lowercase();
    let named = |words: &[&str]| words.iter().any(|word| category.contains(word));
    let by_category = [
        (named(&["metal", "gold", "silver", "bullion"]), Tag::Metals),
        (
            named(&["forex", "currenc", "majors", "minors", "exotic"])
                || category.starts_with("fx"),
            Tag::Forex,
        ),
        (named(&["crypto", "coin"]), Tag::Crypto),
        (named(&["indic", "index"]), Tag::Indices),
        (named(&["energ", "oil", "gas"]), Tag::Energy),
        (
            named(&[
                "stock", "share", "equit", "cfdus", "cfd us", "nasdaq", "nyse",
            ]),
            Tag::Stocks,
        ),
        (named(&["commod", "agri", "soft"]), Tag::Commodities),
    ];
    if let Some((_, tag)) = by_category.into_iter().find(|(found, _)| *found) {
        return Some(tag);
    }
    let name = name.to_uppercase();
    let starts = |words: &str| words.split(' ').any(|word| name.starts_with(word));
    const MONEY: &str =
        "USD EUR GBP JPY AUD NZD CAD CHF SGD HKD NOK SEK DKK PLN CZK HUF TRY ZAR MXN CNH";
    let money = |text: Option<&str>| text.is_some_and(|text| MONEY.split(' ').any(|m| m == text));
    let by_name = [
        (starts("XAU XAG XPT XPD GOLD SILVER COPPER"), Tag::Metals),
        (
            starts("BTC ETH SOL XRP LTC DOGE ADA BNB DOT AVAX LINK TRX TON SHIB BCH XLM UNI PEPE"),
            Tag::Crypto,
        ),
        (money(name.get(..3)) && money(name.get(3..6)), Tag::Forex),
        (
            starts("US30 US100 US500 USTEC NAS NDX SPX SP500 DJ DOW GER DE30 DE40 DAX UK100 FTSE JP225 JPN NIK HK50 AUS200 FRA40 EU50 STOXX ES35 VIX"),
            Tag::Indices,
        ),
        (
            starts("WTI BRENT USOIL UKOIL XTI XBR XNG NGAS NATGAS CL BZ"),
            Tag::Energy,
        ),
    ];
    if let Some((_, tag)) = by_name.into_iter().find(|(found, _)| *found) {
        return Some(tag);
    }
    (!category.is_empty() && category != "other").then_some(Tag::Folder(category))
}

/// Decodes `GET /api/market/symbols`. One broken row does not cost the others.
pub fn decode(body: &[u8]) -> Option<Vec<Symbol>> {
    let rows: Vec<Symbol> = serde_json::from_slice(body).ok().or_else(|| {
        let rows: Vec<serde_json::Value> = serde_json::from_slice(body).ok()?;
        let rows = rows.into_iter();
        Some(
            rows.filter_map(|row| serde_json::from_value(row).ok())
                .collect(),
        )
    })?;
    let symbols = rows.into_iter().filter_map(Symbol::prepare);
    // The same instrument from two terminals of one broker server is shown once.
    let mut seen = std::collections::HashSet::new();
    let once = symbols.filter(|symbol| match symbol.server.as_deref() {
        Some(server) if is_mt5(&symbol.source) && !server.trim().is_empty() => {
            let code = symbol.code.as_deref().unwrap_or(short_name(&symbol.id));
            seen.insert((server.trim().to_lowercase(), code.to_uppercase()))
        }
        _ => true,
    });
    Some(once.collect())
}

/// Symbols a user's own connector lists (MT5 or built-in data sources such as VN Stocks),
/// named so that charts route requests through that connector.
pub fn from_connector(body: &[u8], connector: &str, label: &str) -> Option<Vec<Symbol>> {
    let rows = decode(body)?;
    Some(
        rows.into_iter()
            .filter_map(|mut row| {
                let code = row
                    .code
                    .as_deref()
                    .map(str::trim)
                    .filter(|text| !text.is_empty())
                    .unwrap_or_else(|| short_name(&row.id))
                    .to_string();
                if code.is_empty() || code.contains(':') {
                    return None;
                }
                row.code = Some(code.clone());
                row.id = crate::market::connector_ids::connector_id(connector, &code);
                crate::market::connector_ids::connector_symbol(&row.id)?;
                row.source = format!(
                    "{}{connector}",
                    crate::market::connector_ids::CONNECTOR_PREFIX
                );
                // Keep `row.server` intact for MT5 connectors so drawings stay partitioned
                // by `(broker_server, code)` if the user renames the terminal or switches brokers.
                row.source_label = Some(label.to_string());
                row.prepare()
            })
            .collect(),
    )
}

/// The sources in the order the server lists them.
pub fn source_choices(symbols: &[Symbol]) -> Vec<SourceChoice> {
    let mut choices: Vec<SourceChoice> = Vec::new();
    for symbol in symbols {
        let key = symbol.source_key();
        if !choices.iter().any(|choice| choice.key == key) {
            choices.push(SourceChoice {
                key,
                label: symbol.source_name().to_string(),
                source: symbol.source.clone(),
                broker: symbol.server.as_deref().unwrap_or("").trim().to_string(),
            });
        }
    }
    choices
}

/// The tags of one source with how many instruments have them: kinds first, then what is
/// traded, then the commonest sectors.
pub fn tag_choices(symbols: &[Symbol], source: &str) -> Vec<(Tag, usize)> {
    let mut counts: HashMap<&Tag, usize> = HashMap::new();
    for symbol in symbols.iter().filter(|symbol| in_source(symbol, source)) {
        for tag in &symbol.marks {
            *counts.entry(tag).or_default() += 1;
        }
    }
    let take = |tags: &[Tag]| -> Vec<(Tag, usize)> {
        let found = tags.iter().filter_map(|tag| Some((tag, *counts.get(tag)?)));
        found.map(|(tag, count)| (tag.clone(), count)).collect()
    };
    let mut result = take(&[
        Tag::Metals,
        Tag::Forex,
        Tag::Crypto,
        Tag::Indices,
        Tag::Energy,
        Tag::Stocks,
        Tag::Commodities,
    ]);
    let other = |folders: bool| {
        let mut found: Vec<(Tag, usize)> = counts
            .iter()
            .filter(|(tag, _)| match tag {
                Tag::Folder(_) => folders,
                Tag::Sector(_) => !folders,
                _ => false,
            })
            .map(|(tag, count)| ((*tag).clone(), *count))
            .collect();
        found.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| format!("{:?}", a.0).cmp(&format!("{:?}", b.0)))
        });
        found
    };
    result.extend(other(true));
    let traded = take(&[Tag::Cfd, Tag::Spot, Tag::Perpetual]);
    // One kind for everything narrows nothing.
    if traded.len() > 1 {
        result.extend(traded);
    }
    let sectors = other(false).into_iter().filter(|(_, count)| *count >= 3);
    result.extend(sectors.take(MOST_SECTORS));
    result
}

fn in_source(symbol: &Symbol, source: &str) -> bool {
    source.is_empty() || symbol.source_key() == source
}

fn matches_source_prefix(symbol: &Symbol, prefix: &str) -> bool {
    if prefix.is_empty() {
        return true;
    }
    if prefix == MT5 && symbol.is_terminal() {
        return true;
    }
    if (prefix == "vn" || prefix == "vnstock" || prefix == VN_STOCK) && symbol.is_vn_stock() {
        return true;
    }
    if (prefix == "us" || prefix == "usstock" || prefix == US_STOCK) && symbol.is_us_stock() {
        return true;
    }
    if symbol.source.to_lowercase().contains(prefix) {
        return true;
    }
    if symbol.source_name().to_lowercase().contains(prefix) {
        return true;
    }
    symbol
        .server
        .as_deref()
        .is_some_and(|server| server.to_lowercase().contains(prefix))
}

/// Indexes into `symbols`, best first. Without a text: the open one, recent ones, then all.
/// Supports `SOURCE:QUERY` (e.g. `MT5:XAUUSD`, `BINANCE:XAUUSDT`, `VN:FPT`) across all sources.
pub fn search(
    symbols: &[Symbol],
    text: &str,
    source: &str,
    tag: Option<&Tag>,
    recent: &[String],
) -> Vec<usize> {
    let raw_needle = text.trim().to_lowercase();
    let (explicit_source, needle) = match raw_needle.split_once(':') {
        Some((src, code)) if !src.trim().is_empty() => (Some(src.trim()), code.trim()),
        _ => (None, raw_needle.as_str()),
    };
    let mut found: Vec<(usize, usize)> = symbols
        .iter()
        .enumerate()
        .filter(|(_, symbol)| {
            let source_ok = match explicit_source {
                Some(prefix) => matches_source_prefix(symbol, prefix),
                None => in_source(symbol, source),
            };
            source_ok
                && tag.is_none_or(|tag| symbol.marks.contains(tag))
                && (needle.is_empty() || symbol.haystack.contains(needle))
        })
        .map(|(index, symbol)| {
            let begins = |text: &str| text.to_lowercase().starts_with(needle);
            let rank = if needle.is_empty() {
                let place = recent.iter().position(|id| *id == symbol.id);
                place.unwrap_or(recent.len())
            } else if symbol.name.to_lowercase() == needle {
                0
            } else if begins(&symbol.name) {
                1
            } else if symbol.display_name.as_deref().is_some_and(begins) {
                2
            } else {
                3
            };
            (rank, index)
        })
        .collect();
    found.sort_unstable();
    found.into_iter().map(|(_, index)| index).collect()
}

/// Whether a source is an MT5 one: the host's terminals or the user's own connector.
pub fn is_mt5_source(source: &str) -> bool {
    is_mt5(source) || source.starts_with(crate::market::connector_ids::CONNECTOR_PREFIX)
}

/// The short names an assistant may use for the sources in `all`: `mt5` for every MT5 one,
/// then the others as they are, in their listed order.
pub fn source_kinds(all: &[Symbol]) -> Vec<String> {
    let mut kinds: Vec<String> = Vec::new();
    for one in all {
        let kind = if is_mt5_source(&one.source) {
            MT5.to_string()
        } else {
            one.source.clone()
        };
        if !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }
    kinds
}

/// The symbol a ticker an assistant wrote means. A vendor prefix (`FOREXCOM:XAUUSD`) or a
/// slash (`XAU/USD`) is dropped. With `hint` only that source is searched (`mt5` meaning any
/// MT5 one); otherwise an exact name wins over a longer one in the chart's own source, so
/// `XAUUSD` on a Binance chart finds MT5's XAUUSD rather than Binance's XAUUSDT.
pub fn resolve(
    all: &[Symbol],
    ticker: &str,
    current: Option<&str>,
    hint: Option<&str>,
) -> Option<String> {
    let wanted: String = ticker
        .rsplit(':')
        .next()?
        .chars()
        .filter(|one| !matches!(one, '/' | ' '))
        .collect::<String>()
        .to_uppercase();
    if wanted.is_empty() {
        return None;
    }
    let named = |one: &Symbol| one.name.to_uppercase();
    let exact = |one: &&Symbol| named(one) == wanted;
    let begins = |one: &&Symbol| named(one).starts_with(&wanted);
    let hint = hint
        .map(|one| one.trim().to_lowercase())
        .filter(|one| !one.is_empty());
    if let Some(hint) = hint {
        let fits = |one: &&Symbol| {
            if hint == MT5 {
                return is_mt5_source(&one.source);
            }
            let source = one.source.to_lowercase();
            let label = one
                .source_label
                .as_deref()
                .unwrap_or_default()
                .to_lowercase();
            // `binance` is not `binance-futures`: a source named only in part is no match,
            // so the caller hears which sources there are instead of getting another one.
            source == hint || (label.contains(&hint) && !source.starts_with(&hint))
        };
        let within = || all.iter().filter(fits);
        return within()
            .find(exact)
            .or_else(|| within().find(begins))
            .map(|one| one.id.clone());
    }
    let same = |one: &&Symbol| current.is_none_or(|source| one.source == source);
    let mt5 = |one: &&Symbol| is_mt5_source(&one.source);
    all.iter()
        .filter(same)
        .find(exact)
        .or_else(|| all.iter().filter(mt5).find(exact))
        .or_else(|| all.iter().find(exact))
        .or_else(|| all.iter().filter(same).find(begins))
        .or_else(|| all.iter().filter(mt5).find(begins))
        .or_else(|| all.iter().find(begins))
        .map(|one| one.id.clone())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn rows() -> Vec<Symbol> {
        decode(
            br#"[
            {"id":"XAUUSD","name":"XAUUSD","source":"mt5","server":"Broker-1","digits":2,"category":"Metals"},
            {"id":"mt5-a1:XAUUSD","name":"XAUUSD","code":"XAUUSD","source":"mt5-a1","server":"broker-1"},
            {"id":"EURUSD","name":"EURUSD","source":"mt5","server":"Broker-1"},
            {"id":"binance:BTCUSDT","name":"BTCUSDT","source":"binance","sourceLabel":"Binance Spot","market":"spot","tags":["spot","Layer1"],"category":"CRYPTO","displayName":"BTC / USDT"},
            {"id":"binance-futures:XAUUSDT","name":"XAUUSDT","source":"binance-futures","sourceLabel":"Binance Futures","market":"perpetual","category":"TRADIFI"},
            {"name":""}, {"name":7},
            {"id":"vn-stock:FPT","name":"FPT","source":"vn-stock","category":"Stocks","digits":0}]"#,
        )
        .unwrap()
    }

    fn names(symbols: &[Symbol], found: &[usize]) -> Vec<String> {
        found.iter().map(|at| symbols[*at].id.clone()).collect()
    }

    #[test]
    fn an_assistant_ticker_finds_the_exact_symbol_first() {
        let symbols = rows();
        let futures = Some("binance-futures");
        // On a Binance chart, XAUUSD is MT5's, not Binance's XAUUSDT.
        assert_eq!(
            resolve(&symbols, "XAUUSD", futures, None).as_deref(),
            Some("XAUUSD")
        );
        assert_eq!(
            resolve(&symbols, "FOREXCOM:XAUUSD", futures, None).as_deref(),
            Some("XAUUSD")
        );
        assert_eq!(
            resolve(&symbols, "xau/usd", futures, None).as_deref(),
            Some("XAUUSD")
        );
        assert_eq!(
            resolve(&symbols, "XAUUSDT", Some("mt5"), None).as_deref(),
            Some("binance-futures:XAUUSDT")
        );
        assert_eq!(
            resolve(&symbols, "XAU", futures, None).as_deref(),
            Some("binance-futures:XAUUSDT")
        );
        assert_eq!(
            resolve(&symbols, "XAU", futures, Some("mt5")).as_deref(),
            Some("XAUUSD")
        );
        // `binance` means Binance Spot only: its futures are another source.
        assert_eq!(resolve(&symbols, "XAUUSD", None, Some("binance")), None);
        assert_eq!(
            resolve(&symbols, "BTCUSDT", None, Some("binance")).as_deref(),
            Some("binance:BTCUSDT")
        );
        assert_eq!(
            resolve(&symbols, "XAUUSDT", None, Some("binance-futures")).as_deref(),
            Some("binance-futures:XAUUSDT")
        );
        assert_eq!(resolve(&symbols, "FPT", None, Some("mt5")), None);
        assert_eq!(resolve(&symbols, "", None, None), None);
        assert_eq!(
            source_kinds(&symbols),
            ["mt5", "binance", "binance-futures", "vn-stock"]
        );
    }

    #[test]
    fn broken_rows_are_left_out_and_one_server_is_one_source() {
        let symbols = rows();
        assert_eq!(symbols.len(), 5);
        let choices = source_choices(&symbols);
        let labels: Vec<_> = choices.iter().map(|choice| choice.label.as_str()).collect();
        assert_eq!(labels, ["Broker-1", "Binance Spot", "Binance Futures", ""]);
        assert!(decode(b"<html>").is_none());
    }

    #[test]
    fn exact_and_beginning_come_first() {
        let symbols = rows();
        let found = search(&symbols, "xau", "", None, &[]);
        assert_eq!(
            names(&symbols, &found),
            ["XAUUSD", "binance-futures:XAUUSDT"]
        );
        let found = search(&symbols, "xauusdt", "", None, &[]);
        assert_eq!(names(&symbols, &found), ["binance-futures:XAUUSDT"]);
    }

    #[test]
    fn without_a_text_recent_ones_lead_and_filters_narrow() {
        let symbols = rows();
        let recent = ["vn-stock:FPT".to_string(), "gone".to_string()];
        let found = search(&symbols, "", "", None, &recent);
        assert_eq!(names(&symbols, &found)[..2], ["vn-stock:FPT", "XAUUSD"]);
        let found = search(&symbols, "", "source:binance", Some(&Tag::Crypto), &[]);
        assert_eq!(names(&symbols, &found), ["binance:BTCUSDT"]);
    }

    #[test]
    fn tags_come_from_the_folder_then_the_name() {
        let symbols = rows();
        assert_eq!(symbols[1].tags(), [Tag::Forex, Tag::Cfd]);
        assert_eq!(symbols[3].tags(), [Tag::Metals, Tag::Perpetual]);
        let choices = tag_choices(&symbols, "");
        assert_eq!(choices[0], (Tag::Metals, 2));
        assert!(choices.contains(&(Tag::Cfd, 2)));
        assert_eq!(tag_choices(&symbols, "source:vn-stock"), [(Tag::Stocks, 1)]);
    }

    #[test]
    fn ids_show_without_their_source() {
        assert_eq!(short_name("mt5-ab:EURUSD.r"), "EURUSD.r");
        assert_eq!(short_name("XAUUSD"), "XAUUSD");
        assert_eq!(source_of("binance:BTCUSDT"), "binance");
        assert_eq!(source_of("XAUUSD"), MT5);
    }

    #[test]
    fn display_labels_hide_broker_suffixes_without_changing_request_codes() {
        assert_eq!(display_name("XAUUSD.sml"), "XAUUSD");
        assert_eq!(display_name("mt5-ab:EURUSD.r"), "EURUSD");
        assert_eq!(short_name("mt5-ab:EURUSD.r"), "EURUSD.r");
        assert_eq!(display_name("binance-futures:BTCUSDT"), "BTCUSDT");
        assert_eq!(display_name("vn-stock:ABC.D"), "ABC.D");
    }

    #[test]
    fn connector_preserves_mt5_server_and_accepts_vn_stock_sources() {
        let mt5_raw = br#"[{"id":"XAUUSD","name":"XAUUSD","source":"mt5","server":"ICMarketsSC-Demo","category":"Metals"}]"#;
        let mt5 = from_connector(mt5_raw, "c1", "MT5-1").unwrap();
        assert_eq!(mt5.len(), 1);
        assert_eq!(mt5[0].id, "conn-c1:XAUUSD");
        assert_eq!(mt5[0].source, "conn-c1");
        assert_eq!(mt5[0].server.as_deref(), Some("ICMarketsSC-Demo"));
        assert_eq!(mt5[0].source_name(), "MT5-1");
        assert!(mt5[0].is_terminal());
        assert!(!mt5[0].is_vn_stock());
        assert!(mt5[0].tags().contains(&Tag::Cfd));

        let vn_raw = br#"[{"id":"FPT","name":"FPT","code":"FPT","source":"vn-stock","category":"Stocks","market":"stock","tradable":false,"logoUrl":"https://www.google.com/s2/favicons?domain=dnse.com.vn&sz=64"}]"#;
        let vn = from_connector(vn_raw, "c2", "VN Stocks").unwrap();
        assert_eq!(vn.len(), 1);
        assert_eq!(vn[0].id, "conn-c2:FPT");
        assert_eq!(vn[0].source_name(), "VN Stocks");
        assert!(!vn[0].is_terminal());
        assert!(vn[0].is_vn_stock());
        assert_eq!(vn[0].tradable, Some(false));
        assert!(!vn[0].tags().contains(&Tag::Cfd));
        assert_eq!(
            broker_mark("conn-c2", "VN Stocks"),
            (String::new(), 0xe0453a)
        );

        // SOURCE:QUERY search crosses the selected source tab and matches MT5, Binance, and VN Stocks.
        let mut all = rows();
        all.extend(mt5);
        all.extend(vn);
        let mt5_hits = search(&all, "MT5:XAUUSD", "source:binance", None, &[]);
        let mt5_names = names(&all, &mt5_hits);
        assert!(mt5_names.iter().any(|one| one == "XAUUSD"));
        assert!(mt5_names.iter().any(|one| one == "conn-c1:XAUUSD"));
        assert!(!mt5_names.iter().any(|one| one == "binance-futures:XAUUSDT"));

        let bin_hits = search(&all, "BINANCE:XAUUSDT", "source:conn-c1", None, &[]);
        assert_eq!(names(&all, &bin_hits), ["binance-futures:XAUUSDT"]);

        let vn_hits = search(&all, "VN:FPT", "source:conn-c1", None, &[]);
        assert!(names(&all, &vn_hits).iter().any(|one| one == "conn-c2:FPT"));
    }
}
