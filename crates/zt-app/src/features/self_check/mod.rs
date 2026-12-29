//! Runs the HTTP port against `scripts/probe_server.py` and reports what this platform really
//! does. It only talks to that local test server, never to Core or a broker.
use crate::adapters::transport::{CallId, HttpCall, HttpEvent, HttpFailure, Transport};
use crate::i18n::{Locale, Message};
use makepad_widgets::*;
use zt_application::candle_page::{decode, PAGE_LIMIT};

/// The page's own origin on the Web; the emulator reaches the PC through `adb reverse`.
const SERVER: &str = if cfg!(target_arch = "wasm32") {
    ""
} else {
    "http://127.0.0.1:8031"
};
const SMALL: usize = 64 * 1024;
const PAGE_BYTES: usize = 512 * 1024;
const VIETNAMESE: &str = "Giá vàng tăng mạnh – đặt lệnh chờ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    CandlePage,
    HeaderValue,
    Vietnamese,
    Conflict,
    BodyLimit,
    Stream,
    Cancel,
    SlowAnswer,
}

const ALL: [Check; 8] = [
    Check::CandlePage,
    Check::HeaderValue,
    Check::Vietnamese,
    Check::Conflict,
    Check::BodyLimit,
    Check::Stream,
    Check::Cancel,
    Check::SlowAnswer,
];

impl Check {
    fn message(self) -> Message {
        match self {
            Self::CandlePage => Message::CheckCandlePage,
            Self::HeaderValue => Message::CheckHeader,
            Self::Vietnamese => Message::CheckVietnamese,
            Self::Conflict => Message::CheckConflict,
            Self::BodyLimit => Message::CheckBodyLimit,
            Self::Stream => Message::CheckStream,
            Self::Cancel => Message::CheckCancel,
            Self::SlowAnswer => Message::CheckSlow,
        }
    }

    fn call(self) -> HttpCall {
        let get = |path: &str, limit| HttpCall::get(format!("{SERVER}/probe/{path}"), limit);
        match self {
            Self::CandlePage => get("candles", PAGE_BYTES),
            Self::HeaderValue => HttpCall {
                headers: vec![("X-Probe", "http://a:1 12:30".into())],
                ..get("header", SMALL)
            },
            Self::Vietnamese => HttpCall {
                method: HttpMethod::POST,
                headers: vec![("Content-Type", "application/json".into())],
                body: VIETNAMESE.as_bytes().to_vec(),
                ..get("echo", SMALL)
            },
            Self::Conflict => HttpCall {
                method: HttpMethod::PUT,
                headers: vec![("If-Match", "7".into())],
                body: b"{}".to_vec(),
                ..get("revision", SMALL)
            },
            Self::BodyLimit => get("large", SMALL),
            Self::Stream => get("stream", SMALL),
            Self::Cancel => get("endless", SMALL),
            Self::SlowAnswer => get("slow", SMALL),
        }
    }
}

struct Running {
    index: usize,
    call: CallId,
    body: Vec<u8>,
    chunk_times: Vec<f64>,
    /// The endless request was cancelled; `call` now asks the server whether it noticed.
    confirming_cancel: bool,
}

#[derive(Default)]
pub struct SelfCheck {
    transport: Transport,
    running: Option<Running>,
    results: Vec<(Check, bool)>,
}

impl SelfCheck {
    pub fn is_running(&self) -> bool {
        self.running.is_some()
    }

    pub fn start(&mut self, cx: &mut Cx) {
        if self.running.is_none() {
            self.results.clear();
            self.begin(cx, 0);
        }
    }

    /// Returns true when the report text changed.
    pub fn handle_event(&mut self, cx: &mut Cx, event: &Event) -> bool {
        let mut changed = false;
        for (id, event) in self.transport.poll(event) {
            let Some(running) = self.running.as_mut().filter(|run| run.call == id) else {
                continue;
            };
            let check = ALL[running.index];
            let outcome = match event {
                HttpEvent::Chunk(bytes) => {
                    running.body.extend_from_slice(&bytes);
                    running.chunk_times.push(Cx::monotonic_now());
                    if check != Check::Cancel || running.confirming_cancel {
                        continue;
                    }
                    self.transport.cancel(cx, id);
                    let ask = HttpCall::get(format!("{SERVER}/probe/cancelled"), SMALL);
                    running.call = self.transport.start(cx, ask);
                    running.confirming_cancel = true;
                    running.body.clear();
                    continue;
                }
                HttpEvent::Done { status } => Ok(status),
                HttpEvent::Failed(failure) => Err(failure),
            };
            let passed = passes(check, running, outcome);
            if !passed {
                log!("zt-check failed {check:?}: {outcome:?}");
            }
            let next = running.index + 1;
            self.results.push((check, passed));
            self.running = None;
            if next < ALL.len() {
                self.begin(cx, next);
            }
            changed = true;
        }
        changed
    }

    fn begin(&mut self, cx: &mut Cx, index: usize) {
        let call = self.transport.start(cx, ALL[index].call());
        self.running = Some(Running {
            index,
            call,
            body: Vec::new(),
            chunk_times: Vec::new(),
            confirming_cancel: false,
        });
    }

    pub fn report(&self, locale: Locale) -> String {
        let mut lines: Vec<String> = self
            .results
            .iter()
            .map(|(check, passed)| {
                let verdict = if *passed {
                    Message::CheckPassed
                } else {
                    Message::CheckFailed
                };
                format!("{}: {}", locale.text(verdict), locale.text(check.message()))
            })
            .collect();
        if let Some(running) = &self.running {
            let name = locale.text(ALL[running.index].message());
            lines.push(format!("{}: {name}", locale.text(Message::CheckRunning)));
        }
        lines.join("\n")
    }

    pub fn passed(&self) -> usize {
        self.results.iter().filter(|(_, passed)| *passed).count()
    }

    pub fn total(&self) -> usize {
        ALL.len()
    }
}

fn passes(check: Check, running: &Running, outcome: Result<u16, HttpFailure>) -> bool {
    let body = running.body.as_slice();
    match check {
        Check::CandlePage => {
            outcome == Ok(200)
                && decode(body, PAGE_BYTES, None).is_ok_and(|page| page.len() == PAGE_LIMIT)
        }
        Check::HeaderValue => outcome == Ok(200) && body == b"http://a:1 12:30",
        Check::Vietnamese => outcome == Ok(200) && body == VIETNAMESE.as_bytes(),
        Check::Conflict => outcome == Ok(409) && body == br#"{"detail":{"revision":8}}"#,
        Check::BodyLimit => outcome == Err(HttpFailure::TooLarge) && body.len() <= SMALL,
        Check::Stream => {
            // Five parts are sent over 1.2 seconds; a collected answer arrives at one instant.
            let times = &running.chunk_times;
            let spread = times.last().zip(times.first()).map_or(0.0, |(b, a)| b - a);
            outcome == Ok(200) && times.len() >= 4 && spread > 0.6
        }
        Check::Cancel => running.confirming_cancel && outcome == Ok(200) && body == b"yes",
        Check::SlowAnswer => outcome == Ok(200) && body == b"late",
    }
}
