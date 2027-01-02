//! Layered chart settings. A layer holds only what the user changed there; everything else
//! comes from the layer below: app default < general < symbol < pair (one symbol at one
//! timeframe). Core also knows a timeframe for every symbol, which no chart reads. Which layers may hold a field is fixed in [`KEYS`], the same table as
//! `core/BE/chart_settings_fields.json`, and a test compares the two.
use serde_json::{json, Map};
use std::collections::BTreeMap;
use zt_core::market::Timeframe;
use zt_studies::market::bubbles::Rules;

pub use serde_json::Value;

/// What a setting holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// `#rrggbb`, or empty for the theme's own colour.
    Colour,
    /// On or off.
    Switch,
    /// A whole number from the first to the second.
    Integer(i64, i64),
    /// A number from the first to the second.
    Number(f64, f64),
    /// One of these words.
    Choice(&'static [&'static str]),
    /// At most so many characters on one line.
    Text(usize),
}

/// Line styles most lines take.
pub const LINE_STYLES: [&str; 3] = ["solid", "dashed", "dotted"];
/// Line styles of session breaks, which can also be dash-dot.
pub const BREAK_STYLES: [&str; 4] = ["solid", "dashed", "dotted", "dash-dot"];
/// Sides of the chart a label or a bar can sit on.
pub const SIDES: [&str; 4] = ["left", "right", "top", "bottom"];
/// The edges the drawing toolbar can be docked to, in the old app's order.
pub const EDGES: [&str; 4] = ["left", "top", "bottom", "right"];
/// Directions a floating toolbar can run in.
pub const DIRECTIONS: [&str; 2] = ["horizontal", "vertical"];
/// Colour palettes for the Liquidity Heatmap.
pub const HEATMAP_PALETTES: [&str; 3] = ["bookmap", "thermal", "ice"];

/// Which layers may hold a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// How a chart looks: every layer.
    Look,
    /// How the app behaves: the same everywhere.
    General,
    /// Facts about one instrument, meaningless anywhere else.
    Symbol,
    /// Applies to General and Symbol layers, not per-timeframe.
    GeneralSymbol,
}

impl Reach {
    /// This setting may be saved in this layer.
    pub fn allows(self, scope: &Scope) -> bool {
        match self {
            Self::Look => true,
            Self::General => matches!(scope, Scope::General),
            Self::Symbol => matches!(scope, Scope::Symbol(_)),
            Self::GeneralSymbol => matches!(scope, Scope::General | Scope::Symbol(_)),
        }
    }
}

macro_rules! keys {
    ($($name:ident $text:literal $kind:expr, $reach:ident, $default:expr;)*) => {
        /// One chart setting. Each variant is named after its saved key ([`Key::as_str`]).
        #[allow(missing_docs)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
        pub enum Key { $($name),* }

        /// Every setting, in the order of the table.
        pub const KEYS: &[Key] = &[$(Key::$name),*];

        impl Key {
            /// Its name, as saved and as Core knows it.
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$name => $text),* }
            }
            /// What it holds.
            pub fn kind(self) -> Kind {
                match self { $(Self::$name => $kind),* }
            }
            /// Which layers may hold it.
            pub fn reach(self) -> Reach {
                match self { $(Self::$name => Reach::$reach),* }
            }
            /// The app's default; `Null` where it is worked out from the data.
            pub fn default_value(self) -> Value {
                match self { $(Self::$name => json!($default)),* }
            }
        }
    };
}

keys! {
    UpBody "candle.upBody" Kind::Colour, Look, "";
    DownBody "candle.downBody" Kind::Colour, Look, "";
    ShowBody "candle.showBody" Kind::Switch, Look, true;
    ShowBorder "candle.showBorder" Kind::Switch, Look, true;
    UpBorder "candle.upBorder" Kind::Colour, Look, "";
    DownBorder "candle.downBorder" Kind::Colour, Look, "";
    ShowWick "candle.showWick" Kind::Switch, Look, true;
    UpWick "candle.upWick" Kind::Colour, Look, "";
    DownWick "candle.downWick" Kind::Colour, Look, "";
    Background "canvas.background" Kind::Colour, Look, "";
    ShowGrid "canvas.showGrid" Kind::Switch, Look, false;
    Grid "canvas.grid" Kind::Colour, Look, "";
    ScaleText "canvas.text" Kind::Colour, Look, "";
    ShowVolume "canvas.showVolume" Kind::Switch, Look, true;
    ShowPriceLine "price.showLine" Kind::Switch, Look, true;
    PriceLine "price.line" Kind::Colour, Look, "";
    PriceLabelGround "price.labelGround" Kind::Colour, Look, "";
    PriceLabelText "price.labelText" Kind::Colour, Look, "";
    CrosshairVertical "crosshair.showVertical" Kind::Switch, General, true;
    CrosshairHorizontal "crosshair.showHorizontal" Kind::Switch, General, true;
    CrosshairLine "crosshair.line" Kind::Colour, General, "";
    Decimals "symbol.decimals" Kind::Integer(0, 8), Symbol, Value::Null;
    PriceOffset "symbol.priceOffset" Kind::Number(-1e9, 1e9), Symbol, 0.0;
    ChartLine "line.color" Kind::Colour, Look, "";
    ChartLineWidth "line.width" Kind::Integer(1, 4), Look, 2;
    ShowWatermark "canvas.showWatermark" Kind::Switch, Look, false;
    IndicatorLabelsOnHover "canvas.indicatorLabelsOnHover" Kind::Switch, Look, true;
    ShowName "info.showSymbol" Kind::Switch, Look, true;
    ShowOhlc "info.showOhlc" Kind::Switch, Look, true;
    ShowQuote "info.showQuote" Kind::Switch, Look, true;
    PriceLineWidth "price.lineWidth" Kind::Integer(1, 4), Look, 1;
    PriceLineStyle "price.lineStyle" Kind::Choice(&LINE_STYLES), Look, "dotted";
    ShowCountdown "price.showCountdown" Kind::Switch, Look, true;
    CountdownText "price.countdownText" Kind::Colour, Look, "";
    PriceTextSize "price.textSize" Kind::Integer(8, 24), Look, 11;
    CountdownTextSize "price.countdownTextSize" Kind::Integer(8, 24), Look, Value::Null;
    CountdownTop "price.countdownTop" Kind::Number(0.0, 12.0), Look, 0.0;
    PriceLabelWidth "price.labelWidth" Kind::Integer(64, 240), Look, 64;
    PriceLabelMargin "price.labelMargin" Kind::Integer(0, 40), Look, 4;
    PriceLabelGap "price.labelGap" Kind::Integer(0, 24), Look, 6;
    PriceLabelLeft "price.labelLeft" Kind::Integer(0, 24), Look, 4;
    PriceLabelRight "price.labelRight" Kind::Integer(0, 24), Look, 4;
    PriceLabelHeight "price.labelHeight" Kind::Integer(0, 12), Look, 3;
    CountdownPlace "price.countdownPlace" Kind::Choice(&SIDES), Look, "left";
    ShowBid "bid.showLine" Kind::Switch, Look, false;
    BidLine "bid.line" Kind::Colour, Look, "";
    BidWidth "bid.width" Kind::Integer(1, 4), Look, 1;
    BidStyle "bid.style" Kind::Choice(&LINE_STYLES), Look, "dashed";
    ShowBidLabel "bid.showLabel" Kind::Switch, Look, true;
    BidTitle "bid.title" Kind::Text(40), Look, "Bid";
    BidGround "bid.labelGround" Kind::Colour, Look, "";
    BidText "bid.labelText" Kind::Colour, Look, "";
    ShowAsk "ask.showLine" Kind::Switch, Look, false;
    AskLine "ask.line" Kind::Colour, Look, "";
    AskWidth "ask.width" Kind::Integer(1, 4), Look, 1;
    AskStyle "ask.style" Kind::Choice(&LINE_STYLES), Look, "dashed";
    ShowAskLabel "ask.showLabel" Kind::Switch, Look, true;
    AskTitle "ask.title" Kind::Text(40), Look, "Ask";
    AskGround "ask.labelGround" Kind::Colour, Look, "";
    AskText "ask.labelText" Kind::Colour, Look, "";
    ShowBreaks "session.showBreaks" Kind::Switch, Look, false;
    BreakLine "session.breakLine" Kind::Colour, Look, "";
    BreakWidth "session.breakWidth" Kind::Number(0.1, 4.0), Look, 1.0;
    BreakStyle "session.breakStyle" Kind::Choice(&BREAK_STYLES), Look, "dashed";
    ShowSessions "session.highlight" Kind::Switch, Look, false;
    CrosshairVerticalLine "crosshair.vertical" Kind::Colour, General, "";
    CrosshairHorizontalLine "crosshair.horizontal" Kind::Colour, General, "";
    Pointer "crosshair.pointer" Kind::Colour, General, "";
    TimeLabelGround "crosshair.timeGround" Kind::Colour, General, "";
    TimeLabelText "crosshair.timeText" Kind::Colour, General, "";
    TimeLabelSize "crosshair.timeSize" Kind::Integer(8, 24), General, 11;
    TimeLabelBottom "crosshair.timeBottom" Kind::Integer(0, 40), General, 4;
    ExtendTime "time.extend" Kind::Switch, General, true;
    CrosshairWidth "crosshair.width" Kind::Number(0.5, 4.0), General, 0.5;
    CrosshairStyle "crosshair.style" Kind::Choice(&LINE_STYLES), General, "solid";
    PointerSize "crosshair.pointerSize" Kind::Integer(4, 40), General, 12;
    PriceTagSize "crosshair.priceSize" Kind::Integer(8, 24), General, 11;
    ToolbarShown "drawing.toolbarShown" Kind::Switch, General, Value::Null;
    ToolbarDocked "drawing.toolbarStick" Kind::Switch, General, true;
    ToolbarEdge "drawing.toolbarDock" Kind::Choice(&EDGES), General, "left";
    ToolbarGrouped "drawing.toolbarGrouped" Kind::Switch, General, true;
    ToolbarDirection "drawing.toolbarOrientation" Kind::Choice(&DIRECTIONS), General, "horizontal";
    BubbleShow "bubble.show" Kind::Switch, Look, false;
    BubblePivot "bubble.pivotLength" Kind::Integer(1, 25), Look, 3;
    BubbleSources "bubble.sourceLimit" Kind::Integer(1, 100), Look, 15;
    BubbleKeep "bubble.keepHistory" Kind::Switch, Look, true;
    BubbleDedupe "bubble.dedupePerBar" Kind::Switch, Look, true;
    BubbleHistory "bubble.historyBars" Kind::Integer(120, 2000), Look, 550;
    BubbleConfirmed "bubble.confirmedOnly" Kind::Switch, Look, false;
    BubbleSensitivity "bubble.sensitivity" Kind::Number(0.1, 5.0), Look, 1.0;
    BubbleScale "bubble.pixelScale" Kind::Number(0.25, 4.0), Look, 1.0;
    BubbleOpacity "bubble.opacity" Kind::Integer(5, 100), Look, 70;
    BubbleMost "bubble.maxBubbles" Kind::Integer(1, 1000), Look, 70;
    BubbleVolume "bubble.showVolume" Kind::Switch, Look, true;
    BubbleUp "bubble.upColor" Kind::Colour, Look, "#089981";
    BubbleDown "bubble.downColor" Kind::Colour, Look, "#f23645";
    BubbleTextSize "bubble.textSize" Kind::Integer(8, 24), Look, 10;
    BubbleTextColor "bubble.textColor" Kind::Colour, Look, "#089981";
    BubbleDownTextColor "bubble.downTextColor" Kind::Colour, Look, "#f23645";
    FootprintShow "footprint.show" Kind::Switch, Look, false;
    FootprintBuy "footprint.buyColor" Kind::Colour, Look, "#089981";
    FootprintSell "footprint.sellColor" Kind::Colour, Look, "#f23645";
    FootprintPoc "footprint.pocColor" Kind::Colour, Look, "#f5c542";
    HeatmapShow "heatmap.show" Kind::Switch, Look, false;
    HeatmapPalette "heatmap.palette" Kind::Choice(&HEATMAP_PALETTES), Look, "bookmap";
    HeatmapContrast "heatmap.contrast" Kind::Number(0.3, 3.0), Look, 1.2;
    HeatmapThreshold "heatmap.threshold" Kind::Integer(0, 80), Look, 10;
    HeatmapExtend "heatmap.extendRight" Kind::Switch, Look, true;
    HeatmapDom "heatmap.showDom" Kind::Switch, Look, true;
    HeatmapOpacity "heatmap.opacity" Kind::Integer(15, 100), Look, 85;
    ShowNews "news.show" Kind::Switch, GeneralSymbol, false;
    NewsShowLines "news.showLines" Kind::Switch, GeneralSymbol, false;
    NewsHigh "news.showHigh" Kind::Switch, GeneralSymbol, true;
    NewsMedium "news.showMedium" Kind::Switch, GeneralSymbol, false;
    NewsLow "news.showLow" Kind::Switch, GeneralSymbol, false;
    NewsMarkers "news.showMarkers" Kind::Switch, GeneralSymbol, true;
    NewsPast "news.showPast" Kind::Switch, GeneralSymbol, true;
    NewsFuture "news.showFuture" Kind::Switch, GeneralSymbol, true;
    NewsHighColor "news.lineColor" Kind::Colour, GeneralSymbol, "#ef4444";
    NewsMediumColor "news.mediumColor" Kind::Colour, GeneralSymbol, "#f59e0b";
    NewsLowColor "news.lowColor" Kind::Colour, GeneralSymbol, "#6b7280";
    NewsLineStyle "news.lineStyle" Kind::Choice(&LINE_STYLES), GeneralSymbol, "dashed";
    NewsLineWidth "news.lineWidth" Kind::Number(0.1, 10.0), GeneralSymbol, 1.0;
    NewsLineOpacity "news.lineOpacity" Kind::Integer(10, 100), GeneralSymbol, 50;
    ShowTradeLevels "trade.showLevels" Kind::Switch, Look, false;
    TradeLevelWidth "trade.lineWidth" Kind::Number(0.5, 4.0), General, 0.5;
    TradeLevelStyle "trade.lineStyle" Kind::Choice(&LINE_STYLES), General, "dotted";
    HistoryBuy "trade.historyBuyColor" Kind::Colour, Look, "";
    HistorySell "trade.historySellColor" Kind::Colour, Look, "";
}

impl Key {
    /// This value fits the setting: the right kind, in its range.
    pub fn accepts(self, value: &Value) -> bool {
        match self.kind() {
            Kind::Colour => value
                .as_str()
                .is_some_and(|text| text.is_empty() || parse_colour(text).is_some()),
            Kind::Switch => value.is_boolean(),
            Kind::Integer(low, high) => value
                .as_i64()
                .is_some_and(|number| (low..=high).contains(&number)),
            Kind::Number(low, high) => value
                .as_f64()
                .is_some_and(|number| (low..=high).contains(&number)),
            Kind::Choice(words) => value.as_str().is_some_and(|word| words.contains(&word)),
            Kind::Text(most) => value.as_str().is_some_and(|text| {
                text.chars().count() <= most && !text.chars().any(char::is_control)
            }),
        }
    }
}

/// `#rrggbb` as a number.
pub fn parse_colour(text: &str) -> Option<u32> {
    let digits = text.strip_prefix('#')?;
    let plain = digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_hexdigit());
    plain.then(|| u32::from_str_radix(digits, 16).ok())?
}

/// A colour as `#rrggbb`.
pub fn colour_text(colour: u32) -> String {
    format!("#{:06x}", colour & 0xff_ffff)
}

/// Strips an ephemeral `conn-<id>:` prefix so per-symbol and per-timeframe chart settings
/// survive connector restarts, reinstalls, and Admin updates.
pub fn canonical_symbol(symbol: &str) -> &str {
    zt_core::market::connector_ids::connector_symbol(symbol)
        .map(|(_, code)| code)
        .unwrap_or(symbol)
}

/// One layer.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Scope {
    /// Every chart.
    General,
    /// Every chart of this symbol.
    Symbol(String),
    /// This symbol at this timeframe only.
    Pair(String, &'static str),
}

impl Scope {
    /// Canonical symbol scope, stripping any ephemeral `conn-<id>:` prefix.
    pub fn symbol(symbol: &str) -> Self {
        Self::Symbol(canonical_symbol(symbol).to_string())
    }

    /// Canonical symbol+timeframe scope, stripping any ephemeral `conn-<id>:` prefix.
    pub fn pair(symbol: &str, timeframe: &'static str) -> Self {
        Self::Pair(canonical_symbol(symbol).to_string(), timeframe)
    }

    /// The canonical layers a chart writes and reads, strongest first.
    pub fn chain(symbol: &str, timeframe: Timeframe) -> [Self; 3] {
        let key = canonical_symbol(symbol);
        [
            Self::Pair(key.to_string(), timeframe.as_str()),
            Self::Symbol(key.to_string()),
            Self::General,
        ]
    }

    /// The layers a chart reads, strongest first, with backward-compatible fallback to any
    /// legacy `conn-<id>:<symbol>` entry for the currently active connector symbol.
    pub fn chain_for(symbol: &str, timeframe: Timeframe) -> Vec<Self> {
        let canonical = canonical_symbol(symbol);
        let tf = timeframe.as_str();
        let mut layers = Vec::with_capacity(5);
        layers.push(Self::Pair(canonical.to_string(), tf));
        if canonical != symbol {
            layers.push(Self::Pair(symbol.to_string(), tf));
        }
        layers.push(Self::Symbol(canonical.to_string()));
        if canonical != symbol {
            layers.push(Self::Symbol(symbol.to_string()));
        }
        layers.push(Self::General);
        layers
    }

    fn path(&self) -> Vec<&str> {
        match self {
            Self::General => vec!["general"],
            Self::Symbol(symbol) => vec!["symbols", symbol],
            Self::Pair(symbol, timeframe) => vec!["pairs", symbol, timeframe],
        }
    }
}

/// The whole document. Fields and layers this version does not know stay in it untouched.
#[derive(Clone, Debug, PartialEq)]
pub struct ChartSettings {
    document: Map<String, Value>,
}

impl Default for ChartSettings {
    fn default() -> Self {
        let Value::Object(document) = json!({
            "version": 1, "general": {}, "symbols": {}, "timeframes": {}, "pairs": {}
        }) else {
            unreachable!()
        };
        Self { document }
    }
}

impl ChartSettings {
    /// Settings from a saved document; `None` unless it is version 1.
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        Self::from_value(serde_json::from_slice(bytes).ok()?)
    }

    /// Core's answer: `{"revision": n, "document": {...}}`.
    pub fn decode_answer(bytes: &[u8]) -> Option<Self> {
        let mut answer: Value = serde_json::from_slice(bytes).ok()?;
        Self::from_value(answer.get_mut("document")?.take())
    }

    fn from_value(value: Value) -> Option<Self> {
        match value {
            Value::Object(document) if document.get("version") == Some(&json!(1)) => {
                Some(Self { document })
            }
            _ => None,
        }
    }

    /// The document, to save or send.
    pub fn encode(&self) -> Vec<u8> {
        serde_json::to_vec(&self.document).unwrap_or_default()
    }

    /// What this layer itself says, if anything. A broken value counts as absent.
    pub fn own(&self, scope: &Scope, key: Key) -> Option<&Value> {
        let path = scope.path();
        let mut layer = self.document.get(path[0])?;
        for name in &path[1..] {
            layer = layer.get(name)?;
        }
        layer
            .get(key.as_str())
            .filter(|value| key.reach().allows(scope) && key.accepts(value))
    }

    /// The value a chart uses and the layer it comes from; `None` is the app's default.
    pub fn resolve<'a>(&self, chain: &'a [Scope], key: Key) -> (Value, Option<&'a Scope>) {
        chain
            .iter()
            .find_map(|scope| Some((self.own(scope, key)?.clone(), Some(scope))))
            .unwrap_or_else(|| (key.default_value(), None))
    }

    /// Writes or, with `None`, clears one field. Refuses what the field does not allow.
    pub fn set(&mut self, scope: &Scope, key: Key, value: Option<Value>) -> Option<Change> {
        if !key.reach().allows(scope) || value.as_ref().is_some_and(|value| !key.accepts(value)) {
            return None;
        }
        write(&mut self.document, &scope.path(), key, value.as_ref());
        Some(Change {
            scope: scope.clone(),
            key,
            value,
        })
    }

    /// Applies an edit that was made elsewhere, without checking it again.
    pub fn apply(&mut self, change: &Change) {
        let path = change.scope.path();
        write(&mut self.document, &path, change.key, change.value.as_ref());
    }

    /// Whether this layer says anything this version knows.
    pub fn has_own(&self, scope: &Scope) -> bool {
        KEYS.iter().any(|key| self.own(scope, *key).is_some())
    }

    /// Every layer `other` has: general, each symbol and each symbol and interval.
    fn scopes(&self) -> Vec<Scope> {
        let mut all = vec![Scope::General];
        let layer = |name: &str| self.document.get(name).and_then(Value::as_object);
        if let Some(symbols) = layer("symbols") {
            all.extend(symbols.keys().map(|symbol| Scope::Symbol(symbol.clone())));
        }
        if let Some(pairs) = layer("pairs") {
            for (symbol, frames) in pairs {
                let frames = frames.as_object().into_iter().flat_map(|one| one.keys());
                for frame in frames.filter_map(|one| Timeframe::parse(one)) {
                    all.push(Scope::Pair(symbol.clone(), frame.as_str()));
                }
            }
        }
        all
    }

    /// Takes what `other` says where these settings say nothing: a guest's choices join an
    /// account without changing any it made itself. Answers the changes, to send.
    pub fn fill_from(&mut self, other: &ChartSettings) -> Vec<Change> {
        let mut changes = Vec::new();
        for scope in other.scopes() {
            for key in KEYS {
                let Some(value) = other.own(&scope, *key) else {
                    continue;
                };
                if self.own(&scope, *key).is_none() {
                    changes.extend(self.set(&scope, *key, Some(value.clone())));
                }
            }
        }
        changes
    }
}

/// Descends to the layer, writes, and drops layers that became empty.
fn write(level: &mut Map<String, Value>, path: &[&str], key: Key, value: Option<&Value>) {
    let Some((name, rest)) = path.split_first() else {
        match value {
            Some(value) => level.insert(key.as_str().to_string(), value.clone()),
            None => level.remove(key.as_str()),
        };
        return;
    };
    let next = level.entry(*name).or_insert_with(|| json!({}));
    if !next.is_object() {
        *next = json!({});
    }
    if let Value::Object(next) = next {
        write(next, rest, key, value);
        let top = ["general", "symbols", "timeframes", "pairs"].contains(name);
        if next.is_empty() && !top {
            level.remove(*name);
        }
    }
}

/// One edit, as Core takes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    /// Layer the edit is in.
    pub scope: Scope,
    /// The setting edited.
    pub key: Key,
    /// `None` makes the field inherit again.
    pub value: Option<Value>,
}

impl Change {
    fn to_json(&self) -> Value {
        let mut change = json!({ "key": self.key.as_str(), "value": self.value });
        let (scope, symbol, timeframe) = match &self.scope {
            Scope::General => ("general", None, None),
            Scope::Symbol(symbol) => ("symbol", Some(symbol), None),
            Scope::Pair(symbol, timeframe) => ("pair", Some(symbol), Some(timeframe)),
        };
        change["scope"] = json!(scope);
        if let Some(symbol) = symbol {
            change["symbol"] = json!(symbol);
        }
        if let Some(timeframe) = timeframe {
            change["timeframe"] = json!(timeframe);
        }
        change
    }
}

/// Edits that Core has not confirmed yet. Only the newest value of a field is kept.
#[derive(Clone, Debug, Default)]
pub struct Pending(BTreeMap<(Scope, Key), Change>);

impl Pending {
    /// Adds an edit, replacing an older one of the same field.
    pub fn add(&mut self, change: Change) {
        self.0.insert((change.scope.clone(), change.key), change);
    }

    /// Puts edits that were not saved back, except where a newer one is waiting.
    pub fn put_back(&mut self, unsaved: Pending) {
        for (at, change) in unsaved.0 {
            self.0.entry(at).or_insert(change);
        }
    }

    /// No edit is waiting.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Body of the request that saves these edits.
    pub fn body(&self) -> Vec<u8> {
        let changes: Vec<Value> = self.0.values().map(Change::to_json).collect();
        serde_json::to_vec(&json!({ "changes": changes })).unwrap_or_default()
    }

    /// Applies every waiting edit to these settings.
    pub fn apply_to(&self, settings: &mut ChartSettings) {
        self.0.values().for_each(|change| settings.apply(change));
    }

    /// Edits waiting.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// One set per change, to find which one an older Core refuses.
    pub fn split(self) -> Vec<Pending> {
        let one = |(at, change)| Pending(BTreeMap::from([(at, change)]));
        self.0.into_iter().map(one).collect()
    }

    /// The general-layer values of these changes, for keeping on a device.
    pub fn encode_general(&self) -> Vec<u8> {
        let values: serde_json::Map<String, Value> = self
            .0
            .values()
            .filter(|change| change.scope == Scope::General)
            .filter_map(|change| Some((change.key.as_str().to_string(), change.value.clone()?)))
            .collect();
        serde_json::to_vec(&values).unwrap_or_default()
    }

    /// What `encode_general` kept; unknown or broken fields are left out.
    pub fn decode_general(bytes: &[u8]) -> Pending {
        let mut found = Pending::default();
        let values: serde_json::Map<String, Value> =
            serde_json::from_slice(bytes).unwrap_or_default();
        for (name, value) in values {
            let key = KEYS.iter().find(|key| key.as_str() == name);
            if let Some(&key) = key.filter(|key| key.accepts(&value)) {
                let scope = Scope::General;
                found.add(Change {
                    scope,
                    key,
                    value: Some(value),
                });
            }
        }
        found
    }
}

/// How a line is drawn. A missing colour is the theme's.
#[derive(Clone, Debug, PartialEq)]
pub struct LineLook {
    /// Drawn at all.
    pub shown: bool,
    /// Colour; `None` is the theme's.
    pub colour: Option<u32>,
    /// Width in pixels.
    pub width: f64,
    /// Dash pattern.
    pub dashes: Dashes,
}

/// A dash pattern of a line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dashes {
    /// A continuous line.
    #[default]
    Solid,
    /// Dashes.
    Dashed,
    /// Dots.
    Dotted,
    /// Dashes and dots.
    DashDot,
}

impl Dashes {
    fn parse(word: &str) -> Self {
        match word {
            "dashed" => Self::Dashed,
            "dotted" => Self::Dotted,
            "dash-dot" => Self::DashDot,
            _ => Self::Solid,
        }
    }

    /// Drawn, left out and so on, in pixels; empty without a gap.
    pub fn pattern(self, width: f64) -> Vec<f64> {
        match self {
            Self::Solid => Vec::new(),
            Self::Dashed => vec![5.0, 5.0],
            Self::Dotted => vec![width.max(1.0), width.max(1.0) * 2.0],
            Self::DashDot => vec![6.0, 4.0, 1.5, 4.0],
        }
    }
}

/// The line of the bid or the ask, with its label on the price axis.
#[derive(Clone, Debug, PartialEq)]
pub struct QuoteLook {
    /// The line.
    pub line: LineLook,
    /// Its label on the price axis is shown.
    pub label: bool,
    /// Text of the label.
    pub title: String,
    /// Background of the label; `None` is the theme's.
    pub ground: Option<u32>,
    /// Text colour of the label; `None` is the theme's.
    pub text: Option<u32>,
}

/// A side of the chart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// Left.
    Left,
    /// Right.
    Right,
    /// Top.
    Top,
    /// Bottom.
    Bottom,
}

/// The label of the last price, with the time left until the candle closes.
#[derive(Clone, Debug, PartialEq)]
pub struct PriceLabelLook {
    /// Background; `None` is the theme's.
    pub ground: Option<u32>,
    /// Text colour; `None` is the theme's.
    pub text: Option<u32>,
    /// Font size in pixels.
    pub size: f64,
    /// The time left until the candle closes is shown.
    pub countdown: bool,
    /// Text colour of the countdown; `None` is the theme's.
    pub countdown_text: Option<u32>,
    /// Font size of the countdown in pixels.
    pub countdown_size: f64,
    /// Space above the countdown, in pixels.
    pub countdown_top: f64,
    /// Where the countdown sits beside the price.
    pub countdown_place: Side,
    /// The place was chosen in the settings, not left at its default: a phone then keeps it
    /// instead of putting the countdown under the price.
    pub countdown_place_chosen: bool,
    /// Least width of the label in pixels, 64 to 240.
    pub width: f64,
    /// Margin of the label in pixels.
    pub margin: f64,
    /// Gap between the parts of the label, in pixels.
    pub gap: f64,
    /// Left, right, above and below.
    pub padding: [f64; 3],
}

/// Everything the chart needs to draw, worked out once per change. A missing colour is the
/// theme's.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// Up, down.
    pub body: [Option<u32>; 2],
    /// Candle border colours: up, down.
    pub border: [Option<u32>; 2],
    /// Candle wick colours: up, down.
    pub wick: [Option<u32>; 2],
    /// Candle bodies are drawn.
    pub show_body: bool,
    /// Candle borders are drawn.
    pub show_border: bool,
    /// Candle wicks are drawn.
    pub show_wick: bool,
    /// Background of the chart; `None` is the theme's.
    pub background: Option<u32>,
    /// The grid is drawn.
    pub show_grid: bool,
    /// Colour of the grid; `None` is the theme's.
    pub grid: Option<u32>,
    /// Colour of the text on the axes; `None` is the theme's.
    pub scale_text: Option<u32>,
    /// Volume bars under the candles.
    pub show_volume: bool,
    /// The symbol's name large behind the candles.
    pub watermark: bool,
    /// Show indicator labels (Pine `zt.position` stats & `label.new`) only when hovered.
    pub indicator_labels_on_hover: bool,
    /// The text in the top left corner.
    pub show_name: bool,
    /// Open, high, low and close of the candle under the pointer, in the corner.
    pub show_ohlc: bool,
    /// Bid and ask, in the corner.
    pub show_quote: bool,
    /// The line of a line chart.
    pub chart_line: Option<u32>,
    /// Width of the line of a line chart, in pixels.
    pub chart_line_width: f64,
    /// Line at the last price.
    pub price_line: LineLook,
    /// Label of the last price on the price axis.
    pub price_label: PriceLabelLook,
    /// Line and label of the bid.
    pub bid: QuoteLook,
    /// Line and label of the ask.
    pub ask: QuoteLook,
    /// Lines where trading sessions break.
    pub breaks: LineLook,
    /// Trading sessions are shaded.
    pub sessions: bool,
    /// The upright and the level line.
    pub crosshair: [LineLook; 2],
    /// Font size of the price under the pointer, in pixels.
    pub price_tag_size: f64,
    /// Colour of the cross that stands in for the pointer; `None` is the theme's.
    pub pointer: Option<u32>,
    /// How wide and high the cross in the place of the mouse pointer is.
    pub pointer_size: f64,
    /// Background of the time under the pointer; `None` is the theme's.
    pub time_label_ground: Option<u32>,
    /// Text colour of the time under the pointer; `None` is the theme's.
    pub time_label_text: Option<u32>,
    /// Font size of the time under the pointer, in pixels.
    pub time_label_size: f64,
    /// Space under the time label, in pixels.
    pub time_label_bottom: f64,
    /// Times to the right of the newest candle.
    pub extend_time: bool,
    /// `None` follows the symbol.
    pub decimals: Option<usize>,
    /// Added to prices on screen only, never to the data.
    pub price_offset: f64,
    /// Where the drawing toolbar is.
    pub toolbar: ToolbarLook,
    /// How the bubble chart looks.
    pub bubble: BubbleLook,
    /// Colours and visibility of the footprint overlay.
    pub footprint: FootprintLook,
    /// Bookmap-style live Liquidity Heatmap overlay.
    pub heatmap: HeatmapLook,
    /// How economic news shows on the chart.
    pub news: NewsLook,
    /// How trade levels show on the chart.
    pub trade_levels: TradeLevelsLook,
}

/// Trade level lines on the chart: visibility cascades Symbol → Timeframe (off by default,
/// auto-enabled per symbol when trading); line width/style live in General (0.5px dotted default).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TradeLevelsLook {
    /// Trade levels are drawn.
    pub show: bool,
    /// Width of the lines in pixels.
    pub width: f64,
    /// Dash pattern of the lines.
    pub dashes: Dashes,
    /// The buy and sell arrows of past trades shown on the chart; `None` follows the theme.
    pub history: [Option<u32>; 2],
}

/// Economic news overlay on the chart (General + Symbol layers only, off by default).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NewsLook {
    /// News is shown.
    pub show: bool,
    /// A line marks the time of each news item.
    pub show_lines: bool,
    /// High impact news is shown.
    pub high: bool,
    /// Medium impact news is shown.
    pub medium: bool,
    /// Low impact news is shown.
    pub low: bool,
    /// The small marks over the axis of the times.
    pub markers: bool,
    /// News already out is shown.
    pub past: bool,
    /// News still to come is shown.
    pub future: bool,
    /// High, medium, low.
    pub colours: [Option<u32>; 3],
    /// Dash pattern of the news lines.
    pub dashes: Dashes,
    /// Width of the news lines in pixels.
    pub width: f64,
    /// 0.1 to 1.
    pub opacity: f64,
}

/// How the bubble chart finds and draws its bubbles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BubbleLook {
    /// Overlay volume bubbles on any chart type.
    pub show: bool,
    /// How bubbles are found.
    pub rules: Rules,
    /// Candles searched for bubbles, 120 to 2000.
    pub history: usize,
    /// Only bubbles on closed candles.
    pub confirmed_only: bool,
    /// Weight of a bubble's volume in its size, 0.1 to 5.
    pub sensitivity: f64,
    /// Size of the bubbles, 0.25 to 4 times the usual.
    pub scale: f64,
    /// Opacity of the bubbles, 0 to 1.
    pub opacity: f64,
    /// Most bubbles drawn at once.
    pub most: usize,
    /// Each bubble shows its volume.
    pub volume: bool,
    /// Colour of up bubbles; `None` is the theme's.
    pub up_color: Option<u32>,
    /// Colour of down bubbles; `None` is the theme's.
    pub down_color: Option<u32>,
    /// Font size of the bubble text in pixels.
    pub text_size: f64,
    /// Text colour of up bubbles; `None` is the theme's.
    pub text_color: Option<u32>,
    /// Text colour of down bubbles; `None` is the theme's.
    pub down_text_color: Option<u32>,
}

/// Custom colours and visibility for the Footprint overlay (buy, sell, POC).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FootprintLook {
    /// Overlay footprint bars / window view on any chart type.
    pub show: bool,
    /// Colour of bought volume; `None` is the theme's.
    pub buy_color: Option<u32>,
    /// Colour of sold volume; `None` is the theme's.
    pub sell_color: Option<u32>,
    /// Colour of the point of control; `None` is the theme's.
    pub poc_color: Option<u32>,
}

/// Colour theme for the Liquidity Heatmap.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HeatmapPalette {
    /// Classic Bookmap navy -> steel blue -> gold -> orange-red walls.
    #[default]
    Bookmap,
    /// Indigo -> cyan -> bright yellow thermal gradient.
    Thermal,
    /// Deep slate -> sky blue -> crisp white ice gradient.
    Ice,
}

impl HeatmapPalette {
    /// Parses a saved palette name.
    pub fn parse(word: &str) -> Self {
        match word {
            "thermal" => Self::Thermal,
            "ice" => Self::Ice,
            _ => Self::Bookmap,
        }
    }
}

/// Bookmap-style live Liquidity Heatmap settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeatmapLook {
    /// Show the live Liquidity Heatmap overlay on any chart type.
    pub show: bool,
    /// Colour theme.
    pub palette: HeatmapPalette,
    /// Contrast / gamma boost (0.3 to 3.0) so resting liquidity walls stand out.
    pub contrast: f64,
    /// Minimum normalized liquidity threshold (0.0 to 0.8) to filter out background noise.
    pub threshold: f64,
    /// Project live resting order-book levels horizontally right of the latest candle.
    pub extend_right: bool,
    /// Show live Bid/Ask DOM depth histogram along the right edge of the plot.
    pub show_dom: bool,
    /// Overall heatmap opacity (0.15 to 1.0).
    pub opacity: f64,
}

/// Where the drawing toolbar is: on an edge of the charts, or floating where it was moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolbarLook {
    /// Whether the bar is on screen; `None` until chosen: off on a phone, else on.
    pub shown: Option<bool>,
    /// Docked to an edge of the charts; otherwise floating.
    pub docked: bool,
    /// The edge it is docked to.
    pub edge: Side,
    /// Each group of tools behind one button, when docked.
    pub grouped: bool,
    /// Floating up and down instead of across.
    pub upright: bool,
}

impl ToolbarLook {
    /// Up and down when docked to a side, else as chosen for floating.
    pub fn vertical(&self) -> bool {
        match self.docked {
            true => matches!(self.edge, Side::Left | Side::Right),
            false => self.upright,
        }
    }
}

impl Look {
    /// Whether a chart of this symbol at this timeframe shows the news, as `new(..).news.show`
    /// says, without working out the rest of the look: asked on every price tick.
    pub fn news_shown(settings: &ChartSettings, symbol: &str, timeframe: Timeframe) -> bool {
        let chain = Scope::chain_for(symbol, timeframe);
        let value = settings.resolve(&chain, Key::ShowNews).0;
        value.as_bool().unwrap_or(true)
    }

    /// The look of a chart of this symbol at this timeframe.
    pub fn new(settings: &ChartSettings, symbol: &str, timeframe: Timeframe) -> Self {
        let chain = Scope::chain_for(symbol, timeframe);
        let value = |key| settings.resolve(&chain, key).0;
        let colour = |key| value(key).as_str().and_then(parse_colour);
        let on = |key| value(key).as_bool().unwrap_or(true);
        let number = |key| value(key).as_f64().unwrap_or_default();
        let word = |key| value(key).as_str().unwrap_or_default().to_string();
        let line = |shown, paint, width, style| LineLook {
            shown: on(shown),
            colour: colour(paint),
            width: number(width),
            dashes: Dashes::parse(&word(style)),
        };
        let size = number(Key::PriceTextSize);
        Self {
            body: [colour(Key::UpBody), colour(Key::DownBody)],
            border: [colour(Key::UpBorder), colour(Key::DownBorder)],
            wick: [colour(Key::UpWick), colour(Key::DownWick)],
            show_body: on(Key::ShowBody),
            show_border: on(Key::ShowBorder),
            show_wick: on(Key::ShowWick),
            background: colour(Key::Background),
            show_grid: on(Key::ShowGrid),
            grid: colour(Key::Grid),
            scale_text: colour(Key::ScaleText),
            show_volume: on(Key::ShowVolume),
            watermark: on(Key::ShowWatermark),
            indicator_labels_on_hover: on(Key::IndicatorLabelsOnHover),
            show_name: on(Key::ShowName),
            show_ohlc: on(Key::ShowOhlc),
            show_quote: on(Key::ShowQuote),
            chart_line: colour(Key::ChartLine),
            chart_line_width: number(Key::ChartLineWidth),
            price_line: line(
                Key::ShowPriceLine,
                Key::PriceLine,
                Key::PriceLineWidth,
                Key::PriceLineStyle,
            ),
            price_label: PriceLabelLook {
                ground: colour(Key::PriceLabelGround),
                text: colour(Key::PriceLabelText),
                size,
                countdown: on(Key::ShowCountdown),
                countdown_text: colour(Key::CountdownText),
                countdown_size: value(Key::CountdownTextSize)
                    .as_f64()
                    .unwrap_or((size - 1.0).max(8.0)),
                countdown_top: number(Key::CountdownTop),
                countdown_place: match word(Key::CountdownPlace).as_str() {
                    "right" => Side::Right,
                    "top" => Side::Top,
                    "bottom" => Side::Bottom,
                    _ => Side::Left,
                },
                countdown_place_chosen: settings.resolve(&chain, Key::CountdownPlace).1.is_some(),
                width: number(Key::PriceLabelWidth),
                margin: number(Key::PriceLabelMargin),
                gap: number(Key::PriceLabelGap),
                padding: [
                    number(Key::PriceLabelLeft),
                    number(Key::PriceLabelRight),
                    number(Key::PriceLabelHeight),
                ],
            },
            bid: QuoteLook {
                line: line(Key::ShowBid, Key::BidLine, Key::BidWidth, Key::BidStyle),
                label: on(Key::ShowBidLabel),
                title: word(Key::BidTitle),
                ground: colour(Key::BidGround),
                text: colour(Key::BidText),
            },
            ask: QuoteLook {
                line: line(Key::ShowAsk, Key::AskLine, Key::AskWidth, Key::AskStyle),
                label: on(Key::ShowAskLabel),
                title: word(Key::AskTitle),
                ground: colour(Key::AskGround),
                text: colour(Key::AskText),
            },
            breaks: line(
                Key::ShowBreaks,
                Key::BreakLine,
                Key::BreakWidth,
                Key::BreakStyle,
            ),
            sessions: on(Key::ShowSessions),
            crosshair: [
                (Key::CrosshairVertical, Key::CrosshairVerticalLine),
                (Key::CrosshairHorizontal, Key::CrosshairHorizontalLine),
            ]
            .map(|(shown, own)| LineLook {
                colour: colour(own).or(colour(Key::CrosshairLine)),
                ..line(shown, own, Key::CrosshairWidth, Key::CrosshairStyle)
            }),
            price_tag_size: number(Key::PriceTagSize),
            pointer: colour(Key::Pointer),
            pointer_size: number(Key::PointerSize),
            time_label_ground: colour(Key::TimeLabelGround),
            time_label_text: colour(Key::TimeLabelText),
            time_label_size: number(Key::TimeLabelSize),
            time_label_bottom: number(Key::TimeLabelBottom),
            extend_time: on(Key::ExtendTime),
            decimals: value(Key::Decimals).as_u64().map(|count| count as usize),
            price_offset: value(Key::PriceOffset).as_f64().unwrap_or(0.0),
            toolbar: ToolbarLook {
                shown: value(Key::ToolbarShown).as_bool(),
                docked: on(Key::ToolbarDocked),
                edge: match word(Key::ToolbarEdge).as_str() {
                    "left" => Side::Left,
                    "top" => Side::Top,
                    "right" => Side::Right,
                    _ => Side::Bottom,
                },
                grouped: on(Key::ToolbarGrouped),
                upright: word(Key::ToolbarDirection) == "vertical",
            },
            bubble: BubbleLook {
                show: on(Key::BubbleShow),
                rules: Rules {
                    pivot_length: number(Key::BubblePivot) as usize,
                    source_limit: number(Key::BubbleSources) as usize,
                    keep_history: on(Key::BubbleKeep),
                    dedupe: on(Key::BubbleDedupe),
                },
                history: number(Key::BubbleHistory) as usize,
                confirmed_only: on(Key::BubbleConfirmed),
                sensitivity: number(Key::BubbleSensitivity),
                scale: number(Key::BubbleScale),
                opacity: number(Key::BubbleOpacity) / 100.0,
                most: number(Key::BubbleMost) as usize,
                volume: on(Key::BubbleVolume),
                up_color: colour(Key::BubbleUp),
                down_color: colour(Key::BubbleDown),
                text_size: number(Key::BubbleTextSize).clamp(8.0, 24.0),
                text_color: colour(Key::BubbleTextColor),
                down_text_color: colour(Key::BubbleDownTextColor),
            },
            footprint: FootprintLook {
                show: on(Key::FootprintShow),
                buy_color: colour(Key::FootprintBuy),
                sell_color: colour(Key::FootprintSell),
                poc_color: colour(Key::FootprintPoc),
            },
            heatmap: HeatmapLook {
                show: on(Key::HeatmapShow),
                palette: HeatmapPalette::parse(&word(Key::HeatmapPalette)),
                contrast: number(Key::HeatmapContrast).clamp(0.3, 3.0),
                threshold: (number(Key::HeatmapThreshold) / 100.0).clamp(0.0, 0.8),
                extend_right: on(Key::HeatmapExtend),
                show_dom: on(Key::HeatmapDom),
                opacity: (number(Key::HeatmapOpacity) / 100.0).clamp(0.15, 1.0),
            },
            news: NewsLook {
                show: on(Key::ShowNews),
                show_lines: on(Key::NewsShowLines),
                high: on(Key::NewsHigh),
                medium: on(Key::NewsMedium),
                low: on(Key::NewsLow),
                markers: on(Key::NewsMarkers),
                past: on(Key::NewsPast),
                future: on(Key::NewsFuture),
                colours: [
                    colour(Key::NewsHighColor),
                    colour(Key::NewsMediumColor),
                    colour(Key::NewsLowColor),
                ],
                dashes: Dashes::parse(&word(Key::NewsLineStyle)),
                width: number(Key::NewsLineWidth).clamp(0.1, 10.0),
                opacity: (number(Key::NewsLineOpacity) / 100.0).clamp(0.1, 1.0),
            },
            trade_levels: TradeLevelsLook {
                show: on(Key::ShowTradeLevels),
                width: number(Key::TradeLevelWidth).clamp(0.5, 4.0),
                dashes: Dashes::parse(&word(Key::TradeLevelStyle)),
                history: [colour(Key::HistoryBuy), colour(Key::HistorySell)],
            },
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const GOLD: &str = "XAUUSD";

    fn m5() -> Timeframe {
        Timeframe::parse("5m").unwrap()
    }

    /// Strongest first, like the chain a chart reads.
    fn layers() -> [Scope; 3] {
        Scope::chain(GOLD, m5())
    }

    #[test]
    fn the_same_table_as_core() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../services/core/src/zonetrading_core/documents/chart_settings_fields.json"
        );
        let schema: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let fields = schema["fields"].as_array().unwrap();
        assert_eq!(fields.len(), KEYS.len());
        for (field, key) in fields.iter().zip(KEYS) {
            assert_eq!(field["key"], key.as_str());
            let kind = match field["type"].as_str().unwrap() {
                "color" => Kind::Colour,
                "switch" => Kind::Switch,
                "integer" => Kind::Integer(
                    field["min"].as_i64().unwrap(),
                    field["max"].as_i64().unwrap(),
                ),
                "choice" => {
                    let words = field["options"].as_array().unwrap().iter();
                    let words: Vec<&str> = words.map(|word| word.as_str().unwrap()).collect();
                    let Kind::Choice(known) = key.kind() else {
                        panic!("{key:?}");
                    };
                    assert_eq!(words, known, "{key:?}");
                    key.kind()
                }
                "text" => Kind::Text(field["max"].as_u64().unwrap() as usize),
                _ => Kind::Number(
                    field["min"].as_f64().unwrap(),
                    field["max"].as_f64().unwrap(),
                ),
            };
            assert_eq!(kind, key.kind(), "{key:?}");
            let reach = match field["reach"].as_str().unwrap() {
                "look" => Reach::Look,
                "general" => Reach::General,
                "general_symbol" => Reach::GeneralSymbol,
                _ => Reach::Symbol,
            };
            assert_eq!(reach, key.reach(), "{key:?}");
            let default = key.default_value();
            assert!(default.is_null() || key.accepts(&default), "{key:?}");
        }
    }

    #[test]
    fn the_closest_layer_wins_and_clearing_falls_back() {
        let mut settings = ChartSettings::default();
        let chain = layers();
        let colours = ["#000003", "#000002", "#000001"];
        for (scope, colour) in chain.iter().zip(colours) {
            settings.set(scope, Key::UpBody, Some(json!(colour)));
        }
        for (scope, colour) in chain.iter().zip(colours) {
            let (value, from) = settings.resolve(&chain, Key::UpBody);
            assert_eq!((value, from), (json!(colour), Some(scope)));
            settings.set(scope, Key::UpBody, None);
        }
        assert_eq!(settings.resolve(&chain, Key::UpBody), (json!(""), None));
        assert_eq!(settings, ChartSettings::default());
    }

    #[test]
    fn a_layer_changes_only_its_own_charts() {
        let mut settings = ChartSettings::default();
        settings.set(
            &Scope::Pair(GOLD.into(), "5m"),
            Key::ShowGrid,
            Some(json!(true)),
        );
        let grid = |symbol, timeframe| {
            Look::new(&settings, symbol, Timeframe::parse(timeframe).unwrap()).show_grid
        };
        assert!(grid(GOLD, "5m"));
        assert!(!grid(GOLD, "1h"));
        assert!(!grid("EURUSD", "5m"));
    }

    #[test]
    fn a_field_is_refused_outside_its_layers() {
        let mut settings = ChartSettings::default();
        let [pair, symbol, general] = layers();
        for scope in [&pair, &general] {
            assert!(settings
                .set(scope, Key::PriceOffset, Some(json!(1.0)))
                .is_none());
            assert!(settings.set(scope, Key::Decimals, Some(json!(2))).is_none());
        }
        assert!(settings
            .set(&symbol, Key::CrosshairLine, Some(json!("")))
            .is_none());
        assert!(settings
            .set(&general, Key::UpBody, Some(json!("red")))
            .is_none());
        assert_eq!(settings, ChartSettings::default());
        // Also when such a value is already in a stored document.
        let stored = br##"{"version":1,"general":{"symbol.decimals":2,"later":7}}"##;
        let stored = ChartSettings::decode(stored).unwrap();
        assert_eq!(
            stored.resolve(&layers(), Key::Decimals),
            (json!(null), None)
        );
        assert!(String::from_utf8(stored.encode())
            .unwrap()
            .contains("later"));
    }

    #[test]
    fn only_the_newest_unsaved_value_is_sent() {
        let mut settings = ChartSettings::default();
        let scope = Scope::Symbol(GOLD.into());
        let mut edit = |value: f64| {
            settings
                .set(&scope, Key::PriceOffset, Some(json!(value)))
                .unwrap()
        };
        let (first, second) = (edit(1.0), edit(2.5));
        let mut sent = Pending::default();
        sent.add(first);
        let mut waiting = Pending::default();
        waiting.add(second);
        waiting.put_back(sent);
        let body: Value = serde_json::from_slice(&waiting.body()).unwrap();
        assert_eq!(
            body,
            json!({"changes": [{"scope": "symbol", "symbol": GOLD,
                "key": "symbol.priceOffset", "value": 2.5}]})
        );
    }

    #[test]
    fn news_shown_reads_as_the_whole_look_does() {
        let mut settings = ChartSettings::default();
        let m5 = Timeframe::parse("5m").unwrap();
        let same = |settings: &ChartSettings, symbol: &str| {
            let whole = Look::new(settings, symbol, m5).news.show;
            assert_eq!(Look::news_shown(settings, symbol, m5), whole);
            whole
        };
        let default = same(&settings, "XAUUSD");
        settings.set(
            &Scope::symbol("XAUUSD"),
            Key::ShowNews,
            Some(json!(!default)),
        );
        assert_eq!(same(&settings, "XAUUSD"), !default);
        assert_eq!(same(&settings, "EURUSD"), default);
    }

    #[test]
    fn connector_symbol_settings_survive_connector_id_changes() {
        let mut settings = ChartSettings::default();
        let h1 = Timeframe::parse("1h").unwrap();
        let m5 = Timeframe::parse("5m").unwrap();
        let sym_scope = Scope::symbol("conn-old111:XAUUSD");
        let pair_scope = Scope::pair("conn-old111:XAUUSD", h1.as_str());
        assert_eq!(sym_scope, Scope::Symbol("XAUUSD".into()));
        assert_eq!(pair_scope, Scope::Pair("XAUUSD".into(), "1h"));

        settings.set(&sym_scope, Key::ShowTradeLevels, Some(json!(true)));
        settings.set(&pair_scope, Key::ShowTradeLevels, Some(json!(false)));

        // After Admin update / reconnect with a brand-new connector ID, settings still apply.
        let look_h1 = Look::new(&settings, "conn-new999:XAUUSD", h1);
        let look_m5 = Look::new(&settings, "conn-new999:XAUUSD", m5);
        assert!(!look_h1.trade_levels.show);
        assert!(look_m5.trade_levels.show);
    }

    #[test]
    fn legacy_connector_pair_setting_still_applies_without_resurrecting_other_connectors() {
        let mut settings = ChartSettings::default();
        let h1 = Timeframe::parse("1h").unwrap();
        // Legacy entries stored under two different connector IDs.
        settings.set(
            &Scope::Symbol("conn-stale111:XAUUSD".into()),
            Key::Background,
            Some(json!("#111111")),
        );
        settings.set(
            &Scope::Pair("conn-active222:XAUUSD".into(), "1h"),
            Key::ShowTradeLevels,
            Some(json!(false)),
        );
        settings.set(
            &Scope::Symbol("conn-active222:XAUUSD".into()),
            Key::ShowTradeLevels,
            Some(json!(true)),
        );

        let look = Look::new(&settings, "conn-active222:XAUUSD", h1);
        assert!(!look.trade_levels.show);
        assert_eq!(look.background, None);
    }
}
