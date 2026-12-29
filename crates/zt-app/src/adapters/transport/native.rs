//! Windows and Android: the SDK's blocking client on a small number of threads. It is used
//! directly because `Cx::http_request` cannot stream or cancel on these two platforms.
use super::{CallId, HttpCall, HttpEvent, HttpFailure, MAX_ACTIVE};
use makepad_widgets::makepad_platform::makepad_network::blocking_http::{
    request_to_writer_no_redirect, CancelToken, Error, Limits, Request,
};
use makepad_widgets::*;
use std::collections::{HashMap, VecDeque};
use std::io::{self, Write};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};

type Message = (CallId, HttpEvent);

/// A slow UI makes the reader thread wait instead of piling up chunks.
const QUEUED_EVENTS: usize = 64;

pub struct Transport {
    active: HashMap<CallId, CancelToken>,
    /// Calls past `MAX_ACTIVE`, started in order as running ones finish. Turning them away
    /// instead made a slow link (a tunnel) retry and the first charts wait a long time.
    waiting: VecDeque<(CallId, HttpCall)>,
    failed_to_start: Vec<Message>,
    sender: SyncSender<Message>,
    receiver: Receiver<Message>,
}

impl Default for Transport {
    fn default() -> Self {
        let (sender, receiver) = sync_channel(QUEUED_EVENTS);
        Self {
            active: HashMap::new(),
            waiting: VecDeque::new(),
            failed_to_start: Vec::new(),
            sender,
            receiver,
        }
    }
}

impl Transport {
    pub fn start(&mut self, _cx: &mut Cx, call: HttpCall) -> CallId {
        let id = CallId::next();
        if self.active.len() < MAX_ACTIVE {
            self.spawn(id, call);
        } else {
            self.waiting.push_back((id, call));
        }
        id
    }

    fn spawn(&mut self, id: CallId, call: HttpCall) {
        let token = CancelToken::new();
        let sender = self.sender.clone();
        let worker_token = token.clone();
        let spawned = std::thread::Builder::new()
            .name("zt-http".into())
            .spawn(move || run(id, call, worker_token, sender))
            .is_ok();
        if spawned {
            self.active.insert(id, token);
        } else {
            self.failed_to_start
                .push((id, HttpEvent::Failed(HttpFailure::Busy)));
            SignalToUI::set_ui_signal();
        }
    }

    /// Starts waiting calls while there is room.
    fn start_waiting(&mut self) {
        while self.active.len() < MAX_ACTIVE {
            let Some((id, call)) = self.waiting.pop_front() else {
                break;
            };
            self.spawn(id, call);
        }
    }

    /// No event of `id` is delivered after this; the connection closes shortly after.
    pub fn cancel(&mut self, _cx: &mut Cx, id: CallId) {
        if let Some(token) = self.active.remove(&id) {
            token.cancel();
        }
        self.waiting.retain(|(one, _)| *one != id);
        self.start_waiting();
    }

    pub fn poll(&mut self, _event: &Event) -> Vec<Message> {
        let mut ready = std::mem::take(&mut self.failed_to_start);
        while let Ok((id, event)) = self.receiver.try_recv() {
            if !self.active.contains_key(&id) {
                continue;
            }
            if !matches!(event, HttpEvent::Chunk(_)) {
                self.active.remove(&id);
            }
            ready.push((id, event));
        }
        self.start_waiting();
        ready
    }
}

impl Drop for Transport {
    fn drop(&mut self) {
        for token in self.active.values() {
            token.cancel();
        }
    }
}

struct ChunkWriter {
    id: CallId,
    sender: SyncSender<Message>,
}

impl ChunkWriter {
    fn send(&self, event: HttpEvent) -> io::Result<()> {
        // Signalled before as well: a full queue only drains when the UI wakes up.
        SignalToUI::set_ui_signal();
        let result = self.sender.send((self.id, event));
        SignalToUI::set_ui_signal();
        result.map_err(|_| io::ErrorKind::BrokenPipe.into())
    }
}

impl Write for ChunkWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if !bytes.is_empty() {
            self.send(HttpEvent::Chunk(bytes.to_vec()))?;
        }
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// With `ZT_NET_LOG` set to a file, each call adds one line: its path, outcome and time. Never
/// headers or bodies, so no proof of an account ends up there.
fn note(url: &str, started: std::time::Instant, outcome: &HttpEvent) {
    let Some(file) = std::env::var_os("ZT_NET_LOG") else {
        return;
    };
    let path = url.split("://").nth(1).unwrap_or(url);
    let path = path.find('/').map_or(path, |at| &path[at..]);
    let path = match path.split_once('?') {
        Some((base, query)) if base.contains("/candles") => format!("{base}?{query}"),
        Some((base, _)) => base.to_string(),
        None => path.to_string(),
    };
    let result = match outcome {
        HttpEvent::Done { status } => status.to_string(),
        HttpEvent::Failed(failure) => format!("{failure:?}"),
        _ => "?".into(),
    };
    let line = format!("{:>7}ms {result} {path}", started.elapsed().as_millis());
    write_note(&file, &line);
}

fn write_note(file: &std::ffi::OsStr, line: &str) {
    if let Ok(mut out) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)
    {
        let _ = out.write_all(format!("{line}\n").as_bytes());
    }
}

/// One line in the network log when `ZT_NET_LOG` names a file; never a token or a body.
pub fn net_note(line: &str) {
    if let Some(file) = std::env::var_os("ZT_NET_LOG") {
        write_note(&file, line);
    }
}

fn run(id: CallId, call: HttpCall, token: CancelToken, sender: SyncSender<Message>) {
    let mut writer = ChunkWriter { id, sender };
    let (url, started) = (call.url.clone(), std::time::Instant::now());
    let outcome = match fetch(call, token, &mut writer) {
        Ok(status) => HttpEvent::Done { status },
        Err(error) => HttpEvent::Failed(match error {
            Error::ResponseTooLarge => HttpFailure::TooLarge,
            Error::Timeout => HttpFailure::Timeout,
            Error::CleartextForbidden => HttpFailure::CleartextBlocked,
            Error::Connect => HttpFailure::Connect,
            Error::Reset => HttpFailure::Reset,
            Error::InvalidResponse | Error::UnsupportedTransferEncoding => {
                HttpFailure::InvalidResponse
            }
            Error::Io => HttpFailure::Io,
            _ => HttpFailure::Connection,
        }),
    };
    note(&url, started, &outcome);
    // Fails only when the app is closing and nobody listens any more.
    let _ = writer.send(outcome);
}

fn fetch(call: HttpCall, token: CancelToken, writer: &mut ChunkWriter) -> Result<u16, Error> {
    let mut request = Request::with_method(call.url, call.method)
        .allow_private_http(true)
        .limits(Limits {
            max_body_bytes: call.max_body,
            idle_timeout: call.idle,
            ..Limits::default()
        })
        .cancel_token(token)
        .body(call.body);
    for (name, value) in &call.headers {
        request = request.header(name, value)?;
    }
    Ok(request_to_writer_no_redirect(request, writer)?.status)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lan_opt_in_still_blocks_public_cleartext_before_connecting() {
        for host in ["8.8.8.8", "host.example", "0.0.0.0", "[::]"] {
            let request = Request::get(format!("http://{host}/")).allow_private_http(true);
            let result = request_to_writer_no_redirect(request, &mut Vec::new());
            assert!(matches!(result, Err(Error::CleartextForbidden)));
        }
    }
}
