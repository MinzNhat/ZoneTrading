//! The trading account as Core gives it (`/api/trading/state`, `/api/trading/history`) and the
//! requests the order ticket sends to `/api/trading/trade`. Paper and live answers have the same
//! form; Core decides where an order goes and refuses what is not allowed.
use serde_json::{json, Map, Value};

/// A trading account as Core reports it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Account {
    /// Login number of the account.
    pub login: i64,
    /// Broker server it is on.
    pub server: String,
    /// Broker company.
    pub company: String,
    /// Currency of the account.
    pub currency: String,
    /// Balance, in the account's currency.
    pub balance: f64,
    /// Equity, in the account's currency.
    pub equity: f64,
    /// Margin in use, in the account's currency.
    pub margin: f64,
    /// Margin still free, in the account's currency.
    pub free_margin: f64,
    /// The broker lets the account trade now.
    pub trading_allowed: bool,
    /// `DEMO`, `CONTEST` or `REAL` for live accounts; empty on paper.
    pub trade_mode: String,
    /// Whether MT5's fast-close EA runs, so many tickets close at once. `None` when
    /// the Core does not say (paper, or an older Core).
    pub fast_trade: Option<bool>,
}

/// One partial take profit of a position or order.
#[derive(Clone, Debug, PartialEq)]
pub struct PartialTarget {
    /// Id of the target.
    pub id: String,
    /// Price it closes at.
    pub price: f64,
    /// Lots it closes.
    pub quantity: f64,
}

/// An open position.
#[derive(Clone, Debug, PartialEq)]
pub struct Position {
    /// Ticket of the position.
    pub ticket: i64,
    /// Symbol traded.
    pub symbol: String,
    /// A buy; otherwise a sell.
    pub long: bool,
    /// Lots.
    pub quantity: f64,
    /// Entry price.
    pub entry: f64,
    /// Current price.
    pub current: f64,
    /// Stop loss price, if set.
    pub stop_loss: Option<f64>,
    /// Take profit price, if set.
    pub take_profit: Option<f64>,
    /// Price at which the stop moves to the entry, if set.
    pub break_even_trigger: Option<f64>,
    /// Partial take profits still waiting.
    pub partial_take_profits: Vec<PartialTarget>,
    /// Floating profit or loss, in the account's currency.
    pub profit: f64,
    /// When it opened, as Core wrote it.
    pub opened: String,
}

/// A pending order.
#[derive(Clone, Debug, PartialEq)]
pub struct Order {
    /// Ticket of the order.
    pub ticket: i64,
    /// Symbol traded.
    pub symbol: String,
    /// A buy order; otherwise a sell order.
    pub buy: bool,
    /// `LIMIT` or `STOP`.
    pub kind: String,
    /// Lots.
    pub quantity: f64,
    /// Price it fills at.
    pub price: f64,
    /// Stop loss price, if set.
    pub stop_loss: Option<f64>,
    /// Take profit price, if set.
    pub take_profit: Option<f64>,
    /// Price at which the stop moves to the entry, if set.
    pub break_even_trigger: Option<f64>,
    /// Partial take profits it will place.
    pub partial_take_profits: Vec<PartialTarget>,
    /// When it was placed, as Core wrote it.
    pub created: String,
}

/// A closed trade.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Deal {
    /// Ticket of the position.
    pub ticket: i64,
    /// Symbol traded.
    pub symbol: String,
    /// A buy; otherwise a sell.
    pub long: bool,
    /// Lots.
    pub quantity: f64,
    /// Entry price.
    pub entry: f64,
    /// Exit price.
    pub exit: f64,
    /// Profit or loss, in the account's currency.
    pub profit: f64,
    /// When it opened, as Core wrote it.
    pub opened: String,
    /// When it closed, as Core wrote it.
    pub closed: String,
}

/// The trading state: account, positions and pending orders.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    /// `paper` or `live`.
    pub mode: String,
    /// Core lets this person trade a live account.
    pub live_allowed: bool,
    /// The account.
    pub account: Account,
    /// Open positions.
    pub positions: Vec<Position>,
    /// Pending orders.
    pub orders: Vec<Order>,
}

fn number(value: &Value, key: &str) -> f64 {
    match value.get(key) {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(Value::String(text)) => text.parse().unwrap_or(0.0),
        _ => 0.0,
    }
}

fn price(value: &Value, key: &str) -> Option<f64> {
    let found = number(value, key);
    (found > 0.0).then_some(found)
}

fn text(value: &Value, key: &str) -> String {
    match value.get(key) {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

fn ticket(value: &Value) -> i64 {
    match value.get("id").or_else(|| value.get("ticket")) {
        Some(Value::Number(n)) => n.as_i64().unwrap_or(0),
        Some(Value::String(text)) => text.parse().unwrap_or(0),
        _ => 0,
    }
}

fn symbol(value: &Value) -> String {
    let found = text(value, "symbolName");
    if found.is_empty() {
        text(value, "symbol")
    } else {
        found
    }
}

fn long(value: &Value) -> bool {
    matches!(
        text(value, "side").as_str(),
        "LONG" | "BUY" | "long" | "buy"
    )
}

fn list(value: &Value, key: &str) -> Vec<Value> {
    value
        .get(key)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

fn completed_target(value: &Value, status_key: &str) -> bool {
    matches!(
        value.get(status_key).and_then(Value::as_str),
        Some("done" | "triggered" | "cancelled" | "disabled")
    ) || value.get("triggered").and_then(Value::as_bool) == Some(true)
}

fn read_be(value: &Value) -> Option<f64> {
    if completed_target(value, "breakEvenTriggerStatus") {
        None
    } else {
        price(value, "breakEvenTrigger")
    }
}

fn read_partials(value: &Value) -> Vec<PartialTarget> {
    list(value, "partialTakeProfits")
        .iter()
        .filter_map(|one| {
            if completed_target(one, "status") {
                return None;
            }
            let price = number(one, "price");
            let quantity = number(one, "quantity");
            (price > 0.0 && quantity > 0.0).then(|| PartialTarget {
                id: text(one, "id"),
                price,
                quantity,
            })
        })
        .collect()
}

/// The state in Core's `/api/trading/state` answer.
pub fn read_snapshot(body: &[u8]) -> Option<Snapshot> {
    let value: Value = serde_json::from_slice(body).ok()?;
    let account = value.get("account")?;
    let positions = list(&value, "positions")
        .iter()
        .map(|one| Position {
            ticket: ticket(one),
            symbol: symbol(one),
            long: long(one),
            quantity: number(one, "quantity"),
            entry: number(one, "entryPrice"),
            current: number(one, "currentPrice"),
            stop_loss: price(one, "stopLoss"),
            take_profit: price(one, "takeProfit"),
            break_even_trigger: read_be(one),
            partial_take_profits: read_partials(one),
            profit: number(one, "unrealizedPnl"),
            opened: text(one, "openedAt"),
        })
        .collect();
    let orders = list(&value, "orders")
        .iter()
        .map(|one| Order {
            ticket: ticket(one),
            symbol: symbol(one),
            buy: long(one),
            kind: text(one, "type"),
            quantity: number(one, "quantity"),
            price: number(one, "price"),
            stop_loss: price(one, "stopLoss"),
            take_profit: price(one, "takeProfit"),
            break_even_trigger: read_be(one),
            partial_take_profits: read_partials(one),
            created: text(one, "createdAt"),
        })
        .collect();
    Some(Snapshot {
        mode: text(&value, "mode"),
        live_allowed: value
            .get("liveAllowed")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        account: Account {
            login: number(account, "login") as i64,
            server: text(account, "server"),
            company: text(account, "company"),
            currency: text(account, "currency"),
            balance: number(account, "balance"),
            equity: number(account, "equity"),
            margin: number(account, "margin"),
            free_margin: number(account, "freeMargin"),
            trading_allowed: account.get("tradingAllowed").and_then(Value::as_bool) == Some(true),
            fast_trade: account.get("fastTrade").and_then(Value::as_bool),
            trade_mode: match account.get("tradeMode") {
                Some(Value::String(mode)) => mode.clone(),
                Some(Value::Number(n)) => match n.as_i64() {
                    Some(0) => "DEMO".into(),
                    Some(1) => "CONTEST".into(),
                    Some(2) => "REAL".into(),
                    _ => String::new(),
                },
                _ => String::new(),
            },
        },
        positions,
        orders,
    })
}

/// Closed trades in Core's `/api/trading/history` answer; empty when it cannot be read.
pub fn read_history(body: &[u8]) -> Vec<Deal> {
    let Ok(value) = serde_json::from_slice::<Value>(body) else {
        return Vec::new();
    };
    let all = match &value {
        Value::Array(all) => all.clone(),
        other => list(other, "history"),
    };
    all.iter()
        .map(|one| Deal {
            ticket: ticket(one),
            symbol: symbol(one),
            long: long(one),
            quantity: number(one, "quantity"),
            entry: number(one, "entryPrice"),
            exit: number(one, "exitPrice"),
            profit: number(one, "realizedPnl"),
            opened: text(one, "openedAt"),
            closed: text(one, "closedAt"),
        })
        .collect()
}

/// How an order is placed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Kind {
    /// At the current price.
    #[default]
    Market,
    /// Waits for a better price.
    Limit,
    /// Waits for the price to break through.
    Stop,
}

impl Kind {
    /// Every kind, in the order of the ticket.
    pub const ALL: [Kind; 3] = [Kind::Market, Kind::Limit, Kind::Stop];

    /// Its name, as Core takes it.
    pub fn word(self) -> &'static str {
        match self {
            Kind::Market => "MARKET",
            Kind::Limit => "LIMIT",
            Kind::Stop => "STOP",
        }
    }
}

/// What the ticket asks for.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Ticket {
    /// Symbol to trade.
    pub symbol: String,
    /// A buy; otherwise a sell.
    pub buy: bool,
    /// How it is placed.
    pub kind: Kind,
    /// Lots.
    pub lots: f64,
    /// Price of a limit or stop order; `None` for a market order.
    pub price: Option<f64>,
    /// Stop loss price, if any.
    pub stop_loss: Option<f64>,
    /// Take profit price, if any.
    pub take_profit: Option<f64>,
    /// Partial take profits: price and lots, closed one by one by Core.
    pub targets: Vec<(f64, f64)>,
    /// The tag Core keeps on every order of one grid.
    pub group: Option<String>,
}

/// Why an order cannot be sent as it is, before Core is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// No trading account is connected.
    NoAccount,
    /// No lots.
    NoVolume,
    /// A limit or stop order without a price.
    NoPrice,
    /// A stop loss on the wrong side of the entry.
    StopSide,
    /// A take profit on the wrong side of the entry.
    TargetSide,
    /// Partial take profits without lots, or more lots than the order.
    TargetVolume,
    /// Core: the symbol's data source cannot be traded, not even on paper.
    ReadOnlySource,
    /// The chart's price is too far from the trading account's own price for the symbol: the
    /// offset of the symbol has to be set first.
    PriceGap,
}

/// How far the chart may be from the account's price before an order is refused: 0.15 % of the
/// price, so a few points on an index and a few dollars on gold.
pub fn too_far(chart: f64, account: f64) -> bool {
    chart > 0.0 && account > 0.0 && (chart - account).abs() > chart * 0.0015
}

/// Checks a ticket before it is sent, against the account and the current bid and ask.
pub fn check(
    ticket: &Ticket,
    account: Option<&Account>,
    bid: f64,
    ask: f64,
) -> Result<(), Refusal> {
    if !account.is_some_and(|one| one.trading_allowed && one.login > 0) {
        return Err(Refusal::NoAccount);
    }
    if ticket.lots.is_nan() || ticket.lots <= 0.0 {
        return Err(Refusal::NoVolume);
    }
    let entry = match ticket.kind {
        Kind::Market => {
            if ticket.buy {
                ask
            } else {
                bid
            }
        }
        _ => match ticket.price.filter(|one| *one > 0.0) {
            Some(price) => price,
            None => return Err(Refusal::NoPrice),
        },
    };
    let sign = if ticket.buy { 1.0 } else { -1.0 };
    if entry > 0.0 {
        if ticket
            .stop_loss
            .is_some_and(|stop| (entry - stop) * sign <= 0.0)
        {
            return Err(Refusal::StopSide);
        }
        if ticket
            .take_profit
            .is_some_and(|target| (target - entry) * sign <= 0.0)
        {
            return Err(Refusal::TargetSide);
        }
        if ticket
            .targets
            .iter()
            .any(|(price, _)| (price - entry) * sign <= 0.0)
        {
            return Err(Refusal::TargetSide);
        }
    }
    let partial: f64 = ticket.targets.iter().map(|(_, lots)| lots).sum();
    if ticket.targets.iter().any(|(_, lots)| *lots <= 0.0) || partial > ticket.lots + 1e-8 {
        return Err(Refusal::TargetVolume);
    }
    Ok(())
}

fn base(account: &Account, request_id: &str, action: &str) -> Map<String, Value> {
    let mut found = Map::new();
    found.insert("requestId".into(), request_id.into());
    found.insert("login".into(), account.login.into());
    found.insert("server".into(), account.server.clone().into());
    found.insert("action".into(), action.into());
    if !account.trade_mode.is_empty() {
        found.insert(
            "expectedTradeMode".into(),
            account.trade_mode.clone().into(),
        );
    }
    found
}

/// The body of a new order. `request_id` makes a repeated send harmless.
pub fn place(account: &Account, ticket: &Ticket, request_id: &str) -> Value {
    let mut found = base(account, request_id, "place");
    found.insert("symbol".into(), ticket.symbol.clone().into());
    found.insert(
        "side".into(),
        if ticket.buy { "BUY" } else { "SELL" }.into(),
    );
    found.insert("kind".into(), ticket.kind.word().into());
    found.insert("quantity".into(), json!(ticket.lots));
    if ticket.kind != Kind::Market {
        if let Some(price) = ticket.price {
            found.insert("price".into(), json!(price));
        }
    }
    if let Some(stop) = ticket.stop_loss {
        found.insert("stopLoss".into(), json!(stop));
    }
    if let Some(target) = ticket.take_profit {
        found.insert("takeProfit".into(), json!(target));
    }
    if !ticket.targets.is_empty() {
        let targets = ticket.targets.iter().enumerate().map(|(at, (price, lots))| {
            json!({"id": format!("{request_id}-tp{}", at + 1), "price": price, "quantity": lots})
        });
        found.insert("targets".into(), Value::Array(targets.collect()));
    }
    if let Some(group) = &ticket.group {
        found.insert("group".into(), group.clone().into());
    }
    Value::Object(found)
}

/// Closes a position: `quantity` lots of it, or all of it.
pub fn close(account: &Account, ticket: i64, quantity: Option<f64>, request_id: &str) -> Value {
    let mut found = base(account, request_id, "close");
    found.insert("ticket".into(), ticket.into());
    if let Some(quantity) = quantity {
        found.insert("quantity".into(), json!(quantity));
    }
    Value::Object(found)
}

/// Half of a position, on the 0.01 lot step; `None` when it cannot be split.
pub fn half(quantity: f64) -> Option<f64> {
    let half = ((quantity / 2.0) * 100.0).floor() / 100.0;
    (half >= 0.01 && half < quantity).then_some(half)
}

/// Many positions closed, or pending orders cancelled, in one request.
pub fn sweep(account: &Account, tickets: &[i64], cancel: bool, request_id: &str) -> Value {
    let mut found = base(account, request_id, "sweep");
    found.insert("tickets".into(), json!(tickets));
    found.insert("cancel".into(), cancel.into());
    Value::Object(found)
}

/// Installs MT5's fast-close EA; the terminal restarts for it.
pub fn enable_fast(account: &Account, request_id: &str) -> Value {
    Value::Object(base(account, request_id, "enable-fast"))
}

/// Request that cancels a pending order.
pub fn cancel(account: &Account, ticket: i64, request_id: &str) -> Value {
    let mut found = base(account, request_id, "cancel");
    found.insert("ticket".into(), ticket.into());
    Value::Object(found)
}

/// New stop loss and take profit of a position; `None` takes one away.
pub fn modify_position(
    account: &Account,
    ticket: i64,
    stop_loss: Option<f64>,
    take_profit: Option<f64>,
    request_id: &str,
) -> Value {
    let mut found = base(account, request_id, "modify-position");
    found.insert("ticket".into(), ticket.into());
    found.insert("stopLoss".into(), json!(stop_loss));
    found.insert("takeProfit".into(), json!(take_profit));
    Value::Object(found)
}

/// New entry, stop loss and take profit of a pending order.
pub fn modify_order(
    account: &Account,
    ticket: i64,
    price: Option<f64>,
    stop_loss: Option<f64>,
    take_profit: Option<f64>,
    request_id: &str,
) -> Value {
    let mut found = base(account, request_id, "modify-order");
    found.insert("ticket".into(), ticket.into());
    if let Some(price) = price {
        found.insert("price".into(), json!(price));
    }
    found.insert("stopLoss".into(), json!(stop_loss));
    found.insert("takeProfit".into(), json!(take_profit));
    Value::Object(found)
}

/// Request that sets or clears the break-even trigger of a position.
pub fn set_be_trigger(
    account: &Account,
    ticket: i64,
    trigger: Option<f64>,
    request_id: &str,
) -> Value {
    let mut found = base(account, request_id, "set-be-trigger");
    found.insert("ticket".into(), ticket.into());
    found.insert("breakEvenTrigger".into(), json!(trigger));
    Value::Object(found)
}

/// Request that sets the partial take profits of a position.
pub fn set_partial_targets(
    account: &Account,
    ticket: i64,
    targets: &[PartialTarget],
    request_id: &str,
) -> Value {
    let mut found = base(account, request_id, "set-targets");
    found.insert("ticket".into(), ticket.into());
    let list = targets
        .iter()
        .enumerate()
        .map(|(at, one)| {
            let id = if one.id.is_empty() {
                format!("tp-{}", at + 1)
            } else {
                one.id.clone()
            };
            json!({ "id": id, "price": one.price, "quantity": one.quantity })
        })
        .collect();
    found.insert("targets".into(), Value::Array(list));
    Value::Object(found)
}

/// Core's refusal: a known one as a [`Refusal`], otherwise its words or the status.
pub fn refusal_text(status: u16, body: &[u8]) -> Result<Refusal, String> {
    let detail = serde_json::from_slice::<Value>(body)
        .ok()
        .and_then(|value| value.get("detail").cloned());
    match detail {
        Some(Value::String(text)) => Err(text),
        Some(Value::Object(detail)) => {
            if detail.get("code").and_then(Value::as_str) == Some("SOURCE_NOT_TRADABLE") {
                return Ok(Refusal::ReadOnlySource);
            }
            match detail.get("message").and_then(Value::as_str) {
                Some(text) => Err(text.to_string()),
                None => Err(format!("HTTP {status}")),
            }
        }
        _ => Err(format!("HTTP {status}")),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const PAPER: &str = r#"{"mode":"paper","liveAllowed":false,"account":{"login":1,"server":"ZoneTrading Paper","currency":"USD","balance":100000,"equity":100012.5,"margin":0,"freeMargin":100012.5,"tradingAllowed":true,"tradeMode":0},
"positions":[{"id":"7","symbolName":"XAUUSD","side":"LONG","quantity":0.1,"entryPrice":2000,"currentPrice":2001.25,"stopLoss":1990,"takeProfit":null,"unrealizedPnl":12.5,"openedAt":"2026-12-18T00:00:00Z"}],
"orders":[{"id":8,"symbolName":"XAUUSD","side":"SELL","type":"LIMIT","quantity":0.2,"price":2010,"stopLoss":null,"takeProfit":2000,"createdAt":"x"}]}"#;

    #[test]
    fn reads_the_paper_account() {
        let found = read_snapshot(PAPER.as_bytes()).expect("reads");
        assert_eq!(found.account.server, "ZoneTrading Paper");
        assert_eq!(found.account.trade_mode, "DEMO");
        assert_eq!(found.positions[0].ticket, 7);
        assert!(found.positions[0].long);
        assert_eq!(found.positions[0].take_profit, None);
        assert_eq!(found.orders[0].kind, "LIMIT");
        assert!(!found.orders[0].buy);
    }

    #[test]
    fn snapshot_excludes_completed_targets_but_keeps_actionable_errors() {
        let mut value: Value = serde_json::from_str(PAPER).unwrap();
        let targets = serde_json::json!([
            {"id":"tp-1", "price":2002, "quantity":0.02, "status":"done"},
            {"id":"tp-2", "price":2003, "quantity":0.02, "status":"active"},
            {"id":"tp-3", "price":2004, "quantity":0.02, "triggered":true},
            {"id":"tp-4", "price":2005, "quantity":0, "status":"active"},
            {"id":"tp-5", "price":2006, "quantity":0.02, "status":"error"}
        ]);
        for item in ["positions", "orders"] {
            value[item][0]["partialTakeProfits"] = targets.clone();
            value[item][0]["breakEvenTrigger"] = serde_json::json!(2001);
            value[item][0]["breakEvenTriggerStatus"] = serde_json::json!("done");
        }
        let snapshot = read_snapshot(&serde_json::to_vec(&value).unwrap()).unwrap();
        for targets in [
            &snapshot.positions[0].partial_take_profits,
            &snapshot.orders[0].partial_take_profits,
        ] {
            assert_eq!(
                targets.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
                ["tp-2", "tp-5"]
            );
        }
        assert_eq!(snapshot.positions[0].break_even_trigger, None);
        assert_eq!(snapshot.orders[0].break_even_trigger, None);
    }

    #[test]
    fn checks_and_builds_an_order() {
        let snapshot = read_snapshot(PAPER.as_bytes()).expect("reads");
        let mut ticket = Ticket {
            symbol: "XAUUSD".into(),
            buy: true,
            kind: Kind::Market,
            lots: 0.01,
            price: None,
            stop_loss: Some(1995.0),
            take_profit: Some(2010.0),
            targets: Vec::new(),
            group: None,
        };
        let account = Some(&snapshot.account);
        assert_eq!(check(&ticket, account, 1999.0, 2000.0), Ok(()));
        ticket.stop_loss = Some(2001.0);
        assert_eq!(
            check(&ticket, account, 1999.0, 2000.0),
            Err(Refusal::StopSide)
        );
        ticket.kind = Kind::Limit;
        assert_eq!(
            check(&ticket, account, 1999.0, 2000.0),
            Err(Refusal::NoPrice)
        );
        ticket.stop_loss = None;
        ticket.price = Some(1990.0);
        let body = place(&snapshot.account, &ticket, "abcdefgh");
        assert_eq!(body["kind"], "LIMIT");
        assert_eq!(body["price"], 1990.0);
        assert_eq!(body["login"], 1);
        assert_eq!(body["expectedTradeMode"], "DEMO");
        let refused = br#"{"detail":{"code":"SOURCE_NOT_TRADABLE","message":"x"}}"#;
        assert_eq!(refusal_text(409, refused), Ok(Refusal::ReadOnlySource));
        assert_eq!(refusal_text(404, b"{}"), Err("HTTP 404".into()));
        assert_eq!(half(0.1), Some(0.05));
        assert_eq!(half(0.01), None);
        let body = modify_position(&snapshot.account, 7, None, Some(2.0), "abcdefgh");
        assert!(body["stopLoss"].is_null());
    }
}
