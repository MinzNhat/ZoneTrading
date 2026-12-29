//! The owner's way into the host's console: the phrase the owner types in the search goes to
//! the host, which knows it (the app does not) and answers with the console's address and a
//! ticket good for one use. Only the host's owner asks; for anyone else nothing is sent.
use crate::adapters::signed::SignedClient;
use makepad_widgets::*;
use serde_json::{json, Value};

const PATH: &str = "/api/admin/open";

#[derive(Default)]
pub struct ConsoleOpener {
    client: SignedClient<()>,
}

impl ConsoleOpener {
    pub fn ask(&mut self, cx: &mut Cx, bearer: String, phrase: &str) {
        let body = serde_json::to_vec(&json!({ "phrase": phrase })).unwrap_or_default();
        self.client
            .send(cx, bearer, (), HttpMethod::POST, PATH, body);
    }

    pub fn wants_renewal(&self) -> bool {
        self.client.wants_renewal()
    }

    pub fn renewed(&mut self, cx: &mut Cx, bearer: &str) {
        self.client.renewed(cx, bearer);
    }

    /// The console's address on the host (a path with its ticket), once the host gave it.
    pub fn handle_event(&mut self, event: &Event) -> Option<String> {
        let mut found = None;
        for ((), answer) in self.client.poll(event) {
            let Ok(answer) = answer else {
                continue;
            };
            if answer.status != 200 {
                continue;
            }
            let body: Value = serde_json::from_slice(&answer.body).unwrap_or(Value::Null);
            found = body["url"]
                .as_str()
                .filter(|url| url.starts_with('/'))
                .map(str::to_string);
        }
        found
    }
}
