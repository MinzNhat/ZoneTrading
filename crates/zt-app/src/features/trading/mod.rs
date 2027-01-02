//! Orders, like the old terminal: the order ticket of the right panel and the Positions, Orders
//! and History tables of the bottom panel. Replay uses its own local book. Outside replay,
//! Core decides whether an order goes to paper or live and refuses what is not allowed.
mod answers;
pub mod calendar;
mod device;
pub mod form;
mod orders;
pub mod quote;
pub mod review;
pub mod risk;
pub mod slider;
pub mod symbol_card;
pub mod table;
pub mod ticket;

pub use ticket::{Side, TicketAction, TradeTicketWidgetRefExt};

use crate::adapters::connector_live::{ConnectorLive, Push};
use crate::adapters::local_store::LocalStore;
use crate::adapters::{
    core::{Answer, CoreClient},
    random::seed,
    transport::{CallId, HttpFailure},
};
use makepad_widgets::*;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};
use zt_application::direct_feed;
use zt_core::market::symbol_match;
use zt_core::trading::device_paper::DevicePaper;
use zt_core::trading::order_planning::Spec;
use zt_core::trading::replay_trading::{Command, Quote, ReplayPaper};
use zt_core::trading::{
    self, check, read_history, read_snapshot, refusal_text, Account, Deal, Refusal, Snapshot,
    Ticket,
};

/// Positions or pending orders of one kind, closed or cancelled together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sweep {
    All,
    Profitable,
    Losing,
    Orders,
    Limits,
    Stops,
}

impl Sweep {
    pub const EVERY: [Sweep; 6] = [
        Sweep::All,
        Sweep::Profitable,
        Sweep::Losing,
        Sweep::Orders,
        Sweep::Limits,
        Sweep::Stops,
    ];

    /// Whether it cancels pending orders rather than closing positions.
    pub fn orders(self) -> bool {
        matches!(self, Sweep::Orders | Sweep::Limits | Sweep::Stops)
    }
}

pub fn script_mod(vm: &mut ScriptVm) {
    table::script_mod(vm);
    calendar::script_mod(vm);
    slider::script_mod(vm);
    symbol_card::script_mod(vm);
    form::script_mod(vm);
    quote::script_mod(vm);
    review::script_mod(vm);
    risk::script_mod(vm);
    ticket::script_mod(vm);
}

const REFRESH_EVERY: f64 = 2.0;
/// Pushed prices are shown at most this often.
const WATCH_SAY_SECONDS: f64 = 0.2;
use zt_application::panels::{
    journal_of, read_depth, read_journal, read_news, read_tick, Level, News, Note as JournalNote,
    Tick,
};

/// What the last request came to.
#[derive(Clone, Debug, PartialEq)]
pub enum Note {
    Sending,
    Sent,
    Refused(String),
    Wrong(Refusal),
}

/// A connected MT5 trading account returned by `/api/trading/summary`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TradeAccount {
    pub instance_id: String,
    pub name: String,
    pub server: String,
    pub connected: bool,
    pub algo_enabled: bool,
}

/// Resolved data→trade symbol mapping for the active chart symbol on the chosen target.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SymbolRoute {
    pub instance_id: String,
    pub data_symbol: String,
    pub trade_symbol: String,
    pub candidates: Vec<String>,
    pub error: Option<String>,
}

/// What the open panels need besides the account.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wants {
    /// The order book of this symbol.
    pub depth: Option<String>,
    /// Last prices of these symbols.
    pub ticks: Vec<String>,
    pub news: bool,
    pub journal: bool,
    /// Active chart symbol for symbol-mapping resolution.
    pub active_symbol: String,
}

/// Asks Core for the account while a trading panel is open and sends what the user orders.
/// What the app tells the user about trading, whether the ticket is open or not.
#[derive(Clone, Debug, PartialEq)]
pub enum TradeEvent {
    /// A request Core refused or that did not reach it.
    Problem(Note),
    /// The account asked for answers now.
    Switched,
    /// The account asked for did not answer; why, as Core said it.
    SwitchFailed(String),
    /// A first order on an MT5 account waits for its risk disclosure: `key` is
    /// "server|login", `label` what the dialog shows.
    RiskNeeded {
        key: String,
        label: String,
        real: bool,
    },
}

/// Orders waiting for an account's risk disclosure: its key, the tickets and their quote.
type RiskWaiting = (String, Vec<Ticket>, Option<(f64, f64)>);

#[derive(Default)]
pub struct TradingController {
    /// Told to the user once, then taken by the app.
    pub events: Vec<TradeEvent>,
    /// A change of account or mode on its way: its first answer is told.
    pub switching: bool,
    /// The last note told, so the same refusal is not told on every refresh.
    told: Option<Note>,
    replay: Option<ReplayPaper>,
    /// Paper trading kept on this device, when the host keeps none (see `device.rs`).
    device: Option<DevicePaper>,
    device_dirty: bool,
    /// MT5 accounts ("server|login") whose risk disclosure was accepted on this device.
    risk_ok: std::collections::HashSet<String>,
    /// The orders that wait for it: tickets, quote and proof.
    risk_waiting: Option<RiskWaiting>,
    device_specs: HashMap<String, Spec>,
    saved: Option<(Option<Snapshot>, Vec<Deal>)>,
    replay_ready: HashSet<String>,
    core: CoreClient,
    /// Market feeds have their own connections, so a slow one never holds an order back.
    feeds: CoreClient,
    timer: Timer,
    active: bool,
    beat: u64,
    wants: Wants,
    /// The account of the user's own MT5, pushed by its connector while the panel is open,
    /// instead of read every two seconds.
    live: ConnectorLive,
    /// The host has no prices of its own (`/api/market/tick` answered 404): not asked again.
    no_host_ticks: bool,
    /// Binance pushes the prices of the Binance rows a list shows.
    watch_stream: crate::adapters::watch_stream::WatchStream,
    /// Prices came that the panel has not been told of yet, and when it last was.
    watch_unsaid: bool,
    watch_said_at: f64,
    asking: Option<CallId>,
    /// A trade's answer came while the state was already being read: that read may be from
    /// before the trade, so the state is read once more when it lands.
    look_again: bool,
    asking_history: Option<CallId>,
    asking_depth: Option<CallId>,
    /// The in-flight depth ask went directly to Binance, not to the host.
    depth_direct: bool,
    asking_news: Option<CallId>,
    asking_journal: Option<CallId>,
    asking_summary: Option<CallId>,
    asking_resolve: Option<(CallId, String, String)>,
    asking_suggest: Option<(CallId, String, String)>,
    asking_conn_symbols: Option<(CallId, String)>,
    asking_ticks: Vec<(CallId, String)>,
    sending: Option<CallId>,
    /// Requests sent side by side (closing a cluster; orders while MT5's fast EA runs):
    /// the call and the ticket it closes (0 for a new order).
    side_calls: Vec<(CallId, i64)>,
    /// Requests waiting for a free place among `side_calls`: body, ticket, whether it
    /// closes all of that position.
    side_queue: VecDeque<(Value, i64, bool)>,
    /// Positions closed whole or being closed, kept out of sight until a snapshot no longer
    /// has them (or a few seconds pass): the ticket and when it was hidden.
    closing: Vec<(i64, f64)>,
    /// Changes sent and shown already, kept over snapshots that do not have them yet.
    edits: Vec<(i64, Edit, f64)>,
    /// Something shown changed without an answer: the page draws it again.
    dirty: bool,
    /// Orders of a grid waiting for the one before to be answered.
    queue: VecDeque<Value>,
    /// Journal writes and the session mode, answered by a fresh look.
    changing: Option<CallId>,
    sent: u64,
    news_at: f64,
    /// The last news ask went to the feed itself, not to the host.
    news_direct: bool,
    /// The feed failed: ask the host's copy next.
    news_from_host: bool,
    summary_at: f64,
    /// Access token returned 401; ask App to refresh it.
    wants_renewal: bool,
    /// Already tried auto-falling back from unavailable Live MT5 to Paper once.
    paper_fallback_tried: bool,
    pub snapshot: Option<Snapshot>,
    pub history: Vec<Deal>,
    pub depth: Vec<Level>,
    pub news: Vec<News>,
    pub journal: Vec<JournalNote>,
    pub ticks: HashMap<String, Tick>,
    pub trade_accounts: Vec<TradeAccount>,
    /// User's own MT5 terminals linked through ZoneTrading Connector (`conn:<id>`).
    pub personal_accounts: Vec<TradeAccount>,
    connector_symbols: HashMap<String, Vec<String>>,
    connector_mappings: HashMap<(String, String), String>,
    /// Selected execution target MT5 instance (`None` = default/paper session).
    pub target_instance: Option<String>,
    pub symbol_route: Option<SymbolRoute>,
    pub note: Option<Note>,
    /// The account's own price of each symbol it holds, as its last state said: live ticks of
    /// the chart move the positions, never these.
    marks: HashMap<String, f64>,
    /// The account last picked, kept on this device so a reload trades on it again.
    kept: KeptTarget,
}

/// The trading account picked last on this device. It is chosen again only once, and only
/// when it is in the signed-in user's own list of accounts.
struct KeptTarget {
    store: LocalStore,
    id: Option<String>,
    settled: bool,
}

impl Default for KeptTarget {
    fn default() -> Self {
        Self {
            store: LocalStore::new("trade_target"),
            id: None,
            settled: false,
        }
    }
}

/// News is asked again after this many seconds.
const NEWS_EVERY: f64 = 600.0;
/// While the calendar is still empty, a failed ask is tried again after this many seconds.
const NEWS_RETRY: f64 = 20.0;
/// The economic calendar's public weekly feed (Forex Factory).
const NEWS_FEED: &str = "https://nfs.faireconomy.media/ff_calendar_thisweek.json";

/// A change of a position or order the trader made, shown before Core answers.
#[derive(Clone, Debug, PartialEq)]
enum Edit {
    Brackets {
        order: bool,
        price: Option<f64>,
        stop: Option<f64>,
        target: Option<f64>,
    },
    BreakEven(Option<f64>),
    Targets(Vec<trading::PartialTarget>),
}

impl Edit {
    fn same_kind(&self, other: &Edit) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}

fn near(a: Option<f64>, b: Option<f64>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => (a - b).abs() <= 1e-6 * a.abs().max(1.0),
        _ => false,
    }
}

/// Puts `edit` on the snapshot; whether it was there already.
fn apply_edit(snapshot: &mut trading::Snapshot, ticket: i64, edit: &Edit) -> bool {
    if let Some(one) = snapshot
        .positions
        .iter_mut()
        .find(|one| one.ticket == ticket)
    {
        let had = match edit {
            Edit::Brackets { stop, target, .. } => {
                let had = near(one.stop_loss, *stop) && near(one.take_profit, *target);
                (one.stop_loss, one.take_profit) = (*stop, *target);
                had
            }
            Edit::BreakEven(at) => {
                let had = near(one.break_even_trigger, *at);
                one.break_even_trigger = *at;
                had
            }
            Edit::Targets(all) => {
                let had = one.partial_take_profits.len() == all.len()
                    && one.partial_take_profits.iter().zip(all).all(|(a, b)| {
                        near(Some(a.price), Some(b.price))
                            && near(Some(a.quantity), Some(b.quantity))
                    });
                one.partial_take_profits = all.clone();
                had
            }
        };
        return had;
    }
    if let Some(one) = snapshot.orders.iter_mut().find(|one| one.ticket == ticket) {
        let had = match edit {
            Edit::Brackets {
                price,
                stop,
                target,
                ..
            } => {
                let price = price.unwrap_or(one.price);
                let had = near(Some(one.price), Some(price))
                    && near(one.stop_loss, *stop)
                    && near(one.take_profit, *target);
                (one.price, one.stop_loss, one.take_profit) = (price, *stop, *target);
                had
            }
            Edit::BreakEven(at) => {
                let had = near(one.break_even_trigger, *at);
                one.break_even_trigger = *at;
                had
            }
            Edit::Targets(all) => {
                let had = one.partial_take_profits.len() == all.len()
                    && one.partial_take_profits.iter().zip(all).all(|(a, b)| {
                        near(Some(a.price), Some(b.price))
                            && near(Some(a.quantity), Some(b.quantity))
                    });
                one.partial_take_profits = all.clone();
                had
            }
        };
        return had;
    }
    // Gone: nothing to keep.
    true
}

impl TradingController {
    /// Freeze Core trading before replay starts. An outstanding real action must finish first.
    pub fn start_replay(&mut self, cx: &mut Cx) -> bool {
        if self.sending.is_some()
            || self.changing.is_some()
            || !self.queue.is_empty()
            || !self.side_calls.is_empty()
        {
            self.note = Some(Note::Sending);
            return false;
        }
        if self.replay.is_some() {
            return true;
        }
        for call in [
            self.asking.take(),
            self.asking_history.take(),
            self.asking_journal.take(),
        ]
        .into_iter()
        .flatten()
        {
            self.core.cancel(cx, call);
        }
        self.saved = Some((self.snapshot.take(), std::mem::take(&mut self.history)));
        self.replay = Some(ReplayPaper::default());
        self.note = None;
        self.show_replay();
        true
    }

    pub fn end_replay(&mut self, cx: &mut Cx, bearer: Option<String>) {
        if self.replay.take().is_none() {
            return;
        }
        self.replay_ready.clear();
        if let Some((snapshot, history)) = self.saved.take() {
            self.snapshot = snapshot;
            self.history = history;
        }
        self.note = None;
        if self.active {
            self.look(cx, bearer, true);
        }
    }

    pub fn replay_quotes(&mut self, until: i64, quotes: Vec<(i64, Quote)>) {
        self.replay_ready = quotes
            .iter()
            .filter(|(at, _)| *at == until)
            .map(|(_, quote)| quote.symbol.clone())
            .collect();
        if let Some(replay) = &mut self.replay {
            replay.advance(until, quotes);
            if let Some(why) = replay.problem() {
                self.note = Some(Note::Wrong(why));
            }
        }
        self.show_replay();
    }

    fn show_replay(&mut self) {
        if let Some(replay) = &self.replay {
            self.snapshot = Some(replay.snapshot());
            self.history = replay.history();
        }
    }

    fn replay_command(&mut self, command: Command) -> bool {
        if self.replay.is_none() {
            return self.device_command(command);
        }
        if self.replay.is_some() {
            let snapshot = self.snapshot.as_ref();
            let symbol = match &command {
                Command::Place(ticket) => Some(ticket.symbol.as_str()),
                Command::Close(id, _) | Command::Modify(id, false, _) => snapshot
                    .and_then(|one| one.positions.iter().find(|one| one.ticket == *id))
                    .map(|one| one.symbol.as_str()),
                Command::Cancel(id) | Command::Modify(id, true, _) => snapshot
                    .and_then(|one| one.orders.iter().find(|one| one.ticket == *id))
                    .map(|one| one.symbol.as_str()),
                Command::Reset | Command::SetBeTrigger(_, _) | Command::SetPartialTargets(_, _) => {
                    None
                }
            };
            if symbol.is_some_and(|symbol| !self.replay_ready.contains(symbol)) {
                self.note = Some(Note::Wrong(Refusal::NoPrice));
                return true;
            }
        }
        let Some(replay) = &mut self.replay else {
            return false;
        };
        self.note = Some(match replay.submit(command) {
            Ok(()) => Note::Sent,
            Err(why) => Note::Wrong(why),
        });
        self.show_replay();
        true
    }

    pub fn wants_renewal(&self) -> bool {
        self.wants_renewal
    }

    pub fn renewed(&mut self, cx: &mut Cx, bearer: Option<String>) {
        self.wants_renewal = false;
        if self.active {
            self.look(cx, bearer.clone(), true);
            self.feed(cx, bearer);
        }
    }

    pub fn is_replay(&self) -> bool {
        self.replay.is_some()
    }

    /// Polls while `on`, and asks at once when it turns on.
    pub fn set_active(&mut self, cx: &mut Cx, on: bool, wants: Wants, bearer: Option<String>) {
        let depth_changed = wants.depth != self.wants.depth;
        let changed = wants != self.wants;
        self.wants = wants;
        match on && self.replay.is_none() {
            true => self.watch_stream.want(cx, &self.wants.ticks),
            false => self.watch_stream.stop(cx),
        }
        if depth_changed || !on {
            self.asking_depth = None;
            self.depth_direct = false;
            if depth_changed {
                self.depth.clear();
            }
        }
        if on == self.active {
            if changed && on {
                self.feed(cx, bearer);
            }
            return;
        }
        self.active = on;
        cx.stop_timer(self.timer);
        if !on {
            // Nobody looks: the connector stops pushing the account.
            self.live.stop(cx);
        }
        if on {
            self.timer = cx.start_interval(REFRESH_EVERY / 2.0);
            self.look(cx, bearer.clone(), true);
            self.feed(cx, bearer);
        }
    }

    /// Forgets the account of someone who signed out or in.
    pub fn change_account(&mut self, cx: &mut Cx, bearer: Option<String>) {
        if self.replay.is_some() {
            self.replay_ready.clear();
            self.replay = Some(ReplayPaper::default());
            self.saved = None;
            self.note = None;
            self.show_replay();
            return;
        }
        self.snapshot = None;
        self.history.clear();
        self.journal.clear();
        self.trade_accounts.clear();
        self.target_instance = None;
        self.symbol_route = None;
        self.summary_at = 0.0;
        self.note = None;
        self.wants_renewal = false;
        self.paper_fallback_tried = false;
        if self.active {
            self.look(cx, bearer.clone(), true);
            self.feed(cx, bearer);
        }
    }

    fn look(&mut self, cx: &mut Cx, bearer: Option<String>, history: bool) {
        if self.replay.is_some() {
            return;
        }
        self.follow_live(cx, bearer.clone());
        if self.device_active() {
            self.show_device();
            return;
        }
        let inst = self.target_instance.clone();
        // What the connector pushes stands in for reading; the first read (and a switch)
        // still asks, and so does a host without the socket.
        // Only when the socket follows this account: it may carry a list's prices alone.
        let traded_live = inst.as_deref().is_some_and(|id| id.starts_with("conn:"));
        let pushed = traded_live && self.live.live() && !self.switching && !history;
        if self.asking.is_none() && !pushed {
            let path = match inst.as_deref() {
                Some(id) if id.starts_with("conn:") => {
                    format!("/api/connector/{}/mt5/state", &id[5..])
                }
                Some(id) => format!("/api/trading/instances/{id}/state"),
                None => "/api/trading/state".into(),
            };
            self.asking = Some(self.core.get(cx, &path, bearer.clone()));
        } else if history {
            self.look_again = true;
        }
        if history && self.asking_history.is_none() {
            let path = match inst.as_deref() {
                Some(id) if id.starts_with("conn:") => {
                    format!("/api/connector/{}/mt5/history", &id[5..])
                }
                Some(id) => format!("/api/trading/instances/{id}/history"),
                None => "/api/trading/history".into(),
            };
            let call = self.core.get(cx, &path, bearer.clone());
            self.asking_history = Some(call);
        }
        let login = self.snapshot.as_ref().map(|one| one.account.login);
        if let Some(login) = login.filter(|_| history && self.wants.journal) {
            if self.asking_journal.is_none() {
                let path = format!("/api/trading/journal?accountId={login}&limit=200");
                self.asking_journal = Some(self.core.get(cx, &path, bearer.clone()));
            }
        }
        let summary_due = self.summary_at == 0.0 || Cx::time_now() - self.summary_at > 15.0;
        if bearer.is_some() && self.asking_summary.is_none() && summary_due {
            self.summary_at = Cx::time_now();
            self.asking_summary = Some(self.core.get(cx, "/api/trading/summary", bearer.clone()));
        }
        self.maybe_resolve_route(cx, bearer);
    }

    pub fn set_personal_accounts(&mut self, accounts: Vec<TradeAccount>) {
        self.personal_accounts = accounts;
        if self.target_instance.as_ref().is_some_and(|id| {
            !self
                .all_trade_accounts()
                .iter()
                .any(|a| &a.instance_id == id)
        }) {
            self.target_instance = None;
            self.symbol_route = None;
        }
    }

    pub fn all_trade_accounts(&self) -> Vec<TradeAccount> {
        let mut all = self.trade_accounts.clone();
        for one in &self.personal_accounts {
            if !all.iter().any(|a| a.instance_id == one.instance_id) {
                all.push(one.clone());
            }
        }
        all
    }

    pub fn connector_symbols_for(&self, inst: &str) -> &[String] {
        self.connector_symbols.get(inst).map_or(&[], Vec::as_slice)
    }

    pub fn connector_mapping_for(&self, inst: &str, data_symbol: &str) -> Option<&str> {
        self.connector_mappings
            .get(&(inst.to_string(), data_symbol.to_string()))
            .map(String::as_str)
            .or_else(|| {
                self.symbol_route
                    .as_ref()
                    .filter(|r| {
                        r.instance_id == inst
                            && r.data_symbol == data_symbol
                            && !r.trade_symbol.is_empty()
                    })
                    .map(|r| r.trade_symbol.as_str())
            })
    }

    pub fn trade_symbol_for(&self, data_symbol: &str) -> Option<&str> {
        if let Some(inst) = self.target_instance.as_deref() {
            if let Some(mapped) = self.connector_mapping_for(inst, data_symbol) {
                return Some(mapped);
            }
            if let Some(bare) = inst.strip_prefix("conn:") {
                if let Some(mapped) = self.connector_mapping_for(bare, data_symbol) {
                    return Some(mapped);
                }
            }
        }
        self.symbol_route
            .as_ref()
            .filter(|r| r.data_symbol == data_symbol && !r.trade_symbol.is_empty())
            .map(|r| r.trade_symbol.as_str())
    }

    /// Updates open positions' current price, unrealized P&L, and account equity on every live
    /// market tick so Positions, Total P&L, Trade Levels, and Cluster update without polling lag.
    pub fn apply_live_tick(
        &mut self,
        symbol: &str,
        bid: f64,
        ask: f64,
        value_per_price: f64,
    ) -> bool {
        if self.replay.is_some() || bid <= 0.0 || ask <= 0.0 {
            return false;
        }
        let mapped_trade = self.trade_symbol_for(symbol).map(str::to_string);
        let Some(snapshot) = self.snapshot.as_mut() else {
            return false;
        };
        if snapshot.positions.is_empty() {
            return false;
        }
        let target_short = symbol.rsplit(':').next().unwrap_or(symbol);
        let mut updated = false;
        for pos in &mut snapshot.positions {
            let pos_short = pos.symbol.rsplit(':').next().unwrap_or(&pos.symbol);
            let same = pos_short.eq_ignore_ascii_case(target_short)
                || pos_short
                    .to_ascii_uppercase()
                    .starts_with(&target_short.to_ascii_uppercase())
                || target_short
                    .to_ascii_uppercase()
                    .starts_with(&pos_short.to_ascii_uppercase())
                || mapped_trade.as_deref().is_some_and(|m| {
                    let m_short = m.rsplit(':').next().unwrap_or(m);
                    pos.symbol.eq_ignore_ascii_case(m) || pos_short.eq_ignore_ascii_case(m_short)
                });
            if !same {
                continue;
            }
            let live_price = if pos.long { bid } else { ask };
            if (live_price - pos.current).abs() < 1e-10 {
                continue;
            }
            let sign = if pos.long { 1.0 } else { -1.0 };
            let prev_move = (pos.current - pos.entry) * sign;
            let per_price = if prev_move.abs() > 1e-8 && pos.profit.abs() > 1e-8 {
                (pos.profit / prev_move).abs()
            } else if value_per_price > 0.0 {
                value_per_price * pos.quantity
            } else {
                0.0
            };
            pos.current = live_price;
            if per_price > 0.0 {
                pos.profit = (live_price - pos.entry) * sign * per_price;
            }
            updated = true;
        }
        if updated {
            let total_pnl: f64 = snapshot.positions.iter().map(|p| p.profit).sum();
            snapshot.account.equity = snapshot.account.balance + total_pnl;
        }
        updated
    }

    /// How far the chart's price of `symbol` is from the trading account's own price, when an
    /// MT5 of the person's own is the target and its price is known.
    pub fn price_gap(&self, symbol: &str, chart: f64) -> Option<f64> {
        self.target_instance.as_ref()?;
        let traded = self.trade_symbol_for(symbol)?;
        let short = |name: &str| name.rsplit(':').next().unwrap_or(name).to_ascii_uppercase();
        let wanted = short(traded);
        let account = self
            .marks
            .iter()
            .find(|(name, _)| short(name) == wanted)
            .map(|(_, price)| *price)?;
        Some(chart - account)
    }

    fn gap_refused(&mut self, symbol: &str, quote: Option<(f64, f64)>) -> bool {
        let Some((bid, ask)) = quote else {
            return false;
        };
        let chart = (bid + ask) / 2.0;
        let far = self
            .price_gap(symbol, chart)
            .is_some_and(|gap| trading::too_far(chart, chart - gap));
        if far {
            self.note = Some(Note::Wrong(Refusal::PriceGap));
        }
        far
    }

    pub fn route_ready(&self, symbol: &str) -> bool {
        let Some(inst) = self.target_instance.as_deref() else {
            return true;
        };
        self.symbol_route.as_ref().is_some_and(|r| {
            r.instance_id == inst && r.data_symbol == symbol && !r.trade_symbol.is_empty()
        })
    }

    pub fn select_target_instance(
        &mut self,
        cx: &mut Cx,
        instance_id: Option<String>,
        bearer: Option<String>,
    ) {
        if self.target_instance != instance_id {
            if self.kept.store.is_loaded() {
                self.kept.settled = true;
                match &instance_id {
                    Some(id) => self.kept.store.save(cx, id.as_bytes()),
                    None => self.kept.store.clear(cx),
                }
            }
            self.target_instance = instance_id;
            self.symbol_route = None;
            // One account on the chart at a time: what the last one had goes now, and an answer
            // still on its way for it is not taken for the new one.
            self.asking = None;
            self.asking_history = None;
            self.snapshot = None;
            self.history.clear();
            self.marks.clear();
            self.maybe_resolve_route(cx, bearer.clone());
            self.look(cx, bearer, true);
        }
    }

    fn resolve_connector_symbol(&mut self, inst: &str, data_sym: &str) {
        let key = (inst.to_string(), data_sym.to_string());
        let symbols = self
            .connector_symbols
            .get(inst)
            .cloned()
            .unwrap_or_default();
        let raw_short = data_sym.rsplit(':').next().unwrap_or(data_sym).trim();
        // The names most like the chart's first (USTEC for NAS100, XAUUSD.r for XAUUSD).
        let mut candidates: Vec<String> = symbols
            .iter()
            .filter(|one| symbol_match::likeness(raw_short, one) < 3)
            .cloned()
            .collect();
        candidates.sort_by_key(|one| (symbol_match::likeness(raw_short, one), one.len()));
        candidates.truncate(8);
        if candidates.is_empty() && !symbols.is_empty() {
            candidates = symbols.iter().take(6).cloned().collect();
        }
        let chosen = match self.connector_mappings.get(&key) {
            Some(saved) => saved.clone(),
            None => symbol_match::best(raw_short, &symbols)
                .cloned()
                .unwrap_or_default(),
        };
        let error = if chosen.is_empty() && !symbols.is_empty() {
            Some("No matching symbol".into())
        } else {
            None
        };
        self.symbol_route = Some(SymbolRoute {
            instance_id: inst.to_string(),
            data_symbol: data_sym.to_string(),
            trade_symbol: chosen,
            candidates,
            error,
        });
    }

    pub fn maybe_resolve_route(&mut self, cx: &mut Cx, bearer: Option<String>) {
        let (Some(inst), Some(bearer)) = (self.target_instance.clone(), bearer) else {
            return;
        };
        let sym = self.wants.active_symbol.clone();
        if sym.is_empty() {
            return;
        }
        let already = self
            .symbol_route
            .as_ref()
            .is_some_and(|r| r.instance_id == inst && r.data_symbol == sym);
        if already {
            return;
        }
        if let Some(cid) = inst.strip_prefix("conn:") {
            if self.connector_symbols.contains_key(&inst) {
                self.resolve_connector_symbol(&inst, &sym);
            } else if self.asking_conn_symbols.is_none() {
                let path = format!("/api/connector/{cid}/market/symbols");
                let call = self.core.get_market(cx, &path, Some(bearer));
                self.asking_conn_symbols = Some((call, inst));
            }
            return;
        }
        if self.asking_resolve.is_some() {
            return;
        }
        let encoded = encode_query(&sym);
        let path = format!("/api/trading/copy/mapping/{inst}/resolve?symbol={encoded}");
        let call = self.core.get(cx, &path, Some(bearer));
        self.asking_resolve = Some((call, inst, sym));
    }

    pub fn suggest_symbol_mapping(
        &mut self,
        cx: &mut Cx,
        data_symbol: &str,
        bearer: Option<String>,
    ) {
        let (Some(inst), Some(bearer)) = (self.target_instance.clone(), bearer) else {
            return;
        };
        if let Some(cid) = inst.strip_prefix("conn:") {
            if self.connector_symbols.contains_key(&inst) {
                self.resolve_connector_symbol(&inst, data_symbol);
            } else if self.asking_conn_symbols.is_none() {
                let path = format!("/api/connector/{cid}/market/symbols");
                let call = self.core.get_market(cx, &path, Some(bearer));
                self.asking_conn_symbols = Some((call, inst));
            }
            return;
        }
        let body = serde_json::to_vec(&json!({ "symbols": [data_symbol] })).unwrap_or_default();
        let path = format!("/api/trading/copy/mapping/{inst}/suggest");
        let call = self
            .core
            .send(cx, HttpMethod::POST, &path, body, Some(bearer));
        self.asking_suggest = Some((call, inst, data_symbol.to_string()));
    }

    pub fn confirm_symbol_mapping(
        &mut self,
        cx: &mut Cx,
        data_symbol: &str,
        trade_symbol: &str,
        bearer: Option<String>,
    ) {
        let (Some(inst), Some(bearer)) = (self.target_instance.clone(), bearer) else {
            return;
        };
        if inst.starts_with("conn:") {
            self.connector_mappings.insert(
                (inst.clone(), data_symbol.to_string()),
                trade_symbol.to_string(),
            );
            self.resolve_connector_symbol(&inst, data_symbol);
            return;
        }
        let body = serde_json::to_vec(&json!({
            "dataSymbol": data_symbol,
            "tradeSymbol": trade_symbol,
        }))
        .unwrap_or_default();
        let path = format!("/api/trading/copy/mapping/{inst}/confirm");
        self.changing = Some(
            self.core
                .send(cx, HttpMethod::POST, &path, body, Some(bearer)),
        );
        self.symbol_route = None;
    }

    /// The socket of the user's own MT5: the account traded on it, and the prices of the list's
    /// rows from that connector (from the first connector in the list when no account of one
    /// is traded), pushed every few seconds rather than read one by one.
    fn follow_live(&mut self, cx: &mut Cx, bearer: Option<String>) {
        let traded = self
            .target_instance
            .as_deref()
            .and_then(|id| id.strip_prefix("conn:"))
            .filter(|_| !self.device_active())
            .map(str::to_string);
        let listed = |ticks: &[String]| {
            ticks
                .iter()
                .find_map(|one| direct_feed::connector_symbol(one))
                .map(|(connector, _)| connector.to_string())
        };
        let Some(connector) = traded.clone().or_else(|| listed(&self.wants.ticks)) else {
            self.live.stop(cx);
            return;
        };
        if !self.active {
            self.live.stop(cx);
            return;
        }
        let codes: Vec<String> = self
            .wants
            .ticks
            .iter()
            .filter_map(|one| direct_feed::connector_symbol(one))
            .filter(|(one, _)| *one == connector)
            .map(|(_, code)| code.to_string())
            .collect();
        let state = traded.is_some();
        self.live
            .follow_paced(cx, &connector, (codes, true), state, bearer);
    }

    /// The order book every beat, one watched symbol after another, news now and then.
    fn feed(&mut self, cx: &mut Cx, bearer: Option<String>) {
        if self.replay.is_some() {
            return;
        }
        // A host without paper accounts keeps no MT5 order books or news either;
        // Binance order books are read straight from Binance's public REST API.
        let hosted = !self.device_active();
        if let Some(symbol) = self.wants.depth.clone() {
            if self.asking_depth.is_none() {
                if let Some(url) = direct_feed::depth_url(&symbol, direct_feed::DEPTH_LIMIT) {
                    self.depth_direct = true;
                    self.asking_depth = Some(self.feeds.get_outside(cx, &url));
                } else if hosted {
                    self.depth_direct = false;
                    let encoded = encode_query(&symbol);
                    let path = format!("/api/mt5/depth/{encoded}");
                    self.asking_depth = Some(self.feeds.get(cx, &path, bearer.clone()));
                }
            }
        }
        // News does not depend on where trades run. Native apps ask the calendar's feed from
        // the user's own device (it limits each address, and hosts share theirs); when that
        // fails, and always on the Web (the feed allows no pages), the host's copy.
        let due = self.news_at == 0.0 || Cx::time_now() - self.news_at > NEWS_EVERY;
        if self.wants.news && self.asking_news.is_none() && (due || self.news_from_host) {
            self.news_at = Cx::time_now();
            let web = matches!(cx.os_type(), OsType::Web(_));
            let call = if web || self.news_from_host {
                self.news_from_host = false;
                self.news_direct = false;
                self.feeds
                    .get(cx, "/api/market/forex-factory", bearer.clone())
            } else {
                self.news_direct = true;
                self.feeds
                    .get_feed(cx, NEWS_FEED, "https://www.forexfactory.com/")
            };
            self.asking_news = Some(call);
        }
        // Rows whose prices Binance already pushes are not asked for, once they have one.
        let symbols: Vec<String> = self
            .wants
            .ticks
            .iter()
            .filter(|one| !(self.watch_stream.covers(one) && self.ticks.contains_key(*one)))
            .cloned()
            .collect();
        if !symbols.is_empty() && self.asking_ticks.len() < 2 {
            let first = (self.beat as usize * 2) % symbols.len();
            for symbol in symbols
                .iter()
                .cycle()
                .skip(first)
                .take(2.min(symbols.len()))
            {
                if self.asking_ticks.iter().any(|(_, one)| one == symbol) {
                    continue;
                }
                // A connector's prices are pushed through the host's socket; read one by one
                // only from a host without it. A host without prices of its own is not asked
                // every second for nothing.
                let binance = direct_feed::book_ticker_url(symbol).is_some();
                let connector = direct_feed::connector_tick_path(symbol);
                if connector.is_some() && !self.live.unavailable()
                    || (!binance && connector.is_none() && self.no_host_ticks)
                {
                    continue;
                }
                // Binance prices come from Binance, never through the host.
                let call = match (direct_feed::book_ticker_url(symbol), connector) {
                    (Some(url), _) => self.feeds.get_outside(cx, &url),
                    (None, Some(path)) => self.feeds.get(cx, &path, bearer.clone()),
                    (None, None) => {
                        let path = format!("/api/market/tick/{symbol}");
                        self.feeds.get(cx, &path, bearer.clone())
                    }
                };
                self.asking_ticks.push((call, symbol.clone()));
            }
        }
    }
}

fn encode_query(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}
