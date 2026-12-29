//! Cloud-only self-service account and support contracts (`/api/account/*`, `/api/support`).

use serde::{Deserialize, Serialize};

/// `POST /api/account/delete` — request scheduled deletion of the signed-in account.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AccountDeleteRequest {
    /// Optional password confirmation for password-based accounts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password: Option<String>,
    /// Optional reason provided by the user.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// `POST /api/account/delete` and `POST /api/account/restore` — deletion schedule response.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AccountDeletionStatus {
    /// Scheduled deletion Unix timestamp in seconds, or `None` after restore.
    pub delete_at: Option<i64>,
}

/// `POST /api/support` — create a support/feedback message.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SupportCreateRequest {
    /// Message category (e.g. `"bug"`, `"question"`, `"feedback"`).
    pub kind: String,
    /// Message body text.
    pub message: String,
}

/// One support message returned by `GET /api/support`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SupportMessage {
    /// Stable message identifier.
    pub id: String,
    /// Message category.
    pub kind: String,
    /// Message body text.
    pub message: String,
    /// Optional staff reply.
    pub reply: Option<String>,
    /// ISO-8601 creation timestamp.
    pub created_at: Option<String>,
}

/// `GET /api/support` — list of support messages for the signed-in user.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SupportListResponse {
    /// Messages ordered newest first.
    pub items: Vec<SupportMessage>,
}
