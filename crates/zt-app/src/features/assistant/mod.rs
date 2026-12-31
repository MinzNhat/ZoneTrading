//! Zoni AI: the chat with the person's own model provider. The key goes from this device
//! straight to the provider; it is kept in memory, or encrypted on this device when the person
//! asks for that, and never sent to the host, workspaces, logs or the model. The model's
//! changes wait for the person's yes (or run at once when allowed for the session).
pub mod cursor;
pub mod mcp;
pub mod panel;
pub mod words;

pub fn script_mod(vm: &mut makepad_widgets::ScriptVm) {
    cursor::script_mod(vm);
    panel::script_mod(vm);
}

use crate::adapters::{
    files::{FileEvent, FileKind, Files},
    local_store::LocalStore,
    transport::{CallId, HttpCall, HttpEvent, Transport},
};
use makepad_widgets::{image_cache::decode_image_from_data, *};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use words::Word;
use zt_assistant::{chat, tools, Command, Conversation, Failure, Provider, SYSTEM};
use zt_ui::components::{ChatBubble, ChatImage};

static CHAT_IMAGE_ID: AtomicU64 = AtomicU64::new(1);

/// A call of the last reply: its id, its name, and its answer (content, error) once known.
type OpenCall = (String, String, Option<(String, bool)>);

/// Rounds of tool calls one question may take before Zoni stops.
const MOST_ROUNDS: usize = 8;
const MOST_ANSWER: usize = 2 * 1024 * 1024;

/// A local stand-in for the providers, for trying the panel without a key: only a loopback
/// address is taken.
fn local_stand_in(url: String) -> String {
    let Ok(base) = std::env::var("ZT_AI_STAND_IN") else {
        return url;
    };
    if !base.starts_with("http://127.0.0.1:") {
        return url;
    }
    match url.split_once("/v1") {
        Some((_, rest)) => format!("{base}/v1{rest}"),
        None => url,
    }
}

/// One call of the model, checked.
pub struct Call {
    pub id: String,
    pub command: Result<Command, String>,
}

/// A line of the conversation as the panel shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub mine: bool,
    pub text: String,
    pub meta: String,
    /// Pictures sent with it (decoded textures kept in page memory only).
    pub images: Vec<ChatImage>,
}

pub struct Assistant {
    store: LocalStore,
    transport: Transport,
    owner: String,
    /// Every owner's saved choices on this device.
    all: Value,
    pub provider: Provider,
    keys: [String; 3],
    models: [Vec<String>; 3],
    chosen: [String; 3],
    /// The key is kept (encrypted) on this device too.
    pub remember: bool,
    conversation: Conversation,
    pub shown: Vec<Shown>,
    asking: Option<(CallId, Vec<u8>)>,
    listing: Option<(CallId, Provider, Vec<u8>)>,
    /// Calls of the last reply not yet answered, in order.
    open: Vec<OpenCall>,
    /// Fresh calls for the app to look at.
    fresh: Vec<Call>,
    /// Changes waiting for the person's yes.
    pub waiting: Vec<(String, Command)>,
    /// Changes run without asking until the session ends.
    pub allow_session: bool,
    /// The app is hidden (a browser tab in the background): frames and timers wait.
    pub hidden: bool,
    rounds: usize,
    pub failure: Option<String>,
    /// Pictures for the next question: media type, base64, and raw bytes for thumbnail preview.
    pub attached: Vec<(String, String, Vec<u8>)>,
    files: Files,
    /// The secret MCP link of this person; empty when off.
    pub mcp_link: String,
    pub mcp: mcp::McpLink,
    /// Reopens the folded panel 8s after an MCP `send_message` if no further steps arrive.
    pub mcp_reply_unfold: Timer,
    /// Page-memory 60-second cache of multi-timeframe candles fetched for AI analysis.
    pub candle_cache: zt_assistant::analysis::AnalysisCandleCache,
    /// Pending async read calls waiting for multi-TF candles from `Market`.
    pub pending_reads: Vec<PendingRead>,
    /// Looks at the waiting reads often even when nothing else happens on the page.
    pub read_tick: Timer,
    /// `screenshot_chart` calls waiting for the next frame.
    pub shots: Vec<PendingShot>,
    /// Educational disclaimer inserted once per analysis session.
    pub disclaimer_shown: bool,
}

/// An in-flight `get_candles` / `get_market_structure` call waiting for fetched HTF/LTF candles.
pub struct PendingRead {
    /// `"mcp:<u64>"` for MCP calls, or BYOK tool call id.
    pub id: String,
    pub command: Command,
    pub symbol: String,
    pub needed: Vec<zt_core::market::Timeframe>,
    /// Timeframes whose fetch ended without candles: the source does not have them.
    pub failed: Vec<zt_core::market::Timeframe>,
    pub started_at: f64,
}

/// While on, Zoni's chat and pointers are left out of the drawn frame, so a chart picture
/// shows the chart alone.
#[derive(Default)]
pub struct ShotVeil {
    pub on: bool,
}

/// Whether Zoni's own surfaces are left out of this frame.
pub fn veiled(cx: &mut Cx) -> bool {
    cx.global::<ShotVeil>().on
}

/// A `screenshot_chart` call waiting for the next presented frame.
pub struct PendingShot {
    /// `"mcp:<u64>"`.
    pub id: String,
    pub capture: makepad_widgets::makepad_platform::screen_capture::FrameCapture,
    /// The chart's area in layout points, and device pixels per point.
    pub crop: Rect,
    pub dpi: f64,
    pub started_at: f64,
}

/// The largest picture the providers all take, before base64.
const MOST_IMAGE: usize = 3_700_000;
const MOST_IMAGES: usize = 3;

impl Default for Assistant {
    fn default() -> Self {
        Self {
            store: LocalStore::secret("assistant"),
            transport: Transport::default(),
            owner: String::new(),
            all: json!({}),
            provider: Provider::Claude,
            keys: Default::default(),
            models: Default::default(),
            chosen: Default::default(),
            remember: false,
            conversation: Conversation::default(),
            shown: Vec::new(),
            asking: None,
            listing: None,
            open: Vec::new(),
            fresh: Vec::new(),
            waiting: Vec::new(),
            allow_session: false,
            hidden: false,
            rounds: 0,
            failure: None,
            attached: Vec::new(),
            files: Files::of(FileKind::Image),
            mcp_link: String::new(),
            mcp: mcp::McpLink::default(),
            mcp_reply_unfold: Timer::default(),
            candle_cache: Default::default(),
            pending_reads: Vec::new(),
            read_tick: Timer::default(),
            shots: Vec::new(),
            disclaimer_shown: false,
        }
    }
}

fn slot(provider: Provider) -> usize {
    Provider::ALL
        .iter()
        .position(|one| *one == provider)
        .unwrap_or(0)
}

impl Assistant {
    pub fn load(&mut self, cx: &mut Cx) {
        self.store.load(cx);
    }

    /// Another person: their keys, choices and chat only.
    pub fn set_owner(&mut self, cx: &mut Cx, owner: &str) {
        if self.owner == owner {
            return;
        }
        self.owner = owner.to_string();
        self.forget(cx);
        self.read();
    }

    fn forget(&mut self, cx: &mut Cx) {
        if let Some((call, _)) = self.asking.take() {
            self.transport.cancel(cx, call);
        }
        if let Some((call, ..)) = self.listing.take() {
            self.transport.cancel(cx, call);
        }
        self.keys = Default::default();
        self.models = Default::default();
        self.new_chat();
        self.allow_session = false;
    }

    fn read(&mut self) {
        let mine = self.all.get(&self.owner).cloned().unwrap_or_default();
        self.provider = mine["provider"]
            .as_str()
            .and_then(Provider::parse)
            .unwrap_or_default();
        self.remember = mine["remember"].as_bool().unwrap_or(false);
        self.mcp_link = mine["mcp"].as_str().unwrap_or_default().to_string();
        for provider in Provider::ALL {
            let at = slot(provider);
            self.chosen[at] = mine["models"][provider.id()]
                .as_str()
                .unwrap_or_default()
                .to_string();
            if self.remember && self.keys[at].is_empty() {
                self.keys[at] = mine["keys"][provider.id()]
                    .as_str()
                    .unwrap_or_default()
                    .to_string();
            }
        }
    }

    fn write(&mut self, cx: &mut Cx) {
        let mut mine = json!({
            "provider": self.provider.id(),
            "remember": self.remember,
            "models": {},
        });
        if !self.mcp_link.is_empty() {
            mine["mcp"] = json!(self.mcp_link);
        }
        for provider in Provider::ALL {
            let at = slot(provider);
            mine["models"][provider.id()] = json!(self.chosen[at]);
            if self.remember && !self.keys[at].is_empty() {
                mine["keys"][provider.id()] = json!(self.keys[at]);
            }
        }
        if !self.all.is_object() {
            self.all = json!({});
        }
        self.all[self.owner.as_str()] = mine;
        let body = serde_json::to_vec(&self.all).unwrap_or_default();
        self.store.save(cx, &body);
    }

    /// Keeps (or with an empty one, forgets) this person's MCP link.
    pub fn set_mcp_link(&mut self, cx: &mut Cx, link: &str) {
        self.mcp_link = link.to_string();
        self.write(cx);
    }

    pub fn key(&self) -> &str {
        &self.keys[slot(self.provider)]
    }

    pub fn has_key(&self) -> bool {
        !self.key().is_empty()
    }

    pub fn models(&self) -> &[String] {
        &self.models[slot(self.provider)]
    }

    pub fn model(&self) -> &str {
        let at = slot(self.provider);
        match self.chosen[at].as_str() {
            "" => self.models[at].first().map_or("", String::as_str),
            chosen => chosen,
        }
    }

    pub fn busy(&self) -> bool {
        self.asking.is_some()
    }

    pub fn listing(&self) -> bool {
        self.listing.is_some()
    }

    pub fn set_provider(&mut self, cx: &mut Cx, provider: Provider) {
        self.provider = provider;
        self.failure = None;
        self.write(cx);
        self.list_models(cx);
    }

    pub fn set_key(&mut self, cx: &mut Cx, key: &str) {
        let at = slot(self.provider);
        self.keys[at] = key.trim().to_string();
        self.models[at].clear();
        self.failure = None;
        self.write(cx);
        self.list_models(cx);
    }

    /// Takes the key off this device and out of memory.
    pub fn remove_key(&mut self, cx: &mut Cx) {
        let at = slot(self.provider);
        self.keys[at].clear();
        self.models[at].clear();
        self.write(cx);
    }

    pub fn set_remember(&mut self, cx: &mut Cx, remember: bool) {
        self.remember = remember;
        self.write(cx);
    }

    pub fn choose_model(&mut self, cx: &mut Cx, model: &str) {
        self.chosen[slot(self.provider)] = model.to_string();
        self.write(cx);
    }

    /// Asks which models the key may use, once per key.
    pub fn list_models(&mut self, cx: &mut Cx) {
        let at = slot(self.provider);
        if !self.has_key() || !self.models[at].is_empty() || self.listing.is_some() {
            return;
        }
        let request = chat::models_request(self.provider, self.key());
        let call = HttpCall {
            headers: request.headers,
            idle: Duration::from_secs(25),
            ..HttpCall::get(local_stand_in(request.url), 512 * 1024)
        };
        let id = self.transport.start(cx, call);
        self.listing = Some((id, self.provider, Vec::new()));
    }

    pub fn new_chat(&mut self) {
        self.conversation = Conversation::default();
        self.shown.clear();
        self.open.clear();
        self.fresh.clear();
        self.waiting.clear();
        self.rounds = 0;
        self.failure = None;
        self.attached.clear();
        self.disclaimer_shown = false;
        self.pending_reads.clear();
    }

    pub fn pick_image(&mut self, cx: &mut Cx) {
        self.files.pick(cx);
    }

    /// Takes a picked picture; true when the panel should show the change.
    pub fn take_files(&mut self, actions: &Actions, vietnamese: bool) -> bool {
        let mut changed = false;
        for event in self.files.poll(actions) {
            let FileEvent::Picked(bytes) = event else {
                continue;
            };
            changed = true;
            let word = match chat::image_media(&bytes) {
                _ if self.attached.len() >= MOST_IMAGES => Some(Word::TooManyImages),
                _ if bytes.len() > MOST_IMAGE => Some(Word::ImageTooBig),
                None => Some(Word::NotAnImage),
                Some(media) => {
                    let b64 = chat::base64(&bytes);
                    self.attached.push((media.to_string(), b64, bytes));
                    None
                }
            };
            self.failure = word.map(|word| words::text(word, vietnamese).to_string());
        }
        changed
    }

    pub fn bubbles(&self) -> Vec<ChatBubble> {
        self.shown
            .iter()
            .map(|one| ChatBubble {
                mine: one.mine,
                text: one.text.clone(),
                meta: one.meta.clone(),
                images: one.images.clone(),
            })
            .collect()
    }

    pub fn note(&mut self, text: String, meta: &str) {
        self.shown.push(Shown {
            mine: false,
            text,
            meta: meta.to_string(),
            images: Vec::new(),
        });
    }

    fn decode_attached(cx: &mut Cx, bytes: &[u8]) -> ChatImage {
        let id = CHAT_IMAGE_ID.fetch_add(1, Ordering::Relaxed);
        match decode_image_from_data(bytes) {
            Ok(decoded) => {
                let width = decoded.width;
                let height = decoded.height;
                let texture = decoded.into_new_texture(cx);
                ChatImage {
                    id,
                    texture: Some(texture),
                    width,
                    height,
                }
            }
            Err(_) => ChatImage {
                id,
                texture: None,
                width: 0,
                height: 0,
            },
        }
    }

    /// A question from the person (or from a suggestion).
    pub fn send(&mut self, cx: &mut Cx, text: &str, vietnamese: bool) {
        let text = match text.trim() {
            "" if !self.attached.is_empty() => words::text(Word::LikeThis, vietnamese),
            text => text,
        };
        if text.is_empty() || self.busy() || !self.waiting.is_empty() {
            return;
        }
        // No key but an MCP link: the person's own chat reads it.
        if !self.has_key() && !self.mcp_link.is_empty() {
            let taken = std::mem::take(&mut self.attached);
            let mut preview = Vec::with_capacity(taken.len());
            let mut wire = Vec::with_capacity(taken.len());
            for (media, b64, bytes) in taken {
                preview.push(Self::decode_attached(cx, &bytes));
                wire.push((media, b64));
            }
            self.failure = None;
            self.shown.push(Shown {
                mine: true,
                text: text.to_string(),
                meta: words::text(Word::ToMcp, vietnamese).to_string(),
                images: preview,
            });
            let text = text.to_string();
            self.mcp.say(cx, &text, wire);
            return;
        }
        if !self.open.is_empty() {
            // Calls left without answers (a closed plan): they are declined first.
            self.decline(cx, vietnamese);
        }
        self.conversation.drop_unanswered();
        let taken = std::mem::take(&mut self.attached);
        let mut preview = Vec::with_capacity(taken.len());
        let mut wire = Vec::with_capacity(taken.len());
        for (media, b64, bytes) in taken {
            preview.push(Self::decode_attached(cx, &bytes));
            wire.push((media, b64));
        }
        self.shown.push(Shown {
            mine: true,
            text: text.to_string(),
            meta: String::new(),
            images: preview,
        });
        self.conversation.ask_with(text, wire);
        self.rounds = 0;
        self.ask(cx, vietnamese);
    }

    fn ask(&mut self, cx: &mut Cx, vietnamese: bool) {
        self.failure = None;
        if !self.has_key() || self.model().is_empty() {
            let word = if self.has_key() {
                Word::NoModel
            } else {
                Word::NoKey
            };
            self.failure = Some(words::text(word, vietnamese).to_string());
            return;
        }
        let request = chat::request(
            self.provider,
            self.key(),
            self.model(),
            SYSTEM,
            &self.conversation,
            &tools::specs(),
        );
        let call = HttpCall {
            method: HttpMethod::POST,
            headers: request.headers,
            body: request.body,
            idle: Duration::from_secs(120),
            ..HttpCall::get(local_stand_in(request.url), MOST_ANSWER)
        };
        let id = self.transport.start(cx, call);
        self.asking = Some((id, Vec::new()));
    }

    /// The calls of the last reply, for the app to read or run.
    pub fn take_calls(&mut self) -> Vec<Call> {
        std::mem::take(&mut self.fresh)
    }

    /// What came of one call; once all are answered the model hears back.
    pub fn resolve(
        &mut self,
        cx: &mut Cx,
        id: &str,
        content: String,
        error: bool,
        vietnamese: bool,
    ) {
        if let Some(open) = self.open.iter_mut().find(|one| one.0 == id) {
            open.2 = Some((content, error));
        }
        self.waiting.retain(|one| one.0 != id);
        if self.open.is_empty() || self.open.iter().any(|one| one.2.is_none()) {
            return;
        }
        let done = std::mem::take(&mut self.open)
            .into_iter()
            .map(|(id, name, answer)| {
                let (content, error) = answer.unwrap_or_default();
                (id, name, content, error)
            })
            .collect();
        self.conversation.answer(done);
        self.rounds += 1;
        if self.rounds >= MOST_ROUNDS {
            self.note(words::text(Word::TooManyRounds, vietnamese).into(), "");
            return;
        }
        self.ask(cx, vietnamese);
    }

    /// The person said no to the waiting changes.
    pub fn decline(&mut self, cx: &mut Cx, vietnamese: bool) {
        let ids: Vec<String> = self
            .open
            .iter()
            .filter(|one| one.2.is_none())
            .map(|one| one.0.clone())
            .collect();
        self.waiting.clear();
        for id in ids {
            let why = "The person declined this change.".to_string();
            self.resolve(cx, &id, why, true, vietnamese);
        }
    }

    pub fn stop(&mut self, cx: &mut Cx) {
        if let Some((call, _)) = self.asking.take() {
            self.transport.cancel(cx, call);
        }
        self.conversation.drop_unanswered();
    }

    /// Something changed that the panel shows.
    pub fn handle_event(&mut self, cx: &mut Cx, event: &Event, vietnamese: bool) -> bool {
        let mut changed = false;
        if let Some(stored) = self.store.poll(cx, event) {
            self.all = serde_json::from_slice(&stored).unwrap_or_else(|_| json!({}));
            self.read();
            self.list_models(cx);
            changed = true;
        }
        for (call, event) in self.transport.poll(event) {
            if let Some((_, body)) = self.asking.as_mut().filter(|one| one.0 == call) {
                match event {
                    HttpEvent::Chunk(chunk) => body.extend_from_slice(&chunk),
                    HttpEvent::Done { status } => {
                        let body = self.asking.take().map(|one| one.1).unwrap_or_default();
                        self.answered(status, &body, vietnamese);
                        changed = true;
                    }
                    HttpEvent::Failed(_) => {
                        self.asking = None;
                        self.conversation.drop_unanswered();
                        self.failure = Some(words::text(Word::Offline, vietnamese).into());
                        changed = true;
                    }
                }
                continue;
            }
            if let Some((_, _, body)) = self.listing.as_mut().filter(|one| one.0 == call) {
                match event {
                    HttpEvent::Chunk(chunk) => body.extend_from_slice(&chunk),
                    HttpEvent::Done { status } => {
                        let (_, provider, body) =
                            self.listing
                                .take()
                                .unwrap_or((call, self.provider, Vec::new()));
                        match chat::read_models(provider, status, &body) {
                            Ok(models) => self.models[slot(provider)] = models,
                            Err(failure) => self.failure = Some(say_failure(&failure, vietnamese)),
                        }
                        changed = true;
                    }
                    HttpEvent::Failed(_) => {
                        self.listing = None;
                        self.failure = Some(words::text(Word::Offline, vietnamese).into());
                        changed = true;
                    }
                }
            }
        }
        changed
    }

    fn answered(&mut self, status: u16, body: &[u8], vietnamese: bool) {
        let reply = match self.conversation.take(self.provider, status, body) {
            Ok(reply) => reply,
            Err(failure) => {
                self.conversation.drop_unanswered();
                self.failure = Some(say_failure(&failure, vietnamese));
                return;
            }
        };
        if !reply.text.is_empty() {
            self.note(reply.text.clone(), "");
        }
        self.open = reply
            .calls
            .iter()
            .map(|(id, name, _)| (id.clone(), name.clone(), None))
            .collect();
        self.fresh = reply
            .calls
            .into_iter()
            .map(|(id, name, input)| Call {
                command: tools::parse(&name, &input),
                id,
            })
            .collect();
    }
}

pub fn say_failure(failure: &Failure, vietnamese: bool) -> String {
    let word = match failure {
        Failure::Key => Word::BadKey,
        Failure::Limit => Word::Limit,
        Failure::Model => Word::BadModel,
        Failure::Busy => Word::ProviderBusy,
        Failure::Refused => Word::Refused,
        Failure::Unreadable => Word::Unreadable,
        Failure::Other(status, kind) => {
            let base = words::text(Word::Failed, vietnamese);
            return match kind.is_empty() {
                true => format!("{base} (HTTP {status})"),
                false => format!("{base} (HTTP {status}, {kind})"),
            };
        }
    };
    words::text(word, vietnamese).to_string()
}
