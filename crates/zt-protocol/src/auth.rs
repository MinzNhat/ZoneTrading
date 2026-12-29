//! Authentication and host capability contracts (`/api/auth/*`).

use serde::{Deserialize, Serialize};

/// `GET /api/auth/config` — host sign-in policy and advertised capabilities.
///
/// Fields added over time carry `#[serde(default)]` so older and newer servers interoperate.
/// When `features` is omitted (older Cloud servers), it defaults to empty and the app falls
/// back to the legacy boolean flags (`google`, `email_codes`, `password_sign_in`, `account_tools`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AuthConfig {
    /// Textual registration mode (`"disabled"` on self-hosted servers).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub registration: Option<String>,
    /// Whether public sign-up is open.
    pub registration_enabled: bool,
    /// Shortest password accepted for new accounts, in characters.
    pub password_min_length: usize,
    /// Whether unauthenticated guests may read public market data.
    pub guest_access: bool,
    /// Whether paper trading runs purely on the device without server paper accounts.
    pub paper_on_device: bool,
    /// Legacy flag: whether Google sign-in is enabled.
    pub google: bool,
    /// Legacy flag: whether email verification codes are required on sign-up.
    pub email_codes: bool,
    /// Legacy flag: whether email + password sign-in is enabled.
    pub password_sign_in: bool,
    /// Legacy flag: whether self-service account deletion and support routes exist.
    pub account_tools: bool,
    /// Explicit list of capability names offered by this server (e.g. `"password"`,
    /// `"connector"`, `"mcp"`, `"paperSync"`, `"google"`, `"emailCode"`, `"accountDelete"`,
    /// `"support"`). Empty when omitted by older servers.
    pub features: Vec<String>,
}

/// `POST /api/auth/login` — request body for email/password sign-in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginRequest {
    /// Account email address.
    pub email: String,
    /// Account password.
    pub password: String,
}

/// Account identity returned inside `POST /api/auth/login` and by `GET /api/auth/me`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthUser {
    /// Stable server identifier of the account.
    pub id: String,
    /// Email address of the account.
    pub email: String,
    /// Optional first name.
    #[serde(default)]
    pub first_name: Option<String>,
    /// Optional last name.
    #[serde(default)]
    pub last_name: Option<String>,
    /// Roles assigned to the account (`"owner"`, `"admin"`, `"trader"`).
    #[serde(default)]
    pub roles: Vec<String>,
    /// Account status string (e.g. `"ACTIVE"`).
    #[serde(default)]
    pub status: Option<String>,
    /// ISO-8601 creation timestamp.
    #[serde(default)]
    pub created_at: Option<String>,
    /// Scheduled deletion Unix timestamp in seconds, if deletion was requested.
    #[serde(default)]
    pub delete_at: Option<i64>,
}

/// `POST /api/auth/login` and `POST /api/auth/refresh` — signed-in session response.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthSession {
    /// Short-lived bearer token sent in the `Authorization` header.
    pub access_token: String,
    /// Refresh token used with `/api/auth/refresh` and `/api/auth/logout`.
    pub refresh_token: String,
    /// Signed-in account metadata.
    pub user: AuthUser,
}

impl std::fmt::Debug for AuthSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthSession")
            .field("user", &self.user)
            .finish_non_exhaustive()
    }
}

/// `POST /api/auth/refresh` and `POST /api/auth/logout` — request body carrying a refresh token.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RefreshRequest {
    /// Refresh token issued by login or an earlier refresh.
    pub refresh_token: String,
}

impl std::fmt::Debug for RefreshRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RefreshRequest").finish_non_exhaustive()
    }
}

/// `POST /api/auth/email-code` — request a sign-up verification code (Cloud feature `"emailCode"`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmailCodeRequest {
    /// Destination email address.
    pub email: String,
    /// Preferred email language (`"en"` or `"vi"`).
    #[serde(default)]
    pub lang: Option<String>,
}

/// `POST /api/auth/google/begin` — request body to start Google OAuth (Cloud feature `"google"`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoogleBeginRequest {
    /// Whether the user has accepted the host's terms.
    #[serde(default)]
    pub terms: bool,
    /// Whether the browser tab should redirect back to the Web app.
    #[serde(default)]
    pub back: bool,
}

/// `POST /api/auth/google/begin` — response containing the polling pair secret and auth URL.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoogleBeginResponse {
    /// Per-attempt secret used to poll `/api/auth/google/poll`.
    pub pair: String,
    /// Authorization URL to open in the user's browser.
    pub url: String,
}

impl std::fmt::Debug for GoogleBeginResponse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GoogleBeginResponse")
            .field("url", &self.url)
            .finish_non_exhaustive()
    }
}

/// `POST /api/auth/google/poll` — request body to poll a Google sign-in attempt.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GooglePollRequest {
    /// Per-attempt secret returned by `/api/auth/google/begin`.
    pub pair: String,
}

impl std::fmt::Debug for GooglePollRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GooglePollRequest").finish_non_exhaustive()
    }
}

/// `POST /api/auth/google/accept` — accept terms for a newly authenticated Google account.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoogleAcceptRequest {
    /// Per-attempt secret returned by `/api/auth/google/begin`.
    pub pair: String,
    /// Confirmation that the host's terms were accepted.
    pub accepted_terms: bool,
}

impl std::fmt::Debug for GoogleAcceptRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GoogleAcceptRequest")
            .field("accepted_terms", &self.accepted_terms)
            .finish_non_exhaustive()
    }
}

/// `POST /api/auth/google/poll` — intermediate reply when terms must be accepted first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GoogleNeedsTerms {
    /// True when the account cannot be created until terms are accepted.
    pub needs_terms: bool,
    /// Email address verified by Google.
    pub email: String,
}
