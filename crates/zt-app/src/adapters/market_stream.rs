//! The live price stream of Core, `/ws/market`: one socket for one symbol, opened again by
//! itself after a break. It only listens; nothing it sends can place an order.
use super::connector_live::{ConnectorLive, Push};
use super::core::CoreClient;
use super::{core::Answer, transport::CallId};
use makepad_widgets::makepad_platform::makepad_network::{
    HttpRequest, NetworkResponse, WsMessage, WsSend,
};
use makepad_widgets::*;
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{atomic::AtomicBool, Arc};
use zt_application::direct_feed;
use zt_core::series::live_candle::subscription;

/// Keeps our ids apart from sockets Makepad opens itself.
const ID_TAG: u64 = 0x5a55 << 40;
/// Another number for each socket, so late messages of an old one are known.
static OPENED: AtomicU64 = AtomicU64::new(1);
const RETRY_SECONDS: f64 = 1.0;
/// Core says something at least every five seconds; a socket quiet for longer is stuck.
const QUIET_SECONDS: f64 = 10.0;
/// How often the price of the user's own MT5 is read through their connector.
const CONNECTOR_SECONDS: f64 = 0.5;
/// Backup HTTP tick interval while a Core/Connector WebSocket is connecting or recovering.
const BACKUP_SECONDS: f64 = 1.5;

#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
struct OpenAttempt {
    retired: AtomicBool,
    failed: AtomicBool,
}

#[derive(Default)]
pub struct MarketStream {
    socket: Option<LiveId>,
    symbol: String,
    bearer: Option<String>,
    retry: Timer,
    watch: Timer,
    heard: f64,
    #[cfg(not(target_arch = "wasm32"))]
    opening: Arc<AtomicBool>,
    #[cfg(not(target_arch = "wasm32"))]
    attempt: Option<Arc<OpenAttempt>>,
    /// When the socket was asked for and whether it has spoken yet, for the network log.
    asked: f64,
    spoke: bool,
    /// The user's own MT5: its connector pushes the price through the host's socket.
    live: Option<ConnectorLive>,
    /// The host has no such socket: the price is read again and again through it instead.
    no_live: bool,
    poller: Option<Poller>,
    /// Parallel HTTP tick seed & failover while WebSocket is connecting or recovering.
    backup: Option<Poller>,
    /// Live Binance `@depth` diff updates queued for the active symbol's Heatmap.
    depth_diffs: Vec<StreamDepthDiff>,
    /// A liquidity heatmap shows the symbol: Binance sends its book's changes too.
    depth: bool,
}

/// One queued Binance `@depth` diff: `(symbol, time_secs, bids, asks)`.
pub type StreamDepthDiff = (String, i64, Vec<(f64, f64)>, Vec<(f64, f64)>);

struct Poller {
    core: CoreClient,
    path: String,
    every: Timer,
    call: Option<CallId>,
}

impl MarketStream {
    /// Drains live Binance `@depth` diffs received since the last call.
    pub fn take_depth_diffs(&mut self) -> Vec<StreamDepthDiff> {
        std::mem::take(&mut self.depth_diffs)
    }

    /// Whether the book's changes are wanted; Binance's socket is opened again to add or
    /// drop them, everything else is unchanged.
    pub fn set_depth(&mut self, cx: &mut Cx, on: bool) {
        if self.depth == on {
            return;
        }
        self.depth = on;
        if !on {
            self.depth_diffs.clear();
        }
        if !self.symbol.is_empty() && direct_feed::stream_url(&self.symbol, on).is_some() {
            self.close(cx);
            self.open(cx);
        }
    }

    /// Listens to `symbol` from now on, as the account of `bearer` or as a guest.
    pub fn follow(&mut self, cx: &mut Cx, symbol: &str, bearer: Option<String>) {
        self.stop(cx);
        self.symbol = symbol.to_string();
        self.bearer = bearer;
        self.open(cx);
        self.watch = cx.start_interval(QUIET_SECONDS / 3.0);
    }

    /// Reconnect with a renewed proof without reloading candle history/viewport.
    pub fn renewed(&mut self, cx: &mut Cx, bearer: Option<String>) {
        if self.bearer == bearer {
            return;
        }
        self.bearer = bearer;
        if !self.symbol.is_empty() {
            self.close(cx);
            self.open(cx);
        }
    }

    fn retry_later(&mut self, cx: &mut Cx) {
        cx.stop_timer(self.retry);
        self.retry = cx.start_timeout(RETRY_SECONDS);
    }

    pub fn stop(&mut self, cx: &mut Cx) {
        cx.stop_timer(self.retry);
        cx.stop_timer(self.watch);
        self.symbol.clear();
        self.close(cx);
    }

    pub fn symbol(&self) -> &str {
        &self.symbol
    }

    fn stop_backup(&mut self, cx: &mut Cx) {
        if let Some(mut backup) = self.backup.take() {
            cx.stop_timer(backup.every);
            if let Some(call) = backup.call.take() {
                backup.core.cancel(cx, call);
            }
        }
    }

    /// Starts an immediate HTTP tick request plus periodic failover until the WebSocket delivers.
    fn start_backup(&mut self, cx: &mut Cx) {
        if self.backup.is_some()
            || self.symbol.is_empty()
            || direct_feed::stream_url(&self.symbol, false).is_some()
        {
            return;
        }
        let path = direct_feed::tick_path(&self.symbol);
        let mut poller = Poller {
            core: CoreClient::default(),
            path,
            every: cx.start_interval(BACKUP_SECONDS),
            call: None,
        };
        poller.call = Some(poller.core.get(cx, &poller.path, self.bearer.clone()));
        self.backup = Some(poller);
    }

    fn close(&mut self, cx: &mut Cx) {
        if let Some(mut live) = self.live.take() {
            live.stop(cx);
        }
        if let Some(mut poller) = self.poller.take() {
            cx.stop_timer(poller.every);
            if let Some(call) = poller.call.take() {
                poller.core.cancel(cx, call);
            }
        }
        self.stop_backup(cx);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(attempt) = self.attempt.take() {
            attempt.retired.store(true, Ordering::SeqCst);
        }
        if let Some(socket) = self.socket.take() {
            let _ = cx.net.ws_close(socket);
        }
    }

    fn open(&mut self, cx: &mut Cx) {
        cx.stop_timer(self.retry);
        self.retry = Timer::default();
        if let Some((connector, code)) = direct_feed::connector_symbol(&self.symbol) {
            if !self.no_live {
                self.heard = Cx::monotonic_now();
                let mut live = ConnectorLive::default();
                let follows = vec![code.to_string()];
                live.follow(cx, connector, follows, false, self.bearer.clone());
                self.live = Some(live);
                // Seed Bid/Ask immediately over HTTP so trading UI never waits for WS handshake.
                self.start_backup(cx);
                return;
            }
        }
        if let Some(path) = direct_feed::connector_tick_path(&self.symbol) {
            self.heard = Cx::monotonic_now();
            let mut poller = Poller {
                core: CoreClient::default(),
                path,
                every: cx.start_interval(CONNECTOR_SECONDS),
                call: None,
            };
            poller.call = Some(poller.core.get(cx, &poller.path, self.bearer.clone()));
            self.poller = Some(poller);
            return;
        }
        // Binance is heard straight from Binance, as its own pages do.
        let outside = direct_feed::stream_url(&self.symbol, self.depth);
        let Some(base) = outside.clone().or_else(|| socket_base(cx)) else {
            return;
        };
        // Do not accumulate new blocked connect workers on every watchdog tick.
        #[cfg(not(target_arch = "wasm32"))]
        if self.opening.swap(true, Ordering::SeqCst) {
            self.retry_later(cx);
            return;
        }
        // Seed Bid/Ask immediately over HTTP for Core/MT5 symbols while WS connects.
        if outside.is_none() {
            self.start_backup(cx);
        }
        let socket = LiveId(ID_TAG | OPENED.fetch_add(1, Ordering::Relaxed));
        self.socket = Some(socket);
        self.asked = Cx::monotonic_now();
        self.spoke = false;
        note("ws open", self.asked);
        self.heard = Cx::monotonic_now();
        // A browser cannot add headers to a socket, so Core takes the proof in the address.
        let proof = self.bearer.as_deref().and_then(|bearer| {
            let token = bearer.trim_start_matches("Bearer ");
            let plain = |byte: u8| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte);
            token.bytes().all(plain).then_some(token)
        });
        let url = match proof {
            _ if outside.is_some() => base,
            Some(token) => format!("{base}/ws/market?access_token={token}"),
            None => format!("{base}/ws/market"),
        };
        let request = HttpRequest::new(url, HttpMethod::GET);
        let net = cx.net.clone();
        // Native platforms connect synchronously inside `ws_open`, which would block the UI thread.
        #[cfg(not(target_arch = "wasm32"))]
        {
            let attempt = Arc::new(OpenAttempt::default());
            self.attempt = Some(attempt.clone());
            let opening = self.opening.clone();
            let result = std::thread::Builder::new()
                .name("zt-market-open".into())
                .spawn(move || {
                    let failed = net.ws_open(socket, request).is_err();
                    // stop/renew/watchdog may have retired this attempt before the
                    // SDK registered it. Close it even when it completed too late.
                    if attempt.retired.load(Ordering::SeqCst) {
                        let _ = net.ws_close(socket);
                    } else if failed {
                        attempt.failed.store(true, Ordering::SeqCst);
                    }
                    opening.store(false, Ordering::SeqCst);
                    SignalToUI::set_ui_signal();
                });
            if result.is_err() {
                self.opening.store(false, Ordering::SeqCst);
                self.close(cx);
                self.retry_later(cx);
            }
        }
        #[cfg(target_arch = "wasm32")]
        if net.ws_open(socket, request).is_err() {
            self.close(cx);
            self.retry_later(cx);
        }
    }

    /// The texts that arrived, in order. Asks for a new socket when this one broke.
    pub fn poll(&mut self, cx: &mut Cx, event: &Event) -> Vec<String> {
        #[cfg(not(target_arch = "wasm32"))]
        if self
            .attempt
            .as_ref()
            .is_some_and(|a| a.failed.swap(false, Ordering::SeqCst))
        {
            note("ws open failed", self.asked);
            self.close(cx);
            self.retry_later(cx);
        }
        if self.retry.is_event(event).is_some() && !self.symbol.is_empty() {
            self.close(cx);
            self.open(cx);
        }
        let quiet = Cx::monotonic_now() - self.heard > QUIET_SECONDS;
        let resumed = matches!(event, Event::Resume)
            && Cx::monotonic_now() - self.heard > QUIET_SECONDS / 3.0;
        if (self.watch.is_event(event).is_some() && quiet || resumed)
            && !self.symbol.is_empty()
            && self.socket.is_some()
        {
            self.close(cx);
            self.open(cx);
        }
        let mut texts = Vec::new();
        if let Some(backup) = &mut self.backup {
            if backup.every.is_event(event).is_some() && backup.call.is_none() {
                backup.call = Some(backup.core.get(cx, &backup.path, self.bearer.clone()));
            }
            for (call, answer) in backup.core.poll(event) {
                if Some(call) != backup.call {
                    continue;
                }
                backup.call = None;
                if let Ok(Answer { status: 200, body }) = answer {
                    texts.extend(direct_feed::connector_tick_text(&body, &self.symbol));
                }
            }
        }
        if let Some(live) = &mut self.live {
            let pushes = live.poll(cx, event);
            if live.unavailable() {
                // This host relays requests only: read the price as before.
                self.no_live = true;
                self.close(cx);
                self.open(cx);
                return texts;
            }
            let code = direct_feed::connector_symbol(&self.symbol).map(|(_, code)| code);
            let mut got_tick = false;
            for push in pushes {
                if let Push::Tick { symbol, data } = push {
                    if Some(symbol.as_str()) != code {
                        continue;
                    }
                    self.heard = Cx::monotonic_now();
                    got_tick = true;
                    texts.extend(direct_feed::connector_tick_text(&data, &self.symbol));
                }
            }
            if got_tick {
                self.stop_backup(cx);
            }
            return texts;
        }
        if let Some(poller) = &mut self.poller {
            if poller.every.is_event(event).is_some() && poller.call.is_none() {
                poller.call = Some(poller.core.get(cx, &poller.path, self.bearer.clone()));
            }
            for (call, answer) in poller.core.poll(event) {
                if Some(call) != poller.call {
                    continue;
                }
                poller.call = None;
                if let Ok(Answer { status: 200, body }) = answer {
                    self.heard = Cx::monotonic_now();
                    texts.extend(direct_feed::connector_tick_text(&body, &self.symbol));
                }
            }
            return texts;
        }
        let Event::NetworkResponses(responses) = event else {
            return texts;
        };
        for response in responses {
            match response {
                NetworkResponse::WsOpened { socket_id } if Some(*socket_id) == self.socket => {
                    note("ws opened", self.asked);
                    if direct_feed::stream_url(&self.symbol, false).is_some() {
                        continue;
                    }
                    let wish = WsSend::Text(subscription(&self.symbol));
                    if cx.net.ws_send(*socket_id, wish).is_err() {
                        self.close(cx);
                        self.retry_later(cx);
                    }
                }
                NetworkResponse::WsMessage {
                    socket_id,
                    message: WsMessage::Text(text),
                } if Some(*socket_id) == self.socket => {
                    self.heard = Cx::monotonic_now();
                    if !self.spoke {
                        self.spoke = true;
                        note("ws first message", self.asked);
                    }
                    if direct_feed::stream_url(&self.symbol, false).is_some() {
                        let now = (Cx::time_now() * 1_000.0) as i64;
                        if let Some(tick) = direct_feed::tick_text(text, &self.symbol, now) {
                            texts.push(tick);
                        } else if let Some((bids, asks)) = direct_feed::parse_depth_diff(text) {
                            self.depth_diffs
                                .push((self.symbol.clone(), now / 1_000, bids, asks));
                        }
                    } else {
                        if text.contains("\"MarketTick\"") {
                            self.stop_backup(cx);
                        }
                        texts.push(text.clone());
                    }
                }
                NetworkResponse::WsClosed { socket_id }
                | NetworkResponse::WsError { socket_id, .. }
                    if Some(*socket_id) == self.socket =>
                {
                    note("ws closed or failed", self.asked);
                    self.close(cx);
                    self.start_backup(cx);
                    self.retry_later(cx);
                }
                _ => {}
            }
        }
        texts
    }
}

/// `ws://` or `wss://` and the server: the page's own in a browser, Core's address elsewhere.
fn note(what: &str, since: f64) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let ms = ((Cx::monotonic_now() - since) * 1000.0) as u64;
        crate::adapters::transport::net_note(&format!("{ms:>7}ms {what}"));
    }
    #[cfg(target_arch = "wasm32")]
    let _ = (what, since);
}

fn socket_base(cx: &Cx) -> Option<String> {
    if let OsType::Web(page) = cx.os_type() {
        let secure = page.protocol.starts_with("https");
        let scheme = if secure { "wss" } else { "ws" };
        return Some(format!("{scheme}://{}", page.host));
    }
    let core = CoreClient::default();
    core.base()
        .strip_prefix("http")
        .map(|rest| format!("ws{rest}"))
}
