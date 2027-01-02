//! Read-only market data of the charts on screen: which symbol each one shows, its candles page
//! by page, and the live price. It reports what changed as [`MarketEvent`]s of one chart; the app
//! hands them on. Charts are known by their place, from 0.
use crate::adapters::{
    core::{Answer, CoreClient},
    local_store::LocalStore,
    market_stream::MarketStream,
    transport::{CallId, HttpFailure, MAX_ACTIVE},
};
use makepad_widgets::*;
use std::collections::VecDeque;
use zt_application::candle_page::decode as decode_candles;
use zt_application::candle_page::PAGE_LIMIT;
use zt_application::direct_feed;
use zt_application::direct_feed::Direct;
use zt_application::direct_feed::Market;
use zt_application::direct_feed::Route;
use zt_core::layout::arrangement::MOST_CHARTS;
use zt_core::market::connections::decode as decode_list;
use zt_core::market::connections::Source;
use zt_core::market::symbols;
use zt_core::market::symbols::Symbol;
use zt_core::market::symbols::DEFAULT_MT5;
use zt_core::market::symbols::DEFAULT_OPEN;
use zt_core::market::Candle;
use zt_core::market::Timeframe;
use zt_core::series::live_candle::decode_tick;
use zt_core::series::live_candle::follow;
use zt_core::series::live_candle::Outcome;
use zt_core::series::MillisRange;
use zt_studies::market::footprint;
use zt_studies::market::footprint::FootprintBlock;
use zt_studies::market::footprint::MAX_WINDOW_MS;

const REFRESH_SECONDS: f64 = 30.0;
/// How many candles a refresh reads again.
const REFRESH_LIMIT: usize = 300;
/// A hole between two prices is filled at most this often.
const GAP_SECONDS: f64 = 5.0;
/// Pages looked through at once for older candles, so a closed market is stepped over.
const OLDER_STEPS: [i64; 3] = [1, 4, 16];
const CANDLE_BYTES: usize = 8 * 1024 * 1024;
const MOST_RECENT: usize = 12;
const MOST_CACHED: usize = 24;
/// Limit concurrent heavy candle requests so multi-chart layouts do not pile up on Core's MT5 lock.
const MAX_CANDLE_ACTIVE: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    Offline,
    NotAllowed,
    NotFound,
    /// The server is there, the source behind it is not.
    SourceOff,
    NoHistory,
    Unexpected,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Loading,
    Ready,
    Failed(Problem),
}

#[derive(Debug)]
pub enum MarketEvent {
    /// Another chart: these replace everything. Empty while nothing has arrived.
    Candles(Vec<Candle>),
    /// The newest part again; what the chart holds before it stays.
    Refreshed(Vec<Candle>),
    Older(Vec<Candle>),
    /// Asked for again when the chart is moved next.
    OlderFailed,
    Newest(Candle),
    /// Bid and ask; no ask is 0.
    Quote(f64, f64),
    /// Footprint volume profile for one bar from Core `/api/market/footprint`.
    Footprint {
        bar_time: i64,
        block: FootprintBlock,
    },
    /// A footprint bar fetch failed so the chart may retry it later.
    FootprintFailed(i64),
    /// A footprint bar fetch was called off (the chart read again): ask it again, no retry lost.
    FootprintDropped(i64),
    /// The source was busy or slow for a footprint bar: asked again after a pause.
    FootprintBusy(i64),
    /// Live order-book depth snapshot for the Liquidity Heatmap (`(price, volume, is_ask)`).
    HeatmapDepth {
        time_secs: i64,
        levels: Vec<(f64, f64, bool)>,
    },
    /// Live WebSocket `@depth` diff update for the local Liquidity Heatmap order book.
    HeatmapDiff {
        time_secs: i64,
        bids: Vec<(f64, f64)>,
        asks: Vec<(f64, f64)>,
    },
    /// The symbol, the status or the list of symbols changed.
    Changed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ask {
    Sources,
    Symbols,
    Latest,
    Refresh,
    Older(usize),
    /// Candles a study needs besides those of a chart.
    Side,
    /// Candles a replay reads around its start, with the replay's own tag.
    Replay(u32),
    /// Footprint profile of one bar (`bar_time` in seconds).
    Footprint(i64),
    /// Live Binance order-book depth snapshot for Liquidity Heatmap.
    HeatmapDepth,
    /// Candles of another interval of the symbol on screen, read ahead into the cache so a
    /// switch to it shows at once.
    Prefetch(Timeframe),
}

type Key = (String, Timeframe);

/// The data of one chart.
#[derive(Default)]
struct Feed {
    /// What the chart asks for; an empty symbol is the default one.
    wanted: Option<Key>,
    /// The chart whose candles are shown or on their way.
    open: Option<Key>,
    status: Status,
    first: Option<i64>,
    last: Option<Candle>,
    /// No older candles, or none for now.
    older_done: bool,
    refresh: Timer,
    gap_filled: f64,
    /// The chart on its way was already asked for a second time.
    asked_again: bool,
    /// Only the interval changed: the old candles stay on screen until the new ones come,
    /// without the loading cover.
    quiet: bool,
}

impl Feed {
    fn keep_ends(&mut self, candles: &[Candle]) {
        if let (Some(first), Some(last)) = (candles.first(), candles.last()) {
            let first = first.time.value();
            self.first = Some(self.first.map_or(first, |known| known.min(first)));
            if self.last.is_none_or(|known| known.time <= last.time) {
                self.last = Some(*last);
            }
        }
    }
}

/// First wait before a failed connector symbol list is asked again, and the longest.
const OWN_RETRY_FIRST: f64 = 2.0;
const OWN_RETRY_MOST: f64 = 30.0;

pub struct MarketController {
    core: CoreClient,
    /// One for each symbol on screen.
    streams: Vec<MarketStream>,
    /// With the place of the chart that asked.
    running: Vec<(CallId, usize, Ask)>,
    /// The user's own connectors that share prices: id and name, and their symbols.
    connectors: Vec<(String, String)>,
    own_symbols: Vec<Symbol>,
    /// Binance's own lists, read by this device rather than through the host.
    binance_symbols: Vec<Symbol>,
    asking_binance: Vec<(CallId, Market)>,
    asking_own: Vec<(CallId, String, String)>,
    /// Connectors whose symbol list failed, asked again when `own_retry` fires.
    own_failed: Vec<(String, String)>,
    own_retry: Timer,
    own_wait: f64,
    /// Calls this device sent to Binance itself, and how their klines become candles.
    direct: Vec<(CallId, Direct)>,
    /// Calls this device sent directly to Binance `aggTrades` for Footprint bars.
    direct_footprints: Vec<(CallId, direct_feed::DirectFootprint)>,
    /// Asked later, with the address: sixteen charts want more at once than may run.
    queue: VecDeque<(usize, Ask, String)>,
    events: Vec<(usize, MarketEvent)>,
    bearer: Option<String>,
    feeds: [Feed; MOST_CHARTS],
    cache: Vec<(Key, Vec<Candle>)>,
    symbols: Option<Vec<Symbol>>,
    /// Where each symbol of `symbols` is, by id: lists look a symbol up on every price tick.
    symbol_index: std::collections::HashMap<String, usize>,
    /// Counts the changes of `symbols`, so what is worked out from them can be kept.
    symbols_revision: u64,
    symbols_failed: bool,
    /// Whether the MT5 of this host is there, once known.
    mt5: Option<bool>,
    /// Core refused every data source, or offers none that works.
    no_source: bool,
    /// Symbols the host keeps no footprint for: not asked again this session.
    no_footprint: Vec<String>,
    /// Symbols the app chose itself that did not work.
    passed_over: Vec<String>,
    /// The symbol whose other intervals are read ahead, and those intervals.
    prefetch: Option<(String, Vec<Timeframe>)>,
    store: LocalStore,
    recent: Vec<String>,
    renewing: bool,
    renewed: bool,
    /// Candles studies need: other intervals and symbols, kept fresh while they are wanted.
    sides: Vec<Side>,
    side_paths: Vec<(CallId, String)>,
    side_timer: Timer,
    side_changed: bool,
    /// Replay pages that came, by tag; nothing when one failed.
    replayed: Vec<(u32, Option<Vec<Candle>>)>,
}

struct Side {
    key: Key,
    candles: Vec<Candle>,
    /// How many candles it was asked for.
    limit: usize,
    path: String,
    /// The newest candles only, which the timer asks for once the first answer came.
    fresh_path: String,
    /// Asked for by Zoni's analysis: kept even when no chart's study wants it.
    for_analysis: bool,
    /// So many candles the full ask was answered for: a symbol with a shorter
    /// history never reaches `limit`, and must not be asked again for it.
    answered: usize,
    /// When the last full ask failed, so it waits before asking again.
    failed_at: Option<f64>,
}

impl Side {
    /// Whether a full ask for `limit` candles would bring anything new.
    fn wants(&self, limit: usize) -> bool {
        let waiting = self
            .failed_at
            .is_some_and(|at| Cx::time_now() - at < SIDE_RETRY_SECS);
        self.candles.len() < limit && self.answered < limit && !waiting
    }
}

/// So long a failed ask for side candles waits before it is asked again.
const SIDE_RETRY_SECS: f64 = 30.0;

/// So many intervals Zoni's analysis keeps beside what the studies read.
const MOST_ANALYSIS_SIDES: usize = 8;

/// So many candles of an interval a study reads.
pub const SIDE_LIMIT: usize = 600;
/// So many candles the timer asks for to bring the side candles up to date.
const SIDE_FRESH: usize = 60;

fn side_path(key: &Key, limit: usize) -> String {
    format!(
        "/api/market/candles/{}?timeframe={}&limit={limit}&strict=true",
        escaped(&key.0),
        key.1.as_str()
    )
}

/// `older` brought up to date by the newest candles: theirs win from the first of them on.
fn merged(older: &[Candle], newest: Vec<Candle>) -> Vec<Candle> {
    let Some(first) = newest.first().map(|one| one.time) else {
        return older.to_vec();
    };
    let kept = older.iter().take_while(|one| one.time < first).copied();
    kept.chain(newest).collect()
}

impl Default for MarketController {
    fn default() -> Self {
        Self {
            core: CoreClient::default(),
            streams: Vec::new(),
            running: Vec::new(),
            direct: Vec::new(),
            direct_footprints: Vec::new(),
            connectors: Vec::new(),
            own_symbols: Vec::new(),
            binance_symbols: Vec::new(),
            asking_binance: Vec::new(),
            asking_own: Vec::new(),
            own_failed: Vec::new(),
            own_retry: Timer::default(),
            own_wait: OWN_RETRY_FIRST,
            queue: VecDeque::new(),
            events: Vec::new(),
            bearer: None,
            feeds: Default::default(),
            cache: Vec::new(),
            symbols: None,
            symbol_index: std::collections::HashMap::new(),
            symbols_revision: 0,
            symbols_failed: false,
            mt5: None,
            no_source: false,
            no_footprint: Vec::new(),
            passed_over: Vec::new(),
            prefetch: None,
            store: LocalStore::new("market"),
            recent: Vec::new(),
            renewing: false,
            renewed: false,
            sides: Vec::new(),
            side_paths: Vec::new(),
            side_timer: Timer::default(),
            side_changed: false,
            replayed: Vec::new(),
        }
    }
}

/// The path part of an address.
fn escaped(text: &str) -> String {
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

impl MarketController {
    pub fn server_address(&self) -> String {
        self.core.display_address()
    }

    /// Reads what this device showed last.
    pub fn restore(&mut self, cx: &mut Cx) {
        self.store.load(cx);
    }

    pub fn status(&self, place: usize) -> Status {
        self.feeds[place].status
    }

    /// The symbol on screen; empty until the default one is known.
    pub fn symbol(&self, place: usize) -> &str {
        let open = self.feeds[place].open.as_ref();
        open.map_or("", |(symbol, _)| symbol)
    }

    /// The symbol chart `place` has open, when that chart exists.
    pub fn open_symbol(&self, place: usize) -> Option<&str> {
        self.feeds
            .get(place)?
            .open
            .as_ref()
            .map(|(symbol, _)| symbol.as_str())
    }

    pub fn details(&self, place: usize) -> Option<&Symbol> {
        self.find(self.symbol(place))
    }

    pub fn symbols(&self) -> Option<&[Symbol]> {
        self.symbols.as_deref()
    }

    /// The symbol with this id, by the index rather than a walk through every one.
    pub fn find(&self, id: &str) -> Option<&Symbol> {
        let at = *self.symbol_index.get(id)?;
        self.symbols.as_ref()?.get(at)
    }

    /// Changes each time the list of symbols does.
    pub fn symbols_revision(&self) -> u64 {
        self.symbols_revision
    }

    fn set_symbols(&mut self, symbols: Option<Vec<Symbol>>) {
        self.symbol_index.clear();
        if let Some(all) = &symbols {
            for (at, one) in all.iter().enumerate() {
                // The first of two with one id wins, as the walk through them found.
                self.symbol_index.entry(one.id.clone()).or_insert(at);
            }
        }
        self.symbols = symbols;
        self.symbols_revision += 1;
    }

    /// Changes the list of symbols, when there is one, keeping the index right.
    fn change_symbols(&mut self, change: impl FnOnce(&mut Vec<Symbol>)) {
        if let Some(mut all) = self.symbols.take() {
            change(&mut all);
            self.set_symbols(Some(all));
        }
    }

    pub fn symbols_failed(&self) -> bool {
        self.symbols_failed
    }

    pub fn recent(&self) -> &[String] {
        &self.recent
    }

    /// Shows these charts. One with an empty symbol gets one from the app.
    pub fn show(&mut self, cx: &mut Cx, charts: Vec<(String, Timeframe)>) {
        for (place, wanted) in charts
            .into_iter()
            .map(Some)
            .chain(std::iter::repeat_n(None, MOST_CHARTS))
            .enumerate()
        {
            if place < MOST_CHARTS && self.feeds[place].wanted != wanted {
                self.feeds[place].wanted = wanted;
                self.start(cx, place);
            }
        }
        self.follow(cx);
    }

    /// Listens to the symbols on screen, each of them once.
    fn follow(&mut self, cx: &mut Cx) {
        let mut symbols: Vec<String> = Vec::new();
        for (symbol, _) in self.feeds.iter().filter_map(|feed| feed.open.as_ref()) {
            if !symbols.contains(symbol) {
                symbols.push(symbol.clone());
            }
        }
        self.streams.retain_mut(|stream| {
            let stays = symbols.iter().any(|symbol| symbol == stream.symbol());
            if !stays {
                stream.stop(cx);
            }
            stays
        });
        for symbol in symbols {
            if !self.streams.iter().any(|one| one.symbol() == symbol) {
                let mut stream = MarketStream::default();
                stream.follow(cx, &symbol, self.bearer.clone());
                self.streams.push(stream);
            }
        }
    }

    /// Keeps the choice of the user on this device.
    pub fn remember(&mut self, cx: &mut Cx, symbol: &str, timeframe: Timeframe) {
        if !symbol.is_empty() {
            self.recent.retain(|one| one != symbol);
            self.recent.insert(0, symbol.to_string());
            self.recent.truncate(MOST_RECENT);
        }
        let text = format!("{}\n{}", timeframe.as_str(), self.recent.join("\n"));
        self.store.save(cx, text.as_bytes());
    }

    /// Reads everything again.
    pub fn reload(&mut self, cx: &mut Cx) {
        self.passed_over.clear();
        self.cache.clear();
        self.mt5 = None;
        // The proof of the streams may be another one now.
        for mut stream in std::mem::take(&mut self.streams) {
            stream.stop(cx);
        }
        for place in 0..MOST_CHARTS {
            self.start(cx, place);
        }
        self.follow(cx);
        self.ask_symbols(cx);
    }

    /// Another account sees other sources: nothing of the last one stays.
    /// The user's connectors that share prices, online now: their symbols join the list.
    pub fn set_connectors(&mut self, cx: &mut Cx, connectors: Vec<(String, String)>) {
        if connectors == self.connectors {
            return;
        }
        let gone = |id: &str| !connectors.iter().any(|one| one.0 == id);
        let owner = |symbol: &Symbol| {
            let rest = symbol.id.strip_prefix(direct_feed::CONNECTOR_PREFIX);
            rest.and_then(|rest| rest.split_once(':'))
                .map(|one| one.0.to_string())
        };
        let keep = |symbol: &Symbol| owner(symbol).is_none_or(|id| !gone(&id));
        self.own_symbols.retain(keep);
        self.change_symbols(|all| all.retain(keep));
        let new: Vec<_> = connectors
            .iter()
            .filter(|one| !self.connectors.contains(one))
            .cloned()
            .collect();
        self.own_failed.retain(|one| !gone(&one.0));
        self.connectors = connectors;
        for (id, name) in new {
            self.ask_own(cx, id, name);
        }
        self.recover_connector_feeds(cx);
    }

    /// Rebinds stale connector symbol IDs (after Connector restart/update) and automatically
    /// retries failed connector charts as soon as their connector comes back online.
    fn recover_connector_feeds(&mut self, cx: &mut Cx) {
        if self.connectors.is_empty() {
            return;
        }
        let mut restarted = false;
        for place in 0..MOST_CHARTS {
            let Some((wanted, tf)) = self.feeds[place].wanted.clone() else {
                continue;
            };
            if direct_feed::connector_symbol(&wanted).is_none() {
                continue;
            }
            let Some(resolved) = self.choose(&wanted) else {
                continue;
            };
            let Some((live_cid, _)) = direct_feed::connector_symbol(&resolved) else {
                continue;
            };
            if !self.connectors.iter().any(|one| one.0 == live_cid) {
                continue;
            }
            let failed = matches!(self.feeds[place].status, Status::Failed(_));
            let rebound = resolved != wanted
                || self.feeds[place]
                    .open
                    .as_ref()
                    .is_some_and(|(open_sym, _)| open_sym != &resolved);
            if failed || rebound {
                self.feeds[place].wanted = Some((resolved, tf));
                self.start(cx, place);
                restarted = true;
            }
        }
        if restarted {
            self.follow(cx);
        }
    }

    fn ask_own(&mut self, cx: &mut Cx, id: String, name: String) {
        let path = format!("/api/connector/{id}/market/symbols");
        let call = self.core.get_market(cx, &path, self.bearer.clone());
        self.asking_own.push((call, id, name));
    }

    pub fn change_account(&mut self, cx: &mut Cx, bearer: Option<String>) {
        self.connectors.clear();
        self.own_failed.clear();
        cx.stop_timer(self.own_retry);
        self.own_wait = OWN_RETRY_FIRST;
        self.own_symbols.clear();
        self.asking_own.clear();
        self.bearer = bearer;
        self.set_symbols(None);
        self.no_source = false;
        self.renewing = false;
        self.renewed = false;
        for (call, ..) in std::mem::take(&mut self.running) {
            self.core.cancel(cx, call);
        }
        self.queue.clear();
        self.reload(cx);
    }

    /// Nothing can be charted: a guest should sign in instead of watching empty charts.
    pub fn has_no_source(&self) -> bool {
        self.no_source
    }

    pub fn wants_renewal(&self) -> bool {
        self.renewing
    }

    /// The same account with a new proof.
    pub fn renewed(&mut self, cx: &mut Cx, bearer: String) {
        self.bearer = Some(bearer);
        if std::mem::take(&mut self.renewing) {
            self.renewed = true;
            self.reload(cx);
        } else {
            // A refresh requested by another feature still replaces the proof
            // used by the existing sockets and their future reconnects.
            for stream in &mut self.streams {
                stream.renewed(cx, self.bearer.clone());
            }
        }
    }

    pub fn ask_symbols(&mut self, cx: &mut Cx) {
        if !self.asks().any(|(_, ask)| ask == Ask::Symbols) {
            self.symbols_failed = false;
            self.ask(cx, 0, Ask::Symbols, "/api/market/symbols".into());
        }
        if self.binance_symbols.is_empty() && self.asking_binance.is_empty() {
            for (market, url) in [
                (Market::Futures, direct_feed::FUTURES_SYMBOLS),
                (Market::Spot, direct_feed::SPOT_SYMBOLS),
            ] {
                let call = self.core.get_outside(cx, url);
                self.asking_binance.push((call, market));
            }
        }
    }

    /// The candles studies want now, and how many of each; those no longer wanted are
    /// forgotten.
    pub fn want_sides(&mut self, cx: &mut Cx, asked: Vec<(Key, usize)>) {
        // One ask a key, for the most any study wants.
        let mut wanted: Vec<(Key, usize)> = Vec::new();
        for (key, limit) in asked {
            match wanted.iter_mut().find(|one| one.0 == key) {
                Some(one) => one.1 = one.1.max(limit),
                None => wanted.push((key, limit)),
            }
        }
        self.sides.retain(|one| {
            one.for_analysis
                || wanted
                    .iter()
                    .any(|(key, limit)| *key == one.key && *limit <= one.limit)
        });
        let mut added = false;
        // A chart whose symbol is not chosen yet has nothing to ask for.
        for (key, limit) in wanted.into_iter().filter(|(key, _)| !key.0.is_empty()) {
            if let Some(existing) = self.sides.iter().find(|one| one.key == key) {
                if existing.candles.is_empty() && existing.wants(1) {
                    let path = existing.path.clone();
                    let busy = self.queue.iter().any(|one| one.2 == path)
                        || self.side_paths.iter().any(|one| one.1 == path);
                    if !busy {
                        self.ask(cx, 0, Ask::Side, path);
                    }
                }
                continue;
            }
            let path = side_path(&key, limit);
            self.ask(cx, 0, Ask::Side, path.clone());
            self.sides.push(Side {
                fresh_path: side_path(&key, SIDE_FRESH.min(limit)),
                key,
                candles: Vec::new(),
                limit,
                path,
                for_analysis: false,
                answered: 0,
                failed_at: None,
            });
            added = true;
        }
        if added && self.side_timer.is_empty() {
            self.side_timer = cx.start_interval(45.0);
        }
    }

    pub fn side(&self, symbol: &str, timeframe: Timeframe) -> Option<&[Candle]> {
        let short = symbols::short_name(symbol);
        let found = self
            .sides
            .iter()
            .find(|one| one.key.0 == symbol && one.key.1 == timeframe)
            .or_else(|| {
                self.sides
                    .iter()
                    .find(|one| one.key.1 == timeframe && symbols::short_name(&one.key.0) == short)
            });
        found
            .map(|one| one.candles.as_slice())
            .filter(|one| !one.is_empty())
    }

    /// Cached candles from chart switches or `read_ahead` prefetching (avoids redundant MT5 fetches).
    pub fn cached_candles(&self, symbol: &str, timeframe: Timeframe) -> Option<&[Candle]> {
        let short = symbols::short_name(symbol);
        let found = self
            .cache
            .iter()
            .find(|((sym, tf), _)| sym == symbol && *tf == timeframe)
            .or_else(|| {
                self.cache
                    .iter()
                    .find(|((sym, tf), _)| *tf == timeframe && symbols::short_name(sym) == short)
            });
        found
            .map(|(_, candles)| candles.as_slice())
            .filter(|candles| !candles.is_empty())
    }

    /// One-shot, deduplicated fetch of multi-timeframe candles for Zoni AI analysis.
    /// Uses the existing market data path (Binance direct or MT5 connector) with NO periodic polling.
    pub fn fetch_analysis_candles(
        &mut self,
        cx: &mut Cx,
        symbol: &str,
        timeframe: Timeframe,
        limit: usize,
        renew: bool,
    ) {
        if symbol.is_empty() {
            return;
        }
        let limit = limit.clamp(20, 500);
        let key = (symbol.to_string(), timeframe);
        if let Some(existing) = self.sides.iter().find(|one| one.key == key) {
            // Enough candles already (or all there are), unless the newest
            // ones are known to be old.
            if !existing.wants(limit) && !renew {
                return;
            }
        }
        let path = side_path(&key, limit);
        let busy = self.queue.iter().any(|one| one.2 == path)
            || self.side_paths.iter().any(|one| one.1 == path);
        if busy {
            return;
        }
        match self.sides.iter_mut().find(|one| one.key == key) {
            Some(side) => {
                side.for_analysis = true;
                side.limit = side.limit.max(limit);
                side.path = path.clone();
                side.failed_at = None;
            }
            None => {
                self.sides.push(Side {
                    fresh_path: side_path(&key, SIDE_FRESH.min(limit)),
                    key,
                    candles: Vec::new(),
                    limit,
                    path: path.clone(),
                    for_analysis: true,
                    answered: 0,
                    failed_at: None,
                });
                // The oldest analysis interval goes once there are too many.
                let analysed = self.sides.iter().filter(|one| one.for_analysis).count();
                if analysed > MOST_ANALYSIS_SIDES {
                    if let Some(at) = self.sides.iter().position(|one| one.for_analysis) {
                        self.sides.remove(at);
                    }
                }
            }
        }
        self.ask(cx, 0, Ask::Side, path);
    }

    /// Whether the side candles of `symbol` at `timeframe` are still being asked for.
    pub fn side_loading(&self, symbol: &str, timeframe: Timeframe) -> bool {
        let Some(side) = self
            .sides
            .iter()
            .find(|one| one.key.0 == symbol && one.key.1 == timeframe)
        else {
            return false;
        };
        let asked = |path: &str| {
            self.queue.iter().any(|one| one.2 == path)
                || self.side_paths.iter().any(|one| one.1 == path)
        };
        asked(&side.path) || asked(&side.fresh_path)
    }

    /// Whether side candles arrived since the last call.
    pub fn take_side_changed(&mut self) -> bool {
        std::mem::take(&mut self.side_changed)
    }

    /// A symbol of the same source whose name begins as `ticker` ends, as the old app finds
    /// the second symbol of SMT.
    pub fn resolve(&self, ticker: &str, like: &str, hint: Option<&str>) -> Option<String> {
        let current = self.details_of(like).map(|one| one.source.as_str());
        zt_core::market::symbols::resolve(self.symbols.as_deref()?, ticker, current, hint)
    }

    /// The sources an assistant may name: `mt5` and the others listed.
    pub fn source_kinds(&self) -> Vec<String> {
        self.symbols
            .as_deref()
            .map(zt_core::market::symbols::source_kinds)
            .unwrap_or_default()
    }

    pub fn details_of(&self, id: &str) -> Option<&Symbol> {
        self.find(id)
    }

    /// What is under way or waiting for it.
    fn asks(&self) -> impl Iterator<Item = (usize, Ask)> + '_ {
        let running = self.running.iter().map(|(_, place, ask)| (*place, *ask));
        running.chain(self.queue.iter().map(|(place, ask, _)| (*place, *ask)))
    }

    fn ask(&mut self, cx: &mut Cx, place: usize, ask: Ask, path: String) {
        if matches!(ask, Ask::Sources | Ask::Symbols) {
            self.queue.push_front((place, ask, path));
        } else if ask == Ask::Latest {
            let at = self
                .queue
                .iter()
                .position(|(_, queued, _)| {
                    !matches!(queued, Ask::Sources | Ask::Symbols | Ask::Latest)
                })
                .unwrap_or(self.queue.len());
            self.queue.insert(at, (place, ask, path));
        } else if matches!(ask, Ask::Footprint(_)) {
            let at = self
                .queue
                .iter()
                .position(|(_, queued, _)| {
                    !matches!(
                        queued,
                        Ask::Sources | Ask::Symbols | Ask::Latest | Ask::Footprint(_)
                    )
                })
                .unwrap_or(self.queue.len());
            self.queue.insert(at, (place, ask, path));
        } else {
            self.queue.push_back((place, ask, path));
        }
        self.ask_next(cx);
    }

    fn is_heavy(ask: Ask) -> bool {
        matches!(
            ask,
            Ask::Latest
                | Ask::Older(_)
                | Ask::Refresh
                | Ask::Side
                | Ask::Replay(_)
                | Ask::Prefetch(_)
        )
    }

    fn ask_next(&mut self, cx: &mut Cx) {
        // A cancelled call never answers.
        let running = &self.running;
        self.direct
            .retain(|one| running.iter().any(|run| run.0 == one.0));
        self.direct_footprints
            .retain(|one| running.iter().any(|run| run.0 == one.0));
        while self.running.len() < MAX_ACTIVE {
            let heavy = self
                .running
                .iter()
                .filter(|(_, _, ask)| Self::is_heavy(*ask))
                .count();
            // Reading ahead waits until nothing else wants candles, one at a time.
            let busy = |ask: &Ask| Self::is_heavy(*ask) && !matches!(ask, Ask::Prefetch(_));
            let others = self.running.iter().any(|(_, _, ask)| busy(ask))
                || self.queue.iter().any(|(_, ask, _)| busy(ask));
            let reading = self
                .running
                .iter()
                .any(|(_, _, ask)| matches!(ask, Ask::Prefetch(_)));
            let index = self.queue.iter().position(|(_, ask, _)| match ask {
                Ask::Prefetch(_) => !others && !reading,
                _ => !Self::is_heavy(*ask) || heavy < MAX_CANDLE_ACTIVE,
            });
            let Some(index) = index else {
                return;
            };
            let Some((place, ask, path)) = self.queue.remove(index) else {
                return;
            };
            let call = match direct_feed::route(&path) {
                Route::Binance(direct) => {
                    let call = self.core.get_outside(cx, &direct.url);
                    self.direct.push((call, direct));
                    call
                }
                Route::BinanceFootprint(fp) => {
                    let call = self.core.get_outside(cx, &fp.url);
                    self.direct_footprints.push((call, fp));
                    call
                }
                Route::Core(path) => self.core.get_market(cx, &path, self.bearer.clone()),
                // Binance has no such interval: failed at once, without a call.
                Route::Missing => {
                    self.fail(cx, place, ask, Some(404));
                    continue;
                }
            };
            if ask == Ask::Side {
                self.side_paths.push((call, path));
            }
            self.running.push((call, place, ask));
        }
    }

    fn ask_candles(&mut self, cx: &mut Cx, place: usize, ask: Ask, range: Option<MillisRange>) {
        let Some((symbol, timeframe)) = &self.feeds[place].open else {
            return;
        };
        let limit = if ask == Ask::Refresh {
            REFRESH_LIMIT
        } else {
            PAGE_LIMIT
        };
        let mut path = format!(
            "/api/market/candles/{}?timeframe={}&limit={limit}&strict=true",
            escaped(symbol),
            timeframe.as_str()
        );
        if let Some(range) = range {
            path.push_str(&format!("&from={}&to={}", range.from, range.to));
        }
        self.ask(cx, place, ask, path);
    }

    /// The symbol to open: the wanted one, else gold.
    fn choose(&self, wanted: &str) -> Option<String> {
        if !wanted.is_empty() {
            if let Some((cid, code)) = direct_feed::connector_symbol(wanted) {
                if !self.connectors.iter().any(|one| one.0 == cid) && !self.connectors.is_empty() {
                    // Saved workspace points to a connector ID that is no longer online (e.g.
                    // after Connector update/re-link): rebind to an online connector offering the
                    // same broker symbol, or the sole online connector while symbols load.
                    if let Some(matched) = self
                        .own_symbols
                        .iter()
                        .find(|s| {
                            direct_feed::connector_symbol(&s.id).is_some_and(|(_, sym)| sym == code)
                        })
                        .or_else(|| {
                            self.own_symbols.iter().find(|s| {
                                direct_feed::connector_symbol(&s.id)
                                    .is_some_and(|(_, sym)| sym.eq_ignore_ascii_case(code))
                            })
                        })
                    {
                        return Some(matched.id.clone());
                    }
                    if self.connectors.len() == 1 {
                        return Some(direct_feed::connector_id(&self.connectors[0].0, code));
                    }
                }
            }
            return Some(wanted.to_string());
        }
        let fits = |one: &&str| !self.passed_over.iter().any(|passed| passed == one);
        let gold = if self.mt5? { DEFAULT_MT5 } else { DEFAULT_OPEN };
        let gold = [gold].into_iter().find(|one| fits(one));
        Some(gold.unwrap_or(DEFAULT_OPEN).to_string())
    }

    /// Reads a chart from the beginning; the caller then calls `follow`.
    fn start(&mut self, cx: &mut Cx, place: usize) {
        cx.stop_timer(self.feeds[place].refresh);
        // What all charts wait for goes on.
        let stays = |asker, ask| {
            asker != place
                || matches!(
                    ask,
                    Ask::Symbols | Ask::Sources | Ask::Replay(_) | Ask::Side | Ask::Prefetch(_)
                )
        };
        let mut dropped = Vec::new();
        self.queue.retain(|(asker, ask, _)| {
            let kept = stays(*asker, *ask);
            if let (false, Ask::Footprint(bar_time)) = (kept, ask) {
                dropped.push(*bar_time);
            }
            kept
        });
        let running = std::mem::take(&mut self.running);
        for (call, asker, ask) in running {
            if stays(asker, ask) {
                self.running.push((call, asker, ask));
            } else {
                if let Ask::Footprint(bar_time) = ask {
                    dropped.push(bar_time);
                }
                self.core.cancel(cx, call);
            }
        }
        // The chart took these as asked; it asks again for whatever it still shows.
        for bar_time in dropped {
            self.tell(place, MarketEvent::FootprintDropped(bar_time));
        }
        let wanted = self.feeds[place].wanted.clone();
        let was = self.feeds[place].open.clone();
        let had = self.feeds[place].status == Status::Ready;
        self.feeds[place] = Feed {
            wanted: wanted.clone(),
            ..Feed::default()
        };
        let Some((wanted, timeframe)) = wanted.filter(|_| !self.store.is_loading()) else {
            return;
        };
        let Some(symbol) = self.choose(&wanted) else {
            self.tell(place, MarketEvent::Candles(Vec::new()));
            if !self.asks().any(|(_, ask)| ask == Ask::Sources) {
                self.ask(cx, place, Ask::Sources, "/api/market/sources".into());
            }
            self.tell(place, MarketEvent::Changed);
            return;
        };
        let key = (symbol, timeframe);
        let cached = self.cache.iter().find(|(one, _)| *one == key);
        let candles = cached.map_or(Vec::new(), |(_, candles)| candles.clone());
        // Another interval of the same symbol: what is on screen stays until the new
        // candles come, so the chart does not blink to the loading cover.
        let quiet = candles.is_empty()
            && had
            && was
                .as_ref()
                .is_some_and(|(one, frame)| *one == key.0 && *frame != key.1);
        let feed = &mut self.feeds[place];
        feed.open = Some(key);
        feed.keep_ends(&candles);
        feed.quiet = quiet;
        if !candles.is_empty() {
            feed.status = Status::Ready;
        }
        feed.refresh = cx.start_interval(REFRESH_SECONDS);
        if !quiet {
            self.tell(place, MarketEvent::Candles(candles));
        }
        self.tell(place, MarketEvent::Changed);
        self.ask_candles(cx, place, Ask::Latest, None);
    }

    fn tell(&mut self, place: usize, event: MarketEvent) {
        self.events.push((place, event));
    }

    /// The app picks another symbol where the person chose none.
    fn start_chosen(&mut self, cx: &mut Cx) {
        for place in 0..MOST_CHARTS {
            let wanted = self.feeds[place].wanted.as_ref();
            if wanted.is_some_and(|(symbol, _)| symbol.is_empty()) {
                self.start(cx, place);
            }
        }
        self.follow(cx);
    }

    /// Load older candles before `oldest` (used in Replay when the chart holds an earlier window).
    pub fn load_older_before(&mut self, cx: &mut Cx, place: usize, oldest: Option<i64>) {
        if let Some(oldest) = oldest {
            let feed = &mut self.feeds[place];
            if feed.first.is_none_or(|first| oldest < first) {
                feed.first = Some(oldest);
                feed.older_done = false;
            }
        }
        let waiting = |ask: Ask| matches!(ask, Ask::Older(_) | Ask::Latest);
        if !self.feeds[place].older_done && !self.is_asking(place, waiting) {
            self.ask_older(cx, place, 0);
        }
    }

    /// Whether the chart at `place` already has every older candle the source holds.
    pub fn history_complete(&self, place: usize) -> bool {
        self.feeds.get(place).is_none_or(|feed| feed.older_done)
    }

    fn is_asking(&self, place: usize, which: impl Fn(Ask) -> bool) -> bool {
        self.asks().any(|(asker, ask)| asker == place && which(ask))
    }

    fn ask_older(&mut self, cx: &mut Cx, place: usize, step: usize) {
        let feed = &self.feeds[place];
        let (Some(first), Some((_, timeframe))) = (feed.first, &feed.open) else {
            return;
        };
        let to = first * 1_000;
        let wide = timeframe.seconds() * 1_000 * PAGE_LIMIT as i64 * OLDER_STEPS[step];
        let range = MillisRange {
            from: (to - wide).max(1),
            to,
        };
        self.ask_candles(cx, place, Ask::Older(step), Some(range));
    }

    fn fail(&mut self, cx: &mut Cx, place: usize, ask: Ask, status: Option<u16>) {
        let refused = matches!(status, Some(401 | 403));
        if refused && self.bearer.is_some() && !self.renewed {
            self.renewing = true;
            return;
        }
        match ask {
            Ask::Symbols if !self.binance_symbols.is_empty() => {
                let mut all = self.binance_symbols.clone();
                all.extend(self.own_symbols.iter().cloned());
                self.set_symbols(Some(all));
                for place in 0..MOST_CHARTS {
                    self.tell(place, MarketEvent::Changed);
                }
            }
            Ask::Symbols => self.symbols_failed = true,
            // The next one comes by itself.
            Ask::Refresh | Ask::Side | Ask::Replay(_) | Ask::Prefetch(_) => return,
            Ask::Footprint(bar_time) => {
                if matches!(status, Some(404 | 501)) {
                    let symbol = self.symbol(place).to_string();
                    if !self.no_footprint.contains(&symbol) {
                        self.no_footprint.push(symbol);
                    }
                }
                // A busy or slow source is asked again later; only a real failure counts.
                let event = match status {
                    None | Some(429 | 502 | 503 | 504) => MarketEvent::FootprintBusy(bar_time),
                    _ => MarketEvent::FootprintFailed(bar_time),
                };
                self.tell(place, event);
                return;
            }
            Ask::HeatmapDepth => return,
            Ask::Older(_) => self.tell(place, MarketEvent::OlderFailed),
            Ask::Sources if status.is_some() => {
                self.no_source = refused;
                self.mt5 = Some(false);
                return self.start_chosen(cx);
            }
            // A source often answers too late the first time it hears of a symbol.
            Ask::Latest if matches!(status, Some(502..=504)) && !self.feeds[place].asked_again => {
                self.feeds[place].asked_again = true;
                return self.ask_candles(cx, place, Ask::Latest, None);
            }
            // All charts that wait for a symbol hear the same.
            Ask::Sources => {
                for waiting in 0..MOST_CHARTS {
                    let feed = &mut self.feeds[waiting];
                    if feed.wanted.is_some() && feed.open.is_none() {
                        feed.status = Status::Failed(Problem::Offline);
                        self.tell(waiting, MarketEvent::Changed);
                    }
                }
                return;
            }
            Ask::Latest => {
                let wanted = self.feeds[place].wanted.as_ref();
                let chosen_here = wanted.is_some_and(|(one, _)| one.is_empty());
                let open = self.symbol(place).to_string();
                let default_blocked = matches!(status, Some(401 | 403)) && open == DEFAULT_MT5;
                if status.is_some() && (chosen_here || default_blocked) && open != DEFAULT_OPEN {
                    if default_blocked && !chosen_here {
                        if let Some((symbol, _)) = &mut self.feeds[place].wanted {
                            symbol.clear();
                        }
                        self.mt5 = Some(false);
                    }
                    self.passed_over.push(open);
                    return self.start_chosen(cx);
                }
                let feed = &mut self.feeds[place];
                if feed.quiet && feed.status != Status::Ready {
                    // The old interval's candles must not stay under the new one's error.
                    feed.quiet = false;
                    self.tell(place, MarketEvent::Candles(Vec::new()));
                }
                let feed = &mut self.feeds[place];
                if feed.status != Status::Ready {
                    feed.status = Status::Failed(match status {
                        None => Problem::Offline,
                        Some(401 | 403) => Problem::NotAllowed,
                        Some(404) => Problem::NotFound,
                        Some(502..=504) => Problem::SourceOff,
                        Some(_) => Problem::Unexpected,
                    });
                }
            }
        }
        self.tell(place, MarketEvent::Changed);
    }

    fn take(&mut self, cx: &mut Cx, place: usize, ask: Ask, body: &[u8]) -> Option<()> {
        match ask {
            Ask::Symbols => {
                let mut all = symbols::decode(body)?;
                // Binance comes from Binance itself; the host's copy would only repeat it.
                all.retain(|one| !one.id.starts_with("binance"));
                all.extend(self.binance_symbols.iter().cloned());
                all.extend(self.own_symbols.iter().cloned());
                self.set_symbols(Some(all));
                for place in 0..MOST_CHARTS {
                    self.tell(place, MarketEvent::Changed);
                }
            }
            Ask::Sources => {
                let sources: Vec<Source> = decode_list(body)?;
                let mt5 = |source: &Source| source.id == symbols::MT5 && source.available();
                self.mt5 = Some(sources.iter().any(mt5));
                self.no_source = !sources.iter().any(Source::available);
                self.start_chosen(cx);
            }
            Ask::Latest | Ask::Refresh => {
                let candles = decode_candles(body, CANDLE_BYTES, None).ok()?;
                self.renewed = false;
                let feed = &mut self.feeds[place];
                let reaches = candles.first().map(|one| one.time) <= feed.last.map(|one| one.time);
                if ask == Ask::Refresh && !reaches {
                    // Longer away than a refresh covers.
                    self.ask_candles(cx, place, Ask::Latest, None);
                    return Some(());
                }
                if candles.is_empty() {
                    if feed.status != Status::Ready {
                        feed.status = Status::Failed(Problem::NoHistory);
                    }
                    if std::mem::take(&mut feed.quiet) {
                        self.tell(place, MarketEvent::Candles(Vec::new()));
                    }
                    self.tell(place, MarketEvent::Changed);
                    return Some(());
                }
                feed.quiet = false;
                // Candles kept from before that end earlier than the newest page begins would
                // leave a hole on the chart: the page replaces them instead of being joined on.
                let first_time = feed.status != Status::Ready || !reaches;
                if !reaches {
                    feed.first = None;
                    feed.last = None;
                    feed.older_done = false;
                }
                feed.keep_ends(&candles);
                feed.status = Status::Ready;
                self.keep_cached(place, &candles);
                let event = if first_time {
                    MarketEvent::Candles(candles)
                } else {
                    MarketEvent::Refreshed(candles)
                };
                self.tell(place, event);
                self.tell(place, MarketEvent::Changed);
                if self.symbols.is_none() && !self.symbols_failed {
                    self.ask_symbols(cx);
                }
            }
            Ask::Side | Ask::Replay(_) => {}
            Ask::Prefetch(timeframe) => {
                let candles = decode_candles(body, CANDLE_BYTES, None).ok()?;
                let symbol = self.prefetch.as_ref().map(|(symbol, _)| symbol.clone())?;
                let key = (symbol, timeframe);
                let shown = self
                    .feeds
                    .iter()
                    .any(|feed| feed.open.as_ref() == Some(&key));
                if candles.len() > REFRESH_LIMIT && !shown {
                    self.cache_key(key, candles);
                }
            }
            Ask::Footprint(bar_time) => {
                if let Some(block) = footprint::decode_block(body) {
                    self.tell(place, MarketEvent::Footprint { bar_time, block });
                }
            }
            Ask::HeatmapDepth => {
                let raw = direct_feed::read_binance_depth(body);
                if !raw.is_empty() {
                    let levels = raw
                        .into_iter()
                        .map(|lvl| (lvl.price, lvl.volume, lvl.ask))
                        .collect();
                    let time_secs = Cx::time_now() as i64;
                    self.tell(place, MarketEvent::HeatmapDepth { time_secs, levels });
                }
            }
            Ask::Older(step) => {
                let candles = decode_candles(body, CANDLE_BYTES, None).ok()?;
                let feed = &mut self.feeds[place];
                let older: Vec<Candle> = candles
                    .into_iter()
                    .filter(|one| feed.first.is_none_or(|first| one.time.value() < first))
                    .collect();
                if older.is_empty() && step + 1 < OLDER_STEPS.len() {
                    self.ask_older(cx, place, step + 1);
                    return Some(());
                }
                feed.older_done = older.is_empty();
                feed.keep_ends(&older);
                self.tell(place, MarketEvent::Older(older));
                self.tell(place, MarketEvent::Changed);
            }
        }
        Some(())
    }

    fn keep_cached(&mut self, place: usize, candles: &[Candle]) {
        let open = self.feeds[place].open.clone();
        let Some(key) = open.filter(|_| candles.len() > REFRESH_LIMIT) else {
            return;
        };
        self.cache_key(key, candles.to_vec());
    }

    fn cache_key(&mut self, key: Key, candles: Vec<Candle>) {
        self.cache.retain(|(one, _)| *one != key);
        if self.cache.len() >= MOST_CACHED {
            self.cache.remove(0);
        }
        self.cache.push((key, candles));
    }

    /// Reads these intervals of the first chart's symbol ahead, once each, when nothing else
    /// wants candles: a switch to one of them then shows at once.
    pub fn read_ahead(&mut self, cx: &mut Cx, frames: &[Timeframe]) {
        let Some((symbol, open)) = self.feeds[0].open.clone() else {
            return;
        };
        if self.feeds[0].status != Status::Ready {
            return;
        }
        let same = self
            .prefetch
            .as_ref()
            .is_some_and(|(one, asked)| *one == symbol && asked.as_slice() == frames);
        if same {
            return;
        }
        self.queue
            .retain(|(_, ask, _)| !matches!(ask, Ask::Prefetch(_)));
        // A connector's MT5 has no second candles, and every read waits its turn on that PC:
        // reading those ahead only delays the candles the chart is asking for.
        let connector = direct_feed::connector_symbol(&symbol).is_some();
        let fits = |one: &Timeframe| *one != open && !(connector && one.seconds() < 60);
        for frame in frames.iter().copied().filter(fits) {
            let key = (symbol.clone(), frame);
            if self.cache.iter().any(|(one, _)| *one == key) {
                continue;
            }
            let path = format!(
                "/api/market/candles/{}?timeframe={}&limit={PAGE_LIMIT}&strict=true",
                escaped(&symbol),
                frame.as_str()
            );
            self.queue.push_back((0, Ask::Prefetch(frame), path));
        }
        self.prefetch = Some((symbol, frames.to_vec()));
        self.ask_next(cx);
    }

    /// Whether the chart shows its loading cover: not while only its interval changes.
    pub fn loading_shown(&self, place: usize) -> bool {
        let feed = &self.feeds[place];
        feed.status == Status::Loading && !feed.quiet
    }

    fn hear(&mut self, cx: &mut Cx, place: usize, texts: &[String]) {
        let Some((symbol, timeframe)) = self.feeds[place].open.clone() else {
            return;
        };
        let ticks: Vec<_> = texts
            .iter()
            .filter_map(|text| decode_tick(text, &symbol))
            .collect();
        if let Some(tick) = ticks.last() {
            self.tell(place, MarketEvent::Quote(tick.bid, tick.ask));
        }
        for tick in ticks {
            let feed = &mut self.feeds[place];
            let Some(last) = feed.last.filter(|_| feed.status == Status::Ready) else {
                continue;
            };
            match follow(&last, tick, timeframe.seconds()) {
                Outcome::Same => {}
                Outcome::Newest(candle) => {
                    feed.last = Some(candle);
                    // Only the last of several in one go is drawn.
                    self.tell(place, MarketEvent::Newest(candle));
                }
                Outcome::Gap => {
                    let now = Cx::monotonic_now();
                    let due = now - feed.gap_filled > GAP_SECONDS;
                    if due && !self.is_asking(place, |ask| ask == Ask::Refresh) {
                        self.feeds[place].gap_filled = now;
                        self.ask_candles(cx, place, Ask::Refresh, None);
                    }
                }
            }
        }
    }

    /// Request recorded footprint order-flow for one bar from Core `/api/market/footprint`.
    /// Returns `true` if queued/started, `false` if skipped or concurrency-capped.
    pub fn ask_footprint(
        &mut self,
        cx: &mut Cx,
        place: usize,
        symbol: &str,
        bar_time: i64,
        duration_secs: i64,
        step: f64,
    ) -> bool {
        if place >= MOST_CHARTS
            || !footprint::has_order_flow_source(symbol)
            || self.no_footprint.iter().any(|one| one == symbol)
            || duration_secs <= 0
            || !step.is_finite()
            || step <= 0.0
        {
            return false;
        }
        if self.is_asking(place, |ask| ask == Ask::Footprint(bar_time)) {
            return false;
        }
        let in_flight = self
            .asks()
            .filter(|(asker, ask)| *asker == place && matches!(ask, Ask::Footprint(_)))
            .count();
        // Binance, and a connector reading ticks on the user's PC, take two at a time; a
        // footprint deep in the past can take MT5 seconds, and more would crowd its prices out.
        let one_pc = direct_feed::connector_symbol(symbol).is_some();
        let cap = if direct_feed::binance_symbol(symbol).is_some() || one_pc {
            2
        } else {
            4
        };
        if in_flight >= cap {
            return false;
        }
        let from_ms = bar_time.saturating_mul(1_000);
        let span_ms = duration_secs.saturating_mul(1_000).min(MAX_WINDOW_MS);
        let to_ms = from_ms.saturating_add(span_ms);
        let query = format!("from={from_ms}&to={to_ms}&step={step}");
        // A connector's MT5 builds its footprint from its own ticks, on the user's PC.
        let path = match direct_feed::connector_symbol(symbol) {
            Some((connector, code)) => {
                let code = escaped(code);
                format!("/api/connector/{connector}/mt5/footprint/{code}?{query}")
            }
            None => format!("/api/market/footprint/{}?{query}", escaped(symbol)),
        };
        self.ask(cx, place, Ask::Footprint(bar_time), path);
        true
    }

    /// The streams of these symbols carry their book's changes; the others only prices.
    pub fn want_book_changes(&mut self, cx: &mut Cx, symbols: &[String]) {
        for stream in &mut self.streams {
            let on = symbols.iter().any(|one| one == stream.symbol());
            stream.set_depth(cx, on);
        }
    }

    /// Requests one live Binance order-book depth snapshot (`limit=100`) for Liquidity Heatmap.
    /// Returns `true` if started; skips if already in flight or symbol is not Binance.
    pub fn ask_heatmap_depth(&mut self, cx: &mut Cx, place: usize, symbol: &str) -> bool {
        if place >= MOST_CHARTS || self.is_asking(place, |ask| ask == Ask::HeatmapDepth) {
            return false;
        }
        let Some(url) = direct_feed::heatmap_depth_url(symbol) else {
            return false;
        };
        let call = self.core.get_outside(cx, &url);
        self.running.push((call, place, Ask::HeatmapDepth));
        true
    }

    /// With the place of their chart.
    /// Candles of `symbol` between two moments in seconds, at most `limit`, for a replay; the
    /// answer comes back from `take_replayed` with `tag`.
    pub fn ask_replay(
        &mut self,
        cx: &mut Cx,
        tag: u32,
        (symbol, timeframe): (&str, Timeframe),
        (from, to): (i64, i64),
        limit: usize,
    ) {
        let path = format!(
            "/api/market/candles/{}?timeframe={}&limit={limit}&strict=true&from={}&to={}",
            escaped(symbol),
            timeframe.as_str(),
            from * 1_000,
            to * 1_000
        );
        self.ask(cx, 0, Ask::Replay(tag), path);
    }

    /// Replay pages that came since the last call.
    pub fn take_replayed(&mut self) -> Vec<(u32, Option<Vec<Candle>>)> {
        std::mem::take(&mut self.replayed)
    }

    pub fn take_events(&mut self) -> Vec<(usize, MarketEvent)> {
        std::mem::take(&mut self.events)
    }

    pub fn handle_event(&mut self, cx: &mut Cx, event: &Event) {
        if self.own_retry.is_event(event).is_some() {
            for (id, name) in std::mem::take(&mut self.own_failed) {
                if self.connectors.iter().any(|one| one.0 == id) {
                    self.ask_own(cx, id, name);
                }
            }
        }
        if let Event::Storage(_) = event {
            let waited = self.store.is_loading();
            if let Some(stored) = self.store.poll(cx, event) {
                let text = String::from_utf8_lossy(&stored);
                // The first line is the last timeframe, which the workspaces keep now.
                let lines = text.lines().skip(1);
                let known = |line: &&str| !line.is_empty() && line.len() <= 128;
                self.recent = lines.filter(known).map(str::to_string).collect();
                self.recent.truncate(MOST_RECENT);
            }
            if waited && !self.store.is_loading() {
                for place in 0..MOST_CHARTS {
                    self.start(cx, place);
                }
                self.follow(cx);
            }
        }
        for place in 0..MOST_CHARTS {
            let due = self.feeds[place].refresh.is_event(event).is_some();
            if due && !self.is_asking(place, |ask| ask != Ask::Symbols) {
                let ask = match self.feeds[place].status {
                    Status::Ready => Ask::Refresh,
                    _ => Ask::Latest,
                };
                self.ask_candles(cx, place, ask, None);
            }
        }
        for index in 0..self.streams.len() {
            let texts = self.streams[index].poll(cx, event);
            if !texts.is_empty() {
                for place in 0..MOST_CHARTS {
                    self.hear(cx, place, &texts);
                }
            }
            let diffs = self.streams[index].take_depth_diffs();
            for (sym, time_secs, bids, asks) in diffs {
                for place in 0..MOST_CHARTS {
                    if self.symbol(place) == sym {
                        self.tell(
                            place,
                            MarketEvent::HeatmapDiff {
                                time_secs,
                                bids: bids.clone(),
                                asks: asks.clone(),
                            },
                        );
                    }
                }
            }
        }
        if self.side_timer.is_event(event).is_some() {
            // Those that came are brought up to date with their newest candles only.
            let paths: Vec<String> = self
                .sides
                .iter()
                .filter_map(|one| match one.candles.is_empty() {
                    // None came yet: asked again in full, unless the answer was
                    // that there are none, or the last ask failed a moment ago.
                    true => one.wants(1).then(|| one.path.clone()),
                    false => Some(one.fresh_path.clone()),
                })
                .collect();
            let waiting: Vec<String> = self.queue.iter().map(|one| one.2.clone()).collect();
            let running: Vec<String> = self.side_paths.iter().map(|one| one.1.clone()).collect();
            let busy = |path: &String| waiting.contains(path) || running.contains(path);
            for path in paths.into_iter().filter(|one| !busy(one)) {
                self.ask(cx, 0, Ask::Side, path);
            }
            if self.sides.is_empty() {
                cx.stop_timer(self.side_timer);
                self.side_timer = Timer::default();
            }
        }
        for (call, mut answer) in self.core.poll(event) {
            if let Some(at) = self.asking_binance.iter().position(|one| one.0 == call) {
                let (_, market) = self.asking_binance.swap_remove(at);
                let found = match &answer {
                    Ok(Answer { status: 200, body }) => {
                        direct_feed::binance_symbol_rows(body, market)
                            .and_then(|rows| symbols::decode(&rows))
                    }
                    _ => None,
                };
                if let Some(found) = found {
                    let source = found.first().map(|one| one.source.clone());
                    let same = |one: &Symbol| Some(&one.source) == source.as_ref();
                    self.binance_symbols.retain(|one| !same(one));
                    self.binance_symbols.extend(found.iter().cloned());
                    match self.symbols {
                        Some(_) => self.change_symbols(|all| {
                            all.retain(|one| !same(one));
                            all.extend(found);
                        }),
                        // The host has none to give: Binance alone still fills the list.
                        None if self.symbols_failed => {
                            self.symbols_failed = false;
                            let mut all = found;
                            all.extend(self.own_symbols.iter().cloned());
                            self.set_symbols(Some(all));
                        }
                        None => {}
                    }
                    for place in 0..MOST_CHARTS {
                        self.tell(place, MarketEvent::Changed);
                    }
                }
                self.recover_connector_feeds(cx);
                continue;
            }
            if let Some(at) = self.asking_own.iter().position(|one| one.0 == call) {
                let (_, id, name) = self.asking_own.swap_remove(at);
                let found = match &answer {
                    Ok(Answer { status: 200, body }) => symbols::from_connector(body, &id, &name),
                    _ => None,
                };
                let Some(found) = found else {
                    // A connector that just came online may not answer yet: ask again soon.
                    if self.connectors.iter().any(|one| one.0 == id) {
                        self.own_failed.push((id, name));
                        cx.stop_timer(self.own_retry);
                        self.own_retry = cx.start_timeout(self.own_wait);
                        self.own_wait = (self.own_wait * 2.0).min(OWN_RETRY_MOST);
                    }
                    continue;
                };
                self.own_wait = OWN_RETRY_FIRST;
                {
                    let prefix = format!("{}{id}:", direct_feed::CONNECTOR_PREFIX);
                    self.own_symbols.retain(|one| !one.id.starts_with(&prefix));
                    self.own_symbols.extend(found.iter().cloned());
                    self.change_symbols(|all| {
                        all.retain(|one| !one.id.starts_with(&prefix));
                        all.extend(found);
                    });
                    for place in 0..MOST_CHARTS {
                        self.tell(place, MarketEvent::Changed);
                    }
                }
                self.recover_connector_feeds(cx);
                continue;
            }
            if let Some(at) = self.direct.iter().position(|one| one.0 == call) {
                let (_, direct) = self.direct.swap_remove(at);
                if let Ok(Answer { status: 200, body }) = &mut answer {
                    match direct_feed::candle_page(body, &direct) {
                        Some(page) => *body = page,
                        None => {
                            answer = Ok(Answer {
                                status: 502,
                                body: Vec::new(),
                            })
                        }
                    }
                }
            }
            if let Some(at) = self.direct_footprints.iter().position(|one| one.0 == call) {
                let (_, direct) = self.direct_footprints.swap_remove(at);
                if let Ok(Answer { status: 200, body }) = &mut answer {
                    match direct_feed::footprint_block(body, &direct) {
                        Some(block) => *body = block,
                        None => {
                            answer = Ok(Answer {
                                status: 502,
                                body: Vec::new(),
                            })
                        }
                    }
                }
            }
            let Some(at) = self.running.iter().position(|(id, ..)| *id == call) else {
                continue;
            };
            let (_, place, ask) = self.running.swap_remove(at);
            if let Ask::Replay(tag) = ask {
                let candles = match &answer {
                    Ok(Answer { status: 200, body }) => {
                        decode_candles(body, CANDLE_BYTES, None).ok()
                    }
                    _ => None,
                };
                self.replayed.push((tag, candles));
                continue;
            }
            if ask == Ask::Side {
                let path = self
                    .side_paths
                    .iter()
                    .find(|one| one.0 == call)
                    .map(|one| one.1.clone());
                self.side_paths.retain(|one| one.0 != call);
                let Some(path) = path else {
                    continue;
                };
                let decoded = match &answer {
                    Ok(Answer { status: 200, body }) => {
                        decode_candles(body, CANDLE_BYTES, None).ok()
                    }
                    _ => None,
                };
                let Some(candles) = decoded else {
                    // A failed full ask waits a while, so a refresh does not ask again at once.
                    if let Some(side) = self.sides.iter_mut().find(|one| one.path == path) {
                        side.failed_at = Some(Cx::time_now());
                    }
                    continue;
                };
                let found = self.sides.iter_mut().find(|one| one.path == path);
                if let Some(side) = found {
                    side.answered = side.limit;
                    side.failed_at = None;
                    side.candles = candles;
                    self.side_changed = true;
                } else if let Some(side) = self.sides.iter_mut().find(|one| one.fresh_path == path)
                {
                    let next = merged(&side.candles, candles);
                    if next != side.candles {
                        side.candles = next;
                        self.side_changed = true;
                    }
                }
                continue;
            }
            match answer {
                Ok(Answer { status: 200, body }) => {
                    if self.take(cx, place, ask, &body).is_none() {
                        self.fail(cx, place, ask, Some(200));
                    }
                }
                Ok(Answer { status, .. }) => self.fail(cx, place, ask, Some(status)),
                Err(HttpFailure::TooLarge) => self.fail(cx, place, ask, Some(200)),
                Err(HttpFailure::Timeout)
                    if ask == Ask::Latest && !self.feeds[place].asked_again =>
                {
                    self.feeds[place].asked_again = true;
                    self.ask_candles(cx, place, Ask::Latest, None);
                }
                Err(_) => self.fail(cx, place, ask, None),
            }
        }
        self.ask_next(cx);
    }
}

#[cfg(test)]
mod tests {
    use super::escaped;

    #[test]
    fn symbols_are_safe_in_an_address() {
        assert_eq!(escaped("binance:BTCUSDT"), "binance%3ABTCUSDT");
        assert_eq!(escaped("US 30/x?"), "US%2030%2Fx%3F");
    }
}
