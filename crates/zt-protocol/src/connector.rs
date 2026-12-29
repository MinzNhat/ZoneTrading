//! Connector registration and relay contracts (`/api/connector/*` and `/ws/connector`).

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One linked MT5 connector entry inside [`ConnectorListResponse`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ConnectorItem {
    /// Stable connector identifier.
    pub id: String,
    /// Display name chosen by the user.
    pub name: String,
    /// Whether this connector is currently online over `/ws/connector`.
    pub online: bool,
    /// Connector role (`"data"`, `"trade"`, `"both"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// Latest reported broker account info, when online.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account: Option<Value>,
    /// Latest problem string reported by the connector, if offline/error.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
}

/// `GET /api/connector` — list of connectors belonging to the signed-in user.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ConnectorListResponse {
    /// Whether this server offers a downloadable connector package.
    pub program_available: bool,
    /// Connectors registered to the current user.
    pub connectors: Vec<ConnectorItem>,
}

/// `POST /api/connector` — create a short-lived pairing code for a new connector.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ConnectorPairResponse {
    /// Pairing code to enter into the Connector app.
    pub code: String,
    /// Full `https://host/#CODE` pairing string, when provided.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Seconds until the pairing code expires.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_in: Option<u64>,
}

/// One relayed HTTP request sent from the server to a connector over `/ws/connector`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelayRequest {
    /// Correlation identifier matched by the connector's reply frame.
    pub id: u64,
    /// HTTP method (`"GET"` or `"POST"`).
    pub method: String,
    /// Relative path allowed by `rules.py` (e.g. `"mt5/state"`).
    pub path: String,
    /// Query parameters as `[key, value]` pairs.
    #[serde(default)]
    pub query: Vec<(String, String)>,
    /// Optional UTF-8 request body.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
}
