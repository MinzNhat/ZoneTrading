//! Downloadable client package availability contracts (`/api/apps/*`).

use serde::{Deserialize, Serialize};

/// `GET /api/apps` — which platform installers this host can serve.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppsAvailability {
    /// Whether a Windows app package is available.
    pub windows: bool,
    /// Whether a Windows connector package is available.
    pub connector: bool,
    /// Whether an Android APK package is available.
    pub android: bool,
}

/// `GET /api/apps/build` — metadata about the host's bundled app packages.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppBuildInfo {
    /// Host public address embedded in built packages.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    /// Optional version label.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}
