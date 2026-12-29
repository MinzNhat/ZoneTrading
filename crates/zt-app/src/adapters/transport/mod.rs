//! One HTTP port for every platform: bounded, cancellable and delivered in chunks.
//! Requests never block the UI thread and events only arrive through [`Transport::poll`].
use makepad_widgets::*;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(target_arch = "wasm32")]
mod web;

#[cfg(not(target_arch = "wasm32"))]
pub use native::{net_note, Transport};
#[cfg(target_arch = "wasm32")]
pub use web::Transport;

/// Requests beyond this are refused with [`HttpFailure::Busy`], not queued.
pub const MAX_ACTIVE: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CallId(u64);

impl CallId {
    /// Never used twice in one run: in a browser every client sees the answers of all others,
    /// and only the number tells them apart.
    fn next() -> Self {
        static LAST: AtomicU64 = AtomicU64::new(0);
        Self(LAST.fetch_add(1, Ordering::Relaxed) + 1)
    }
}

pub struct HttpCall {
    pub method: HttpMethod,
    /// Absolute on native targets. The Web build also accepts a same-origin path.
    pub url: String,
    pub headers: Vec<(&'static str, String)>,
    pub body: Vec<u8>,
    pub max_body: usize,
    /// Longest silence allowed. The Web backend uses a fixed 90 seconds.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub idle: Duration,
}

impl HttpCall {
    pub fn get(url: String, max_body: usize) -> Self {
        Self {
            method: HttpMethod::GET,
            url,
            headers: Vec::new(),
            body: Vec::new(),
            max_body,
            idle: Duration::from_secs(90),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpFailure {
    Busy,
    TooLarge,
    Timeout,
    /// Plain `http://` is only allowed to loopback or literal private LAN IPs.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    CleartextBlocked,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Connect,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Reset,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    InvalidResponse,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Io,
    Connection,
}

impl HttpFailure {
    /// Static, secret-free diagnostic code for unreachable-server notices.
    pub fn code(self) -> &'static str {
        match self {
            Self::Busy => "busy",
            Self::TooLarge => "too_large",
            Self::Timeout => "timeout",
            Self::CleartextBlocked => "cleartext",
            Self::Connect => "connect",
            Self::Reset => "reset",
            Self::InvalidResponse => "invalid_response",
            Self::Io => "io",
            Self::Connection => "connection",
        }
    }
}

#[derive(Debug)]
pub enum HttpEvent {
    Chunk(Vec<u8>),
    /// All chunks were delivered. Check `status` before using them.
    Done {
        status: u16,
    },
    Failed(HttpFailure),
}
