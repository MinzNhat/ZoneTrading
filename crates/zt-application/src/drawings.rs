//! The drawings of one symbol in an account: what Core has, and what this device changed since.
use serde_json::{json, Value};
use zt_core::{
    drawings::{add, read_all, rebase, Drawing, Mutation},
    layout::Ids,
    market::symbols::{short_name, Symbol, VN_STOCK},
};
use zt_protocol::profile::DrawingsResponse;

const PATH: &str = "/api/profile/drawings";
/// As many other names as Core takes.
const MOST_NAMES: usize = 256;

/// The part of an address between two slashes, or a value after `=`.
fn escaped(text: &str) -> String {
    let mut result = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            result.push(byte as char);
        } else {
            result.push_str(&format!("%{byte:02X}"));
        }
    }
    result
}

/// Where the drawings of a symbol are kept. The same symbol of one broker server is one place,
/// whichever terminal brings it.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    /// The symbol, or the broker's code of it for a terminal symbol.
    pub symbol: String,
    server: Option<(String, Vec<String>)>,
}

impl Place {
    /// The place of a symbol with no broker server.
    pub fn new(symbol: &str) -> Self {
        Self {
            symbol: symbol.to_string(),
            server: None,
        }
    }

    /// The place of `found`: one per broker server and code, with every other name the same symbol goes by among `all`.
    pub fn of(found: &Symbol, all: &[Symbol]) -> Self {
        let server = |one: &Symbol| one.server.as_deref().unwrap_or("").trim().to_lowercase();
        let code = |one: &Symbol| {
            let own = one.code.as_deref().unwrap_or_default().trim();
            let code = if own.is_empty() {
                short_name(&one.id)
            } else {
                own
            };
            code.to_uppercase()
        };
        let (own, symbol) = (server(found), code(found));
        if found.is_vn_stock() {
            return Self::new(&format!("{VN_STOCK}:{symbol}"));
        }
        if own.is_empty() || !found.is_terminal() {
            return Self::new(&found.id);
        }
        let mut names = Vec::new();
        let same = all
            .iter()
            .filter(|one| server(one) == own && code(one) == symbol);
        for one in std::iter::once(found).chain(same) {
            for name in [&code(one), &one.id, &one.name] {
                if !names.contains(name) && names.len() < MOST_NAMES {
                    names.push(name.clone());
                }
            }
        }
        Self {
            symbol,
            server: Some((own, names)),
        }
    }

    /// The same for every name of this place.
    pub fn key(&self) -> String {
        match &self.server {
            Some((server, _)) => format!("{server}/{}", self.symbol),
            None => self.symbol.clone(),
        }
    }

    /// Path to read the drawings from.
    pub fn read_path(&self) -> String {
        let Some((server, names)) = &self.server else {
            return self.write_path();
        };
        let mut path = format!(
            "{}?server={}&symbol={}",
            self.write_path(),
            escaped(server),
            escaped(&self.symbol)
        );
        for name in names {
            path.push_str(&format!("&legacySymbols={}", escaped(name)));
        }
        path
    }

    /// Path to save the drawings to.
    pub fn write_path(&self) -> String {
        match &self.server {
            Some(_) => format!("{PATH}/server-symbol"),
            None => format!("{PATH}/{}", escaped(&self.symbol)),
        }
    }
}

/// What to ask Core next.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// Read what Core has.
    Load,
    /// Send these changes.
    Save(Vec<u8>),
}

/// Where the drawings of a symbol stand with Core.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sync {
    /// Not read yet.
    #[default]
    Loading,
    /// Everything is saved.
    Saved,
    /// A save is under way.
    Saving,
    /// Core could not be reached; changes wait on this device.
    Offline,
    /// Core holds edits that clash with this device's.
    Conflict,
}

/// The drawings of one place: what Core has, and what this device changed since.
#[derive(Clone, Debug, PartialEq)]
pub struct Shelf {
    place: Place,
    revision: u64,
    saved: Vec<Drawing>,
    waiting: Vec<Mutation>,
    sent: Vec<Mutation>,
    /// Core answered since the account came.
    loaded: bool,
    busy: bool,
    offline: bool,
}

impl Shelf {
    /// Nothing read yet.
    pub fn new(place: Place) -> Self {
        Self {
            place,
            revision: 0,
            saved: Vec::new(),
            waiting: Vec::new(),
            sent: Vec::new(),
            loaded: false,
            busy: false,
            offline: false,
        }
    }

    /// Where the drawings are kept.
    pub fn place(&self) -> &Place {
        &self.place
    }

    fn unsaved(&self) -> Vec<Mutation> {
        let mut all = self.sent.clone();
        all.extend(self.waiting.iter().cloned());
        all
    }

    /// The drawings with everything this device changed, saved or not.
    pub fn drawings(&self) -> Vec<Drawing> {
        let unsaved = self.unsaved();
        let rebased = rebase(&self.saved, &unsaved);
        let mut drawings = rebased.drawings;
        // Until the person decides, the own version of a contested one shows.
        for one in unsaved
            .iter()
            .filter(|one| rebased.conflicts.contains(&one.id))
        {
            drawings.retain(|drawing| drawing.id() != one.id);
            drawings.extend(one.after.clone());
        }
        drawings
    }

    /// Edits of this device that clash with Core's.
    pub fn conflicts(&self) -> usize {
        rebase(&self.saved, &self.unsaved()).conflicts.len()
    }

    /// Where the drawings stand with Core.
    pub fn state(&self) -> Sync {
        if self.loaded && self.conflicts() > 0 {
            Sync::Conflict
        } else if self.offline {
            Sync::Offline
        } else if !self.loaded {
            Sync::Loading
        } else if self.has_unsaved() {
            Sync::Saving
        } else {
            Sync::Saved
        }
    }

    /// Some change is not saved yet.
    pub fn has_unsaved(&self) -> bool {
        !self.waiting.is_empty() || !self.sent.is_empty()
    }

    /// Records changes made on this device; they wait to be sent.
    pub fn edit(&mut self, changes: Vec<Mutation>) {
        for change in changes {
            add(&mut self.waiting, change);
        }
    }

    /// One request at a time keeps them in order. `refresh` also asks for changes of others.
    pub fn next(&mut self, refresh: bool) -> Option<Step> {
        if self.busy {
            return None;
        }
        let step = if !self.loaded || refresh && self.waiting.is_empty() {
            Step::Load
        } else if self.waiting.is_empty() || self.conflicts() > 0 {
            return None;
        } else {
            let drawings = rebase(&self.saved, &self.waiting).drawings;
            self.sent = std::mem::take(&mut self.waiting);
            Step::Save(self.body(&drawings))
        };
        self.busy = true;
        Some(step)
    }

    fn body(&self, drawings: &[Drawing]) -> Vec<u8> {
        let drawings: Vec<Value> = drawings.iter().map(Drawing::value).collect();
        let mut body = json!({
            "revision": self.revision,
            "document": { "version": 1, "drawings": drawings },
        });
        if let Some((server, names)) = &self.place.server {
            body["server"] = server.as_str().into();
            body["symbol"] = self.place.symbol.as_str().into();
            body["legacySymbols"] = names.clone().into();
        }
        body.to_string().into_bytes()
    }

    /// What Core holds now, after a read or a save. `false` when it says nothing of use.
    pub fn answer(&mut self, body: &[u8], saved: bool) -> bool {
        self.busy = false;
        let Some((revision, drawings)) = read_record(body) else {
            self.put_back();
            self.offline = true;
            return false;
        };
        if saved {
            self.sent.clear();
        }
        if revision >= self.revision {
            (self.revision, self.saved) = (revision, drawings);
        }
        (self.loaded, self.offline) = (true, false);
        true
    }

    /// Somebody else saved in between: read again, then the own changes go on top.
    pub fn outdated(&mut self) {
        self.put_back();
        (self.busy, self.loaded) = (false, false);
    }

    /// The last request failed: its changes wait again and the shelf counts as offline.
    pub fn failed(&mut self) {
        self.put_back();
        (self.busy, self.offline) = (false, true);
    }

    fn put_back(&mut self) {
        let later = std::mem::replace(&mut self.waiting, std::mem::take(&mut self.sent));
        self.edit(later);
    }

    /// Decides about contested ones: what Core has wins, or the own ones become copies beside it.
    pub fn resolve(&mut self, copies: bool, ids: &mut Ids) {
        let conflicts = rebase(&self.saved, &self.waiting).conflicts;
        let (contested, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.waiting)
            .into_iter()
            .partition(|one| conflicts.contains(&one.id));
        self.waiting = rest;
        for mut own in contested.into_iter().filter_map(|one| one.after) {
            if copies {
                let id = ids.create();
                own.set("id", id.as_str());
                self.waiting.push(Mutation {
                    id,
                    before: None,
                    after: Some(own),
                });
            }
        }
    }

    /// What is kept on this device: Core's drawings, its revision and the waiting changes.
    pub fn encode(&self) -> Value {
        let drawings: Vec<Value> = self.saved.iter().map(Drawing::value).collect();
        let waiting: Vec<Value> = self.unsaved().iter().map(Mutation::value).collect();
        json!({ "revision": self.revision, "drawings": drawings, "waiting": waiting })
    }

    /// A shelf as [`Shelf::encode`] kept it on this device.
    pub fn decode(place: Place, stored: &Value) -> Self {
        let mut shelf = Self::new(place);
        shelf.fill(stored);
        shelf
    }

    /// What this device kept, until Core answers.
    pub fn fill(&mut self, stored: &Value) {
        let waiting = stored["waiting"].as_array().into_iter().flatten();
        self.revision = stored["revision"].as_u64().unwrap_or_default();
        self.saved = read_all(&stored["drawings"]);
        self.edit(waiting.filter_map(Mutation::read).collect());
    }
}

fn read_record(body: &[u8]) -> Option<(u64, Vec<Drawing>)> {
    let raw: Value = serde_json::from_slice(body).ok()?;
    let obj = raw.as_object()?;
    if !obj.get("revision")?.is_u64() || !obj.get("document")?.get("drawings")?.is_array() {
        return None;
    }
    let parsed: DrawingsResponse = serde_json::from_value(raw).ok()?;
    Some((
        parsed.revision,
        read_all(&Value::Array(parsed.document.drawings)),
    ))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn line(id: &str, price: f64) -> Drawing {
        Drawing::read(&json!({ "id": id, "type": "horizontal", "price": price })).unwrap()
    }

    fn record(revision: u64, drawings: &[Drawing]) -> Vec<u8> {
        let drawings: Vec<Value> = drawings.iter().map(Drawing::value).collect();
        let document = json!({ "version": 1, "drawings": drawings });
        json!({ "revision": revision, "document": document })
            .to_string()
            .into_bytes()
    }

    fn new(one: &Drawing) -> Mutation {
        Mutation {
            id: one.id().into(),
            before: None,
            after: Some(one.clone()),
        }
    }

    fn change(before: &Drawing, after: &Drawing) -> Mutation {
        Mutation {
            before: Some(before.clone()),
            ..new(after)
        }
    }

    fn loaded(drawings: &[Drawing]) -> Shelf {
        let mut shelf = Shelf::new(Place::new("XAUUSD"));
        assert_eq!(shelf.next(false), Some(Step::Load));
        assert!(shelf.answer(&record(3, drawings), false));
        shelf
    }

    #[test]
    fn it_reads_first_and_saves_one_after_the_other() {
        let mut shelf = Shelf::new(Place::new("XAUUSD"));
        shelf.edit(vec![new(&line("a", 1.0))]);
        assert_eq!(shelf.next(false), Some(Step::Load));
        assert_eq!(shelf.next(false), None);
        shelf.answer(&record(3, &[line("b", 2.0)]), false);
        let Some(Step::Save(body)) = shelf.next(false) else {
            panic!("a save");
        };
        let body: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(body["revision"], 3);
        assert_eq!(body["document"]["drawings"].as_array().unwrap().len(), 2);
        // Another change while that one is under way.
        shelf.edit(vec![change(&line("a", 1.0), &line("a", 5.0))]);
        assert_eq!(shelf.next(false), None);
        shelf.answer(&record(4, &[line("b", 2.0), line("a", 1.0)]), true);
        assert_eq!(shelf.state(), Sync::Saving);
        assert_eq!(shelf.drawings()[1].number("price"), Some(5.0));
        assert!(matches!(shelf.next(false), Some(Step::Save(_))));
    }

    #[test]
    fn a_save_that_comes_too_late_is_done_again() {
        let mut shelf = loaded(&[line("a", 1.0)]);
        shelf.edit(vec![change(&line("a", 1.0), &line("a", 5.0))]);
        assert!(matches!(shelf.next(false), Some(Step::Save(_))));
        shelf.outdated();
        assert_eq!(shelf.next(false), Some(Step::Load));
        shelf.answer(&record(5, &[line("a", 1.0), line("c", 3.0)]), false);
        assert_eq!(shelf.drawings().len(), 2);
        assert!(matches!(shelf.next(false), Some(Step::Save(_))));
        shelf.failed();
        assert_eq!(shelf.state(), Sync::Offline);
        assert_eq!(shelf.drawings()[0].number("price"), Some(5.0));
    }

    #[test]
    fn contested_ones_wait_for_the_person() {
        let mut shelf = loaded(&[line("a", 2.0)]);
        shelf.edit(vec![change(&line("a", 1.0), &line("a", 5.0))]);
        assert_eq!(shelf.state(), Sync::Conflict);
        assert_eq!(shelf.next(false), None);
        assert_eq!(shelf.drawings()[0].number("price"), Some(5.0));
        let mut other = shelf.clone();
        shelf.resolve(false, &mut Ids::new(1));
        assert_eq!(shelf.drawings(), [line("a", 2.0)]);
        other.resolve(true, &mut Ids::new(1));
        assert_eq!(other.drawings().len(), 2);
        assert_eq!(other.state(), Sync::Saving);
    }

    #[test]
    fn what_waits_survives_a_restart() {
        let mut shelf = loaded(&[line("a", 1.0)]);
        shelf.edit(vec![new(&line("b", 2.0))]);
        shelf.next(false);
        let again = Shelf::decode(Place::new("XAUUSD"), &shelf.encode());
        assert_eq!(again.drawings(), shelf.drawings());
        assert!(again.has_unsaved() && !again.loaded);
    }

    #[test]
    fn one_symbol_of_a_server_is_one_place() {
        let place = |row: &str| {
            let all = zt_core::market::symbols::decode(format!("[{row}]").as_bytes()).unwrap();
            Place::of(&all[0], &all)
        };
        let one = place(r#"{ "name": "XAUUSD", "source": "mt5", "server": "Broker-Live" }"#);
        let other = place(
            r#"{ "id": "mt5-2:XAUUSD", "name": "XAUUSD", "source": "mt5-2",
                 "server": "broker-live ", "code": "xauusd" }"#,
        );
        assert_eq!(one.key(), other.key());
        let path = one.read_path();
        assert!(path.starts_with(
            "/api/profile/drawings/server-symbol?server=broker-live&symbol=XAUUSD&legacySymbols="
        ));
        assert!(other.read_path().contains("mt5-2%3AXAUUSD"));
        let row = r#"{ "id": "binance:BTCUSDT", "name": "BTCUSDT", "source": "binance" }"#;
        let binance = place(row).read_path();
        assert_eq!(binance, "/api/profile/drawings/binance%3ABTCUSDT");

        // Connector MT5: renaming keeps the same broker-server place; switching brokers isolates it.
        let mt5_a = zt_core::market::symbols::from_connector(
            br#"[{"id":"XAUUSD","name":"XAUUSD","source":"mt5","server":"ICMarkets-Demo"}]"#,
            "c1",
            "MT5-1",
        )
        .unwrap();
        let mt5_renamed = zt_core::market::symbols::from_connector(
            br#"[{"id":"XAUUSD","name":"XAUUSD","source":"mt5","server":"ICMarkets-Demo"}]"#,
            "c1",
            "Prop Fund",
        )
        .unwrap();
        let mt5_other_broker = zt_core::market::symbols::from_connector(
            br#"[{"id":"XAUUSD","name":"XAUUSD","source":"mt5","server":"Exness-Real"}]"#,
            "c1",
            "Prop Fund",
        )
        .unwrap();
        assert_eq!(
            Place::of(&mt5_a[0], &mt5_a).key(),
            Place::of(&mt5_renamed[0], &mt5_renamed).key()
        );
        assert_ne!(
            Place::of(&mt5_a[0], &mt5_a).key(),
            Place::of(&mt5_other_broker[0], &mt5_other_broker).key()
        );

        // Connector VN Stocks: drawings stay anchored to `vn-stock:<code>` across reconnects.
        let vn = zt_core::market::symbols::from_connector(
            br#"[{"id":"FPT","name":"FPT","source":"vn-stock","logoUrl":"https://www.google.com/s2/favicons?domain=dnse.com.vn&sz=64"}]"#,
            "c9",
            "VN Stocks",
        )
        .unwrap();
        assert_eq!(Place::of(&vn[0], &vn).key(), "vn-stock:FPT");
    }
}
