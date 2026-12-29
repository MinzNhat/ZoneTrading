//! Account profile, chart settings, drawings, Telegram, and paper-book sync contracts
//! (`/api/profile/*`).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// `GET /api/profile/preferences` and `PUT /api/profile/preferences` — versioned preferences.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PreferencesResponse {
    /// Optimistic-concurrency revision.
    pub revision: u64,
    /// Preferences document (`{ version, namespaces }`).
    pub document: PreferencesDocument,
    /// ISO-8601 timestamp of the last save.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
}

/// Inner document of `/api/profile/preferences`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PreferencesDocument {
    /// Document schema version.
    pub version: u32,
    /// Namespaced preference bags (theme, accent, panels, hotkeys, etc.).
    pub namespaces: BTreeMap<String, Value>,
}

/// `PUT /api/profile/preferences` — save request body.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreferencesWrite {
    /// Expected server revision.
    pub revision: u64,
    /// Updated preferences document.
    pub document: PreferencesDocument,
}

/// `GET /api/profile/chart-settings` and `PATCH /api/profile/chart-settings` — layered settings.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChartSettingsResponse {
    /// Optimistic-concurrency revision.
    pub revision: u64,
    /// Layered chart-settings document.
    pub document: ChartSettingsDocument,
    /// Optional ISO-8601 timestamp of the last save.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
}

/// Inner document of `/api/profile/chart-settings`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChartSettingsDocument {
    /// Document schema version.
    pub version: u32,
    /// General settings shared across all symbols and timeframes.
    pub general: BTreeMap<String, Value>,
    /// Per-symbol overrides keyed by symbol name.
    pub symbols: BTreeMap<String, BTreeMap<String, Value>>,
    /// Per-timeframe overrides keyed by timeframe code.
    pub timeframes: BTreeMap<String, BTreeMap<String, Value>>,
    /// Per-(symbol, timeframe) overrides.
    pub pairs: BTreeMap<String, BTreeMap<String, Value>>,
}

/// `PATCH /api/profile/chart-settings` — partial layer update.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartSettingsPatch {
    /// Expected server revision.
    pub revision: u64,
    /// Partial layer changes (`general`, `symbols`, `timeframes`, `pairs`).
    pub patch: Value,
}

/// `GET /api/profile/drawings/{symbol}` and `PUT /api/profile/drawings/{symbol}` — response.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DrawingsResponse {
    /// Optimistic-concurrency revision.
    pub revision: u64,
    /// Drawings document for this symbol or `(server, symbol)` bucket.
    pub document: DrawingsDocument,
    /// Optional ISO-8601 timestamp of the last save.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
}

/// Inner document of `/api/profile/drawings/*`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DrawingsDocument {
    /// Document schema version.
    pub version: u32,
    /// Serialized drawings belonging to this symbol bucket.
    pub drawings: Vec<Value>,
}

/// `PUT /api/profile/drawings/{symbol}` — save request body.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DrawingsWrite {
    /// Expected server revision.
    pub revision: u64,
    /// Updated drawings document.
    pub document: DrawingsDocument,
}

/// `GET/PUT /api/profile/telegram` — per-account Telegram alert credentials.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TelegramSettings {
    /// Bot API token, omitted when not configured.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    /// Target chat ID or `@channel`, omitted when not configured.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chat: Option<String>,
}

impl std::fmt::Debug for TelegramSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TelegramSettings")
            .field("configured", &self.token.is_some())
            .field("chat", &self.chat)
            .finish()
    }
}

/// `GET /api/profile/paper` and `PUT /api/profile/paper` — revisioned device paper book.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PaperBookResponse {
    /// Optimistic-concurrency revision (`0` when the host has no saved book yet).
    pub revision: u64,
    /// Stored paper-book document.
    pub document: PaperBookDocument,
    /// Optional ISO-8601 timestamp of the last save.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
}

/// Inner document of `/api/profile/paper`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PaperBookDocument {
    /// Serialized device paper book, or `None` when the host has no book yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub book: Option<String>,
}

/// `PUT /api/profile/paper` — save request body for the device paper book.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaperBookWrite {
    /// Expected server revision (`0` on first upload).
    pub revision: u64,
    /// Paper-book document to persist.
    pub document: PaperBookDocument,
}
