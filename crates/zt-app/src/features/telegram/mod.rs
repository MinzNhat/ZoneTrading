//! Telegram alerts, as the old account menu had them: line alerts that cross are also sent to the
//! user's own bot and chat. An account keeps its token and chat on the host, so each of its
//! devices has them; a guest keeps them encrypted on this device. They never go to workspaces
//! or logs.
use crate::adapters::{
    local_store::LocalStore,
    signed::SignedClient,
    transport::{CallId, HttpCall, HttpEvent, Transport},
};
use makepad_widgets::*;
use serde_json::{json, Value};
use std::collections::VecDeque;

const API: &str = "https://api.telegram.org/bot";
const PATH: &str = "/api/profile/telegram";

/// What a request to the host was for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ask {
    Load,
    Save,
}
/// One alert is sent once even when several charts of a window see it cross.
const REMEMBERED: usize = 64;

pub struct TelegramController {
    store: LocalStore,
    transport: Transport,
    client: SignedClient<Ask>,
    /// Whose settings are loaded: an email, or empty for a guest.
    owner: String,
    /// Signed in: the host keeps the settings. The proof the last request went with.
    bearer: Option<String>,
    /// The host has answered for this owner, or is asked.
    loaded: bool,
    loading: bool,
    token: String,
    chat: String,
    /// Everything stored, for every owner of this device.
    all: Value,
    sent: VecDeque<String>,
    testing: Option<CallId>,
}

impl Default for TelegramController {
    fn default() -> Self {
        Self {
            store: LocalStore::secret("telegram"),
            transport: Transport::default(),
            client: SignedClient::default(),
            owner: String::new(),
            bearer: None,
            loaded: false,
            loading: false,
            token: String::new(),
            chat: String::new(),
            all: json!({}),
            sent: VecDeque::new(),
            testing: None,
        }
    }
}

impl TelegramController {
    pub fn load(&mut self, cx: &mut Cx) {
        self.store.load(cx);
    }

    /// Settings belong to whoever saved them; another account starts without any. An
    /// account's come from the host (`bearer` set), a guest's from this device.
    pub fn set_owner(&mut self, cx: &mut Cx, owner: &str, bearer: Option<&str>) {
        let changed = self.owner != owner;
        if changed {
            self.sent.clear();
            self.client.stop(cx);
            self.loaded = false;
            self.loading = false;
        }
        self.bearer = bearer.map(str::to_string);
        if changed {
            // Until the host answers, what this device kept (older versions) stands in.
            self.read(owner);
        }
        if let Some(bearer) = bearer.filter(|_| !owner.is_empty()) {
            if !self.loaded && !self.loading {
                self.loading = true;
                let (load, get) = (Ask::Load, HttpMethod::GET);
                self.client
                    .send(cx, bearer.to_string(), load, get, PATH, Vec::new());
            }
        }
    }

    pub fn wants_renewal(&self) -> bool {
        self.client.wants_renewal()
    }

    pub fn renewed(&mut self, cx: &mut Cx, bearer: &str) {
        self.bearer = Some(bearer.to_string());
        self.client.renewed(cx, bearer);
    }

    /// Sends the account's settings to the host, or removes them there when off.
    fn send(&mut self, cx: &mut Cx) {
        let Some(bearer) = self.bearer.clone() else {
            return;
        };
        match self.enabled() {
            true => {
                let body = json!({ "token": self.token, "chat": self.chat });
                let body = serde_json::to_vec(&body).unwrap_or_default();
                self.client
                    .send(cx, bearer, Ask::Save, HttpMethod::PUT, PATH, body);
            }
            false => {
                self.client
                    .send(cx, bearer, Ask::Save, HttpMethod::DELETE, PATH, Vec::new());
            }
        }
    }

    /// Drops this owner's copy on the device: the host keeps it now.
    fn forget_here(&mut self, cx: &mut Cx) {
        let Some(all) = self.all.as_object_mut() else {
            return;
        };
        if all.remove(&self.owner).is_some() {
            let body = serde_json::to_vec(&self.all).unwrap_or_default();
            self.store.save(cx, &body);
        }
    }

    fn read(&mut self, owner: &str) {
        self.owner = owner.to_string();
        let mine = self.all.get(owner);
        let word = |key| {
            mine.and_then(|one| one.get(key))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        self.token = word("token");
        self.chat = word("chat");
    }

    pub fn enabled(&self) -> bool {
        !self.token.is_empty() && !self.chat.is_empty()
    }

    /// Something is saved for this owner (even half of it), so it can be removed.
    pub fn saved(&self) -> bool {
        !self.token.is_empty() || !self.chat.is_empty()
    }

    pub fn chat(&self) -> &str {
        &self.chat
    }

    /// Empty values turn the alerts off.
    pub fn save(&mut self, cx: &mut Cx, token: &str, chat: &str) {
        let token = if token.is_empty() && !chat.is_empty() {
            self.token.clone()
        } else {
            token.to_string()
        };
        self.token = token;
        self.chat = chat.to_string();
        if self.bearer.is_some() && !self.owner.is_empty() {
            self.send(cx);
            self.forget_here(cx);
            return;
        }
        let enabled = self.enabled();
        if let Some(all) = self.all.as_object_mut() {
            match enabled {
                true => {
                    let mine = json!({ "token": self.token, "chat": self.chat });
                    all.insert(self.owner.clone(), mine);
                }
                false => {
                    all.remove(&self.owner);
                }
            }
        }
        let body = serde_json::to_vec(&self.all).unwrap_or_default();
        self.store.save(cx, &body);
    }

    fn post(&mut self, cx: &mut Cx, token: &str, chat: &str, text: &str) -> CallId {
        let body = json!({ "chat_id": chat, "text": text, "disable_web_page_preview": true });
        let call = HttpCall {
            method: HttpMethod::POST,
            headers: vec![("Content-Type", "application/json".into())],
            body: serde_json::to_vec(&body).unwrap_or_default(),
            ..HttpCall::get(format!("{API}{token}/sendMessage"), 64 * 1024)
        };
        self.transport.start(cx, call)
    }

    /// Sends `text` for the alert `key` unless it went already.
    pub fn alert(&mut self, cx: &mut Cx, key: &str, text: &str) {
        if !self.enabled() || self.sent.iter().any(|one| one == key) {
            return;
        }
        self.sent.push_back(key.to_string());
        if self.sent.len() > REMEMBERED {
            self.sent.pop_front();
        }
        let (token, chat) = (self.token.clone(), self.chat.clone());
        self.post(cx, &token, &chat, text);
    }

    /// A message with the values typed in the dialog, before they are saved.
    pub fn test(&mut self, cx: &mut Cx, token: &str, chat: &str, text: &str) {
        let token = if token.is_empty() {
            self.token.clone()
        } else {
            token.to_string()
        };
        self.testing = Some(self.post(cx, &token, chat, text));
    }

    /// Whether the test was taken, once it is answered.
    pub fn handle_event(&mut self, cx: &mut Cx, event: &Event) -> Option<bool> {
        if let Some(stored) = self.store.poll(cx, event) {
            self.all = serde_json::from_slice(&stored).unwrap_or_else(|_| json!({}));
            if !self.loaded {
                let owner = self.owner.clone();
                self.read(&owner);
            }
        }
        for (ask, answer) in self.client.poll(event) {
            let Ok(answer) = answer else {
                continue;
            };
            if ask != Ask::Load {
                continue;
            }
            // Asked once per owner: a host without this keeps the device's copy.
            (self.loading, self.loaded) = (false, true);
            if answer.status != 200 {
                continue;
            }
            let found: Value = serde_json::from_slice(&answer.body).unwrap_or_else(|_| json!({}));
            let word = |key| {
                found
                    .get(key)
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string()
            };
            let (token, chat) = (word("token"), word("chat"));
            if token.is_empty() && self.enabled() {
                // Kept on this device by an older version: the host keeps it from now on.
                self.send(cx);
            } else {
                self.token = token;
                self.chat = chat;
            }
            self.forget_here(cx);
        }
        let mut answer = None;
        for (call, event) in self.transport.poll(event) {
            if Some(call) != self.testing {
                continue;
            }
            match event {
                HttpEvent::Chunk(_) => {}
                HttpEvent::Done { status } => {
                    self.testing = None;
                    answer = Some(status == 200);
                }
                HttpEvent::Failed(_) => {
                    self.testing = None;
                    answer = Some(false);
                }
            }
        }
        answer
    }
}
