//! JSON requests to ZoneTrading Core. Answers are collected up to a size limit; everything
//! else (threads, limits, cancelling) is the transport's.
use super::transport::{CallId, HttpCall, HttpEvent, HttpFailure, Transport};
use makepad_widgets::*;
use std::{collections::HashMap, time::Duration};

/// The Core on this machine; the emulator reaches it through `adb reverse`.
#[cfg(not(target_arch = "wasm32"))]
const LOCAL_CORE: &str = "http://127.0.0.1:3000";
const SMALL_ANSWER: usize = 256 * 1024;
const LARGE_ANSWER: usize = 16 * 1024 * 1024;
const IDLE: Duration = Duration::from_secs(30);
/// Market history calls may traverse a tunnel; keep bounded so dropped WiFi sockets recover fast.
const MARKET_IDLE: Duration = Duration::from_secs(25);

pub struct Answer {
    pub status: u16,
    pub body: Vec<u8>,
}

pub struct CoreClient {
    base: String,
    transport: Transport,
    bodies: HashMap<CallId, Vec<u8>>,
}

impl Default for CoreClient {
    fn default() -> Self {
        Self {
            base: base_address(),
            transport: Transport::default(),
            bodies: HashMap::new(),
        }
    }
}

/// The browser only talks to the address the page came from. Other builds take `ZT_CORE_URL`
/// when starting, then the server named by the package they came in, then the built-in one.
pub(crate) fn base_address() -> String {
    #[cfg(target_arch = "wasm32")]
    return String::new();
    #[cfg(not(target_arch = "wasm32"))]
    {
        let chosen = std::env::var("ZT_CORE_URL")
            .ok()
            .filter(|value| !value.trim().is_empty());
        let built_in = option_env!("ZT_CORE_URL").unwrap_or(LOCAL_CORE);
        let address = chosen
            .or_else(packaged_address)
            .unwrap_or_else(|| built_in.to_string());
        address.trim().trim_end_matches('/').to_string()
    }
}

/// A server's own download says which server it belongs to in `host.txt` beside the program.
#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
fn packaged_address() -> Option<String> {
    let program = std::env::current_exe().ok()?;
    let text = std::fs::read_to_string(program.parent()?.join("host.txt")).ok()?;
    web_address(&text)
}

/// Android: the same address, written into the APK's signing block (see Core `app_packages.py`).
#[cfg(target_os = "android")]
fn packaged_address() -> Option<String> {
    let maps = std::fs::read_to_string("/proc/self/maps").unwrap_or_default();
    let mut packages: Vec<String> = maps.lines().filter_map(package_path).collect();
    // ART does not always map the APK itself (e.g. extracted native libraries). Its
    // AssetManager still owns a descriptor; inspect only our own process's descriptors.
    if let Ok(files) = std::fs::read_dir("/proc/self/fd") {
        for file in files.flatten() {
            if let Ok(path) = std::fs::read_link(file.path()) {
                if let Some(path) = path.to_str().and_then(package_path) {
                    packages.push(path);
                }
            }
        }
    }
    packages.sort();
    packages.dedup();
    packages
        .iter()
        .find_map(|path| web_address(&note_in_package(path)?))
}

#[cfg(any(target_os = "android", test))]
fn package_path(line: &str) -> Option<String> {
    let path = line[line.find('/')?..].trim();
    let path = path.strip_suffix(" (deleted)").unwrap_or(path);
    let path = path.split('!').next().unwrap_or(path);
    let file_name = path.rsplit('/').next()?;
    let is_split = file_name.starts_with("split");
    (path.contains("com.zonetrading.app") && path.ends_with(".apk") && !is_split)
        .then(|| path.to_string())
}

#[cfg(any(target_os = "android", test))]
fn note_in_package(path: &str) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    const END: usize = 22;
    const MAGIC: &[u8] = b"APK Sig Block 42";
    const NOTE: u32 = 0x5A54_4853;
    const LARGEST: u64 = 4 << 20;
    let mut file = std::fs::File::open(path).ok()?;
    let mut read = |from: u64, size: u64| -> Option<Vec<u8>> {
        file.seek(SeekFrom::Start(from)).ok()?;
        let mut bytes = vec![0; usize::try_from(size).ok()?];
        file.read_exact(&mut bytes).ok()?;
        Some(bytes)
    };
    let length = std::fs::metadata(path).ok()?.len();
    let tail_size = length.min(END as u64 + 65_535);
    let tail = read(length - tail_size, tail_size)?;
    let end = (0..=tail.len().checked_sub(END)?).rev().find(|at| {
        tail[*at..].starts_with(b"PK\x05\x06")
            && *at + END + usize::from(u16::from_le_bytes([tail[*at + 20], tail[*at + 21]]))
                == tail.len()
    })?;
    let directory = u64::from(u32::from_le_bytes(
        tail[end + 16..end + 20].try_into().ok()?,
    ));
    let footer = read(directory.checked_sub(24)?, 24)?;
    if &footer[8..] != MAGIC {
        return None;
    }
    let size = u64::from_le_bytes(footer[..8].try_into().ok()?);
    if !(24..=LARGEST).contains(&size) {
        return None;
    }
    let header = read(directory.checked_sub(size)?.checked_sub(8)?, 8)?;
    if header != size.to_le_bytes() {
        return None;
    }
    let block = read(directory.checked_sub(size)?, size - 24)?;
    let mut rest = block.as_slice();
    while rest.len() >= 12 {
        let pair = usize::try_from(u64::from_le_bytes(rest[..8].try_into().ok()?)).ok()?;
        if pair < 4 {
            return None;
        }
        let body = rest.get(8..8usize.checked_add(pair)?)?;
        if body.get(..4)? == NOTE.to_le_bytes() {
            return String::from_utf8(body[4..].to_vec()).ok();
        }
        rest = &rest[8 + pair..];
    }
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn web_address(text: &str) -> Option<String> {
    let address = text.trim_start_matches('\u{feff}').lines().next()?.trim();
    let plain = !address.contains(char::is_whitespace);
    (plain && (address.starts_with("https://") || address.starts_with("http://")))
        .then(|| address.to_string())
}

impl CoreClient {
    /// Which Core this is, to keep one server's data apart from another's.
    pub fn base(&self) -> &str {
        &self.base
    }

    /// The connection target, without user info, query strings or other private URL parts.
    pub fn display_address(&self) -> String {
        let Some((scheme, rest)) = self.base.split_once("://") else {
            return "/".into();
        };
        let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
        let host = authority.rsplit('@').next().unwrap_or_default();
        format!("{scheme}://{host}")
    }

    pub fn get(&mut self, cx: &mut Cx, path: &str, bearer: Option<String>) -> CallId {
        let call = HttpCall::get(format!("{}{path}", self.base), SMALL_ANSWER);
        self.start(cx, call, bearer)
    }

    /// Market data is larger than any other answer.
    pub fn get_market(&mut self, cx: &mut Cx, path: &str, bearer: Option<String>) -> CallId {
        let mut call = HttpCall::get(format!("{}{path}", self.base), LARGE_ANSWER);
        call.idle = MARKET_IDLE;
        self.start_with_idle(cx, call, bearer)
    }

    /// A public page of another server, such as an exchange's own price API: no account rides.
    pub fn get_outside(&mut self, cx: &mut Cx, url: &str) -> CallId {
        let mut call = HttpCall::get(url.to_string(), LARGE_ANSWER);
        call.idle = MARKET_IDLE;
        self.start_with_idle(cx, call, None)
    }

    /// A public feed that turns away clients without a browser's headers (native apps only:
    /// a browser sets these itself).
    pub fn get_feed(&mut self, cx: &mut Cx, url: &str, referer: &str) -> CallId {
        let mut call = HttpCall::get(url.to_string(), SMALL_ANSWER);
        call.headers.push((
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131 Safari/537.36"
                .into(),
        ));
        call.headers
            .push(("Accept", "application/json, text/plain, */*".into()));
        call.headers.push(("Referer", referer.into()));
        self.start(cx, call, None)
    }

    pub fn post(&mut self, cx: &mut Cx, path: &str, body: Vec<u8>) -> CallId {
        self.send(cx, HttpMethod::POST, path, body, None)
    }

    pub fn send(
        &mut self,
        cx: &mut Cx,
        method: HttpMethod,
        path: &str,
        body: Vec<u8>,
        bearer: Option<String>,
    ) -> CallId {
        let call = HttpCall {
            method,
            headers: vec![("Content-Type", "application/json".into())],
            body,
            ..HttpCall::get(format!("{}{path}", self.base), SMALL_ANSWER)
        };
        self.start(cx, call, bearer)
    }

    /// For the account: its documents may be large, and deleting one names the revision it had.
    pub fn signed(
        &mut self,
        cx: &mut Cx,
        method: HttpMethod,
        path: &str,
        body: Vec<u8>,
        bearer: String,
        if_match: Option<u64>,
    ) -> CallId {
        let mut call = HttpCall {
            method,
            body,
            ..HttpCall::get(format!("{}{path}", self.base), LARGE_ANSWER)
        };
        if !call.body.is_empty() {
            let json = "application/json".into();
            call.headers.push(("Content-Type", json));
        }
        if let Some(revision) = if_match {
            call.headers.push(("If-Match", revision.to_string()));
        }
        self.start(cx, call, Some(bearer))
    }

    fn start(&mut self, cx: &mut Cx, mut call: HttpCall, bearer: Option<String>) -> CallId {
        call.idle = IDLE;
        self.start_with_idle(cx, call, bearer)
    }

    fn start_with_idle(
        &mut self,
        cx: &mut Cx,
        mut call: HttpCall,
        bearer: Option<String>,
    ) -> CallId {
        if let Some(bearer) = bearer {
            call.headers.push(("Authorization", bearer));
        }
        let id = self.transport.start(cx, call);
        self.bodies.insert(id, Vec::new());
        id
    }

    /// No answer of `id` arrives after this.
    pub fn cancel(&mut self, cx: &mut Cx, id: CallId) {
        self.bodies.remove(&id);
        self.transport.cancel(cx, id);
    }

    pub fn poll(&mut self, event: &Event) -> Vec<(CallId, Result<Answer, HttpFailure>)> {
        let mut finished = Vec::new();
        for (id, event) in self.transport.poll(event) {
            match event {
                HttpEvent::Chunk(bytes) => {
                    if let Some(body) = self.bodies.get_mut(&id) {
                        body.extend_from_slice(&bytes);
                    }
                }
                HttpEvent::Done { status } => {
                    if let Some(body) = self.bodies.remove(&id) {
                        finished.push((id, Ok(Answer { status, body })));
                    }
                }
                HttpEvent::Failed(failure) => {
                    if self.bodies.remove(&id).is_some() {
                        finished.push((id, Err(failure)));
                    }
                }
            }
        }
        finished
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn a_package_names_its_server() {
        let pair = |kind: u32, body: &[u8]| {
            let mut pair = (body.len() as u64 + 4).to_le_bytes().to_vec();
            pair.extend(kind.to_le_bytes());
            pair.extend(body);
            pair
        };
        let pairs = [
            pair(0x7109_871A, b"signature"),
            pair(0x5A54_4853, b"https://one.example"),
        ]
        .concat();
        let size = (pairs.len() as u64 + 24).to_le_bytes();
        let mut package = b"files".to_vec();
        package.extend(size);
        package.extend(&pairs);
        package.extend(size);
        package.extend(b"APK Sig Block 42");
        let directory = package.len() as u32;
        package.extend(b"directoryPK\x05\x06");
        package.extend([0; 12]);
        package.extend(directory.to_le_bytes());
        package.extend([0; 2]);
        let path = std::env::temp_dir().join(format!("zt-note-{}.apk", std::process::id()));
        std::fs::write(&path, package).unwrap();
        let note = note_in_package(path.to_str().unwrap());
        std::fs::remove_file(&path).unwrap();
        assert_eq!(note.as_deref(), Some("https://one.example"));
    }

    #[test]
    fn only_a_web_address_is_taken() {
        let read = web_address("\u{feff}https://one.example\r\n");
        assert_eq!(read.as_deref(), Some("https://one.example"));
        assert_eq!(web_address("file:///c:/x"), None);
        assert_eq!(web_address(""), None);
    }

    #[test]
    fn android_finds_the_installed_base_apk() {
        let path = "/data/app/~~random/com.zonetrading.app-abc==/base.apk";
        assert_eq!(
            package_path(&format!("1000-2000 r--p 0 0 1 {path}")),
            Some(path.into())
        );
        assert_eq!(
            package_path(&format!(
                "1000-2000 r-xp 0 0 1 {path}!lib/arm64-v8a/libmakepad.so"
            )),
            Some(path.into())
        );
        assert_eq!(package_path(path), Some(path.into()));
        assert_eq!(package_path("/data/app/com.other.app-abc/base.apk"), None);
        assert_eq!(
            package_path("/data/app/com.zonetrading.app-abc/split.apk"),
            None
        );
    }

    #[test]
    fn errors_show_the_origin_without_private_url_parts() {
        let core = CoreClient {
            base: "https://user:password@host.example:3020/path?token=private#fragment".into(),
            ..CoreClient::default()
        };
        assert_eq!(core.display_address(), "https://host.example:3020");
        for locale in [crate::i18n::Locale::En, crate::i18n::Locale::Vi] {
            let text = locale.connection_problem(
                crate::i18n::Message::AuthUnreachable,
                &core.display_address(),
            );
            assert!(text.contains("https://host.example:3020"));
            assert!(!text.contains("password"));
        }
    }
}
