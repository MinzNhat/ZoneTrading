//! Core's sign-in contract: what is sent, what comes back and what a refusal means.
//! Nothing here talks to the network or stores anything.
use serde::{Deserialize, Serialize};
use std::fmt;
use zt_protocol::auth::{AuthConfig, AuthSession, LoginRequest, RefreshRequest};

/// Longest email Core accepts, in characters.
pub const EMAIL_LIMIT: usize = 254;
/// Longest password Core accepts, in characters.
pub const PASSWORD_LIMIT: usize = 256;
/// Core's own minimum, used until its policy answers.
pub const NEW_PASSWORD_MINIMUM: usize = 10;

/// The signed-in account, as Core sends it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    /// Core's id of the account.
    pub id: String,
    /// Email address of the account.
    pub email: String,
    /// What the host lets the account do; `owner` is the host's own account.
    #[serde(default)]
    pub roles: Vec<String>,
    /// When the account goes (seconds), if its person asked to delete it: signing in again
    /// within the day asks whether to keep it.
    #[serde(default, rename = "deleteAt")]
    pub delete_at: Option<i64>,
}

impl Account {
    /// The host's own account.
    pub fn is_owner(&self) -> bool {
        self.roles.iter().any(|one| one == "owner")
    }

    /// The owner or an admin the owner named: may open the host's console.
    pub fn is_staff(&self) -> bool {
        self.roles
            .iter()
            .any(|one| one == "owner" || one == "admin")
    }

    /// The two letters of the account's avatar.
    pub fn initials(&self) -> String {
        self.email
            .chars()
            .take(2)
            .collect::<String>()
            .to_uppercase()
    }
}

/// A signed-in session. Its `Debug` text never contains a token.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    access_token: String,
    refresh_token: String,
    user: Account,
}

impl fmt::Debug for Session {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("Session").finish_non_exhaustive()
    }
}

/// A session on disk belongs to one Core: its tokens are never sent to another address.
#[derive(Serialize, Deserialize)]
struct Stored {
    core: String,
    session: Session,
}

impl Session {
    /// A session from Core's answer; `None` when a token or the account id is empty or unusable.
    pub fn decode(body: &[u8]) -> Option<Self> {
        let raw: AuthSession = serde_json::from_slice(body).ok()?;
        let session = Self {
            access_token: raw.access_token,
            refresh_token: raw.refresh_token,
            user: Account {
                id: raw.user.id,
                email: raw.user.email,
                roles: raw.user.roles,
                delete_at: raw.user.delete_at,
            },
        };
        let parts = [
            &session.access_token,
            &session.refresh_token,
            &session.user.id,
        ];
        // A control character would break the header the token is sent in.
        let usable = |part: &&String| !part.is_empty() && !part.chars().any(char::is_control);
        parts.iter().all(usable).then_some(session)
    }

    /// The account it belongs to.
    pub fn account(&self) -> &Account {
        &self.user
    }

    /// The account was kept: it no longer goes.
    pub fn forget_deletion(&mut self) {
        self.user.delete_at = None;
    }

    /// The value of the `Authorization` header.
    pub fn bearer(&self) -> String {
        format!("Bearer {}", self.access_token)
    }

    /// Body of both `/auth/refresh` and `/auth/logout`.
    pub fn refresh_body(&self) -> Vec<u8> {
        serde_json::to_vec(&RefreshRequest {
            refresh_token: self.refresh_token.clone(),
        })
        .unwrap_or_default()
    }

    /// The session to save on the device, tied to the Core at `core`.
    pub fn to_stored(&self, core: &str) -> Vec<u8> {
        let stored = Stored {
            core: core.to_string(),
            session: self.clone(),
        };
        serde_json::to_vec(&stored).unwrap_or_default()
    }

    /// A saved session, only when it was saved for the Core at `core`.
    pub fn from_stored(bytes: &[u8], core: &str) -> Option<Self> {
        let stored: Stored = serde_json::from_slice(bytes).ok()?;
        (stored.core == core).then_some(stored.session)
    }
}

fn json(value: &serde_json::Value) -> Vec<u8> {
    value.to_string().into_bytes()
}

/// Signing in to an account or opening a new one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Entry {
    /// An existing account.
    #[default]
    SignIn,
    /// A new account.
    Register,
}

impl Entry {
    /// The Core endpoint the form is sent to.
    pub fn path(self) -> &'static str {
        match self {
            Self::SignIn => "/api/auth/login",
            Self::Register => "/api/auth/register",
        }
    }

    /// The request body as JSON, or `None` while the form is not complete.
    /// A new account needs the host's terms accepted (`terms`); signing in does not.
    pub fn body_value(
        self,
        email: &str,
        password: &str,
        terms: bool,
        policy: &Policy,
    ) -> Option<serde_json::Value> {
        let email = email.trim();
        let minimum = match self {
            Self::SignIn => 1,
            Self::Register => policy.password_min_length,
        };
        let length = password.chars().count();
        let complete = !email.is_empty()
            && email.chars().count() <= EMAIL_LIMIT
            && (minimum..=PASSWORD_LIMIT).contains(&length);
        match self {
            Self::SignIn if complete => serde_json::to_value(LoginRequest {
                email: email.to_string(),
                password: password.to_string(),
            })
            .ok(),
            Self::Register if complete && terms => Some(serde_json::json!({
                "email": email,
                "password": password,
                "acceptedTerms": true,
            })),
            _ => None,
        }
    }

    /// Serialized request body, or `None` while the form is not complete.
    pub fn body(
        self,
        email: &str,
        password: &str,
        terms: bool,
        policy: &Policy,
    ) -> Option<Vec<u8>> {
        self.body_value(email, password, terms, policy)
            .map(|value| json(&value))
    }
}

/// `GET /api/auth/config`. Closed until Core explicitly allows sign-up.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Policy {
    /// The host lets new accounts be opened.
    pub registration_enabled: bool,
    /// Shortest new password the host accepts, in characters.
    pub password_min_length: usize,
    /// Whether someone who is not signed in may use the server at all.
    pub guest_access: bool,
    /// The host keeps no paper accounts: paper trading runs and is saved on the device.
    pub paper_on_device: bool,
    /// Accounts can be opened through Google.
    pub google: bool,
    /// A new account needs a code mailed to its address.
    pub email_codes: bool,
    /// Email and password accounts; a host may sign in with Google only.
    pub password_sign_in: bool,
    /// The host lets an account delete itself and write to its owner (`/api/account/*`,
    /// `/api/support`).
    pub account_tools: bool,
    /// Explicit capabilities advertised by the server (e.g. `"password"`, `"connector"`,
    /// `"mcp"`, `"paperSync"`, `"google"`, `"emailCode"`, `"accountDelete"`, `"support"`).
    /// Empty when omitted by older servers.
    pub features: Vec<String>,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            registration_enabled: false,
            password_min_length: NEW_PASSWORD_MINIMUM,
            guest_access: true,
            paper_on_device: false,
            google: false,
            email_codes: false,
            password_sign_in: true,
            account_tools: false,
            features: Vec::new(),
        }
    }
}

impl Policy {
    /// Whether the server explicitly advertised `name` in `features`.
    pub fn has_feature(&self, name: &str) -> bool {
        self.features.iter().any(|one| one == name)
    }

    /// The policy from Core's answer.
    pub fn decode(body: &[u8]) -> Option<Self> {
        let raw: AuthConfig = serde_json::from_slice(body).ok()?;
        // Preserve defaults when fields are omitted on older servers.
        let value: serde_json::Value = serde_json::from_slice(body).ok()?;
        let obj = value.as_object()?;
        let defaults = Self::default();
        let bool_or = |key: &str, parsed: bool, fallback: bool| {
            if obj.contains_key(key) {
                parsed
            } else {
                fallback
            }
        };
        let password_min_length = if obj.contains_key("passwordMinLength") {
            raw.password_min_length
        } else {
            defaults.password_min_length
        };
        let has_features_field = obj.contains_key("features");
        let has = |name: &str| raw.features.iter().any(|one| one == name);
        let (google, email_codes, password_sign_in, account_tools) = if has_features_field {
            (
                has("google"),
                has("emailCode"),
                has("password"),
                has("accountDelete") || has("support"),
            )
        } else {
            (
                bool_or("google", raw.google, defaults.google),
                bool_or("emailCodes", raw.email_codes, defaults.email_codes),
                bool_or(
                    "passwordSignIn",
                    raw.password_sign_in,
                    defaults.password_sign_in,
                ),
                bool_or("accountTools", raw.account_tools, defaults.account_tools),
            )
        };
        Some(Self {
            registration_enabled: bool_or(
                "registrationEnabled",
                raw.registration_enabled,
                defaults.registration_enabled,
            ),
            password_min_length,
            guest_access: bool_or("guestAccess", raw.guest_access, defaults.guest_access),
            paper_on_device: bool_or(
                "paperOnDevice",
                raw.paper_on_device,
                defaults.paper_on_device,
            ),
            google,
            email_codes,
            password_sign_in,
            account_tools,
            features: raw.features,
        })
    }
}

/// Why Core refused, as far as the user can act on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The email or password is wrong.
    WrongCredentials,
    /// An account with this email already exists.
    EmailTaken,
    /// Core did not accept the form of the email or password.
    BadForm,
    /// Too many failed tries: the account is locked for a while.
    Locked,
    /// The host does not open new accounts.
    RegistrationClosed,
    /// Too many tries; wait before trying again.
    TooMany,
    /// The terms must be accepted first.
    TermsRequired,
    /// The session ended or was revoked: only signing in again helps.
    SessionEnded,
    /// A host-specific structured error code (handled by a host plugin if installed).
    Coded(String),
    /// Anything else, with its HTTP status.
    Unexpected(u16),
}

impl Refusal {
    /// `detail` is a text or `{code, message}`; only the stable code is used.
    pub fn read(status: u16, body: &[u8]) -> Self {
        let answer: serde_json::Value = serde_json::from_slice(body).unwrap_or_default();
        match answer["detail"]["code"].as_str() {
            Some("account_locked") => return Self::Locked,
            Some("registration_disabled") => return Self::RegistrationClosed,
            Some("session_revoked" | "session_invalid") => return Self::SessionEnded,
            Some("too_many_attempts") => return Self::TooMany,
            Some("terms_required") => return Self::TermsRequired,
            Some(code) if !code.is_empty() => return Self::Coded(code.to_string()),
            _ => {}
        }
        match status {
            401 => Self::WrongCredentials,
            409 => Self::EmailTaken,
            400 | 422 => Self::BadForm,
            _ => Self::Unexpected(status),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const ANSWER: &str = r#"{"accessToken":"a.b.c","refreshToken":"r-1",
        "user":{"id":"u1","email":"person@example.test","createdAt":"2026-01-01"}}"#;

    fn session() -> Session {
        Session::decode(ANSWER.as_bytes()).unwrap()
    }

    #[test]
    fn reads_a_session_and_hides_its_tokens() {
        let session = session();
        assert_eq!(session.account().email, "person@example.test");
        assert_eq!(session.account().initials(), "PE");
        assert_eq!(session.bearer(), "Bearer a.b.c");
        assert_eq!(session.refresh_body(), br#"{"refreshToken":"r-1"}"#);
        let shown = format!("{session:?}");
        assert!(!shown.contains("a.b.c") && !shown.contains("r-1"));
    }

    #[test]
    fn refuses_incomplete_or_unsafe_sessions() {
        for body in [
            "",
            "{}",
            r#"{"accessToken":"","refreshToken":"r","user":{"id":"u","email":"e"}}"#,
            r#"{"accessToken":"a\r\nX: 1","refreshToken":"r","user":{"id":"u","email":"e"}}"#,
        ] {
            assert_eq!(Session::decode(body.as_bytes()), None);
        }
    }

    #[test]
    fn a_stored_session_only_returns_to_its_own_core() {
        let stored = session().to_stored("https://core.test");
        assert_eq!(
            Session::from_stored(&stored, "https://core.test"),
            Some(session())
        );
        assert_eq!(Session::from_stored(&stored, "https://other.test"), None);
        assert_eq!(Session::from_stored(b"broken", "https://core.test"), None);
    }

    #[test]
    fn a_form_is_sent_only_when_complete() {
        let policy = Policy::default();
        let body = Entry::SignIn.body("  a@b.test ", "mật khẩu", false, &policy);
        let value: serde_json::Value = serde_json::from_slice(&body.unwrap()).unwrap();
        assert_eq!(value["email"], "a@b.test");
        assert_eq!(value["password"], "mật khẩu");
        assert!(Entry::SignIn.body("a@b.test", "", false, &policy).is_none());
        assert!(Entry::SignIn.body("  ", "secret", false, &policy).is_none());
        assert!(Entry::Register
            .body("a@b.test", "short", true, &policy)
            .is_none());
        // A new account waits for the terms.
        assert!(Entry::Register
            .body("a@b.test", "long enough", false, &policy)
            .is_none());
        let made = Entry::Register
            .body("a@b.test", "long enough", true, &policy)
            .unwrap();
        let made: serde_json::Value = serde_json::from_slice(&made).unwrap();
        assert_eq!(made["acceptedTerms"], true);
        let long = "x".repeat(PASSWORD_LIMIT + 1);
        assert!(Entry::SignIn
            .body("a@b.test", &long, false, &policy)
            .is_none());
    }

    #[test]
    fn policy_keeps_safe_defaults_for_missing_fields() {
        let fallback = Policy::default();
        assert!(!fallback.registration_enabled);
        let empty = Policy::decode(br#"{}"#).unwrap();
        assert!(!empty.registration_enabled);
        assert_eq!(empty.password_min_length, NEW_PASSWORD_MINIMUM);
        let opened = Policy::decode(br#"{"registrationEnabled":true}"#).unwrap();
        assert!(opened.registration_enabled);
        assert_eq!(Policy::decode(b"<html>"), None);
    }

    #[test]
    fn refusals_follow_the_code_before_the_status() {
        let coded = |code: &str| format!(r#"{{"detail":{{"code":"{code}","message":"x"}}}}"#);
        for (status, body, expected) in [
            (401, coded("account_locked"), Refusal::Locked),
            (
                403,
                coded("registration_disabled"),
                Refusal::RegistrationClosed,
            ),
            (401, coded("session_revoked"), Refusal::SessionEnded),
            (
                400,
                coded("custom_code"),
                Refusal::Coded("custom_code".into()),
            ),
            (401, r#"{"detail":"no"}"#.into(), Refusal::WrongCredentials),
            (409, r#"{"detail":"taken"}"#.into(), Refusal::EmailTaken),
            (422, r#"{"detail":[{"loc":[]}]}"#.into(), Refusal::BadForm),
            (502, "<html>".into(), Refusal::Unexpected(502)),
        ] {
            assert_eq!(Refusal::read(status, body.as_bytes()), expected);
        }
    }
}
