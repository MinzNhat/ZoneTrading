//! The MCP surface offered to AI clients: tool names, descriptions and input schemas.

use serde::{Deserialize, Serialize};

/// One tool as MCP's `tools/list` returns it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ToolSpec {
    /// The tool's name, such as `draw` or `get_chart_context`.
    pub name: String,
    /// What the tool does, written for the model that calls it.
    pub description: String,
    /// JSON Schema of the tool's arguments.
    #[serde(rename = "inputSchema")]
    pub input_schema: serde_json::Value,
}
