//! Local replay broker, following the React replayBroker/replayTradingStore event model.
//! Historical quotes and timestamped commands rebuild the book on rewind. No I/O is possible.
use super::{
    order_planning::{snap_lots, Spec},
    {check, Account, Deal, Kind, Order, PartialTarget, Position, Refusal, Snapshot, Ticket},
};
use std::collections::{BTreeMap, HashMap};

/// A symbol's price at one moment of the replay.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Quote {
    /// Symbol id.
    pub symbol: String,
    /// Bid price.
    pub bid: f64,
    /// Ask price.
    pub ask: f64,
    /// Contract, for sizing and rounding lots.
    pub spec: Spec,
}

/// What the trader does on the replay's paper account, stamped with the replay time.
#[derive(Clone, Debug)]
pub enum Command {
    /// Places an order.
    Place(Ticket),
    /// Closes a position, wholly or these lots of it.
    Close(i64, Option<f64>),
    /// Cancels a pending order.
    Cancel(i64),
    /// Changes an order (`true`) or a position: its price, stop loss and take profit; `None` keeps one.
    Modify(i64, bool, [Option<f64>; 3]),
    /// Sets or clears the break-even trigger of a position.
    SetBeTrigger(i64, Option<f64>),
    /// Sets the partial take profits of a position.
    SetPartialTargets(i64, Vec<PartialTarget>),
    /// Starts the paper account again.
    Reset,
}

#[derive(Clone)]
pub(super) struct Entry {
    pub(super) at: i64,
    pub(super) id: i64,
    pub(super) command: Command,
    pub(super) quote: Option<Quote>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Holding {
    id: i64,
    ticket: Ticket,
    spec: Spec,
    entry: f64,
    at: i64,
    break_even_trigger: Option<f64>,
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(super) struct Book {
    balance: f64,
    quotes: HashMap<String, Quote>,
    positions: Vec<Holding>,
    orders: Vec<Holding>,
    pub(super) history: Vec<Deal>,
}

impl Default for Book {
    fn default() -> Self {
        Self {
            balance: 10_000.0,
            quotes: HashMap::new(),
            positions: Vec::new(),
            orders: Vec::new(),
            history: Vec::new(),
        }
    }
}

/// The replay's paper account: quotes and commands up to the replay time, replayed again on a rewind.
#[derive(Default)]
pub struct ReplayPaper {
    until: Option<i64>,
    start: Option<i64>,
    next_id: i64,
    quotes: BTreeMap<(i64, String), Quote>,
    commands: Vec<Entry>,
    book: Book,
    problem: Option<Refusal>,
}

fn side(buy: bool) -> f64 {
    if buy {
        1.0
    } else {
        -1.0
    }
}
fn exit(buy: bool, quote: &Quote) -> f64 {
    if buy {
        quote.bid
    } else {
        quote.ask
    }
}
fn entry(buy: bool, quote: &Quote) -> f64 {
    if buy {
        quote.ask
    } else {
        quote.bid
    }
}
pub(super) fn valid_quote(quote: &Quote) -> bool {
    quote.bid.is_finite()
        && quote.ask.is_finite()
        && quote.bid > 0.0
        && quote.ask >= quote.bid
        && quote.spec.value_per_price.is_finite()
        && quote.spec.value_per_price > 0.0
}
fn volume(lots: f64, spec: &Spec) -> bool {
    lots.is_finite()
        && lots <= spec.max_lot
        && snap_lots(lots, spec, false).is_some_and(|snapped| (lots - snapped).abs() < 1e-8)
}

impl Book {
    fn account(&self) -> Account {
        let profit: f64 = self
            .positions
            .iter()
            .filter_map(|one| {
                self.quotes.get(&one.ticket.symbol).map(|quote| {
                    (exit(one.ticket.buy, quote) - one.entry)
                        * side(one.ticket.buy)
                        * one.ticket.lots
                        * one.spec.value_per_price
                })
            })
            .sum();
        Account {
            login: 1,
            server: "Replay".into(),
            company: "Replay".into(),
            currency: "USD".into(),
            balance: self.balance,
            equity: self.balance + profit,
            free_margin: self.balance + profit,
            trading_allowed: true,
            ..Account::default()
        }
    }

    fn validate(&self, ticket: &Ticket) -> Result<Spec, Refusal> {
        let quote = self.quotes.get(&ticket.symbol).ok_or(Refusal::NoPrice)?;
        if !valid_quote(quote) {
            return Err(Refusal::NoPrice);
        }
        let spec = quote.spec;
        if !volume(ticket.lots, &spec) {
            return Err(Refusal::NoVolume);
        }
        check(ticket, Some(&self.account()), quote.bid, quote.ask)?;
        let reference = if ticket.kind == Kind::Market {
            exit(ticket.buy, quote)
        } else {
            ticket.price.unwrap_or_default()
        };
        if ticket.stop_loss.is_some_and(|price| {
            !price.is_finite() || price <= 0.0 || (reference - price) * side(ticket.buy) <= 0.0
        }) {
            return Err(Refusal::StopSide);
        }
        if ticket.take_profit.is_some_and(|price| {
            !price.is_finite() || price <= 0.0 || (price - reference) * side(ticket.buy) <= 0.0
        }) || ticket.targets.iter().any(|(price, _)| {
            !price.is_finite() || *price <= 0.0 || (*price - reference) * side(ticket.buy) <= 0.0
        }) {
            return Err(Refusal::TargetSide);
        }
        if ticket.targets.iter().any(|(_, lots)| !volume(*lots, &spec)) {
            return Err(Refusal::TargetVolume);
        }
        if ticket.kind != Kind::Market {
            let direction = side(ticket.buy)
                * if ticket.kind == Kind::Limit {
                    -1.0
                } else {
                    1.0
                };
            if !reference.is_finite() || (reference - entry(ticket.buy, quote)) * direction <= 0.0 {
                return Err(Refusal::NoPrice);
            }
        }
        Ok(spec)
    }

    fn close(&mut self, id: i64, quantity: Option<f64>, at: i64) -> Result<(), Refusal> {
        let index = self
            .positions
            .iter()
            .position(|one| one.id == id)
            .ok_or(Refusal::NoAccount)?;
        let one = &self.positions[index];
        let quote = self
            .quotes
            .get(&one.ticket.symbol)
            .ok_or(Refusal::NoPrice)?;
        let quantity = quantity.unwrap_or(one.ticket.lots);
        let remaining = (one.ticket.lots - quantity).max(0.0);
        if !volume(quantity, &one.spec)
            || quantity > one.ticket.lots + 1e-8
            || (remaining > 1e-8 && !volume(remaining, &one.spec))
        {
            return Err(Refusal::NoVolume);
        }
        let price = exit(one.ticket.buy, quote);
        let profit =
            (price - one.entry) * side(one.ticket.buy) * quantity * one.spec.value_per_price;
        self.history.push(Deal {
            ticket: self.history.len() as i64 + 1,
            symbol: one.ticket.symbol.clone(),
            long: one.ticket.buy,
            quantity,
            entry: one.entry,
            exit: price,
            profit,
            opened: stamp(one.at),
            closed: stamp(at),
        });
        self.balance += profit;
        if remaining <= 1e-8 {
            self.positions.remove(index);
        } else {
            let one = &mut self.positions[index];
            one.ticket.lots = remaining;
            let mut available = remaining;
            one.ticket.targets.retain_mut(|(_, lots)| {
                *lots = lots.min(available);
                available -= *lots;
                *lots > 1e-8
            });
        }
        Ok(())
    }

    pub(super) fn command(&mut self, one: &Entry) -> Result<(), Refusal> {
        if let Some(quote) = &one.quote {
            self.quotes.insert(quote.symbol.clone(), quote.clone());
        }
        match &one.command {
            Command::Place(ticket) => {
                let spec = self.validate(ticket)?;
                let quote = &self.quotes[&ticket.symbol];
                let holding = Holding {
                    id: one.id,
                    ticket: ticket.clone(),
                    spec,
                    entry: entry(ticket.buy, quote),
                    at: one.at,
                    break_even_trigger: None,
                };
                if ticket.kind == Kind::Market {
                    self.positions.push(holding);
                } else {
                    self.orders.push(holding);
                }
            }
            Command::Close(id, quantity) => self.close(*id, *quantity, one.at)?,
            Command::Cancel(id) => {
                self.orders.retain(|order| order.id != *id);
            }
            Command::Modify(id, order, [price, stop, target]) => {
                let items = if *order {
                    &self.orders
                } else {
                    &self.positions
                };
                let found = items
                    .iter()
                    .find(|item| item.id == *id)
                    .ok_or(Refusal::NoAccount)?;
                let mut ticket = found.ticket.clone();
                if *order {
                    ticket.price = *price;
                }
                ticket.stop_loss = *stop;
                ticket.take_profit = *target;
                self.validate(&ticket)?;
                let items = if *order {
                    &mut self.orders
                } else {
                    &mut self.positions
                };
                if let Some(item) = items.iter_mut().find(|item| item.id == *id) {
                    item.ticket = ticket;
                }
            }
            Command::SetBeTrigger(id, trigger) => {
                for item in self.positions.iter_mut().chain(self.orders.iter_mut()) {
                    if item.id == *id {
                        item.break_even_trigger = *trigger;
                        break;
                    }
                }
            }
            Command::SetPartialTargets(id, targets) => {
                for item in self.positions.iter_mut().chain(self.orders.iter_mut()) {
                    if item.id == *id {
                        item.ticket.targets =
                            targets.iter().map(|t| (t.price, t.quantity)).collect();
                        break;
                    }
                }
            }
            Command::Reset => {
                let quotes = std::mem::take(&mut self.quotes);
                *self = Self::default();
                self.quotes = quotes;
            }
        }
        Ok(())
    }

    pub(super) fn tick(&mut self, quote: Quote, at: i64) {
        let symbol = quote.symbol.clone();
        self.quotes.insert(symbol.clone(), quote.clone());
        let mut index = 0;
        while index < self.orders.len() {
            let one = &self.orders[index];
            let direction = side(one.ticket.buy)
                * if one.ticket.kind == Kind::Limit {
                    -1.0
                } else {
                    1.0
                };
            let hit = one.ticket.symbol == symbol
                && (entry(one.ticket.buy, &quote) - one.ticket.price.unwrap_or_default())
                    * direction
                    >= 0.0;
            if hit {
                let mut one = self.orders.remove(index);
                one.entry = entry(one.ticket.buy, &quote);
                one.at = at;
                one.ticket.kind = Kind::Market;
                one.ticket.price = None;
                self.positions.push(one);
            } else {
                index += 1;
            }
        }
        let ids: Vec<i64> = self
            .positions
            .iter()
            .filter(|one| one.ticket.symbol == symbol)
            .map(|one| one.id)
            .collect();
        for id in ids {
            let Some(one) = self.positions.iter().find(|one| one.id == id) else {
                continue;
            };
            let price = exit(one.ticket.buy, &quote);
            let sign = side(one.ticket.buy);
            let stop = one
                .ticket
                .stop_loss
                .is_some_and(|stop| (price - stop) * sign <= 0.0);
            let target = one
                .ticket
                .take_profit
                .is_some_and(|target| (price - target) * sign >= 0.0);
            if stop {
                let _ = self.close(id, None, at);
                continue;
            }
            if let Some(trigger) = one.break_even_trigger {
                if (price - trigger) * sign >= 0.0 {
                    if let Some(item) = self.positions.iter_mut().find(|item| item.id == id) {
                        item.ticket.stop_loss = Some(item.entry);
                        item.break_even_trigger = None;
                    }
                }
            }
            let Some(one) = self.positions.iter().find(|one| one.id == id) else {
                continue;
            };
            let mut targets = one.ticket.targets.clone();
            targets.sort_by(|a, b| (a.0 * sign).total_cmp(&(b.0 * sign)));
            for (level, lots) in targets {
                if (price - level) * sign < 0.0 {
                    continue;
                }
                let Some(one) = self.positions.iter_mut().find(|one| one.id == id) else {
                    break;
                };
                one.ticket.targets.retain(|(price, _)| *price != level);
                let quantity = lots.min(one.ticket.lots);
                let _ = self.close(id, Some(quantity), at);
            }
            if target && self.positions.iter().any(|one| one.id == id) {
                let _ = self.close(id, None, at);
            }
        }
    }
}

impl Book {
    /// The last quote of the symbol a command acts on.
    pub(super) fn quote_for(&self, command: &Command) -> Option<Quote> {
        let symbol = match command {
            Command::Place(ticket) => Some(ticket.symbol.as_str()),
            Command::Close(id, _) | Command::Modify(id, false, _) => self
                .positions
                .iter()
                .find(|one| one.id == *id)
                .map(|one| one.ticket.symbol.as_str()),
            Command::Modify(id, true, _) => self
                .orders
                .iter()
                .find(|one| one.id == *id)
                .map(|one| one.ticket.symbol.as_str()),
            _ => None,
        };
        symbol.and_then(|symbol| self.quotes.get(symbol)).cloned()
    }

    /// Keeps a symbol's price without trading on it.
    pub(super) fn remember(&mut self, quote: Quote) {
        self.quotes.insert(quote.symbol.clone(), quote);
    }

    pub(super) fn holds(&self, symbol: &str) -> bool {
        self.positions
            .iter()
            .chain(self.orders.iter())
            .any(|one| one.ticket.symbol == symbol)
    }

    pub(super) fn symbols(&self) -> Vec<String> {
        let mut all: Vec<String> = Vec::new();
        for one in self.positions.iter().chain(self.orders.iter()) {
            if !all.contains(&one.ticket.symbol) {
                all.push(one.ticket.symbol.clone());
            }
        }
        all
    }

    /// Starts over at `balance`: no positions, orders or deals.
    pub(super) fn restart(&mut self, balance: f64) {
        let quotes = std::mem::take(&mut self.quotes);
        *self = Self::default();
        self.balance = balance;
        self.quotes = quotes;
    }

    pub(super) fn snapshot(&self) -> Snapshot {
        let positions = self
            .positions
            .iter()
            .map(|one| {
                let current = self
                    .quotes
                    .get(&one.ticket.symbol)
                    .map_or(one.entry, |quote| exit(one.ticket.buy, quote));
                Position {
                    ticket: one.id,
                    symbol: one.ticket.symbol.clone(),
                    long: one.ticket.buy,
                    quantity: one.ticket.lots,
                    entry: one.entry,
                    current,
                    stop_loss: one.ticket.stop_loss,
                    take_profit: one.ticket.take_profit,
                    break_even_trigger: one.break_even_trigger,
                    partial_take_profits: one
                        .ticket
                        .targets
                        .iter()
                        .enumerate()
                        .map(|(i, &(price, quantity))| PartialTarget {
                            id: format!("tp-{}", i + 1),
                            price,
                            quantity,
                        })
                        .collect(),
                    profit: (current - one.entry)
                        * side(one.ticket.buy)
                        * one.ticket.lots
                        * one.spec.value_per_price,
                    opened: stamp(one.at),
                }
            })
            .collect();
        let orders = self
            .orders
            .iter()
            .map(|one| Order {
                ticket: one.id,
                symbol: one.ticket.symbol.clone(),
                buy: one.ticket.buy,
                kind: one.ticket.kind.word().into(),
                quantity: one.ticket.lots,
                price: one.ticket.price.unwrap_or_default(),
                stop_loss: one.ticket.stop_loss,
                take_profit: one.ticket.take_profit,
                break_even_trigger: one.break_even_trigger,
                partial_take_profits: one
                    .ticket
                    .targets
                    .iter()
                    .enumerate()
                    .map(|(i, &(price, quantity))| PartialTarget {
                        id: format!("tp-{}", i + 1),
                        price,
                        quantity,
                    })
                    .collect(),
                created: stamp(one.at),
            })
            .collect();
        Snapshot {
            mode: "paper".into(),
            live_allowed: false,
            account: self.account(),
            positions,
            orders,
        }
    }
}

fn stamp(at: i64) -> String {
    use crate::market::UtcSeconds;
    use crate::time::clock::CivilTime;
    let Some(time) = UtcSeconds::new(at) else {
        return String::new();
    };
    let date = CivilTime::from_utc(time);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        date.year, date.month, date.day, date.hour, date.minute, date.second
    )
}

impl ReplayPaper {
    /// Moves the replay to `until` with these new quotes and rebuilds the account up to then.
    pub fn advance(&mut self, until: i64, quotes: Vec<(i64, Quote)>) {
        let start = self.start.map_or(until, |start| start.min(until));
        self.start = Some(start);
        self.until = Some(until);
        for (at, quote) in quotes {
            if at >= start && at <= until && valid_quote(&quote) {
                self.quotes.insert((at, quote.symbol.clone()), quote);
            }
        }
        self.rebuild();
    }

    fn rebuild(&mut self) {
        self.book = Book::default();
        self.problem = None;
        let Some(until) = self.until else {
            return;
        };
        let mut commands = self
            .commands
            .iter()
            .filter(|one| one.at <= until)
            .peekable();
        for ((at, _), quote) in self.quotes.iter().take_while(|((at, _), _)| *at <= until) {
            while commands.peek().is_some_and(|one| one.at < *at) {
                if let Some(one) = commands.next() {
                    if let Err(why) = self.book.command(one) {
                        self.problem = Some(why);
                        return;
                    }
                }
            }
            self.book.tick(quote.clone(), *at);
        }
        for one in commands {
            if let Err(why) = self.book.command(one) {
                self.problem = Some(why);
                return;
            }
        }
    }

    /// Runs a command at the current replay time.
    pub fn submit(&mut self, command: Command) -> Result<(), Refusal> {
        let at = self.until.ok_or(Refusal::NoPrice)?;
        if let Some(why) = self.problem {
            return Err(why);
        }
        let quote = self.book.quote_for(&command);
        let one = Entry {
            at,
            id: self.next_id + 1,
            command,
            quote,
        };
        self.book.command(&one)?;
        self.next_id = one.id;
        // A new action after rewinding starts a branch; future actions cannot reappear.
        self.commands.retain(|one| one.at <= at);
        self.commands.push(one);
        Ok(())
    }

    /// The account, positions and orders now.
    pub fn snapshot(&self) -> Snapshot {
        self.book.snapshot()
    }

    /// Closed trades so far.
    pub fn history(&self) -> Vec<Deal> {
        self.book.history.clone()
    }
    /// Why the last rebuild stopped early, if it did.
    pub fn problem(&self) -> Option<Refusal> {
        self.problem
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn quote(bid: f64) -> Quote {
        Quote {
            symbol: "mt5:TEST".into(),
            bid,
            ask: bid + 1.0,
            spec: Spec {
                tick_size: 1.0,
                value_per_price: 10.0,
                min_lot: 0.1,
                lot_step: 0.1,
                max_lot: 100.0,
            },
        }
    }
    fn ticket(buy: bool, kind: Kind, price: Option<f64>) -> Ticket {
        Ticket {
            symbol: "mt5:TEST".into(),
            buy,
            kind,
            lots: 1.0,
            price,
            stop_loss: None,
            take_profit: None,
            targets: Vec::new(),
            group: None,
        }
    }
    fn advance(paper: &mut ReplayPaper, at: i64, bid: f64) {
        paper.advance(at, vec![(at, quote(bid))]);
    }

    #[test]
    fn market_fills_and_closes_on_correct_spread_side_with_contract_pnl() {
        let mut paper = ReplayPaper::default();
        advance(&mut paper, 1000, 100.0);
        paper
            .submit(Command::Place(ticket(true, Kind::Market, None)))
            .unwrap();
        paper
            .submit(Command::Place(ticket(false, Kind::Market, None)))
            .unwrap();
        let snapshot = paper.snapshot();
        assert_eq!(
            (snapshot.positions[0].entry, snapshot.positions[1].entry),
            (101.0, 100.0)
        );
        assert_eq!(snapshot.account.equity, 9980.0);
        assert!(!snapshot.live_allowed);
        advance(&mut paper, 1060, 105.0);
        paper.submit(Command::Close(1, Some(0.5))).unwrap();
        assert_eq!(paper.history()[0].profit, 20.0);
        paper.submit(Command::Close(1, None)).unwrap();
        paper.submit(Command::Close(2, None)).unwrap();
        assert_eq!(paper.snapshot().account.balance, 9980.0);
        assert!(paper.snapshot().positions.is_empty());
    }

    #[test]
    fn rewind_rebuilds_commands_and_branch_removes_future_actions() {
        let mut paper = ReplayPaper::default();
        advance(&mut paper, 1000, 100.0);
        paper
            .submit(Command::Place(ticket(true, Kind::Market, None)))
            .unwrap();
        advance(&mut paper, 1060, 110.0);
        paper.submit(Command::Close(1, None)).unwrap();
        advance(&mut paper, 1000, 100.0);
        assert_eq!(paper.snapshot().positions.len(), 1);
        assert!(paper.history().is_empty());
        // A redraw at the same cursor must not duplicate fills or commands.
        advance(&mut paper, 1000, 100.0);
        assert_eq!(paper.snapshot().positions.len(), 1);
        paper
            .submit(Command::Modify(1, false, [None, Some(95.0), None]))
            .unwrap();
        advance(&mut paper, 1060, 110.0);
        assert_eq!(paper.snapshot().positions.len(), 1);
        assert_eq!(paper.snapshot().positions[0].stop_loss, Some(95.0));
        assert!(paper.history().is_empty());
    }

    #[test]
    fn pending_gap_partial_target_then_final_target_and_rewind() {
        let mut paper = ReplayPaper::default();
        advance(&mut paper, 1000, 100.0);
        let mut order = ticket(true, Kind::Stop, Some(105.0));
        order.stop_loss = Some(95.0);
        order.targets = vec![(112.0, 0.4)];
        order.take_profit = Some(120.0);
        paper.submit(Command::Place(order)).unwrap();
        advance(&mut paper, 1060, 108.0);
        assert!(paper.snapshot().orders.is_empty());
        assert_eq!(paper.snapshot().positions[0].entry, 109.0);
        advance(&mut paper, 1120, 113.0);
        assert_eq!(paper.snapshot().positions[0].quantity, 0.6);
        assert!(paper.snapshot().positions[0]
            .partial_take_profits
            .is_empty());
        assert_eq!(paper.history().len(), 1);
        advance(&mut paper, 1180, 121.0);
        assert!(paper.snapshot().positions.is_empty());
        assert_eq!(paper.history().len(), 2);
        advance(&mut paper, 1000, 100.0);
        assert_eq!(paper.snapshot().orders.len(), 1);
        assert!(paper.history().is_empty());
        advance(&mut paper, 1180, 121.0);
        assert_eq!(paper.history().len(), 2);
    }

    #[test]
    fn short_stop_loss_uses_ask_and_reset_is_local_timestamped_command() {
        let mut paper = ReplayPaper::default();
        advance(&mut paper, 1000, 100.0);
        let mut order = ticket(false, Kind::Market, None);
        order.stop_loss = Some(105.0);
        paper.submit(Command::Place(order)).unwrap();
        advance(&mut paper, 1060, 104.0);
        assert!(paper.snapshot().positions.is_empty());
        assert_eq!(paper.history()[0].profit, -50.0);
        paper.submit(Command::Reset).unwrap();
        assert_eq!(paper.snapshot().account.balance, 10_000.0);
        assert!(paper.history().is_empty());
        advance(&mut paper, 1000, 100.0);
        assert_eq!(paper.snapshot().positions.len(), 1);
    }

    #[test]
    fn break_even_clears_trigger_and_rewind_restores_it() {
        let mut paper = ReplayPaper::default();
        advance(&mut paper, 1000, 100.0);
        paper
            .submit(Command::Place(ticket(true, Kind::Market, None)))
            .unwrap();
        paper.submit(Command::SetBeTrigger(1, Some(105.0))).unwrap();
        advance(&mut paper, 1060, 106.0);
        let one = &paper.snapshot().positions[0];
        assert_eq!(one.stop_loss, Some(one.entry));
        assert_eq!(one.break_even_trigger, None);
        advance(&mut paper, 1000, 100.0);
        assert_eq!(
            paper.snapshot().positions[0].break_even_trigger,
            Some(105.0)
        );
    }

    #[test]
    fn rejects_missing_quotes_invalid_volume_pending_side_and_wrong_brackets() {
        let mut paper = ReplayPaper::default();
        assert_eq!(
            paper.submit(Command::Place(ticket(true, Kind::Market, None))),
            Err(Refusal::NoPrice)
        );
        advance(&mut paper, 1000, 100.0);
        assert_eq!(
            paper.submit(Command::Place(ticket(true, Kind::Limit, Some(102.0)))),
            Err(Refusal::NoPrice)
        );
        let mut order = ticket(true, Kind::Market, None);
        order.lots = f64::INFINITY;
        assert_eq!(
            paper.submit(Command::Place(order.clone())),
            Err(Refusal::NoVolume)
        );
        order.lots = 1.0;
        order.stop_loss = Some(100.5);
        assert_eq!(
            paper.submit(Command::Place(order.clone())),
            Err(Refusal::StopSide)
        );
        order.stop_loss = None;
        order.symbol = "other:TEST".into();
        assert_eq!(paper.submit(Command::Place(order)), Err(Refusal::NoPrice));
        assert!(paper.snapshot().positions.is_empty());
    }

    #[test]
    fn pending_limit_partial_tp_survives_pre_fill_touch_and_executes_after_fill() {
        let mut paper = ReplayPaper::default();
        advance(&mut paper, 1000, 100.0);
        let mut order = ticket(true, Kind::Limit, Some(95.0));
        order.lots = 1.0;
        order.stop_loss = Some(90.0);
        order.take_profit = Some(115.0);
        paper.submit(Command::Place(order)).unwrap();
        let order_id = paper.snapshot().orders[0].ticket;
        paper
            .submit(Command::SetPartialTargets(
                order_id,
                vec![PartialTarget {
                    id: "tp-1".into(),
                    price: 102.0,
                    quantity: 0.4,
                }],
            ))
            .unwrap();

        // Price rises above partial TP (102.0) BEFORE the Limit order at 95.0 fills:
        // must NOT trigger and must NOT delete the partial TP!
        advance(&mut paper, 1060, 105.0);
        assert!(paper.snapshot().positions.is_empty());
        assert_eq!(paper.snapshot().orders.len(), 1);
        assert_eq!(paper.snapshot().orders[0].partial_take_profits.len(), 1);

        // Price drops to 93.5 (ask <= 95.0) -> Limit order fills and inherits partial TP.
        advance(&mut paper, 1120, 93.5);
        assert!(paper.snapshot().orders.is_empty());
        assert_eq!(paper.snapshot().positions.len(), 1);
        assert_eq!(paper.snapshot().positions[0].partial_take_profits.len(), 1);

        // Price now rises to 103.0 -> Partial TP executes 0.4 lots, leaving 0.6 lots open.
        advance(&mut paper, 1180, 103.0);
        assert_eq!(paper.snapshot().positions.len(), 1);
        assert!((paper.snapshot().positions[0].quantity - 0.6).abs() < 1e-6);
        assert!(paper.snapshot().positions[0]
            .partial_take_profits
            .is_empty());
    }
}
