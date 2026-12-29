//! One small document kept on this device between runs: a private file on Windows and Android,
//! the origin's own database in a browser. A secret one, such as the sign-in session, is also
//! encrypted for this Windows user (DPAPI).
use makepad_widgets::makepad_platform::{
    makepad_network::at_rest::{protect_at_rest, unprotect_at_rest},
    storage::{StorageRequestId, StorageResult},
};
use makepad_widgets::*;

const NAMESPACE: &str = "zonetrading";
const PURPOSE: &str = "ZoneTrading session";

pub struct LocalStore {
    key: &'static str,
    secret: bool,
    loading: Option<StorageRequestId>,
    /// The disk has answered the load, with or without content.
    loaded: bool,
    writing: Option<StorageRequestId>,
    /// The newest content waiting for the running write; `None` inside removes it.
    waiting: Option<Option<Vec<u8>>>,
}

impl LocalStore {
    pub fn new(key: &'static str) -> Self {
        Self {
            key,
            secret: false,
            loading: None,
            loaded: false,
            writing: None,
            waiting: None,
        }
    }

    pub fn secret(key: &'static str) -> Self {
        Self {
            secret: true,
            ..Self::new(key)
        }
    }

    pub fn load(&mut self, cx: &mut Cx) {
        let storage = cx.storage(NAMESPACE);
        self.loading = Some(storage.get(cx, self.key));
    }

    pub fn save(&mut self, cx: &mut Cx, content: &[u8]) {
        if !self.secret {
            return self.write(cx, Some(content.to_vec()));
        }
        match protect_at_rest(PURPOSE, content) {
            Ok((bytes, _)) => self.write(cx, Some(bytes)),
            Err(_) => log!("{} could not be protected and is not kept", self.key),
        }
    }

    pub fn clear(&mut self, cx: &mut Cx) {
        self.write(cx, None);
    }

    /// One write at a time: workers may finish out of order.
    fn write(&mut self, cx: &mut Cx, content: Option<Vec<u8>>) {
        if self.writing.is_some() {
            self.waiting = Some(content);
            return;
        }
        let storage = cx.storage(NAMESPACE);
        self.writing = Some(match content {
            Some(bytes) => storage.set(cx, self.key, bytes),
            None => storage.delete(cx, self.key),
        });
    }

    /// Every write asked for has reached the disk.
    pub fn is_saved(&self) -> bool {
        self.writing.is_none() && self.waiting.is_none()
    }

    /// The load was answered, even with nothing kept (when [`poll`](Self::poll) gives nothing).
    pub fn is_loaded(&self) -> bool {
        self.loaded
    }

    /// The disk has not answered yet.
    pub fn is_loading(&self) -> bool {
        self.loading.is_some()
    }

    /// The stored content, once, after [`load`](Self::load).
    pub fn poll(&mut self, cx: &mut Cx, event: &Event) -> Option<Vec<u8>> {
        let Event::Storage(answers) = event else {
            return None;
        };
        let mut loaded = None;
        for answer in answers {
            if Some(answer.request_id) == self.loading {
                self.loading = None;
                self.loaded = true;
                if let Ok(StorageResult::Value(Some(bytes))) = &answer.result {
                    loaded = if self.secret {
                        unprotect_at_rest(PURPOSE, bytes).ok()
                    } else {
                        Some(bytes.to_vec())
                    };
                }
            } else if Some(answer.request_id) == self.writing {
                self.writing = None;
                if answer.result.is_err() {
                    log!("{} could not be written to this device", self.key);
                }
                if let Some(content) = self.waiting.take() {
                    self.write(cx, content);
                }
            }
        }
        loaded
    }
}
