//! A conversation with the person's own provider: the requests the app sends (with the person's
//! key, straight from this device) and what is read back. Each provider has its own shape; the
//! conversation is kept in one shape of ours and the provider's own turns are kept beside it,
//! so what it wrote (thinking blocks, signatures) goes back to it unchanged.
use super::tools::ToolSpec;
use serde_json::{json, Value};

/// A model provider the person brings a key for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Provider {
    /// Anthropic's Claude.
    #[default]
    Claude,
    /// OpenAI's GPT.
    OpenAi,
    /// Google's Gemini.
    Gemini,
}

impl Provider {
    /// Every provider, in menu order.
    pub const ALL: [Self; 3] = [Self::Claude, Self::OpenAi, Self::Gemini];

    /// Its id, as saved and in requests: `claude`, `openai` or `gemini`.
    pub fn id(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::OpenAi => "openai",
            Self::Gemini => "gemini",
        }
    }

    /// Its name, as menus show it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Claude => "Claude",
            Self::OpenAi => "GPT",
            Self::Gemini => "Gemini",
        }
    }

    /// The provider with this id.
    pub fn parse(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|one| one.id() == id)
    }

    /// Where the person makes a key.
    pub fn key_page(self) -> &'static str {
        match self {
            Self::Claude => "https://platform.claude.com/settings/keys",
            Self::OpenAi => "https://platform.openai.com/api-keys",
            Self::Gemini => "https://aistudio.google.com/apikey",
        }
    }
}

/// One part of a turn.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    /// Words.
    Text(String),
    /// A picture the person attached: its media type and its bytes in base64.
    Image {
        /// Media type, such as `image/png`.
        media: String,
        /// The bytes in base64.
        data: String,
    },
    /// A tool call the model made.
    Call {
        /// Id of the call, as the provider gave it.
        id: String,
        /// Name of the tool.
        name: String,
        /// Arguments of the call.
        input: Value,
    },
    /// What came of a call, for the model.
    Done {
        /// Id of the call it answers.
        id: String,
        /// Name of the tool.
        name: String,
        /// What came of it, as text.
        content: String,
        /// The call failed.
        error: bool,
    },
}

/// One turn of the conversation.
#[derive(Clone, Debug, PartialEq)]
pub struct Turn {
    /// Written by the model; otherwise by the person or the app.
    pub assistant: bool,
    /// Its parts, in order.
    pub items: Vec<Item>,
    /// The provider's own message, sent back as it was to the same provider.
    raw: Option<(Provider, Value)>,
}

/// A conversation with one model, kept in the app's own shape.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Conversation {
    /// Turns, oldest first.
    pub turns: Vec<Turn>,
}

/// One HTTP request to make.
pub struct Request {
    /// Address to send it to.
    pub url: String,
    /// Headers to send, the key among them.
    pub headers: Vec<(&'static str, String)>,
    /// Body, as JSON.
    pub body: Vec<u8>,
}

/// What the model said in one reply.
#[derive(Clone, Debug, PartialEq)]
pub struct Reply {
    /// Its words.
    pub text: String,
    /// Tool calls: id, tool name and arguments.
    pub calls: Vec<(String, String, Value)>,
}

/// Why a request to a provider failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The key was refused.
    Key,
    /// Too many requests, or the account's credit or quota is used up.
    Limit,
    /// The model name is not offered to this key.
    Model,
    /// The provider is busy or down for now.
    Busy,
    /// The model declined to answer.
    Refused,
    /// Anything else, with the status and the provider's error kind (never its message).
    Other(u16, String),
    /// An answer that could not be read.
    Unreadable,
}

const CLAUDE: &str = "https://api.anthropic.com/v1";
const OPENAI: &str = "https://api.openai.com/v1";
const GEMINI: &str = "https://generativelanguage.googleapis.com/v1beta";
/// API version the Claude requests are written for.
const CLAUDE_VERSION: &str = "2026-10-21";

/// Models that take `output_config.effort` and the server-side refusal fallback.
fn claude_current(model: &str) -> bool {
    ["claude-opus-5", "claude-sonnet-5", "claude-fable-5"]
        .iter()
        .any(|one| model.starts_with(one))
}

fn claude_headers(key: &str) -> Vec<(&'static str, String)> {
    vec![
        ("x-api-key", key.to_string()),
        ("anthropic-version", CLAUDE_VERSION.to_string()),
        // The person's own key, called from their own device or browser.
        (
            "anthropic-dangerous-direct-browser-access",
            "true".to_string(),
        ),
    ]
}

impl Conversation {
    /// The person's next words.
    pub fn ask(&mut self, text: &str) {
        self.ask_with(text, Vec::new());
    }

    /// A question with pictures (media type, base64), which go before the words.
    pub fn ask_with(&mut self, text: &str, images: Vec<(String, String)>) {
        let mut items: Vec<Item> = images
            .into_iter()
            .map(|(media, data)| Item::Image { media, data })
            .collect();
        items.push(Item::Text(text.to_string()));
        self.turns.push(Turn {
            assistant: false,
            items,
            raw: None,
        });
    }

    /// The answers to the last reply's calls, all in one turn.
    pub fn answer(&mut self, done: Vec<(String, String, String, bool)>) {
        let items = done
            .into_iter()
            .map(|(id, name, content, error)| Item::Done {
                id,
                name,
                content,
                error,
            })
            .collect();
        self.turns.push(Turn {
            assistant: false,
            items,
            raw: None,
        });
    }

    /// Drops a question that got no answer, so the next one starts clean.
    pub fn drop_unanswered(&mut self) {
        while self.turns.last().is_some_and(|turn| !turn.assistant) {
            self.turns.pop();
        }
    }

    /// The last reply asks for calls that have no answers yet.
    pub fn waiting_calls(&self) -> bool {
        self.turns.last().is_some_and(|turn| {
            turn.assistant
                && turn
                    .items
                    .iter()
                    .any(|item| matches!(item, Item::Call { .. }))
        })
    }

    fn calls(&self) -> usize {
        self.turns
            .iter()
            .flat_map(|turn| &turn.items)
            .filter(|item| matches!(item, Item::Call { .. }))
            .count()
    }

    /// Reads an answer and keeps it as the model's turn.
    pub fn take(&mut self, provider: Provider, status: u16, body: &[u8]) -> Result<Reply, Failure> {
        let value: Value = serde_json::from_slice(body).map_err(|_| match status {
            200 => Failure::Unreadable,
            _ => failure(status, ""),
        })?;
        if status != 200 {
            let kind = value["error"]["type"]
                .as_str()
                .or_else(|| value["error"]["code"].as_str())
                .or_else(|| value["error"]["status"].as_str())
                .unwrap_or_default();
            return Err(failure(status, kind));
        }
        let first = self.calls();
        let (items, raw) = match provider {
            Provider::Claude => claude_read(&value)?,
            Provider::OpenAi => openai_read(&value)?,
            Provider::Gemini => gemini_read(&value, first)?,
        };
        let mut reply = Reply {
            text: String::new(),
            calls: Vec::new(),
        };
        for item in &items {
            match item {
                Item::Text(text) => {
                    if !reply.text.is_empty() {
                        reply.text.push('\n');
                    }
                    reply.text.push_str(text.trim());
                }
                Item::Call { id, name, input } => {
                    reply.calls.push((id.clone(), name.clone(), input.clone()))
                }
                Item::Done { .. } | Item::Image { .. } => {}
            }
        }
        self.turns.push(Turn {
            assistant: true,
            items,
            raw: raw.map(|raw| (provider, raw)),
        });
        Ok(reply)
    }
}

fn failure(status: u16, kind: &str) -> Failure {
    let kind = kind.to_ascii_lowercase();
    match status {
        401 | 403 => Failure::Key,
        404 => Failure::Model,
        429 => Failure::Limit,
        _ if kind.contains("quota") || kind.contains("credit") || kind.contains("billing") => {
            Failure::Limit
        }
        _ if kind.contains("not_found") => Failure::Model,
        500 | 502 | 503 | 504 | 529 => Failure::Busy,
        _ => {
            // Only the machine word of the error, short and plain.
            let kind: String = kind
                .chars()
                .filter(|one| one.is_ascii_alphanumeric() || *one == '_')
                .take(40)
                .collect();
            Failure::Other(status, kind)
        }
    }
}

/// The request for the next reply.
pub fn request(
    provider: Provider,
    key: &str,
    model: &str,
    system: &str,
    conversation: &Conversation,
    tools: &[ToolSpec],
) -> Request {
    match provider {
        Provider::Claude => claude_request(key, model, system, conversation, tools),
        Provider::OpenAi => openai_request(key, model, system, conversation, tools),
        Provider::Gemini => gemini_request(key, model, system, conversation, tools),
    }
}

fn own_raw(turn: &Turn, provider: Provider) -> Option<&Value> {
    match &turn.raw {
        Some((by, raw)) if *by == provider => Some(raw),
        _ => None,
    }
}

fn claude_request(
    key: &str,
    model: &str,
    system: &str,
    conversation: &Conversation,
    tools: &[ToolSpec],
) -> Request {
    let messages: Vec<Value> = conversation
        .turns
        .iter()
        .map(|turn| {
            let role = if turn.assistant { "assistant" } else { "user" };
            let content = match own_raw(turn, Provider::Claude) {
                Some(raw) => raw.clone(),
                None => Value::Array(
                    turn.items
                        .iter()
                        .map(|item| match item {
                            Item::Text(text) => json!({ "type": "text", "text": text }),
                            Item::Image { media, data } => json!({
                                "type": "image",
                                "source": { "type": "base64", "media_type": media, "data": data }
                            }),
                            Item::Call { id, name, input } => {
                                json!({ "type": "tool_use", "id": id, "name": name, "input": input })
                            }
                            Item::Done { id, content, error, .. } => json!({
                                "type": "tool_result", "tool_use_id": id,
                                "content": content, "is_error": error
                            }),
                        })
                        .collect(),
                ),
            };
            json!({ "role": role, "content": content })
        })
        .collect();
    let tools: Vec<Value> = tools
        .iter()
        .map(|tool| json!({ "name": tool.name, "description": tool.description, "input_schema": tool.schema }))
        .collect();
    let mut body = json!({
        "model": model,
        "max_tokens": 16000,
        "system": system,
        "tools": tools,
        "messages": messages,
    });
    let mut headers = claude_headers(key);
    if claude_current(model) {
        body["output_config"] = json!({ "effort": "medium" });
        // A refusal is retried on a suitable model by the API itself.
        body["fallbacks"] = json!("default");
        headers.push(("anthropic-beta", "server-side-fallback-2026-07-01".into()));
    }
    headers.push(("Content-Type", "application/json".into()));
    Request {
        url: format!("{CLAUDE}/messages"),
        headers,
        body: serde_json::to_vec(&body).unwrap_or_default(),
    }
}

fn claude_read(value: &Value) -> Result<(Vec<Item>, Option<Value>), Failure> {
    if value["stop_reason"] == "refusal" {
        return Err(Failure::Refused);
    }
    let mut content = value["content"]
        .as_array()
        .cloned()
        .ok_or(Failure::Unreadable)?;
    // What the refusing model wrote before the fallback block is not part of the turn.
    if let Some(at) = content
        .iter()
        .rposition(|block| block["type"] == "fallback")
    {
        content.drain(..at);
    }
    let items = content
        .iter()
        .filter_map(|block| match block["type"].as_str()? {
            "text" => Some(Item::Text(block["text"].as_str()?.to_string())),
            "tool_use" => Some(Item::Call {
                id: block["id"].as_str()?.to_string(),
                name: block["name"].as_str()?.to_string(),
                input: block["input"].clone(),
            }),
            _ => None,
        })
        .collect();
    Ok((items, Some(Value::Array(content))))
}

fn openai_request(
    key: &str,
    model: &str,
    system: &str,
    conversation: &Conversation,
    tools: &[ToolSpec],
) -> Request {
    let mut messages = vec![json!({ "role": "system", "content": system })];
    for turn in &conversation.turns {
        if turn.assistant {
            let text: Vec<&str> = turn
                .items
                .iter()
                .filter_map(|item| match item {
                    Item::Text(text) => Some(text.as_str()),
                    _ => None,
                })
                .collect();
            let calls: Vec<Value> = turn
                .items
                .iter()
                .filter_map(|item| match item {
                    Item::Call { id, name, input } => Some(json!({
                        "id": id, "type": "function",
                        "function": { "name": name, "arguments": input.to_string() }
                    })),
                    _ => None,
                })
                .collect();
            let mut message = json!({ "role": "assistant", "content": text.join("\n") });
            if !calls.is_empty() {
                message["tool_calls"] = Value::Array(calls);
            }
            messages.push(message);
            continue;
        }
        let mut parts: Vec<Value> = Vec::new();
        for item in &turn.items {
            match item {
                Item::Text(text) => parts.push(json!({ "type": "text", "text": text })),
                Item::Image { media, data } => parts.push(json!({
                    "type": "image_url",
                    "image_url": { "url": format!("data:{media};base64,{data}") }
                })),
                Item::Done { id, content, .. } => {
                    messages.push(json!({ "role": "tool", "tool_call_id": id, "content": content }))
                }
                Item::Call { .. } => {}
            }
        }
        match parts.as_slice() {
            [] => {}
            [only] if only["type"] == "text" => {
                messages.push(json!({ "role": "user", "content": only["text"] }))
            }
            _ => messages.push(json!({ "role": "user", "content": parts })),
        }
    }
    let tools: Vec<Value> = tools
        .iter()
        .map(|tool| {
            json!({ "type": "function", "function": {
                "name": tool.name, "description": tool.description, "parameters": tool.schema
            }})
        })
        .collect();
    let body = json!({ "model": model, "messages": messages, "tools": tools });
    Request {
        url: format!("{OPENAI}/chat/completions"),
        headers: vec![
            ("Authorization", format!("Bearer {key}")),
            ("Content-Type", "application/json".into()),
        ],
        body: serde_json::to_vec(&body).unwrap_or_default(),
    }
}

fn openai_read(value: &Value) -> Result<(Vec<Item>, Option<Value>), Failure> {
    let message = &value["choices"][0]["message"];
    if message.is_null() {
        return Err(Failure::Unreadable);
    }
    if message["refusal"]
        .as_str()
        .is_some_and(|one| !one.is_empty())
    {
        return Err(Failure::Refused);
    }
    let mut items = Vec::new();
    if let Some(text) = message["content"]
        .as_str()
        .filter(|one| !one.trim().is_empty())
    {
        items.push(Item::Text(text.to_string()));
    }
    for call in message["tool_calls"].as_array().into_iter().flatten() {
        let (Some(id), Some(name)) = (call["id"].as_str(), call["function"]["name"].as_str())
        else {
            continue;
        };
        let arguments = call["function"]["arguments"].as_str().unwrap_or("{}");
        let input = serde_json::from_str(arguments).unwrap_or_else(|_| json!({}));
        items.push(Item::Call {
            id: id.into(),
            name: name.into(),
            input,
        });
    }
    Ok((items, None))
}

fn gemini_request(
    key: &str,
    model: &str,
    system: &str,
    conversation: &Conversation,
    tools: &[ToolSpec],
) -> Request {
    let contents: Vec<Value> = conversation
        .turns
        .iter()
        .map(|turn| {
            if let Some(raw) = own_raw(turn, Provider::Gemini) {
                return raw.clone();
            }
            let parts: Vec<Value> = turn
                .items
                .iter()
                .map(|item| match item {
                    Item::Text(text) => json!({ "text": text }),
                    Item::Image { media, data } => {
                        json!({ "inlineData": { "mimeType": media, "data": data } })
                    }
                    Item::Call { name, input, .. } => {
                        json!({ "functionCall": { "name": name, "args": input } })
                    }
                    Item::Done { name, content, error, .. } => json!({
                        "functionResponse": { "name": name, "response":
                            if *error { json!({ "error": content }) } else { json!({ "result": content }) } }
                    }),
                })
                .collect();
            let role = if turn.assistant { "model" } else { "user" };
            json!({ "role": role, "parts": parts })
        })
        .collect();
    let declarations: Vec<Value> = tools
        .iter()
        .map(|tool| {
            json!({ "name": tool.name, "description": tool.description,
                    "parametersJsonSchema": tool.schema })
        })
        .collect();
    let body = json!({
        "systemInstruction": { "parts": [{ "text": system }] },
        "contents": contents,
        "tools": [{ "functionDeclarations": declarations }],
    });
    Request {
        url: format!("{GEMINI}/models/{model}:generateContent"),
        headers: vec![
            ("x-goog-api-key", key.to_string()),
            ("Content-Type", "application/json".into()),
        ],
        body: serde_json::to_vec(&body).unwrap_or_default(),
    }
}

fn gemini_read(value: &Value, first: usize) -> Result<(Vec<Item>, Option<Value>), Failure> {
    let candidate = &value["candidates"][0];
    if candidate.is_null() {
        let blocked = !value["promptFeedback"]["blockReason"].is_null();
        return Err(if blocked {
            Failure::Refused
        } else {
            Failure::Unreadable
        });
    }
    if matches!(
        candidate["finishReason"].as_str(),
        Some("SAFETY" | "PROHIBITED_CONTENT")
    ) {
        return Err(Failure::Refused);
    }
    let content = candidate["content"].clone();
    let mut items = Vec::new();
    for part in content["parts"].as_array().into_iter().flatten() {
        if part["thought"].as_bool() == Some(true) {
            continue;
        }
        if let Some(text) = part["text"].as_str().filter(|one| !one.trim().is_empty()) {
            items.push(Item::Text(text.to_string()));
        }
        if let Some(name) = part["functionCall"]["name"].as_str() {
            // Older models give calls no id: ours tell them apart.
            let id = part["functionCall"]["id"]
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| format!("call_{}", first + items.len()));
            let input = part["functionCall"]["args"].clone();
            let input = if input.is_null() { json!({}) } else { input };
            items.push(Item::Call {
                id,
                name: name.into(),
                input,
            });
        }
    }
    let raw = (!content.is_null()).then_some(content);
    Ok((items, raw))
}

/// Asks which models the key may use.
pub fn models_request(provider: Provider, key: &str) -> Request {
    let (url, headers) = match provider {
        Provider::Claude => (format!("{CLAUDE}/models?limit=100"), claude_headers(key)),
        Provider::OpenAi => (
            format!("{OPENAI}/models"),
            vec![("Authorization", format!("Bearer {key}"))],
        ),
        Provider::Gemini => (
            format!("{GEMINI}/models?pageSize=200"),
            vec![("x-goog-api-key", key.to_string())],
        ),
    };
    Request {
        url,
        headers,
        body: Vec::new(),
    }
}

/// The models that can chat, best first.
pub fn read_models(provider: Provider, status: u16, body: &[u8]) -> Result<Vec<String>, Failure> {
    let value: Value = serde_json::from_slice(body).map_err(|_| failure(status, ""))?;
    if status != 200 {
        let kind = value["error"]["type"].as_str().unwrap_or_default();
        return Err(failure(status, kind));
    }
    let mut models: Vec<(String, i64)> = match provider {
        Provider::Claude => value["data"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|one| Some((one["id"].as_str()?.to_string(), 0)))
            .collect(),
        Provider::OpenAi => value["data"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|one| {
                let id = one["id"].as_str()?;
                let chats = id.starts_with("gpt-") || id.starts_with('o');
                let other = [
                    "audio",
                    "realtime",
                    "image",
                    "tts",
                    "transcribe",
                    "search",
                    "embedding",
                    "moderation",
                ]
                .iter()
                .any(|word| id.contains(word));
                (chats && !other).then(|| (id.to_string(), one["created"].as_i64().unwrap_or(0)))
            })
            .collect(),
        Provider::Gemini => value["models"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|one| {
                let name = one["name"].as_str()?.trim_start_matches("models/");
                let chats = one["supportedGenerationMethods"]
                    .as_array()
                    .is_some_and(|all| all.iter().any(|method| method == "generateContent"));
                (chats && name.starts_with("gemini")).then(|| (name.to_string(), 0))
            })
            .collect(),
    };
    if provider == Provider::OpenAi {
        models.sort_by_key(|one| std::cmp::Reverse(one.1));
    }
    let mut models: Vec<String> = models.into_iter().map(|(id, _)| id).collect();
    let best = match provider {
        Provider::Claude => models.iter().position(|one| one == "claude-opus-5-6"),
        Provider::OpenAi => None,
        Provider::Gemini => models.iter().position(|one| one.contains("pro")),
    };
    if let Some(best) = best {
        let one = models.remove(best);
        models.insert(0, one);
    }
    Ok(models)
}

/// The media type of a picture the providers read, from its first bytes.
pub fn image_media(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0xFF, 0xD8, 0xFF, ..] => Some("image/jpeg"),
        [b'G', b'I', b'F', b'8', ..] => Some("image/gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        _ => None,
    }
}

/// Standard base64 with padding.
pub fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (chunk[0] as u32) << 16
            | (*chunk.get(1).unwrap_or(&0) as u32) << 8
            | *chunk.get(2).unwrap_or(&0) as u32;
        for (place, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            if place <= chunk.len() {
                out.push(LETTERS[(n >> shift & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}
