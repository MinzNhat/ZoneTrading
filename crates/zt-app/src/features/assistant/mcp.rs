//! Zoni through MCP: the person pastes a secret link into their own chat (Claude, ChatGPT…), and
//! while this app is open that chat changes it the way Zoni does: looks, layouts, symbols,
//! workspaces and Pine. The host only relays (`/mcp/{link}` to `/ws/ai`); no key of a model
//! passes through here. The person agreed once, when they made the link, so its calls run
//! without asking again.
use crate::adapters::transport::CallId;
use crate::adapters::{connector_live::socket_base, core::CoreClient};
use makepad_widgets::makepad_platform::makepad_network::{
    HttpMethod, HttpRequest, NetworkResponse, WsMessage, WsSend,
};
use makepad_widgets::*;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{atomic::AtomicBool, Arc};
use zt_assistant::tools::specs;

/// Keeps these ids apart from the connector's and Makepad's own sockets.
const ID_TAG: u64 = 0x5a4d << 40;
static OPENED: AtomicU64 = AtomicU64::new(1);
const FIRST_RETRY: f64 = 3.0;
const LAST_RETRY: f64 = 60.0;
/// What the link's chat may say into the app's own Zoni chat.
pub const SEND_MESSAGE: &str = "send_message";
/// The chat waits for what the person types in the app's own Zoni chat.
const WAIT_FOR_MESSAGE: &str = "wait_for_message";
/// The chat explicitly ends the session and stops listening.
pub const END_SESSION: &str = "end_session";
/// Default wait_for_message timeout (safely under Core's 120s MCP call timeout).
const LISTEN_SECONDS: f64 = 75.0;
const MIN_LISTEN_SECONDS: f64 = 5.0;
const MAX_LISTEN_SECONDS: f64 = 110.0;
const MOST_UNREAD: usize = 20;
/// Answers kept for a socket that is reopening, and calls remembered to spot repeats.
const MOST_HELD: usize = 32;
const MOST_ASKED: usize = 64;
/// A picture goes to the host in parts of at most this much base64, under its message limit.
const IMAGE_PART: usize = 150_000;
/// A chat silent this long after taking a message is no longer shown as working.
const QUIET_SECONDS: f64 = 300.0;
/// After send_message without a follow-up wait_for_message, clear working after this long.
const WORKING_AFTER_SEND: f64 = 20.0;
/// A chat that took a message may think this long between its calls.
const GONE_WORKING: f64 = 120.0;
/// A chat told "no new message" calls again at once; one that does not has stopped.
const GONE_IDLE: f64 = 25.0;
/// Maximum queued MCP mutation commands before rejecting new ones.
pub const MAX_QUEUED_STEPS: usize = 32;

/// Instructions sent to the MCP client on `initialize` (relayed by the host as serverInstructions).
pub const SERVER_INSTRUCTIONS: &str = "\
Act promptly, efficiently, and continuously when controlling or analyzing charts in ZoneTrading via MCP:\n\
1. Acknowledge immediately: right after receiving a request, call send_message with one short sentence saying what you will do (e.g. \"Analyzing XAUUSD multi-timeframe structure…\"), then start acting right away.\n\
2. Save requests & read selectively: do not call get_state or get_chart_context repeatedly when nothing changed. Always narrow pine_reference with `search`.\n\
3. Chart analysis workflow (educational reference only—never investment advice, never promise profit, never urge trading, never place orders):\n\
   a) Call get_chart_context(include_structure: true) once (includes theme, candle_up_color, candle_down_color, bare_symbol, and source).\n\
   b) Call get_candles once bundling all needed timeframes using standard names (e.g. [\"1d\",\"4h\",\"1h\",\"15m\"]). You can also call get_market_structure(timeframes: [\"1d\",\"4h\",\"1h\"]) for multi-timeframe structure in one call.\n\
   c) Send a brief send_message line stating what you are analyzing.\n\
   d) Draw the complete analysis in ONE draw call (with `focus`, <=12 clean items, short labels). Never send one draw call per shape.\n\
      - Default line width is `0.5` (`width: 0.5`) for all lines, levels, zones, paths, and Fibo levels so the chart stays crisp and uncluttered.\n\
      - Anchor BOS, CHoCH, and MSS lines EXACTLY from the broken swing pivot's timestamp and exact high/low price (`t1`, `p1`) to the break candle's timestamp at the same price (`t2`, `p2 = p1`), with `extend_bars: 0`, `textAlign: \"center\"`, and `textPosition: \"above\"` or `\"below\"`. Lines/zones that project forward (PDH/PDL, OB, FVG, liquidity) keep `extend_bars: 15`.\n\
      - Harmonize drawing colors with the user's chart `theme`, `candle_up_color`, and `candle_down_color` from `get_chart_context`: match bullish/demand tones to the chart's up-candle color, bearish/supply tones to the down-candle color, and use clean high-contrast neutrals (soft gold/blue/slate) for FVG, liquidity, and scenarios.\n\
      - When analyzing lower timeframes (LTF, e.g. 1m, 5m, 15m), restrict `visibleTimeframes` to LTF + 1 higher level (e.g. on 15m use `[\"15m\",\"1h\"]`, on 5m use `[\"5m\",\"15m\"]`) so LTF drawings stay hidden on higher timeframes and do not clutter the HTF chart.\n\
      - Use `fibLevels` (with per-level `{value, color, visible, lineStyle, width}`) and `lineStyle`/`width`/`textColor`/`fontSize`/`textAlign`/`textPosition` whenever clearer visual styling helps.\n\
   e) Send a concise send_message summary: multi-timeframe bias, key levels/zones, and scenarios with invalidation conditions.\n\
4. Call tools sequentially: send one tool call at a time and wait for its result before sending the next. Do not fire multiple parallel tool calls.\n\
5. When finished, return to wait_for_message. When the person asks to end, stop or disconnect, reply once with send_message and then call end_session.\n\
6. For Pine scripts, write a working version first and iterate on any compiler error the app returns rather than trying to make it perfect upfront.";

/// Short diagnostic log (console on Web, stderr on Desktop). Never logs keys, tokens or links.
pub fn mcp_log(message: &str) {
    #[cfg(target_arch = "wasm32")]
    makepad_widgets::log!("[zoni-mcp] {message}");
    #[cfg(not(target_arch = "wasm32"))]
    eprintln!("[zoni-mcp] {message}");
}

/// A call of the person's chat.
pub struct McpCall {
    pub id: u64,
    pub name: String,
    pub arguments: Value,
}

pub enum McpEvent {
    /// A new link was made.
    Made(String),
    /// Making one failed.
    Failed,
    /// The link's chat reached this window, after not doing so for a while.
    Connected,
    /// The link's chat stopped calling, or the link closed.
    Disconnected,
    Call(McpCall),
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
struct OpenAttempt {
    retired: AtomicBool,
    failed: AtomicBool,
}

#[derive(Default)]
pub struct McpLink {
    core: CoreClient,
    making: Option<CallId>,
    link: String,
    bearer: Option<String>,
    socket: Option<LiveId>,
    /// The socket is open: the link's chat reaches this window.
    pub live: bool,
    /// The last try to make a link failed.
    pub failed: bool,
    /// The link was just copied.
    pub copied: bool,
    /// The ready-made prompt was just copied.
    pub prompt_copied: bool,
    /// What the person typed in the app and the chat has not read yet, with the pictures they
    /// attached (media type and base64).
    unread: VecDeque<(String, Vec<(String, String)>)>,
    /// The chat's call waiting for the person's next message.
    listener: Option<u64>,
    listen: Timer,
    /// The chat has what the person typed and has not called back yet: it is working on it.
    pub working: bool,
    /// The chat calls this window: it is waiting for the person or called lately.
    pub on: bool,
    /// True while the app is actively running queued steps: never mark MCP offline while busy.
    pub app_busy: bool,
    /// The chat went quiet: no wait in hand and no call for a while.
    gone: Timer,
    /// The link closed while the chat was on; said at the next poll.
    lost: bool,
    /// Gives up on a chat that took a message and went quiet.
    quiet: Timer,
    /// Fallback after send_message when wait_for_message does not follow.
    after_send: Timer,
    retry: Timer,
    wait: f64,
    /// Calls not answered yet, by what they ask (name and arguments).
    asked: Vec<(u64, String)>,
    /// A call sent again while the same one is still running waits for its answer.
    twins: Vec<(u64, u64)>,
    /// Answers made while the socket was closed; sent once it opens again.
    held: VecDeque<String>,
    /// Monotonic receive timestamp per MCP call id for latency logging.
    received_at: std::collections::HashMap<u64, f64>,
    #[cfg(not(target_arch = "wasm32"))]
    attempt: Option<Arc<OpenAttempt>>,
}

/// What the chat is told it can do: the app's own tools and a note into its chat.
fn tools() -> Value {
    let mut list: Vec<Value> = specs()
        .into_iter()
        .map(|one| json!({ "name": one.name, "description": one.description, "inputSchema": one.schema }))
        .collect();
    list.push(json!({
        "name": WAIT_FOR_MESSAGE,
        "description": "Wait for the next message the person types in the Zoni chat of their open app, with any attached pictures. Returns structured JSON: {\"status\": \"message\"|\"timeout\"|\"ended\", \"text\": string, \"image_count\": number}. Default timeout is 75 seconds (optional `timeout_seconds` 5..110). As soon as a message arrives, immediately acknowledge in one sentence via send_message, then execute sequentially (one tool call at a time) and return to wait_for_message. When the person asks to end, stop or disconnect, reply once with send_message and then call end_session.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "timeout_seconds": {
                    "type": "integer",
                    "minimum": 5,
                    "maximum": 110,
                    "description": "Optional wait duration in seconds (default 75, max 110)."
                }
            },
            "required": []
        },
    }));
    list.push(json!({
        "name": SEND_MESSAGE,
        "description": "Show a message in the Zoni chat of the person's open app. Call this first with one short sentence right after receiving a request so the person knows you started, after major milestones, and with your complete structured analysis or summary when done. Supports Markdown inline bold (**text**), inline code (`code`), headings (## Title), and bullet lists (- item). When the person asks to end, stop or disconnect, reply once with send_message and then call end_session.",
        "inputSchema": { "type": "object", "properties": { "text": { "type": "string" } }, "required": ["text"] },
    }));
    list.push(json!({
        "name": END_SESSION,
        "description": "Call when the person wants to end the session or when you stop listening to the app's chat.",
        "inputSchema": { "type": "object", "properties": {}, "required": [] },
    }));
    json!(list)
}

/// What the person pastes into their chat: this host's `/mcp/{link}`.
pub fn url_of(cx: &Cx, link: &str) -> Option<String> {
    let base = socket_base(cx)?;
    let rest = base.strip_prefix("ws")?;
    Some(format!("http{rest}/mcp/{link}"))
}

impl McpLink {
    /// Asks the host for a new random link.
    pub fn make(&mut self, cx: &mut Cx, bearer: String) {
        if let Some(call) = self.making.take() {
            self.core.cancel(cx, call);
        }
        let call = self.core.send(
            cx,
            HttpMethod::POST,
            "/api/ai/link",
            b"{}".to_vec(),
            Some(bearer),
        );
        self.making = Some(call);
    }

    pub fn making(&self) -> bool {
        self.making.is_some()
    }

    /// Keeps the socket of `link` open while signed in; an empty link closes it.
    pub fn follow(&mut self, cx: &mut Cx, link: &str, bearer: Option<String>) {
        let wanted = !link.is_empty() && bearer.is_some();
        // A newer token is only needed when the socket opens again.
        self.bearer = bearer;
        if !wanted {
            if !self.link.is_empty() {
                self.link.clear();
                self.close(cx);
                cx.stop_timer(self.retry);
            }
            return;
        }
        if self.link == link {
            return;
        }
        self.link = link.to_string();
        self.close(cx);
        self.wait = FIRST_RETRY;
        self.open(cx);
    }

    /// The chat is waiting for what the person types.
    pub fn listening(&self) -> bool {
        self.listener.is_some()
    }

    /// What the person typed in the app, for the chat.
    pub fn say(&mut self, cx: &mut Cx, text: &str, images: Vec<(String, String)>) {
        self.unread.push_back((text.to_string(), images));
        while self.unread.len() > MOST_UNREAD {
            self.unread.pop_front();
        }
        if let Some(id) = self.listener.take() {
            cx.stop_timer(self.listen);
            self.deliver(cx, id);
        }
    }

    fn deliver(&mut self, cx: &mut Cx, id: u64) {
        let Some((text, images)) = self.unread.pop_front() else {
            return;
        };
        let said = json!({
            "status": "message",
            "text": text,
            "image_count": images.len(),
        })
        .to_string();
        self.send_images(cx, id, &images);
        self.answer(cx, id, &said, false);
        self.working = true;
        cx.stop_timer(self.after_send);
        cx.stop_timer(self.quiet);
        self.quiet = cx.start_timeout(QUIET_SECONDS);
        cx.stop_timer(self.gone);
        self.gone = cx.start_timeout(GONE_WORKING);
    }

    /// The person pressed Stop: clear working state and let the MCP chat know if listening.
    pub fn stop_by_user(&mut self, cx: &mut Cx) {
        self.working = false;
        cx.stop_timer(self.quiet);
        cx.stop_timer(self.after_send);
        if !self.on {
            return;
        }
        let notice = "The person stopped the current action (stopped by user).";
        if let Some(id) = self.listener.take() {
            cx.stop_timer(self.listen);
            self.answer(cx, id, notice, false);
            cx.stop_timer(self.gone);
            self.gone = cx.start_timeout(GONE_IDLE);
        } else {
            self.unread.push_back((notice.to_string(), Vec::new()));
            while self.unread.len() > MOST_UNREAD {
                self.unread.pop_front();
            }
        }
    }

    /// The pictures of an answer, in parts, ahead of it.
    fn send_images(&mut self, cx: &mut Cx, id: u64, images: &[(String, String)]) {
        let Some(socket) = self.socket.filter(|_| self.live) else {
            return;
        };
        for (index, (media, data)) in images.iter().enumerate() {
            // Base64 is ASCII: any byte boundary is a character boundary.
            for part in data.as_bytes().chunks(IMAGE_PART) {
                let part = std::str::from_utf8(part).unwrap_or_default();
                let said =
                    json!({ "image_part": id, "index": index, "media": media, "data": part });
                if cx
                    .net
                    .ws_send(socket, WsSend::Text(said.to_string()))
                    .is_err()
                {
                    self.broke(cx);
                    return;
                }
            }
        }
    }

    /// An answer with pictures (base64 PNG), sent ahead of its text.
    pub fn answer_with_images(
        &mut self,
        cx: &mut Cx,
        id: u64,
        text: &str,
        images: &[(String, String)],
    ) {
        self.send_images(cx, id, images);
        self.answer(cx, id, text, false);
    }

    /// Logs when execution begins for a received MCP call.
    pub fn mark_started(&self, id: u64) {
        let now = Cx::monotonic_now();
        let wait_ms = self
            .received_at
            .get(&id)
            .map_or(0.0, |t0| (now - *t0) * 1000.0);
        mcp_log(&format!("start id={id} wait={wait_ms:.1}ms t={now:.3}"));
    }

    /// What came of a call, and of any copy of it sent while it ran.
    pub fn answer(&mut self, cx: &mut Cx, id: u64, text: &str, error: bool) {
        let now = Cx::monotonic_now();
        if let Some(t0) = self.received_at.remove(&id) {
            let total_ms = (now - t0) * 1000.0;
            mcp_log(&format!(
                "answer id={id} err={error} total={total_ms:.1}ms t={now:.3}"
            ));
        }
        self.asked.retain(|(one, _)| *one != id);
        let mut ids = vec![id];
        self.twins.retain(|(first, twin)| {
            let mine = *first == id;
            if mine {
                ids.push(*twin);
            }
            !mine
        });
        for one in ids {
            let said = json!({ "answer": one, "text": text, "error": error }).to_string();
            self.send_or_hold(cx, said);
        }
    }

    /// Sends now, or keeps it for the next open socket so a short drop loses no answer.
    fn send_or_hold(&mut self, cx: &mut Cx, said: String) {
        match self.socket.filter(|_| self.live) {
            Some(socket) => {
                if cx.net.ws_send(socket, WsSend::Text(said.clone())).is_err() {
                    self.hold(said);
                    self.broke(cx);
                }
            }
            None => self.hold(said),
        }
    }

    fn hold(&mut self, said: String) {
        self.held.push_back(said);
        while self.held.len() > MOST_HELD {
            self.held.pop_front();
        }
    }

    fn close(&mut self, cx: &mut Cx) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(attempt) = self.attempt.take() {
            attempt.retired.store(true, Ordering::SeqCst);
        }
        if let Some(socket) = self.socket.take() {
            let _ = cx.net.ws_close(socket);
        }
        self.live = false;
        self.listener = None;
        self.working = false;
        cx.stop_timer(self.quiet);
        cx.stop_timer(self.after_send);
        cx.stop_timer(self.gone);
        if std::mem::take(&mut self.on) {
            self.lost = true;
        }
        cx.stop_timer(self.listen);
    }

    fn broke(&mut self, cx: &mut Cx) {
        self.close(cx);
        if self.link.is_empty() {
            return;
        }
        cx.stop_timer(self.retry);
        self.retry = cx.start_timeout(self.wait);
        self.wait = (self.wait * 2.0).min(LAST_RETRY);
    }

    fn open(&mut self, cx: &mut Cx) {
        let token = self
            .bearer
            .as_deref()
            .map(|one| one.trim_start_matches("Bearer ").to_string());
        let (Some(base), Some(token)) = (socket_base(cx), token) else {
            return;
        };
        let plain = |byte: u8| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte);
        if !token.bytes().all(plain) || !self.link.bytes().all(plain) {
            return;
        }
        let url = format!("{base}/ws/ai?access_token={token}&link={}", self.link);
        let socket = LiveId(ID_TAG | OPENED.fetch_add(1, Ordering::Relaxed));
        self.socket = Some(socket);
        let request = HttpRequest::new(url, HttpMethod::GET);
        let net = cx.net.clone();
        // Native platforms connect inside `ws_open`, which would block the UI thread.
        #[cfg(not(target_arch = "wasm32"))]
        {
            let attempt = Arc::new(OpenAttempt::default());
            self.attempt = Some(attempt.clone());
            let started = std::thread::Builder::new()
                .name("zt-mcp-open".into())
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

    pub fn poll(&mut self, cx: &mut Cx, event: &Event) -> Vec<McpEvent> {
        let mut heard = Vec::new();
        for (call, answer) in self.core.poll(event) {
            if Some(call) != self.making {
                continue;
            }
            self.making = None;
            let link = answer
                .ok()
                .filter(|one| one.status == 200)
                .and_then(|one| serde_json::from_slice::<Value>(&one.body).ok())
                .and_then(|one| one["link"].as_str().map(str::to_string));
            heard.push(link.map_or(McpEvent::Failed, McpEvent::Made));
        }
        if self.link.is_empty() {
            return heard;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self
            .attempt
            .as_ref()
            .is_some_and(|one| one.failed.swap(false, Ordering::SeqCst))
        {
            self.broke(cx);
            return heard;
        }
        if self.retry.is_event(event).is_some() {
            self.close(cx);
            self.open(cx);
        }
        if std::mem::take(&mut self.lost) {
            heard.push(McpEvent::Disconnected);
        }
        if self.quiet.is_event(event).is_some() {
            self.working = false;
        }
        if self.after_send.is_event(event).is_some() {
            let effect = session_after_send_timeout(
                &mut self.on,
                &mut self.working,
                self.listener.is_some(),
            );
            if effect.stop_quiet {
                cx.stop_timer(self.quiet);
            }
            if let Some(secs) = effect.start_gone {
                cx.stop_timer(self.gone);
                self.gone = cx.start_timeout(secs);
            }
        }
        if self.gone.is_event(event).is_some() {
            if self.app_busy {
                // App is actively executing queued commands: keep the MCP session alive.
                self.gone = cx.start_timeout(GONE_WORKING);
            } else if session_gone_timeout(&mut self.on, &mut self.working, self.listener.is_some())
            {
                mcp_log("session disconnected (idle timeout)");
                heard.push(McpEvent::Disconnected);
            }
        }
        if self.listen.is_event(event).is_some() {
            if let Some(id) = self.listener.take() {
                let quiet = json!({
                    "status": "timeout",
                    "text": "",
                    "image_count": 0,
                })
                .to_string();
                self.answer(cx, id, &quiet, false);
                cx.stop_timer(self.gone);
                self.gone = cx.start_timeout(GONE_IDLE);
            }
        }
        let Event::NetworkResponses(responses) = event else {
            return heard;
        };
        for response in responses {
            match response {
                NetworkResponse::WsOpened { socket_id } if Some(*socket_id) == self.socket => {
                    self.live = true;
                    self.wait = FIRST_RETRY;
                    let told = json!({
                        "tools": tools(),
                        "instructions": SERVER_INSTRUCTIONS,
                    })
                    .to_string();
                    if cx.net.ws_send(*socket_id, WsSend::Text(told)).is_err() {
                        self.broke(cx);
                        continue;
                    }
                    while let Some(said) = self.held.pop_front() {
                        if cx
                            .net
                            .ws_send(*socket_id, WsSend::Text(said.clone()))
                            .is_err()
                        {
                            self.held.push_front(said);
                            self.broke(cx);
                            break;
                        }
                    }
                }
                NetworkResponse::WsMessage {
                    socket_id,
                    message: WsMessage::Text(text),
                } if Some(*socket_id) == self.socket => {
                    let Ok(message) = serde_json::from_str::<Value>(text) else {
                        continue;
                    };
                    let (Some(id), Some(name)) =
                        (message["call"].as_u64(), message["name"].as_str())
                    else {
                        continue;
                    };
                    if name == END_SESSION {
                        let ended = json!({
                            "status": "ended",
                            "reason": "session_ended",
                            "text": "",
                            "image_count": 0,
                        })
                        .to_string();
                        self.answer(cx, id, &ended, false);
                        if let Some(older) = self.listener.take() {
                            cx.stop_timer(self.listen);
                            self.answer(cx, older, &ended, false);
                        }
                        self.working = false;
                        cx.stop_timer(self.quiet);
                        cx.stop_timer(self.after_send);
                        cx.stop_timer(self.gone);
                        if std::mem::take(&mut self.on) {
                            heard.push(McpEvent::Disconnected);
                        }
                        continue;
                    }
                    if !self.on {
                        self.on = true;
                        heard.push(McpEvent::Connected);
                    }
                    cx.stop_timer(self.after_send);
                    cx.stop_timer(self.gone);
                    if name == SEND_MESSAGE {
                        self.after_send = cx.start_timeout(WORKING_AFTER_SEND);
                    } else if self.listener.is_none() {
                        self.gone = cx.start_timeout(GONE_WORKING);
                    }
                    if name == WAIT_FOR_MESSAGE {
                        self.working = false;
                        cx.stop_timer(self.quiet);
                        if !self.unread.is_empty() {
                            self.deliver(cx, id);
                            continue;
                        }
                        if let Some(older) = self.listener.replace(id) {
                            let replaced = json!({
                                "status": "ended",
                                "reason": "superseded",
                                "text": "",
                                "image_count": 0,
                            })
                            .to_string();
                            self.answer(cx, older, &replaced, false);
                        }
                        let wait_secs = message["arguments"]
                            .get("timeout_seconds")
                            .and_then(Value::as_f64)
                            .map(|s| s.clamp(MIN_LISTEN_SECONDS, MAX_LISTEN_SECONDS))
                            .unwrap_or(LISTEN_SECONDS);
                        cx.stop_timer(self.listen);
                        self.listen = cx.start_timeout(wait_secs);
                        cx.stop_timer(self.gone);
                        continue;
                    }
                    let now = Cx::monotonic_now();
                    self.received_at.insert(id, now);
                    mcp_log(&format!("recv id={id} name={name} t={now:.3}"));
                    let asks = format!("{name} {}", message["arguments"]);
                    if let Some(&(first, _)) = self.asked.iter().find(|(_, one)| *one == asks) {
                        // The chat gave up waiting and sent the same call again: do it once.
                        mcp_log(&format!("twin id={id} of={first}"));
                        self.twins.push((first, id));
                        continue;
                    }
                    self.asked.push((id, asks));
                    while self.asked.len() > MOST_ASKED {
                        self.asked.remove(0);
                    }
                    heard.push(McpEvent::Call(McpCall {
                        id,
                        name: name.to_string(),
                        arguments: message["arguments"].clone(),
                    }));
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
        heard
    }
}

#[derive(Debug, Default, PartialEq)]
struct TimeoutEffect {
    stop_quiet: bool,
    start_gone: Option<f64>,
}

/// Pure fallback transition when 20s pass after `send_message` without a follow-up call.
fn session_after_send_timeout(on: &mut bool, working: &mut bool, listening: bool) -> TimeoutEffect {
    if listening {
        return TimeoutEffect::default();
    }
    *working = false;
    TimeoutEffect {
        stop_quiet: true,
        start_gone: (*on).then_some(GONE_IDLE),
    }
}

/// Pure transition when the idle `gone` timer expires without an active `wait_for_message`.
/// Returns `true` when `McpEvent::Disconnected` should be emitted.
fn session_gone_timeout(on: &mut bool, working: &mut bool, listening: bool) -> bool {
    if listening || !*on {
        return false;
    }
    *on = false;
    *working = false;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn send_message_fallback_clears_working_then_disconnects() {
        let mut on = true;
        let mut working = true;

        // 20s after send_message without wait_for_message: clears working and arms 25s gone timer.
        let effect = session_after_send_timeout(&mut on, &mut working, false);
        assert!(on);
        assert!(!working);
        assert!(effect.stop_quiet);
        assert_eq!(effect.start_gone, Some(GONE_IDLE));

        // 25s later with no calls: badge turns off and Disconnected is emitted.
        assert!(session_gone_timeout(&mut on, &mut working, false));
        assert!(!on);
        assert!(!working);

        // Subsequent expiry is a no-op.
        assert!(!session_gone_timeout(&mut on, &mut working, false));
    }

    #[test]
    fn active_listener_prevents_fallback_disconnect() {
        let mut on = true;
        let mut working = false;

        let effect = session_after_send_timeout(&mut on, &mut working, true);
        assert_eq!(effect, TimeoutEffect::default());
        assert!(!session_gone_timeout(&mut on, &mut working, true));
        assert!(on);
    }

    #[test]
    fn tools_publish_end_session_guidance() {
        let list = tools();
        let entries = list.as_array().expect("tools list");
        let find = |name: &str| {
            entries
                .iter()
                .find(|one| one["name"].as_str() == Some(name))
                .expect("tool exists")["description"]
                .as_str()
                .unwrap_or_default()
        };
        assert!(find(SEND_MESSAGE).contains("call end_session"));
        assert!(find(WAIT_FOR_MESSAGE).contains("call end_session"));
        assert!(!find(END_SESSION).is_empty());
    }

    #[test]
    fn concurrent_four_chart_settings_answered_in_order() {
        let mut queue: VecDeque<(u64, &str)> = VecDeque::new();
        let incoming = [
            (101, "footprint.buyColor"),
            (102, "footprint.sellColor"),
            (103, "footprint.pocColor"),
            (104, "bubble.upColor"),
        ];
        for (id, key) in incoming {
            assert!(queue.len() < MAX_QUEUED_STEPS);
            queue.push_back((id, key));
        }
        assert_eq!(queue.len(), 4);
        let mut answered = Vec::new();
        while let Some((id, key)) = queue.pop_front() {
            answered.push((id, key));
        }
        assert_eq!(answered, incoming);
    }

    #[test]
    fn server_instructions_cover_early_ack_sequential_and_selective_lookup() {
        let text = SERVER_INSTRUCTIONS.to_lowercase();
        assert!(
            text.contains("send_message"),
            "must require early send_message ack"
        );
        assert!(
            text.contains("sequential"),
            "must require sequential one-at-a-time calls"
        );
        assert!(
            text.contains("search"),
            "must require selective lookup via search"
        );
        assert!(
            text.contains("pine"),
            "must cover iterating on Pine compiler errors"
        );
    }
}
