//! Best bid and ask of the Binance symbols a list shows, pushed by Binance itself: one socket
//! for spot and one for futures, told which symbols to add or drop as the list scrolls, so
//! the prices change as they happen instead of being read one request at a time. It goes
//! straight to Binance, never through the host, and only listens: nothing it sends can place
//! an order.
use makepad_widgets::makepad_platform::makepad_network::{
    HttpRequest, NetworkResponse, WsMessage, WsSend,
};
use makepad_widgets::*;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{atomic::AtomicBool, Arc};
use zt_application::direct_feed::{self, Market};

/// Keeps our ids apart from the other sockets of the app and of Makepad.
const ID_TAG: u64 = 0x5a57 << 40;
static OPENED: AtomicU64 = AtomicU64::new(1);
/// A broken socket is opened again after this wait.
const RETRY_SECONDS: f64 = 3.0;
/// Changes of the list reach Binance at most this often: it takes only a few messages a
/// second on one socket, and a scroll changes the rows many times.
const TELL_SECONDS: f64 = 0.4;
/// Streams on one socket at most; Binance allows 200 (spot 1024), a list shows far fewer.
const MOST_STREAMS: usize = 60;

/// One market's socket.
#[derive(Default)]
struct Side {
    socket: Option<LiveId>,
    /// Open and answering.
    opened: bool,
    /// The streams the socket was opened with or told to add, by name, with the symbol each
    /// one prices.
    told: BTreeMap<String, String>,
    /// The streams the list wants now.
    wanted: BTreeMap<String, String>,
    /// Numbers Binance's answers carry back; ours only.
    asks: u64,
    #[cfg(not(target_arch = "wasm32"))]
    attempt: Option<Arc<Attempt>>,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
struct Attempt {
    retired: AtomicBool,
    failed: AtomicBool,
}

#[derive(Default)]
pub struct WatchStream {
    spot: Side,
    futures: Side,
    /// Sends what changed, a moment after the list stops changing.
    tell: Timer,
    retry: Timer,
}

impl WatchStream {
    /// Follows these symbols from now on; those that are not Binance's are left to others.
    pub fn want(&mut self, cx: &mut Cx, ids: &[String]) {
        let mut spot = BTreeMap::new();
        let mut futures = BTreeMap::new();
        for id in ids {
            let Some((market, code)) = direct_feed::binance_symbol(id) else {
                continue;
            };
            let stream = format!("{}@bookTicker", code.to_ascii_lowercase());
            let side = match market {
                Market::Spot => &mut spot,
                Market::Futures => &mut futures,
            };
            if side.len() < MOST_STREAMS {
                side.insert(stream, id.clone());
            }
        }
        if spot == self.spot.wanted && futures == self.futures.wanted {
            return;
        }
        let first = self.spot.socket.is_none() && self.futures.socket.is_none();
        self.spot.wanted = spot;
        self.futures.wanted = futures;
        if first {
            // Nothing is open yet: no reason to wait.
            self.settle(cx);
        } else if self.tell.is_empty() {
            self.tell = cx.start_timeout(TELL_SECONDS);
        }
    }

    pub fn stop(&mut self, cx: &mut Cx) {
        self.want(cx, &[]);
        cx.stop_timer(self.tell);
        self.tell = Timer::default();
        self.settle(cx);
    }

    /// Whether the socket carries the prices of `id` now, so nobody needs to ask for them.
    pub fn covers(&self, id: &str) -> bool {
        let Some((market, code)) = direct_feed::binance_symbol(id) else {
            return false;
        };
        let side = match market {
            Market::Spot => &self.spot,
            Market::Futures => &self.futures,
        };
        let stream = format!("{}@bookTicker", code.to_ascii_lowercase());
        side.opened && side.told.contains_key(&stream)
    }

    /// The prices that arrived: symbol, bid and ask.
    pub fn poll(&mut self, cx: &mut Cx, event: &Event) -> Vec<(String, f64, f64)> {
        if self.tell.is_event(event).is_some() {
            self.tell = Timer::default();
            self.settle(cx);
        }
        if self.retry.is_event(event).is_some() {
            self.retry = Timer::default();
            self.settle(cx);
        }
        let mut prices = Vec::new();
        let mut broke = false;
        for side in [&mut self.spot, &mut self.futures] {
            #[cfg(not(target_arch = "wasm32"))]
            if side
                .attempt
                .as_ref()
                .is_some_and(|one| one.failed.swap(false, Ordering::SeqCst))
            {
                side.close(cx);
                broke = true;
            }
            let Event::NetworkResponses(responses) = event else {
                continue;
            };
            for response in responses {
                match response {
                    NetworkResponse::WsOpened { socket_id } if Some(*socket_id) == side.socket => {
                        note(&format!("watch opened, {} streams", side.told.len()));
                        side.opened = true;
                        // The list may have changed while it connected.
                        side.tell(cx);
                    }
                    NetworkResponse::WsMessage {
                        socket_id,
                        message: WsMessage::Text(text),
                    } if Some(*socket_id) == side.socket => {
                        match side.price(text) {
                            Some(price) => prices.push(price),
                            // A price of a stream just dropped may still come; anything else
                            // (a refusal, say) goes to the log.
                            None if !text.starts_with("{\"stream\"") => {
                                note(&format!("watch said {}", clip(text)));
                            }
                            None => {}
                        }
                    }
                    NetworkResponse::WsClosed { socket_id }
                    | NetworkResponse::WsError { socket_id, .. }
                        if Some(*socket_id) == side.socket =>
                    {
                        note("watch closed or failed");
                        side.close(cx);
                        broke = true;
                    }
                    _ => {}
                }
            }
        }
        if broke && self.retry.is_empty() {
            self.retry = cx.start_timeout(RETRY_SECONDS);
        }
        prices
    }

    /// Opens, tells or closes each socket as the list wants.
    fn settle(&mut self, cx: &mut Cx) {
        for (side, market) in [
            (&mut self.spot, Market::Spot),
            (&mut self.futures, Market::Futures),
        ] {
            if side.wanted.is_empty() {
                side.close(cx);
            } else if side.socket.is_none() {
                side.open(cx, market);
            } else if side.opened {
                side.tell(cx);
            }
            // Still connecting: it tells once it is open.
        }
    }
}

impl Side {
    fn open(&mut self, cx: &mut Cx, market: Market) {
        let base = match market {
            Market::Spot => "wss://stream.binance.com:9443/stream",
            Market::Futures => "wss://fstream.binance.com/stream",
        };
        let streams: Vec<&str> = self.wanted.keys().map(String::as_str).collect();
        let url = format!("{base}?streams={}", streams.join("/"));
        self.told = self.wanted.clone();
        self.opened = false;
        let socket = LiveId(ID_TAG | OPENED.fetch_add(1, Ordering::Relaxed));
        self.socket = Some(socket);
        let request = HttpRequest::new(url, HttpMethod::GET);
        let net = cx.net.clone();
        // Native platforms connect inside `ws_open`, which would hold the UI thread.
        #[cfg(not(target_arch = "wasm32"))]
        {
            let attempt = Arc::new(Attempt::default());
            self.attempt = Some(attempt.clone());
            let started = std::thread::Builder::new()
                .name("zt-watch-open".into())
                .spawn(move || {
                    let failed = net.ws_open(socket, request).is_err();
                    // Closed meanwhile: close what opened too late.
                    if attempt.retired.load(Ordering::SeqCst) {
                        let _ = net.ws_close(socket);
                    } else if failed {
                        attempt.failed.store(true, Ordering::SeqCst);
                    }
                    SignalToUI::set_ui_signal();
                });
            if started.is_err() {
                self.close(cx);
            }
        }
        #[cfg(target_arch = "wasm32")]
        if net.ws_open(socket, request).is_err() {
            self.close(cx);
        }
    }

    fn close(&mut self, cx: &mut Cx) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(attempt) = self.attempt.take() {
            attempt.retired.store(true, Ordering::SeqCst);
        }
        if let Some(socket) = self.socket.take() {
            let _ = cx.net.ws_close(socket);
        }
        self.opened = false;
        self.told.clear();
    }

    /// Adds the streams the list wants now and drops the ones it no longer shows.
    fn tell(&mut self, cx: &mut Cx) {
        let Some(socket) = self.socket.filter(|_| self.opened) else {
            return;
        };
        let (add, drop) = changes(&self.told, &self.wanted);
        for (method, params) in [("UNSUBSCRIBE", drop), ("SUBSCRIBE", add)] {
            if params.is_empty() {
                continue;
            }
            self.asks += 1;
            let text = serde_json::json!({ "method": method, "params": params, "id": self.asks });
            note(&format!("watch {method} {}", params.len()));
            if cx
                .net
                .ws_send(socket, WsSend::Text(text.to_string()))
                .is_err()
            {
                self.close(cx);
                return;
            }
        }
        self.told = self.wanted.clone();
    }

    /// The symbol, bid and ask of one `@bookTicker` message of a stream this socket follows.
    fn price(&self, text: &str) -> Option<(String, f64, f64)> {
        let message: serde_json::Value = serde_json::from_str(text).ok()?;
        let id = self.told.get(message["stream"].as_str()?)?;
        let price = |key: &str| {
            message["data"][key]
                .as_str()?
                .parse::<f64>()
                .ok()
                .filter(|one| one.is_finite() && *one > 0.0)
        };
        Some((id.clone(), price("b")?, price("a")?))
    }
}

/// A line of the network log (native, with `ZT_NET_LOG` set).
fn note(line: &str) {
    #[cfg(not(target_arch = "wasm32"))]
    crate::adapters::transport::net_note(line);
    #[cfg(target_arch = "wasm32")]
    let _ = line;
}

fn clip(text: &str) -> &str {
    let end = text
        .char_indices()
        .nth(160)
        .map_or(text.len(), |(at, _)| at);
    &text[..end]
}

/// The streams to add and to drop to go from `told` to `wanted`.
fn changes(
    told: &BTreeMap<String, String>,
    wanted: &BTreeMap<String, String>,
) -> (Vec<String>, Vec<String>) {
    let add = wanted.keys().filter(|one| !told.contains_key(*one));
    let drop = told.keys().filter(|one| !wanted.contains_key(*one));
    (add.cloned().collect(), drop.cloned().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn streams(names: &[&str]) -> BTreeMap<String, String> {
        names
            .iter()
            .map(|one| (one.to_string(), String::new()))
            .collect()
    }

    #[test]
    fn changes_add_what_is_new_and_drop_what_is_gone() {
        let told = streams(&["a@bookTicker", "b@bookTicker"]);
        let wanted = streams(&["b@bookTicker", "c@bookTicker"]);
        let (add, drop) = changes(&told, &wanted);
        assert_eq!(add, vec!["c@bookTicker".to_string()]);
        assert_eq!(drop, vec!["a@bookTicker".to_string()]);
        assert_eq!(changes(&wanted, &wanted), (Vec::new(), Vec::new()));
    }

    #[test]
    fn a_price_is_read_from_its_own_stream_only() {
        let mut side = Side::default();
        side.told.insert(
            "btcusdt@bookTicker".into(),
            "binance-futures:BTCUSDT".into(),
        );
        let text = r#"{"stream":"btcusdt@bookTicker","data":{"e":"bookTicker","s":"BTCUSDT","b":"100.5","B":"1","a":"100.7","A":"2"}}"#;
        assert_eq!(
            side.price(text),
            Some(("binance-futures:BTCUSDT".into(), 100.5, 100.7))
        );
        let other = text.replace("btcusdt@", "ethusdt@");
        assert_eq!(side.price(&other), None);
        assert_eq!(side.price(r#"{"result":null,"id":1}"#), None);
    }
}
