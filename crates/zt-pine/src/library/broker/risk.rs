//! `strategy.risk.*`: limits that stop a strategy trading. They are checked as orders fill
//! and at each close; one that is reached closes every trade, drops the waiting orders and
//! keeps new ones out for the rest of the day (or for good).
use super::{Broker, EPSILON};

/// Seconds in a day: trading days are counted in UTC.
const DAY: i64 = 86_400;

#[derive(Clone, Debug, Default)]
pub(super) struct Risk {
    max_size: Option<f64>,
    max_day_fills: Option<usize>,
    /// A limit and whether it is a percent of equity (else cash).
    max_day_loss: Option<(f64, bool)>,
    max_drawdown: Option<(f64, bool)>,
    max_loss_days: Option<usize>,
    day: Option<i64>,
    day_fills: usize,
    /// The equity at the day's start; the first day's is taken at its first check, once
    /// the declaration has set the capital.
    day_equity: Option<f64>,
    loss_days: usize,
    /// No new orders before this day; `i64::MAX` for good.
    halted_until: Option<i64>,
}

/// A limit in cash: a percent is taken of `base`.
fn limit((value, percent): (f64, bool), base: f64) -> f64 {
    match percent {
        true => base * value / 100.0,
        false => value,
    }
}

impl Broker {
    pub fn risk_max_position_size(&mut self, contracts: f64) {
        if contracts > 0.0 {
            self.risk.max_size = Some(contracts);
        }
    }

    pub fn risk_max_intraday_filled_orders(&mut self, count: f64) {
        if count >= 1.0 {
            self.risk.max_day_fills = Some(count as usize);
        }
    }

    pub fn risk_max_intraday_loss(&mut self, value: f64, percent: bool) {
        if value > 0.0 {
            self.risk.max_day_loss = Some((value, percent));
        }
    }

    pub fn risk_max_drawdown(&mut self, value: f64, percent: bool) {
        if value > 0.0 {
            self.risk.max_drawdown = Some((value, percent));
        }
    }

    pub fn risk_max_cons_loss_days(&mut self, count: f64) {
        if count >= 1.0 {
            self.risk.max_loss_days = Some(count as usize);
        }
    }

    /// A limit was reached and new orders are kept out.
    pub(super) fn risk_halted(&self) -> bool {
        match (self.risk.halted_until, self.risk.day) {
            (Some(until), Some(day)) => day < until,
            (Some(_), None) => true,
            _ => false,
        }
    }

    /// How much of `qty` an order going `dir` may fill under `max_position_size`. An order
    /// that `nets` first takes off the other side, which the limit leaves alone.
    pub(super) fn risk_room(&self, dir: f64, qty: f64, nets: bool) -> f64 {
        let Some(most) = self.risk.max_size else {
            return qty;
        };
        let held = self.position_size() * dir;
        let held = if nets { held } else { held.max(0.0) };
        qty.min((most - held).max(0.0))
    }

    pub(super) fn risk_count_fill(&mut self) {
        self.risk.day_fills += 1;
    }

    /// A bar of a new day: the day before is judged and the day's counts start again.
    pub(super) fn risk_new_bar(&mut self, time: i64, price: f64) {
        let day = time.div_euclid(DAY);
        if self.risk.day == Some(day) {
            return;
        }
        let equity = self.equity();
        if let Some(start) = self.risk.day_equity {
            self.risk.loss_days = match equity < start - EPSILON {
                true => self.risk.loss_days + 1,
                false => 0,
            };
        }
        let first = self.risk.day.is_none();
        self.risk.day = Some(day);
        self.risk.day_fills = 0;
        self.risk.day_equity = (!first).then_some(equity);
        let lost = self
            .risk
            .max_loss_days
            .is_some_and(|most| self.risk.loss_days >= most);
        if lost && !self.risk_halted() {
            self.risk_halt(i64::MAX, price);
        }
    }

    /// After fills and at the close: a limit reached closes everything and stops trading.
    pub(super) fn risk_check(&mut self, price: f64) {
        if self.risk_halted() {
            return;
        }
        let equity = self.equity();
        let today = self.risk.day.unwrap_or(0);
        let start = *self.risk.day_equity.get_or_insert(equity);
        let risk = &self.risk;
        let fills = risk
            .max_day_fills
            .is_some_and(|most| risk.day_fills >= most);
        let day_loss = risk
            .max_day_loss
            .is_some_and(|rule| start - equity >= limit(rule, start));
        if fills || day_loss {
            return self.risk_halt(today + 1, price);
        }
        let peak = self.peak.max(equity);
        let drawdown = risk
            .max_drawdown
            .is_some_and(|rule| peak - equity >= limit(rule, peak));
        if drawdown {
            self.risk_halt(i64::MAX, price);
        }
    }

    fn risk_halt(&mut self, until: i64, price: f64) {
        self.risk.halted_until = Some(until);
        self.pending.clear();
        if !self.open.is_empty() {
            let number = self.next_order();
            let id = "Risk management";
            self.close_trades(None, None, f64::NAN, price, id, id, number);
        }
    }
}
