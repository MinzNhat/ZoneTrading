//! The live socket of one of the user's connectors, `/ws/connector/{id}`: the connector pushes
//! the prices and the account the app follows, only when they change. One socket costs the
//! host one request, where reading the same things every second cost thousands.
//!
//! A host without this socket (Core relays connectors by request only) refuses it before it
//! opens; the owner then reads as before ([`ConnectorLive::unavailable`]). It only listens:
//! nothing it sends can place an order.
use super::core::CoreClient;
use makepad_widgets::makepad_platform::makepad_network::{
    HttpRequest, NetworkResponse, WsMessage, WsSend,
};
use makepad_widgets::*;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{atomic::AtomicBool, Arc};

/// Keeps these ids apart from Makepad's own sockets and the market streams'.
const ID_TAG: u64 = 0x5a56 << 40;
static OPENED: AtomicU64 = AtomicU64::new(1);
const RETRY_SECONDS: f64 = 1.5;
/// Fast retry when no message has arrived yet so unsupported hosts fall back quickly.
const EARLY_RETRY_SECONDS: f64 = 0.35;
/// The connector says something at least every twenty seconds while watched.
const QUIET_SECONDS: f64 = 60.0;

/// What the connector pushed.
pub enum Push {
    /// The answer of `market/tick/{symbol}`.
    Tick { symbol: String, data: Vec<u8> },
    /// The answer of `mt5/state`.
    State(Vec<u8>),
    /// The connector went off the line.
    Offline,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
struct OpenAttempt {
    retired: AtomicBool,
    failed: AtomicBool,
}

#[derive(Default)]
pub struct ConnectorLive {
    connector: String,
    ticks: Vec<String>,
    state: bool,
    /// The ticks are a list's rows, not a chart's: the host has them pushed only every few
    /// seconds, as each push costs it.
    slow: bool,
    bearer: Option<String>,
    socket: Option<LiveId>,
    opened: bool,
    /// Once a message arrived, a break is tried again; repeated breaks with no message
    /// mean the host has no watch socket (Windows emits WsOpened before a 404 handshake fails).
    ever_heard: bool,
    early_breaks: u8,
    unavailable: bool,
    retry: Timer,
    watch: Timer,
    heard: f64,
    #[cfg(not(target_arch = "wasm32"))]
    attempt: Option<Arc<OpenAttempt>>,
}

impl ConnectorLive {
    /// Follows `ticks` (the broker's own names) and, with `state`, the account of `connector`.
    pub fn follow(
        &mut self,
        cx: &mut Cx,
        connector: &str,
        ticks: Vec<String>,
        state: bool,
        bearer: Option<String>,
    ) {
        self.follow_paced(cx, connector, (ticks, false), state, bearer);
    }

    /// As [`Self::follow`]; with `ticks.1` the ticks are only a list's rows, pushed slowly.
    pub fn follow_paced(
        &mut self,
        cx: &mut Cx,
        connector: &str,
        (ticks, slow): (Vec<String>, bool),
        state: bool,
        bearer: Option<String>,
    ) {
        let same =
            !self.connector.is_empty() && self.connector == connector && self.bearer == bearer;
        if same {
            // Told only when it changes: each message wakes the host's side of the socket.
            if self.ticks != ticks || self.state != state || self.slow != slow {
                self.ticks = ticks;
                self.state = state;
                self.slow = slow;
                self.tell(cx);
            }
            return;
        }
        self.ticks = ticks;
        self.state = state;
        self.slow = slow;
        self.stop(cx);
        self.connector = connector.to_string();
        self.bearer = bearer;
        self.open(cx);
        self.watch = cx.start_interval(QUIET_SECONDS / 3.0);
    }

    pub fn stop(&mut self, cx: &mut Cx) {
        cx.stop_timer(self.retry);
        cx.stop_timer(self.watch);
        self.close(cx);
        self.connector.clear();
        self.unavailable = false;
        self.ever_heard = false;
        self.early_breaks = 0;
    }

    /// The connector it follows; empty when stopped.
    pub fn connector(&self) -> &str {
        &self.connector
    }

    /// The host refused the socket before it opened: read by request instead.
    pub fn unavailable(&self) -> bool {
        self.unavailable
    }

    /// Open and heard from lately: what it pushes stands in for reading.
    pub fn live(&self) -> bool {
        self.opened && Cx::monotonic_now() - self.heard < QUIET_SECONDS
    }

    fn close(&mut self, cx: &mut Cx) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(attempt) = self.attempt.take() {
            attempt.retired.store(true, Ordering::SeqCst);
        }
        if let Some(socket) = self.socket.take() {
            let _ = cx.net.ws_close(socket);
        }
        self.opened = false;
    }

    fn tell(&mut self, cx: &mut Cx) {
        let (Some(socket), true) = (self.socket, self.opened) else {
            return;
        };
        let mut wish = json!({ "follow": self.ticks, "state": self.state });
        if self.slow && !self.ticks.is_empty() {
            wish["slow"] = json!(true);
        }
        let wish = wish.to_string();
        if cx.net.ws_send(socket, WsSend::Text(wish)).is_err() {
            self.broke(cx);
        }
    }

    fn broke(&mut self, cx: &mut Cx) {
        self.close(cx);
        if !self.ever_heard {
            self.early_breaks = self.early_breaks.saturating_add(1);
            if self.early_breaks >= 2 {
                self.unavailable = true;
                cx.stop_timer(self.watch);
                return;
            }
            cx.stop_timer(self.retry);
            self.retry = cx.start_timeout(EARLY_RETRY_SECONDS);
            return;
        }
        cx.stop_timer(self.retry);
        self.retry = cx.start_timeout(RETRY_SECONDS);
    }

    fn open(&mut self, cx: &mut Cx) {
        let Some(base) = socket_base(cx) else {
            self.unavailable = true;
            return;
        };
        let Some(token) = self
            .bearer
            .as_deref()
            .map(|one| one.trim_start_matches("Bearer "))
        else {
            self.unavailable = true;
            return;
        };
        let plain = |byte: u8| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte);
        if !token.bytes().all(plain) || !self.connector.bytes().all(plain) {
            self.unavailable = true;
            return;
        }
        let url = format!(
            "{base}/ws/connector/{}?access_token={token}",
            self.connector
        );
        let socket = LiveId(ID_TAG | OPENED.fetch_add(1, Ordering::Relaxed));
        self.socket = Some(socket);
        self.heard = Cx::monotonic_now();
        let request = HttpRequest::new(url, HttpMethod::GET);
        let net = cx.net.clone();
        // Native platforms connect inside `ws_open`, which would block the UI thread.
        #[cfg(not(target_arch = "wasm32"))]
        {
            let attempt = Arc::new(OpenAttempt::default());
            self.attempt = Some(attempt.clone());
            let started = std::thread::Builder::new()
                .name("zt-connector-open".into())
                .spawn(move || {
                    let failed = net.ws_open(socket, request).is_err();
                    if attempt.retired.load(Ordering::SeqCst) {
                        let _ = net.ws_close(socket);
                    } else if failed {
                        attempt.failed.store(true, Ordering::SeqCst);
                    }
                    SignalToUI::set_ui_signal();
                });
            if started.is_err() {
                self.broke(cx);
            }
        }
        #[cfg(target_arch = "wasm32")]
        if net.ws_open(socket, request).is_err() {
            self.broke(cx);
        }
    }

    /// What arrived, in order.
    pub fn poll(&mut self, cx: &mut Cx, event: &Event) -> Vec<Push> {
        let mut pushes = Vec::new();
        if self.connector.is_empty() || self.unavailable {
            return pushes;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self
            .attempt
            .as_ref()
            .is_some_and(|one| one.failed.swap(false, Ordering::SeqCst))
        {
            self.broke(cx);
            return pushes;
        }
        if self.retry.is_event(event).is_some() {
            self.close(cx);
            self.open(cx);
        }
        let quiet = Cx::monotonic_now() - self.heard > QUIET_SECONDS;
        if self.watch.is_event(event).is_some() && quiet && self.socket.is_some() {
            self.close(cx);
            self.open(cx);
        }
        let Event::NetworkResponses(responses) = event else {
            return pushes;
        };
        for response in responses {
            match response {
                NetworkResponse::WsOpened { socket_id } if Some(*socket_id) == self.socket => {
                    self.opened = true;
                    self.heard = Cx::monotonic_now();
                    self.tell(cx);
                }
                NetworkResponse::WsMessage {
                    socket_id,
                    message: WsMessage::Text(text),
                } if Some(*socket_id) == self.socket => {
                    self.ever_heard = true;
                    self.early_breaks = 0;
                    self.heard = Cx::monotonic_now();
                    pushes.extend(read(text));
                }
                NetworkResponse::WsClosed { socket_id }
                | NetworkResponse::WsError { socket_id, .. }
                    if Some(*socket_id) == self.socket =>
                {
                    self.broke(cx);
                }
                _ => {}
            }
        }
        pushes
    }
}

fn read(text: &str) -> Option<Push> {
    let message: Value = serde_json::from_str(text).ok()?;
    let data = || serde_json::to_vec(&message["data"]).ok();
    match message["push"].as_str()? {
        "tick" => Some(Push::Tick {
            symbol: message["symbol"].as_str()?.to_string(),
            data: data()?,
        }),
        "state" => Some(Push::State(data()?)),
        "offline" => Some(Push::Offline),
        _ => None,
    }
}

/// `ws://` or `wss://` and the host: the page's own in a browser, Core's address elsewhere.
pub(crate) fn socket_base(cx: &Cx) -> Option<String> {
    if let OsType::Web(page) = cx.os_type() {
        let scheme = if page.protocol.starts_with("https") {
            "wss"
        } else {
            "ws"
        };
        return Some(format!("{scheme}://{}", page.host));
    }
    CoreClient::default()
        .base()
        .strip_prefix("http")
        .map(|rest| format!("ws{rest}"))
}
