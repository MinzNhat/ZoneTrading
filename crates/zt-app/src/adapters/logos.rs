//! Fetches broker and symbol PNG logos from Core's `/api/market/logo` proxy and uploads them
//! into the shared UI `logo_art` texture cache. Never blocks the UI thread and caps concurrency
//! so chart candle requests always stay fast. Each logo is also kept on this device, so the next
//! run shows it at once; one older than a week is fetched again behind it, and one Core does not
//! have is asked for again only after a few days.
use super::core::base_address;
use super::transport::{CallId, HttpCall, HttpEvent, Transport};
use makepad_widgets::{
    image_cache::decode_image_from_data,
    makepad_platform::storage::{StorageRequestId, StorageResult},
    *,
};
use std::collections::{HashMap, VecDeque};
use std::time::Duration;
use zt_ui::components::logo_art;

const MAX_LOGO_BYTES: usize = 256 * 1024;
/// A news picture is fetched from its own address; never kept on the device.
pub const PICTURE_PREFIX: &str = "url|";
const MAX_PICTURE_BYTES: usize = 1536 * 1024;
const MAX_CONCURRENT: usize = 6;
/// Where the logos are kept on this device.
const NAMESPACE: &str = "zonetrading-logos-2";
/// A kept logo older than this is fetched again (it still shows meanwhile).
const REFRESH_AFTER: i64 = 7 * 86_400;
/// A logo Core does not have is asked for again after this long.
const MISSING_FOR: i64 = 3 * 86_400;

pub struct LogoLoader {
    base: String,
    bearer: Option<String>,
    transport: Transport,
    queue: VecDeque<String>,
    active: HashMap<CallId, (String, Vec<u8>)>,
    /// Logos being read from this device.
    reading: HashMap<StorageRequestId, String>,
}

impl Default for LogoLoader {
    fn default() -> Self {
        Self {
            base: base_address(),
            bearer: None,
            transport: Transport::default(),
            queue: VecDeque::new(),
            active: HashMap::new(),
            reading: HashMap::new(),
        }
    }
}

impl LogoLoader {
    /// Drains any newly requested logo keys from `logo_art`, starts bounded fetches, and uploads
    /// completed PNGs into GPU textures.
    pub fn handle_event(&mut self, cx: &mut Cx, event: &Event, bearer: Option<&str>) {
        if self.bearer.as_deref() != bearer {
            self.bearer = bearer.map(str::to_string);
            if self.bearer.is_some() {
                logo_art::clear_missing(cx);
            }
        }
        for key in logo_art::take_pending(cx) {
            if key.starts_with(PICTURE_PREFIX) {
                self.queue.push_back(key);
                continue;
            }
            let id = cx.storage(NAMESPACE).get(cx, &disk_key(&key));
            self.reading.insert(id, key);
        }
        if let Event::Storage(answers) = event {
            for answer in answers {
                if let Some(key) = self.reading.remove(&answer.request_id) {
                    let kept = match &answer.result {
                        Ok(StorageResult::Value(Some(bytes))) => Some(bytes.as_slice()),
                        _ => None,
                    };
                    self.use_kept(cx, key, kept);
                }
            }
        }
        self.pump(cx);
        for (call, outcome) in self.transport.poll(event) {
            match outcome {
                HttpEvent::Chunk(chunk) => {
                    if let Some((_, body)) = self.active.get_mut(&call) {
                        body.extend_from_slice(&chunk);
                    }
                }
                HttpEvent::Done { status } => {
                    if let Some((key, body)) = self.active.remove(&call) {
                        if key.starts_with(PICTURE_PREFIX) {
                            // Shown once it decodes; anything else is not asked again.
                            match decode_image_from_data(&body) {
                                Ok(image) if (200..300).contains(&status) => {
                                    let texture = image.into_new_texture(cx);
                                    logo_art::store(cx, key, texture);
                                }
                                _ => logo_art::mark_missing(cx, key),
                            }
                        } else if (200..300).contains(&status) {
                            if let Ok(image) = decode_image_from_data(&body) {
                                let texture = image.into_new_texture(cx);
                                keep(cx, &key, &body);
                                logo_art::store(cx, key, texture);
                            } else {
                                keep(cx, &key, &[]);
                                logo_art::mark_missing(cx, key);
                            }
                        } else if status == 404 {
                            keep(cx, &key, &[]);
                            logo_art::mark_missing(cx, key);
                        } else {
                            // Transient failure or pre-login 401: allow retry later.
                            logo_art::unmark_requested(cx, &key);
                        }
                    }
                    self.pump(cx);
                }
                HttpEvent::Failed(_) => {
                    if let Some((key, _)) = self.active.remove(&call) {
                        match key.starts_with(PICTURE_PREFIX) {
                            true => logo_art::mark_missing(cx, key),
                            false => logo_art::unmark_requested(cx, &key),
                        }
                    }
                    self.pump(cx);
                }
            }
        }
    }

    fn pump(&mut self, cx: &mut Cx) {
        while self.active.len() < MAX_CONCURRENT {
            // The newest asked first: the rows on screen now.
            let Some(key) = self.queue.pop_back() else {
                break;
            };
            if let Some(address) = key.strip_prefix(PICTURE_PREFIX) {
                let mut call = HttpCall::get(address.to_string(), MAX_PICTURE_BYTES);
                call.idle = Duration::from_secs(12);
                let id = self.transport.start(cx, call);
                self.active.insert(id, (key, Vec::new()));
                continue;
            }
            let url = self.logo_url(&key);
            let mut call = HttpCall::get(url, MAX_LOGO_BYTES);
            call.idle = Duration::from_secs(12);
            if let Some(token) = &self.bearer {
                call.headers
                    .push(("Authorization", format!("Bearer {token}")));
            }
            let id = self.transport.start(cx, call);
            self.active.insert(id, (key, Vec::new()));
        }
    }

    /// What this device kept for `key`: shown at once, fetched again when old or absent.
    fn use_kept(&mut self, cx: &mut Cx, key: String, kept: Option<&[u8]>) {
        let now = Cx::time_now() as i64;
        let Some((at, body)) = kept.and_then(read_kept) else {
            self.queue.push_back(key);
            return;
        };
        let age = now - at;
        if body.is_empty() {
            match age < MISSING_FOR {
                true => logo_art::mark_missing(cx, key),
                false => self.queue.push_back(key),
            }
            return;
        }
        match decode_image_from_data(body) {
            Ok(image) => {
                let texture = image.into_new_texture(cx);
                logo_art::store(cx, key.clone(), texture);
                if age > REFRESH_AFTER {
                    self.queue.push_front(key);
                }
            }
            Err(_) => self.queue.push_back(key),
        }
    }

    fn logo_url(&self, key: &str) -> String {
        let mut parts = key.splitn(2, '|');
        let source = encode_param(parts.next().unwrap_or(""));
        match parts.next().filter(|sym| !sym.is_empty()) {
            Some(symbol) => format!(
                "{}/api/market/logo?source={source}&symbol={}",
                self.base,
                encode_param(symbol)
            ),
            None => format!("{}/api/market/logo?source={source}", self.base),
        }
    }
}

/// Keeps a logo (or that Core has none, when `body` is empty) with the time it was fetched.
fn keep(cx: &mut Cx, key: &str, body: &[u8]) {
    let mut bytes = (Cx::time_now() as i64).to_le_bytes().to_vec();
    bytes.extend_from_slice(body);
    cx.storage(NAMESPACE).set(cx, &disk_key(key), bytes);
}

/// Storage keys take letters, digits and `._-` only.
fn disk_key(key: &str) -> String {
    let mut out = String::from("logo-");
    for byte in key.bytes() {
        use std::fmt::Write;
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// The time a kept logo was fetched, and its PNG (empty when Core had none).
fn read_kept(bytes: &[u8]) -> Option<(i64, &[u8])> {
    let (at, body) = bytes.split_first_chunk::<8>()?;
    Some((i64::from_le_bytes(*at), body))
}

fn encode_param(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for byte in raw.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            use std::fmt::Write;
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_logo_reads_back_with_its_time() {
        let mut bytes = 1_700_000_000_i64.to_le_bytes().to_vec();
        bytes.extend_from_slice(b"png");
        assert_eq!(read_kept(&bytes), Some((1_700_000_000, &b"png"[..])));
        assert_eq!(read_kept(b"short"), None);
    }

    #[test]
    fn decodes_rgba_png_logo() {
        // Minimal valid 1x1 RGBA (color_type=6) PNG matching Core's Pillow RGBA conversion.
        let png: &[u8] = &[
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00,
            0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78,
            0x9C, 0x63, 0xF8, 0xCF, 0xC0, 0xF0, 0x1F, 0x00, 0x05, 0x00, 0x01, 0xFF, 0x89, 0x99,
            0x3D, 0x1D, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
        ];
        let image = decode_image_from_data(png).expect("RGBA PNG should decode");
        assert_eq!(image.width, 1);
        assert_eq!(image.height, 1);
    }
}
