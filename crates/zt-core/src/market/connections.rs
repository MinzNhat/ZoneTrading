//! Where prices and trade accounts come from: the sources a host shares with everyone, and the
//! user's own MT5, linked by the connector program (see `docs/user-connector.md`).
use serde::Deserialize;

/// A price source a host shares.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Source {
    /// Id of the source.
    #[serde(default)]
    pub id: String,
    /// Name shown for it.
    pub label: String,
    #[serde(default)]
    status: String,
}

impl Source {
    /// It answers now.
    pub fn available(&self) -> bool {
        self.status == "available"
    }
}

/// What kind of MT5 account it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AccountMode {
    /// A demo account.
    Demo,
    /// A contest account.
    Contest,
    /// A real money account.
    Real,
}

/// The MT5 account a connector reaches.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    /// Login number.
    pub login: i64,
    /// Broker server.
    pub server: String,
    /// Demo, contest or real, when MT5 says.
    pub mode: Option<AccountMode>,
    /// MT5 lets it trade now.
    pub trading_allowed: bool,
}

/// What an MT5 account is used for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// Only prices.
    Data,
    /// Only trading.
    Trade,
    /// Prices and trading.
    #[default]
    Both,
}

/// One MT5 account on a computer of the user.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Connection {
    /// Id of the connection.
    pub id: String,
    /// Name the user gave the computer.
    pub name: String,
    /// The connector program is running and connected.
    pub online: bool,
    /// What it is used for.
    #[serde(default)]
    pub role: Role,
    /// The MT5 account it reaches, when MT5 answers.
    pub account: Option<Account>,
}

/// What needs the user's attention first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Health {
    /// The program is closed or that computer is off.
    Offline,
    /// The program runs, MT5 does not answer it.
    NoTerminal,
    /// Prices work, orders are switched off in MT5.
    ReadOnly,
    /// Prices and orders work.
    Ready,
}

impl Connection {
    /// What needs the user's attention first.
    pub fn health(&self) -> Health {
        match &self.account {
            _ if !self.online => Health::Offline,
            None => Health::NoTerminal,
            Some(_) if self.role == Role::Data => Health::Ready,
            Some(account) if !account.trading_allowed => Health::ReadOnly,
            Some(_) => Health::Ready,
        }
    }
}

/// The user's own connections to MT5.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Connections {
    /// Whether this host offers the program for download.
    #[serde(default)]
    pub program_available: bool,
    /// Every connection.
    #[serde(default)]
    pub connectors: Vec<Connection>,
}

/// A code that pairs a new connector program with this account.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairingCode {
    /// Pasted whole into the program; it names the server too.
    pub code: String,
    /// Seconds until it expires.
    pub expires_in: u32,
}

/// The apps this host offers for download.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Apps {
    /// A Windows app is offered.
    pub windows: bool,
    /// An Android app is offered.
    pub android: bool,
}

/// Reads a JSON answer of Core into `T`.
pub fn decode<'a, T: Deserialize<'a>>(body: &'a [u8]) -> Option<T> {
    serde_json::from_slice(body).ok()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn says_what_is_missing() {
        let body = br#"{"programAvailable":true,"connectors":[
            {"id":"a","name":"PC","createdAt":"x","online":true,"version":"1","problem":null,
             "account":{"login":7,"server":"S","company":"C","currency":"USD","mode":"demo","tradingAllowed":true}},
            {"id":"b","name":"PC","online":true,"account":{"login":7,"server":"S","mode":null,"tradingAllowed":false}},
            {"id":"e","name":"PC","online":true,"role":"data","account":{"login":7,"server":"S","mode":null,"tradingAllowed":false}},
            {"id":"c","name":"PC","online":true,"account":null},
            {"id":"d","name":"PC","online":false,"account":null}]}"#;
        let decoded: Connections = decode(body).unwrap();
        assert!(decoded.program_available);
        let health: Vec<_> = decoded.connectors.iter().map(Connection::health).collect();
        assert_eq!(
            health,
            [
                Health::Ready,
                Health::ReadOnly,
                Health::Ready,
                Health::NoTerminal,
                Health::Offline
            ]
        );
        assert_eq!(decode::<Connections>(b"<html>"), None);
    }
}
