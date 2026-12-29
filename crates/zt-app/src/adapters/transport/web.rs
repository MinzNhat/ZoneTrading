//! Browser `fetch` through the SDK, with the recorded stream patch. Always streams, because
//! the SDK's collected mode gives up after 20 silent seconds.
use super::{CallId, HttpCall, HttpEvent, HttpFailure, MAX_ACTIVE};
use makepad_widgets::makepad_platform::makepad_network::{HttpRequest, NetworkResponse};
use makepad_widgets::*;
use std::collections::HashSet;

/// Keeps our ids apart from requests Makepad widgets make themselves.
const ID_TAG: u64 = 0x5a54 << 40;

#[derive(Default)]
pub struct Transport {
    active: HashSet<CallId>,
    failed_to_start: Vec<(CallId, HttpEvent)>,
}

impl Transport {
    pub fn start(&mut self, cx: &mut Cx, call: HttpCall) -> CallId {
        let id = CallId(ID_TAG | CallId::next().0);
        if self.active.len() >= MAX_ACTIVE {
            self.failed_to_start
                .push((id, HttpEvent::Failed(HttpFailure::Busy)));
            SignalToUI::set_ui_signal();
            return id;
        }
        let mut request = HttpRequest::new(call.url, call.method);
        request.set_is_streaming();
        request.set_max_response_body_bytes(call.max_body as u64);
        for (name, value) in call.headers {
            request.set_header(name.to_string(), value);
        }
        if !call.body.is_empty() {
            request.set_body(call.body);
        }
        self.active.insert(id);
        cx.http_request(LiveId(id.0), request);
        id
    }

    /// No event of `id` is delivered after this; the browser aborts the fetch.
    pub fn cancel(&mut self, cx: &mut Cx, id: CallId) {
        if self.active.remove(&id) {
            cx.cancel_http_request(LiveId(id.0));
        }
    }

    pub fn poll(&mut self, event: &Event) -> Vec<(CallId, HttpEvent)> {
        let mut ready = std::mem::take(&mut self.failed_to_start);
        let Event::NetworkResponses(responses) = event else {
            return ready;
        };
        for response in responses {
            let (id, event) = match response {
                NetworkResponse::HttpStreamChunk {
                    request_id,
                    response,
                } => (
                    request_id,
                    HttpEvent::Chunk(response.body.as_deref().unwrap_or_default().to_vec()),
                ),
                NetworkResponse::HttpStreamComplete {
                    request_id,
                    response,
                } => (
                    request_id,
                    HttpEvent::Done {
                        status: response.status_code,
                    },
                ),
                NetworkResponse::HttpError { request_id, error } => {
                    (request_id, HttpEvent::Failed(classify(&error.message)))
                }
                _ => continue,
            };
            let id = CallId(id.0);
            let known = if matches!(event, HttpEvent::Chunk(_)) {
                self.active.contains(&id)
            } else {
                self.active.remove(&id)
            };
            if known {
                ready.push((id, event));
            }
        }
        ready
    }
}

/// The page only reports text; both phrases come from the SDK's `web.js`.
fn classify(message: &str) -> HttpFailure {
    if message.contains("exceeds configured limit") {
        HttpFailure::TooLarge
    } else if message.contains("stalled") {
        HttpFailure::Timeout
    } else {
        HttpFailure::Connection
    }
}
