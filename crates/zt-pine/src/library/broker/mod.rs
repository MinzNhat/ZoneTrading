//! The simulated broker behind `strategy.*`, as the Pine reference describes it.
//!
//! Orders placed on a bar fill from the next bar on. Inside a bar the price moves open →
//! the nearer extreme → the other extreme → close. Market orders fill at the next open, or
//! at the bar's close with `process_orders_on_close`. Limit and stop orders fill at their
//! price, or at the open when it gaps through them.
use std::collections::BTreeSet;
use zt_core::market::Candle;

mod risk;

const EPSILON: f64 = 1e-10;
const MOST_FILLS_A_BAR: usize = 200;

/// What `strategy()` declares.
#[derive(Clone, Debug)]
pub struct Options {
    pub initial_capital: f64,
    /// `fixed`, `cash` or `percent_of_equity`.
    pub qty_type: String,
    pub qty_value: f64,
    pub pyramiding: usize,
    /// `percent`, `cash_per_contract` or `cash_per_order`.
    pub commission_type: String,
    pub commission_value: f64,
    /// In ticks.
    pub slippage: f64,
    pub process_on_close: bool,
    /// `FIFO` or `ANY`.
    pub close_entries_rule: String,
    pub mintick: f64,
    pub point_value: f64,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            initial_capital: 1_000_000.0,
            qty_type: "fixed".into(),
            qty_value: 1.0,
            pyramiding: 1,
            commission_type: "percent".into(),
            commission_value: 0.0,
            slippage: 0.0,
            process_on_close: false,
            close_entries_rule: "FIFO".into(),
            mintick: 0.01,
            point_value: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OrderKind {
    Entry,
    Order,
    Close,
}

/// An order waiting to fill.
#[derive(Clone, Debug)]
pub struct Order {
    pub id: String,
    pub kind: OrderKind,
    /// 1 buys, -1 sells.
    pub dir: f64,
    /// Contracts; `None` closes the whole matching position.
    pub qty: Option<f64>,
    pub qty_percent: f64,
    pub limit: f64,
    pub stop: f64,
    pub comment: String,
    /// The bar it was placed on: it fills from the next one.
    bar: usize,
    sequence: u64,
}

impl Order {
    pub fn new(id: String, kind: OrderKind, dir: f64) -> Self {
        Self {
            id,
            kind,
            dir,
            qty: None,
            qty_percent: f64::NAN,
            limit: f64::NAN,
            stop: f64::NAN,
            comment: String::new(),
            bar: 0,
            sequence: 0,
        }
    }
}

/// What `strategy.exit` asks for; `NaN` where nothing is given.
#[derive(Clone, Debug, Default)]
pub struct ExitSpec {
    pub id: String,
    pub from: String,
    pub qty: f64,
    pub qty_percent: f64,
    pub profit: f64,
    pub limit: f64,
    pub loss: f64,
    pub stop: f64,
    pub trail_price: f64,
    pub trail_points: f64,
    pub trail_offset: f64,
    pub comment: String,
    pub comment_profit: String,
    pub comment_loss: String,
    pub comment_trailing: String,
}

#[derive(Clone, Debug)]
struct Exit {
    spec: ExitSpec,
    sequence: u64,
    /// The trades it has guarded; it ends once all of them are closed.
    attached: BTreeSet<u64>,
    done: BTreeSet<u64>,
}

#[derive(Clone, Debug)]
pub struct OpenTrade {
    uid: u64,
    pub entry_id: String,
    pub dir: f64,
    pub qty: f64,
    pub price: f64,
    pub bar: usize,
    /// Milliseconds since 1970.
    pub time: f64,
    pub comment: String,
    /// The number of the order that opened it.
    pub order: u64,
    pub commission: f64,
    pub max_runup: f64,
    pub max_drawdown: f64,
    /// The best price since the trailing stop began; `NaN` before.
    trail: f64,
}

#[derive(Clone, Debug)]
pub struct ClosedTrade {
    pub entry_id: String,
    pub exit_id: String,
    pub dir: f64,
    pub qty: f64,
    pub entry_price: f64,
    pub exit_price: f64,
    pub entry_bar: usize,
    pub exit_bar: usize,
    pub entry_time: f64,
    pub exit_time: f64,
    pub comment: String,
    pub exit_comment: String,
    pub profit: f64,
    pub commission: f64,
    pub max_runup: f64,
    pub max_drawdown: f64,
    /// The numbers of the orders that opened and closed it.
    pub entry_order: u64,
    pub exit_order: u64,
}

/// What a trigger does once the price reaches it.
#[derive(Clone, Debug)]
enum Action {
    /// Fills the waiting order with this sequence.
    Fill(u64),
    /// Closes (some of) a trade for an exit order.
    Exit {
        exit: u64,
        trade: u64,
        comment: String,
    },
}

#[derive(Clone, Debug)]
struct Trigger {
    /// Where on the bar's path: 0 is the open, 3 the close.
    at: f64,
    price: f64,
    sequence: u64,
    action: Action,
}

#[derive(Clone, Copy, PartialEq)]
enum Way {
    Up,
    Down,
}

#[derive(Clone, Debug)]
pub struct Broker {
    pub options: Options,
    pending: Vec<Order>,
    exits: Vec<Exit>,
    pub open: Vec<OpenTrade>,
    pub closed: Vec<ClosedTrade>,
    sequence: u64,
    order_number: u64,
    next_uid: u64,
    /// `all`, `long` or `short`: the side entries may open.
    allowed: String,
    pub net_profit: f64,
    pub gross_profit: f64,
    pub gross_loss: f64,
    pub max_drawdown: f64,
    pub max_runup: f64,
    peak: f64,
    trough: f64,
    pub max_held_all: f64,
    pub max_held_long: f64,
    pub max_held_short: f64,
    /// The bar being run, its close and its opening time in milliseconds.
    pub bar: usize,
    close: f64,
    time: f64,
    risk: risk::Risk,
}

impl Default for Broker {
    fn default() -> Self {
        Self {
            options: Options::default(),
            pending: Vec::new(),
            exits: Vec::new(),
            open: Vec::new(),
            closed: Vec::new(),
            sequence: 0,
            order_number: 0,
            next_uid: 0,
            allowed: "all".into(),
            net_profit: 0.0,
            gross_profit: 0.0,
            gross_loss: 0.0,
            max_drawdown: 0.0,
            max_runup: 0.0,
            peak: f64::NAN,
            trough: f64::NAN,
            max_held_all: 0.0,
            max_held_long: 0.0,
            max_held_short: 0.0,
            bar: 0,
            close: f64::NAN,
            time: f64::NAN,
            risk: risk::Risk::default(),
        }
    }
}

impl Broker {
    // ---------- the position ----------

    pub fn position_size(&self) -> f64 {
        self.open.iter().map(|one| one.dir * one.qty).sum()
    }

    pub fn position_avg_price(&self) -> f64 {
        let qty: f64 = self.open.iter().map(|one| one.qty).sum();
        match qty > 0.0 {
            true => self.open.iter().map(|one| one.price * one.qty).sum::<f64>() / qty,
            false => f64::NAN,
        }
    }

    pub fn position_entry_name(&self) -> String {
        self.open
            .first()
            .map(|one| one.entry_id.clone())
            .unwrap_or_default()
    }

    fn direction(&self) -> f64 {
        match self.position_size() {
            size if size > EPSILON => 1.0,
            size if size < -EPSILON => -1.0,
            _ => 0.0,
        }
    }

    pub fn trade_profit(&self, trade: &OpenTrade, price: f64) -> f64 {
        trade.dir * (price - trade.price) * trade.qty * self.options.point_value
    }

    /// The price open trades are valued at: the bar's close.
    pub fn mark_price(&self) -> f64 {
        self.close
    }

    pub fn open_profit(&self) -> f64 {
        let price = self.close;
        if price.is_nan() {
            return 0.0;
        }
        let each = self.open.iter();
        each.map(|one| self.trade_profit(one, price) - one.commission)
            .sum()
    }

    pub fn equity(&self) -> f64 {
        self.options.initial_capital + self.net_profit + self.open_profit()
    }

    /// The order size the declaration gives, at the bar's close.
    pub fn default_qty(&self) -> f64 {
        let price = self.close * self.options.point_value;
        let value = self.options.qty_value;
        match self.options.qty_type.as_str() {
            "cash" if price > 0.0 => value / price,
            "percent_of_equity" if price > 0.0 => self.equity() * value / 100.0 / price,
            "cash" | "percent_of_equity" => 0.0,
            _ => value,
        }
    }

    pub fn allow_entry_in(&mut self, side: &str) {
        self.allowed = match side {
            "long" | "short" => side.into(),
            _ => "all".into(),
        };
    }

    // ---------- orders from the script ----------

    pub fn place(&mut self, mut order: Order) {
        // An order with the same id replaces the one not yet filled.
        let same = |one: &Order| one.id == order.id && one.kind == order.kind;
        self.pending.retain(|one| !same(one));
        order.bar = self.bar;
        order.sequence = self.next_sequence();
        self.pending.push(order);
    }

    /// `strategy.close(immediately = true)` and `close_all`: fills at the bar's close.
    pub fn close_now(&mut self, id: Option<&str>, qty: Option<f64>, percent: f64, comment: &str) {
        let exit_id = id.unwrap_or("Close position order").to_string();
        let number = self.next_order();
        self.close_trades(id, qty, percent, self.close, &exit_id, comment, number);
    }

    pub fn exit(&mut self, spec: ExitSpec) {
        if let Some(found) = self.exits.iter_mut().find(|one| one.spec.id == spec.id) {
            found.spec = spec;
            return;
        }
        let sequence = self.next_sequence();
        self.exits.push(Exit {
            spec,
            sequence,
            attached: BTreeSet::new(),
            done: BTreeSet::new(),
        });
    }

    /// Cancels the waiting orders and exits of an id, or all of them.
    pub fn cancel(&mut self, id: Option<&str>) {
        match id {
            Some(id) => {
                self.pending.retain(|one| one.id != id);
                self.exits.retain(|one| one.spec.id != id);
            }
            None => {
                self.pending.clear();
                self.exits.clear();
            }
        }
    }

    fn next_sequence(&mut self) -> u64 {
        self.sequence += 1;
        self.sequence
    }

    fn next_order(&mut self) -> u64 {
        self.order_number += 1;
        self.order_number
    }

    // ---------- the bars ----------

    /// Fills what earlier bars placed, along this bar's path.
    pub fn before_bar(&mut self, bar: usize, candles: &[Candle]) {
        self.bar = bar;
        let Some(candle) = candles.get(bar) else {
            return;
        };
        self.close = candle.close;
        self.time = (candle.time.value() * 1000) as f64;
        self.risk_new_bar(candle.time.value(), candle.open);
        if bar == 0 {
            return;
        }
        let (open, high, low, close) = (candle.open, candle.high, candle.low, candle.close);
        let path = match (high - open).abs() <= (open - low).abs() {
            true => [open, high, low, close],
            false => [open, low, high, close],
        };
        let mut cursor = 0.0;
        for _ in 0..MOST_FILLS_A_BAR {
            let Some(trigger) = self.next_trigger(&path, cursor, bar) else {
                break;
            };
            cursor = trigger.at;
            self.run(trigger);
        }
        self.update_trailing(high, low);
    }

    /// Fills `process_orders_on_close` market orders, then notes the equity at the close.
    pub fn after_bar(&mut self, bar: usize, candles: &[Candle]) {
        let Some(candle) = candles.get(bar) else {
            return;
        };
        self.close = candle.close;
        if self.options.process_on_close {
            let market = |one: &Order| one.limit.is_nan() && one.stop.is_nan();
            let ready: Vec<Order> = self
                .pending
                .iter()
                .filter(|one| market(one))
                .cloned()
                .collect();
            self.pending.retain(|one| !market(one));
            for order in ready {
                let price = self.slipped(candle.close, order.dir);
                self.execute(order, price);
            }
        }
        for at in 0..self.open.len() {
            let trade = &self.open[at];
            let (best, worst) = match trade.dir > 0.0 {
                true => (candle.high, candle.low),
                false => (candle.low, candle.high),
            };
            let (best, worst) = (
                self.trade_profit(trade, best),
                self.trade_profit(trade, worst),
            );
            let trade = &mut self.open[at];
            trade.max_runup = trade.max_runup.max(best);
            trade.max_drawdown = trade.max_drawdown.max(-worst);
        }
        let equity = self.equity();
        if self.peak.is_nan() {
            (self.peak, self.trough) = (self.options.initial_capital, self.options.initial_capital);
        }
        self.peak = self.peak.max(equity);
        self.trough = self.trough.min(equity);
        self.max_drawdown = self.max_drawdown.max(self.peak - equity);
        self.max_runup = self.max_runup.max(equity - self.trough);
        self.risk_check(candle.close);
        let size = self.position_size();
        self.max_held_all = self.max_held_all.max(size.abs());
        match size > 0.0 {
            true => self.max_held_long = self.max_held_long.max(size),
            false => self.max_held_short = self.max_held_short.max(-size),
        }
    }

    fn update_trailing(&mut self, high: f64, low: f64) {
        for at in 0..self.exits.len() {
            if self.exits[at].spec.trail_offset.is_nan() {
                continue;
            }
            for trade in self.matching(at) {
                let Some(index) = self.open.iter().position(|one| one.uid == trade) else {
                    continue;
                };
                let activation = self.trail_activation(&self.exits[at].spec, &self.open[index]);
                let one = &mut self.open[index];
                let extreme = if one.dir > 0.0 { high } else { low };
                if !one.trail.is_nan() {
                    one.trail = match one.dir > 0.0 {
                        true => one.trail.max(high),
                        false => one.trail.min(low),
                    };
                } else if !activation.is_nan()
                    && ((one.dir > 0.0 && high >= activation)
                        || (one.dir < 0.0 && low <= activation))
                {
                    one.trail = extreme;
                }
            }
        }
    }

    fn trail_activation(&self, exit: &ExitSpec, trade: &OpenTrade) -> f64 {
        if !exit.trail_price.is_nan() {
            exit.trail_price
        } else if !exit.trail_points.is_nan() {
            trade.price + trade.dir * exit.trail_points * self.options.mintick
        } else {
            f64::NAN
        }
    }

    /// The open trades an exit order guards and has not closed yet.
    fn matching(&self, exit: usize) -> Vec<u64> {
        let exit = &self.exits[exit];
        let from = &exit.spec.from;
        let guarded = |one: &&OpenTrade| from.is_empty() || one.entry_id == *from;
        let open = self.open.iter().filter(guarded);
        open.filter(|one| !exit.done.contains(&one.uid))
            .map(|one| one.uid)
            .collect()
    }

    /// The first order the path reaches at or after `cursor`.
    fn next_trigger(&mut self, path: &[f64; 4], cursor: f64, bar: usize) -> Option<Trigger> {
        let mut best: Option<Trigger> = None;
        let mut consider = |candidate: Option<Trigger>| {
            let Some(candidate) = candidate else {
                return;
            };
            let better = match &best {
                None => true,
                Some(best) => {
                    candidate.at < best.at - EPSILON
                        || ((candidate.at - best.at).abs() <= EPSILON
                            && candidate.sequence < best.sequence)
                }
            };
            if better {
                best = Some(candidate);
            }
        };
        let slip = self.options.slippage * self.options.mintick;
        for order in self.pending.iter().filter(|one| one.bar < bar) {
            let buy = order.dir > 0.0;
            let action = Action::Fill(order.sequence);
            let make = |hit: (f64, f64), price: f64| Trigger {
                at: hit.0,
                price,
                sequence: order.sequence,
                action: action.clone(),
            };
            let (into, out) = match buy {
                true => (Way::Down, Way::Up),
                false => (Way::Up, Way::Down),
            };
            if !order.limit.is_nan() && !order.stop.is_nan() {
                // A stop-limit: the limit waits until the stop is reached.
                if let Some(stop) = crossing(path, cursor, order.stop, out) {
                    let limit = crossing(path, stop.0, order.limit, into);
                    consider(limit.map(|hit| make(hit, hit.1)));
                }
            } else if !order.limit.is_nan() {
                let hit = crossing(path, cursor, order.limit, into);
                consider(hit.map(|hit| make(hit, hit.1)));
            } else if !order.stop.is_nan() {
                let hit = crossing(path, cursor, order.stop, out);
                consider(hit.map(|hit| make(hit, hit.1 + order.dir * slip)));
            } else if cursor == 0.0 {
                consider(Some(make((0.0, path[0]), path[0] + order.dir * slip)));
            }
        }
        for at in 0..self.exits.len() {
            for trade in self.matching(at) {
                self.exits[at].attached.insert(trade);
                let Some(one) = self.open.iter().find(|one| one.uid == trade) else {
                    continue;
                };
                let exit = &self.exits[at];
                let spec = &exit.spec;
                if !spec.trail_offset.is_nan() {
                    let hit = trailing_stop(
                        path,
                        cursor,
                        one.dir,
                        one.trail,
                        self.trail_activation(spec, one),
                        spec.trail_offset * self.options.mintick,
                    );
                    let comment = first_of(&spec.comment_trailing, &spec.comment);
                    consider(hit.map(|(at, price)| Trigger {
                        at,
                        price: price - one.dir * slip,
                        sequence: exit.sequence,
                        action: Action::Exit {
                            exit: exit.sequence,
                            trade,
                            comment,
                        },
                    }));
                }
                for (stop, price, comment) in self.exit_legs(spec, one) {
                    // A long's take-profit fills rising, its stop falling.
                    let way = match (stop, one.dir > 0.0) {
                        (false, true) | (true, false) => Way::Up,
                        _ => Way::Down,
                    };
                    let hit = crossing(path, cursor, price, way);
                    consider(hit.map(|(at, price)| Trigger {
                        at,
                        price: match stop {
                            true => price - one.dir * slip,
                            false => price,
                        },
                        sequence: exit.sequence,
                        action: Action::Exit {
                            exit: exit.sequence,
                            trade,
                            comment,
                        },
                    }));
                }
            }
        }
        best
    }

    /// The take-profit and stop-loss prices of an exit for a trade: (is a stop, price, comment).
    fn exit_legs(&self, exit: &ExitSpec, trade: &OpenTrade) -> Vec<(bool, f64, String)> {
        let tick = self.options.mintick;
        let mut legs = Vec::new();
        let limit = match (exit.limit.is_nan(), exit.profit.is_nan()) {
            (false, _) => exit.limit,
            (true, false) => trade.price + trade.dir * exit.profit * tick,
            _ => f64::NAN,
        };
        if !limit.is_nan() {
            legs.push((false, limit, first_of(&exit.comment_profit, &exit.comment)));
        }
        let stop = match (exit.stop.is_nan(), exit.loss.is_nan()) {
            (false, _) => exit.stop,
            (true, false) => trade.price - trade.dir * exit.loss * tick,
            _ => f64::NAN,
        };
        if !stop.is_nan() {
            legs.push((true, stop, first_of(&exit.comment_loss, &exit.comment)));
        }
        legs
    }

    fn run(&mut self, trigger: Trigger) {
        match trigger.action {
            Action::Fill(sequence) => {
                let Some(at) = self.pending.iter().position(|one| one.sequence == sequence) else {
                    return;
                };
                let order = self.pending.remove(at);
                self.execute(order, trigger.price);
            }
            Action::Exit {
                exit,
                trade,
                comment,
            } => self.fill_exit(exit, trade, trigger.price, &comment),
        }
    }

    fn fill_exit(&mut self, exit: u64, trade: u64, price: f64, comment: &str) {
        let Some(at) = self.exits.iter().position(|one| one.sequence == exit) else {
            return;
        };
        let Some(index) = self.open.iter().position(|one| one.uid == trade) else {
            return;
        };
        let spec = &self.exits[at].spec;
        let held = self.open[index].qty;
        let qty = if !spec.qty.is_nan() {
            held.min(spec.qty)
        } else if !spec.qty_percent.is_nan() {
            held * spec.qty_percent.clamp(0.0, 100.0) / 100.0
        } else {
            held
        };
        let id = spec.id.clone();
        self.exits[at].done.insert(trade);
        let number = self.next_order();
        self.close_trade(index, qty, price, &id, comment, number);
        self.drop_finished_exits();
        self.risk_count_fill();
        self.risk_check(price);
    }

    fn drop_finished_exits(&mut self) {
        let open: BTreeSet<u64> = self.open.iter().map(|one| one.uid).collect();
        self.exits.retain(|exit| {
            exit.attached.is_empty() || exit.attached.iter().any(|one| open.contains(one))
        });
    }

    fn slipped(&self, price: f64, dir: f64) -> f64 {
        price + dir * self.options.slippage * self.options.mintick
    }

    // ---------- fills ----------

    /// Fills an order within the `strategy.risk` limits, then checks them again.
    fn execute(&mut self, mut order: Order, price: f64) {
        if order.kind != OrderKind::Close {
            if self.risk_halted() {
                return;
            }
            let nets = order.kind != OrderKind::Entry;
            order.qty = order.qty.map(|qty| self.risk_room(order.dir, qty, nets));
        }
        let before = self.order_number;
        self.fill_order(order, price);
        if self.order_number != before {
            self.risk_count_fill();
            self.risk_check(price);
        }
    }

    fn fill_order(&mut self, order: Order, price: f64) {
        let current = self.direction();
        if order.kind == OrderKind::Close {
            let id = (!order.id.is_empty()).then_some(order.id.as_str());
            let exit_id = id.unwrap_or("Close position order").to_string();
            let number = self.next_order();
            self.close_trades(
                id,
                order.qty,
                order.qty_percent,
                price,
                &exit_id,
                &order.comment,
                number,
            );
            return;
        }
        let allowed = match self.allowed.as_str() {
            "long" => order.dir > 0.0,
            "short" => order.dir < 0.0,
            _ => true,
        };
        let qty = order.qty.unwrap_or(0.0);
        if order.kind == OrderKind::Entry {
            if current == -order.dir {
                // An entry the other way closes the whole position first.
                let number = self.next_order();
                self.close_trades(
                    None,
                    None,
                    f64::NAN,
                    price,
                    &order.id,
                    &order.comment,
                    number,
                );
                if allowed && qty > 0.0 {
                    self.open_trade(&order, qty, price, number);
                }
                return;
            }
            let full = current == order.dir && self.open.len() >= self.options.pyramiding.max(1);
            if allowed && qty > 0.0 && !full {
                let number = self.next_order();
                self.open_trade(&order, qty, price, number);
            }
            return;
        }
        // strategy.order nets against the other side; the rest opens a trade.
        let number = self.next_order();
        let mut left = qty;
        if current == -order.dir {
            let reduce = left.min(self.position_size().abs());
            self.close_trades(
                None,
                Some(reduce),
                f64::NAN,
                price,
                &order.id,
                &order.comment,
                number,
            );
            left -= reduce;
        }
        if left > EPSILON && allowed {
            self.open_trade(&order, left, price, number);
        }
    }

    fn commission(&self, price: f64, qty: f64) -> f64 {
        let value = self.options.commission_value;
        if value == 0.0 || value.is_nan() {
            return 0.0;
        }
        match self.options.commission_type.as_str() {
            "cash_per_contract" => qty * value,
            "cash_per_order" => value,
            _ => price * qty * self.options.point_value * value / 100.0,
        }
    }

    fn open_trade(&mut self, order: &Order, qty: f64, price: f64, number: u64) {
        self.next_uid += 1;
        self.open.push(OpenTrade {
            uid: self.next_uid,
            entry_id: order.id.clone(),
            dir: order.dir,
            qty,
            price,
            bar: self.bar,
            time: self.time,
            comment: order.comment.clone(),
            order: number,
            commission: self.commission(price, qty),
            max_runup: 0.0,
            max_drawdown: 0.0,
            trail: f64::NAN,
        });
    }

    /// Closes the trades of an entry id, or all of them, oldest first, perhaps in part.
    #[allow(clippy::too_many_arguments)]
    fn close_trades(
        &mut self,
        id: Option<&str>,
        qty: Option<f64>,
        percent: f64,
        price: f64,
        exit_id: &str,
        comment: &str,
        number: u64,
    ) {
        let mut targets: Vec<(u64, u64)> = self
            .open
            .iter()
            .filter(|one| id.is_none_or(|id| one.entry_id == id))
            .map(|one| (one.order, one.uid))
            .collect();
        let total: f64 = self
            .open
            .iter()
            .filter(|one| targets.iter().any(|t| t.1 == one.uid))
            .map(|one| one.qty)
            .sum();
        let mut left = match qty.filter(|one| !one.is_nan()) {
            Some(qty) => qty.min(total),
            None if !percent.is_nan() => total * percent.clamp(0.0, 100.0) / 100.0,
            None => total,
        };
        if self.options.close_entries_rule != "ANY" {
            targets.sort();
        }
        for (_, uid) in targets {
            if left <= EPSILON {
                break;
            }
            let Some(index) = self.open.iter().position(|one| one.uid == uid) else {
                continue;
            };
            let part = self.open[index].qty.min(left);
            left -= part;
            self.close_trade(index, part, price, exit_id, comment, number);
        }
        self.drop_finished_exits();
    }

    fn close_trade(
        &mut self,
        index: usize,
        qty: f64,
        price: f64,
        exit_id: &str,
        comment: &str,
        number: u64,
    ) {
        let trade = &self.open[index];
        let share = if trade.qty > 0.0 {
            qty / trade.qty
        } else {
            1.0
        };
        let entry_commission = trade.commission * share;
        let commission = entry_commission + self.commission(price, qty);
        let profit =
            trade.dir * (price - trade.price) * qty * self.options.point_value - commission;
        self.closed.push(ClosedTrade {
            entry_id: trade.entry_id.clone(),
            exit_id: exit_id.to_string(),
            dir: trade.dir,
            qty,
            entry_price: trade.price,
            exit_price: price,
            entry_bar: trade.bar,
            exit_bar: self.bar,
            entry_time: trade.time,
            exit_time: self.time,
            comment: trade.comment.clone(),
            exit_comment: comment.to_string(),
            profit,
            commission,
            max_runup: trade.max_runup * share,
            max_drawdown: trade.max_drawdown * share,
            entry_order: trade.order,
            exit_order: number,
        });
        self.net_profit += profit;
        if profit > 0.0 {
            self.gross_profit += profit;
        } else if profit < 0.0 {
            self.gross_loss -= profit;
        }
        let trade = &mut self.open[index];
        trade.qty -= qty;
        trade.commission -= entry_commission;
        if trade.qty <= EPSILON {
            self.open.remove(index);
        }
    }
}

fn first_of(first: &str, second: &str) -> String {
    match first.is_empty() {
        true => second.to_string(),
        false => first.to_string(),
    }
}

/// When, at or after `cursor`, the path first reaches `level` moving `way`: where on the
/// path and at what price (the open's own price when it opened through the level).
fn crossing(path: &[f64; 4], cursor: f64, level: f64, way: Way) -> Option<(f64, f64)> {
    let reached = |price: f64| match way {
        Way::Up => price >= level,
        Way::Down => price <= level,
    };
    let segment = (cursor.floor() as usize).min(path.len() - 2);
    let fraction = cursor - segment as f64;
    let start = path[segment] + (path[segment + 1] - path[segment]) * fraction;
    if reached(start) {
        return Some((cursor, if cursor == 0.0 { start } else { level }));
    }
    for index in segment..path.len() - 1 {
        let from = if index == segment { start } else { path[index] };
        let to = path[index + 1];
        if reached(to) && to != from {
            let local = (level - path[index]) / (path[index + 1] - path[index]);
            let floor = if index == segment { fraction } else { 0.0 };
            return Some((index as f64 + local.max(floor), level));
        }
    }
    None
}

/// A trailing stop along the path: active once the price reaches `activation` (or already
/// active at `extreme`), it follows the best price and fills when the price falls back
/// by `offset`.
fn trailing_stop(
    path: &[f64; 4],
    cursor: f64,
    dir: f64,
    extreme: f64,
    activation: f64,
    offset: f64,
) -> Option<(f64, f64)> {
    // Worked out on a long's prices; a short's are mirrored.
    let points = path.map(|price| dir * price);
    let mut best = dir * extreme;
    let activate = dir * activation;
    let segment = (cursor.floor() as usize).min(points.len() - 2);
    let fraction = cursor - segment as f64;
    for index in segment..points.len() - 1 {
        let mut begin = if index == segment { fraction } else { 0.0 };
        let mut from = points[index] + (points[index + 1] - points[index]) * begin;
        let to = points[index + 1];
        if best.is_nan() {
            if activate.is_nan() || from.max(to) < activate {
                continue;
            }
            // It starts where the price reaches the activation, not before.
            if from < activate {
                begin = (activate - points[index]) / (to - points[index]);
                from = activate;
            }
            best = from;
        }
        best = best.max(from);
        let stop = best - offset;
        if from <= stop {
            return Some((index as f64 + begin, dir * from));
        }
        if to > from {
            best = best.max(to);
        } else if to <= stop {
            let local = (stop - points[index]) / (to - points[index]);
            return Some((index as f64 + local, dir * stop));
        }
    }
    None
}
