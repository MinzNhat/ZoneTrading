//! The MCP surface offered to AI clients (`/api/ai/link`, `/mcp/{token}`).

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One tool as MCP's `tools/list` returns it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolSpec {
    /// The tool's name, such as `draw` or `get_chart_context`.
    pub name: String,
    /// What the tool does, written for the model that calls it.
    pub description: String,
    /// JSON Schema of the tool's arguments.
    #[serde(rename = "inputSchema")]
    pub input_schema: Value,
}

/// `POST /api/ai/link` — newly minted (or active) MCP link for the signed-in user.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiLinkResponse {
    /// Opaque link token used in `/mcp/{token}` and `/ws/ai`.
    pub link: String,
    /// Full MCP endpoint URL for external AI clients, when the host knows its public origin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

impl std::fmt::Debug for AiLinkResponse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AiLinkResponse").finish_non_exhaustive()
    }
}

/// `DELETE /api/ai/link` — confirmation that the user's MCP link was revoked.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AiUnlinkResponse {
    /// Whether an active link was revoked.
    pub ok: bool,
}

/// `POST /mcp/{token}` — JSON-RPC 2.0 request envelope.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct McpRpcRequest {
    /// JSON-RPC version string (`"2.0"`).
    pub jsonrpc: String,
    /// Optional request ID (absent for notifications).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Value>,
    /// MCP method name (`"initialize"`, `"tools/list"`, `"tools/call"`, etc.).
    pub method: String,
    /// Optional method parameters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
}

/// JSON-RPC 2.0 error object inside [`McpRpcResponse`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct McpRpcError {
    /// JSON-RPC error code.
    pub code: i64,
    /// Human-readable error message.
    pub message: String,
}

/// `POST /mcp/{token}` — JSON-RPC 2.0 response envelope.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct McpRpcResponse {
    /// JSON-RPC version string (`"2.0"`).
    pub jsonrpc: String,
    /// Echoed request ID.
    #[serde(default)]
    pub id: Value,
    /// Successful result payload, when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    /// Error object, when the call failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<McpRpcError>,
}
