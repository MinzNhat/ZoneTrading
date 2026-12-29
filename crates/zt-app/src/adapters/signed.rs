//! Requests of the signed-in account. When Core refuses one because its proof is too old, it
//! waits here for a new one and is sent once more; a second refusal is final.
use super::{
    core::{Answer, CoreClient},
    transport::{CallId, HttpFailure},
};
use makepad_widgets::*;

struct Request<T> {
    tag: T,
    method: HttpMethod,
    path: String,
    body: Vec<u8>,
    if_match: Option<u64>,
    repeated: bool,
}

pub struct SignedClient<T> {
    core: CoreClient,
    running: Vec<(CallId, Request<T>)>,
    refused: Vec<Request<T>>,
}

impl<T> Default for SignedClient<T> {
    fn default() -> Self {
        Self {
            core: CoreClient::default(),
            running: Vec::new(),
            refused: Vec::new(),
        }
    }
}

impl<T> SignedClient<T> {
    /// `tag` comes back with the answer. An empty body sends none.
    pub fn send(
        &mut self,
        cx: &mut Cx,
        bearer: String,
        tag: T,
        method: HttpMethod,
        path: &str,
        body: Vec<u8>,
    ) {
        let request = Request {
            tag,
            method,
            path: path.to_string(),
            body,
            if_match: None,
            repeated: false,
        };
        self.start(cx, bearer, request);
    }

    /// Only deletes what still has this revision.
    pub fn delete(&mut self, cx: &mut Cx, bearer: String, tag: T, path: &str, revision: u64) {
        let request = Request {
            tag,
            method: HttpMethod::DELETE,
            path: path.to_string(),
            body: Vec::new(),
            if_match: Some(revision),
            repeated: false,
        };
        self.start(cx, bearer, request);
    }

    fn start(&mut self, cx: &mut Cx, bearer: String, request: Request<T>) {
        let (path, body) = (&request.path, request.body.clone());
        let call = self
            .core
            .signed(cx, request.method, path, body, bearer, request.if_match);
        self.running.push((call, request));
    }

    /// Whether a request waits for a new proof.
    pub fn wants_renewal(&self) -> bool {
        !self.refused.is_empty()
    }

    pub fn renewed(&mut self, cx: &mut Cx, bearer: &str) {
        for mut request in std::mem::take(&mut self.refused) {
            request.repeated = true;
            self.start(cx, bearer.to_string(), request);
        }
    }

    /// Drops everything: the account has left.
    pub fn stop(&mut self, cx: &mut Cx) {
        for (call, _) in std::mem::take(&mut self.running) {
            self.core.cancel(cx, call);
        }
        self.refused.clear();
    }

    pub fn poll(&mut self, event: &Event) -> Vec<(T, Result<Answer, HttpFailure>)> {
        let mut finished = Vec::new();
        for (call, answer) in self.core.poll(event) {
            let Some(at) = self.running.iter().position(|(id, _)| *id == call) else {
                continue;
            };
            let (_, request) = self.running.swap_remove(at);
            match answer {
                Ok(answer) if answer.status == 401 && !request.repeated => {
                    self.refused.push(request);
                }
                answer => finished.push((request.tag, answer)),
            }
        }
        finished
    }
}
