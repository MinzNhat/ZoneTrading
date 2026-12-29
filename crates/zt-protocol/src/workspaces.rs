//! Workspace and layout-template document contracts (`/api/workspaces*`, `/api/layout-templates*`).

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One revisioned workspace or layout-template record returned by `GET` and `PUT` on
/// `/api/workspaces` and `/api/layout-templates`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentRecord {
    /// Stable document identifier.
    pub id: String,
    /// Monotonically increasing optimistic-concurrency revision.
    pub revision: u64,
    /// Versioned document payload (workspace v2 or layout template).
    pub document: Value,
    /// Optional ISO-8601 timestamp of the last save.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
}

/// `PUT /api/workspaces/{id}` and `PUT /api/layout-templates/{id}` — save request body.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentWrite {
    /// Last known server revision (`0` when creating a new record).
    pub revision: u64,
    /// Document payload to persist.
    pub document: Value,
}
