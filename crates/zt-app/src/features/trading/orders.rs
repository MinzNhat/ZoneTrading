//! Order placement, modification, closing, sweeping, and journal mutations for TradingController.
use super::*;

impl TradingController {
    fn request_id(&mut self) -> String {
        self.sent += 1;
        format!("zt-{:016x}-{}", seed(), self.sent)
    }

    pub fn account(&self) -> Option<Account> {
        self.snapshot.as_ref().map(|one| one.account.clone())
    }

    /// Checks the ticket against the quote first; Core still has the last word.
    pub fn place(
        &mut self,
        cx: &mut Cx,
        ticket: &Ticket,
        quote: Option<(f64, f64)>,
        bearer: Option<String>,
    ) {
        if self.local() && quote.is_none() {
            self.note = Some(Note::Wrong(Refusal::NoPrice));
            return;
        }
        if let Some((bid, ask)) = quote {
            self.device_quote(&ticket.symbol, bid, ask);
        }
        if self.replay_command(Command::Place(ticket.clone())) {
            return;
        }
        if self.risk_wanted(std::slice::from_ref(ticket), quote) {
            return;
        }
        if self.gap_refused(&ticket.symbol, quote) {
            return;
        }
        let (bid, ask) = quote.unwrap_or((0.0, 0.0));
        let account = self.snapshot.as_ref().map(|one| &one.account);
        if let Err(why) = check(ticket, account, bid, ask) {
            self.note = Some(Note::Wrong(why));
            return;
        }
        let Some(account) = account.cloned() else {
            return;
        };
        let id = self.request_id();
        let body = trading::place(&account, ticket, &id);
        // A new order changes nothing already open, and its id makes it happen once: quick
        // presses go out together instead of waiting for each other's answer.
        self.side_queue.push_back((body, 0, false));
        self.pump_side(cx, bearer);
    }

    /// The orders of a grid, one after the other; the first refusal stops the rest.
    pub fn place_all(
        &mut self,
        cx: &mut Cx,
        tickets: &[Ticket],
        quote: Option<(f64, f64)>,
        bearer: Option<String>,
    ) {
        if self.local() {
            let Some((bid, ask)) = quote else {
                self.note = Some(Note::Wrong(Refusal::NoPrice));
                return;
            };
            for ticket in tickets {
                self.device_quote(&ticket.symbol, bid, ask);
                self.replay_command(Command::Place(ticket.clone()));
                if self.note != Some(Note::Sent) {
                    break;
                }
            }
            return;
        }
        if self.risk_wanted(tickets, quote) {
            return;
        }
        if tickets
            .first()
            .is_some_and(|one| self.gap_refused(&one.symbol, quote))
        {
            return;
        }
        let (bid, ask) = quote.unwrap_or((0.0, 0.0));
        let account = self.snapshot.as_ref().map(|one| &one.account);
        for ticket in tickets {
            if let Err(why) = check(ticket, account, bid, ask) {
                self.note = Some(Note::Wrong(why));
                return;
            }
        }
        let Some(account) = account.cloned() else {
            return;
        };
        // With MT5's fast EA, orders go out together instead of one after another: twenty
        // quick presses take one broker answer, not twenty.
        if self.fast_orders() {
            for ticket in tickets {
                let id = self.request_id();
                self.side_queue
                    .push_back((trading::place(&account, ticket, &id), 0, false));
            }
            self.pump_side(cx, bearer);
            return;
        }
        for ticket in tickets {
            let id = self.request_id();
            self.queue.push_back(trading::place(&account, ticket, &id));
        }
        if self.sending.is_none() {
            if let Some(body) = self.queue.pop_front() {
                self.send(cx, body, bearer);
            }
        }
    }

    /// The MT5 account orders go to now ("server|login"), when it is a broker account (not
    /// paper, replay or the device book).
    fn risk_key(&self) -> Option<(String, String, bool)> {
        if self.local() {
            return None;
        }
        let account = &self.snapshot.as_ref()?.account;
        if account.trade_mode.is_empty() || account.login == 0 {
            return None;
        }
        let key = format!("{}|{}", account.server, account.login);
        let label = format!("{} · {}", account.server, account.login);
        Some((key, label, account.trade_mode.eq_ignore_ascii_case("REAL")))
    }

    /// Whether these orders must wait for the account's risk disclosure; they are kept and
    /// the app is asked to show it.
    fn risk_wanted(&mut self, tickets: &[Ticket], quote: Option<(f64, f64)>) -> bool {
        let Some((key, label, real)) = self.risk_key() else {
            return false;
        };
        if self.risk_ok.contains(&key) {
            return false;
        }
        self.risk_waiting = Some((key.clone(), tickets.to_vec(), quote));
        self.events
            .push(TradeEvent::RiskNeeded { key, label, real });
        true
    }

    /// The accounts this device accepted the disclosure for (of the current owner).
    pub fn set_risk_accepted(&mut self, keys: impl IntoIterator<Item = String>) {
        self.risk_ok = keys.into_iter().collect();
    }

    /// Accepted: the account is remembered and the waiting orders go. Declined: they are
    /// dropped. The waiting orders are returned so the app knows which key was answered.
    pub fn answer_risk(
        &mut self,
        cx: &mut Cx,
        accepted: bool,
        bearer: Option<String>,
    ) -> Option<String> {
        let (key, tickets, quote) = self.risk_waiting.take()?;
        if !accepted {
            return None;
        }
        self.risk_ok.insert(key.clone());
        // Only if the same account still trades: a switch meanwhile drops them.
        if self.risk_key().is_some_and(|(now, _, _)| now == key) {
            match tickets.as_slice() {
                [one] => self.place(cx, one, quote, bearer),
                many => self.place_all(cx, many, quote, bearer),
            }
        }
        Some(key)
    }

    /// Asks for the account again now.
    pub fn refresh(&mut self, cx: &mut Cx, bearer: Option<String>) {
        self.look(cx, bearer, true);
    }

    /// Moves SL (or TP if under water) of every open position on `symbol` & `long` to basket BE.
    pub fn cluster_be(
        &mut self,
        cx: &mut Cx,
        symbol: &str,
        long: bool,
        be_price: f64,
        as_tp: bool,
        bearer: Option<String>,
    ) {
        let Some(snapshot) = self.snapshot.clone() else {
            return;
        };
        let short = zt_core::market::symbols::short_name(symbol);
        let legs: Vec<_> = snapshot
            .positions
            .iter()
            .filter(|p| p.long == long && (p.symbol == symbol || p.symbol == short))
            .cloned()
            .collect();
        if self.local() {
            for leg in legs {
                let prices = if as_tp {
                    [None, leg.stop_loss, Some(be_price)]
                } else {
                    [None, Some(be_price), leg.take_profit]
                };
                self.replay_command(Command::Modify(leg.ticket, false, prices));
            }
            return;
        }
        for leg in legs {
            let id = self.request_id();
            let (sl, tp) = if as_tp {
                (leg.stop_loss, Some(be_price))
            } else {
                (Some(be_price), leg.take_profit)
            };
            let body = trading::modify_position(&snapshot.account, leg.ticket, sl, tp, &id);
            self.queue.push_back(body);
        }
        if self.sending.is_none() {
            if let Some(body) = self.queue.pop_front() {
                self.send(cx, body, bearer);
            }
        }
    }

    /// New brackets for several positions / orders at once, sent one after another.
    pub fn modify_many(
        &mut self,
        cx: &mut Cx,
        changes: Vec<(i64, bool, [Option<f64>; 3])>,
        bearer: Option<String>,
    ) {
        if self.local() {
            for (ticket, order, prices) in changes {
                self.replay_command(Command::Modify(ticket, order, prices));
            }
            return;
        }
        let Some(account) = self.account() else {
            return;
        };
        for (ticket, order, [price, stop, target]) in changes {
            let id = self.request_id();
            let body = match order {
                true => trading::modify_order(&account, ticket, price, stop, target, &id),
                false => trading::modify_position(&account, ticket, stop, target, &id),
            };
            self.queue.push_back(body);
        }
        if self.sending.is_none() {
            if let Some(body) = self.queue.pop_front() {
                self.send(cx, body, bearer);
            }
        }
    }

    /// Closes several positions, each whole (`None`) or by some lots, one after another.
    pub fn close_many(
        &mut self,
        cx: &mut Cx,
        closes: Vec<(i64, Option<f64>)>,
        bearer: Option<String>,
    ) {
        if self.local() {
            for (ticket, lots) in closes {
                self.replay_command(Command::Close(ticket, lots));
            }
            return;
        }
        let Some(account) = self.account() else {
            return;
        };
        for (ticket, lots) in closes {
            let id = self.request_id();
            self.queue
                .push_back(trading::close(&account, ticket, lots, &id));
        }
        if self.sending.is_none() {
            if let Some(body) = self.queue.pop_front() {
                self.send(cx, body, bearer);
            }
        }
    }

    /// Closes `target_lots` (or all when `None`) across open positions on `symbol` & `long`.
    pub fn cluster_close(
        &mut self,
        cx: &mut Cx,
        symbol: &str,
        long: bool,
        target_lots: Option<f64>,
        bearer: Option<String>,
    ) {
        let Some(snapshot) = self.snapshot.clone() else {
            return;
        };
        let short = zt_core::market::symbols::short_name(symbol);
        let legs: Vec<_> = snapshot
            .positions
            .iter()
            .filter(|p| p.long == long && (p.symbol == symbol || p.symbol == short))
            .cloned()
            .collect();
        let mut remaining = target_lots;
        if self.local() {
            for leg in legs {
                let qty = match remaining {
                    None => None,
                    Some(rem) if rem <= 1e-9 => break,
                    Some(rem) if rem + 1e-9 >= leg.quantity => {
                        remaining = Some((rem - leg.quantity).max(0.0));
                        None
                    }
                    Some(rem) => {
                        let cut = (rem * 100.0).round() / 100.0;
                        remaining = Some(0.0);
                        (cut > 0.0).then_some(cut)
                    }
                };
                self.replay_command(Command::Close(leg.ticket, qty));
            }
            return;
        }
        for leg in legs {
            let qty = match remaining {
                None => None,
                Some(rem) if rem <= 1e-9 => break,
                Some(rem) if rem + 1e-9 >= leg.quantity => {
                    remaining = Some((rem - leg.quantity).max(0.0));
                    None
                }
                Some(rem) => {
                    let cut = (rem * 100.0).round() / 100.0;
                    remaining = Some(0.0);
                    if cut <= 0.0 {
                        continue;
                    }
                    Some(cut)
                }
            };
            let id = self.request_id();
            let body = trading::close(&snapshot.account, leg.ticket, qty, &id);
            self.side_queue.push_back((body, leg.ticket, qty.is_none()));
        }
        self.pump_side(cx, bearer);
    }

    /// The tickets a sweep takes: positions to close, or pending orders to cancel.
    pub fn sweep_tickets(&self, sweep: Sweep) -> Vec<i64> {
        let Some(snapshot) = self.snapshot.as_ref() else {
            return Vec::new();
        };
        match sweep {
            Sweep::All | Sweep::Profitable | Sweep::Losing => snapshot
                .positions
                .iter()
                .filter(|one| match sweep {
                    Sweep::Profitable => one.profit > 0.0,
                    Sweep::Losing => one.profit < 0.0,
                    _ => true,
                })
                .map(|one| one.ticket)
                .collect(),
            Sweep::Limits | Sweep::Stops | Sweep::Orders => snapshot
                .orders
                .iter()
                .filter(|one| match sweep {
                    Sweep::Limits => one.kind.eq_ignore_ascii_case("LIMIT"),
                    Sweep::Stops => one.kind.to_ascii_uppercase().starts_with("STOP"),
                    _ => true,
                })
                .map(|one| one.ticket)
                .collect(),
        }
    }

    /// Closes the positions, or cancels the pending orders, of one kind (as MT5 mobile does).
    pub fn sweep(&mut self, cx: &mut Cx, sweep: Sweep, bearer: Option<String>) {
        let tickets = self.sweep_tickets(sweep);
        let live =
            self.replay.is_none() && self.snapshot.as_ref().is_some_and(|one| one.mode == "live");
        if sweep.orders() && live && !tickets.is_empty() {
            if let Some(account) = self.account() {
                let id = self.request_id();
                let body = trading::sweep(&account, &tickets, true, &id);
                let now = Cx::time_now();
                self.closing.extend(tickets.iter().map(|one| (*one, now)));
                self.hide_closing();
                self.dirty = true;
                self.send(cx, body, bearer);
            }
            return;
        }
        if sweep.orders() {
            for ticket in tickets {
                self.cancel(cx, ticket, bearer.clone());
            }
            return;
        }
        if self.local() {
            for ticket in tickets {
                self.replay_command(Command::Close(ticket, None));
            }
            return;
        }
        let Some(snapshot) = self.snapshot.as_ref() else {
            return;
        };
        let account = snapshot.account.clone();
        // A live MT5 takes them in one request: its EA closes them all at once, or its Core
        // goes through them itself, without a round trip for each.
        if snapshot.mode == "live" && !tickets.is_empty() {
            let id = self.request_id();
            let body = trading::sweep(&account, &tickets, false, &id);
            let now = Cx::time_now();
            self.closing.extend(tickets.iter().map(|one| (*one, now)));
            self.hide_closing();
            self.dirty = true;
            self.send(cx, body, bearer);
            return;
        }
        for ticket in tickets {
            let id = self.request_id();
            let body = trading::close(&account, ticket, None, &id);
            self.side_queue.push_back((body, ticket, true));
        }
        self.pump_side(cx, bearer);
    }

    /// Whether the live MT5 closes many tickets one by one (its fast-close EA is not running).
    /// Whether new orders may go out together: live MT5 with the fast EA running.
    fn fast_orders(&self) -> bool {
        self.replay.is_none()
            && self
                .snapshot
                .as_ref()
                .is_some_and(|one| one.mode == "live" && one.account.fast_trade == Some(true))
    }

    pub fn slow_sweeps(&self) -> bool {
        self.replay.is_none()
            && self
                .snapshot
                .as_ref()
                .is_some_and(|one| one.mode == "live" && one.account.fast_trade == Some(false))
    }

    /// Installs MT5's fast-close EA; its terminal restarts for it.
    pub fn enable_fast(&mut self, cx: &mut Cx, bearer: Option<String>) {
        let Some(account) = self.account() else {
            return;
        };
        let id = self.request_id();
        let body = trading::enable_fast(&account, &id);
        self.send(cx, body, bearer);
    }

    /// Shows a change at once, until a snapshot has it (or a few seconds pass).
    fn remember(&mut self, ticket: i64, edit: Edit) {
        self.edits
            .retain(|(one, old, _)| !(*one == ticket && old.same_kind(&edit)));
        if let Some(snapshot) = self.snapshot.as_mut() {
            apply_edit(snapshot, ticket, &edit);
        }
        self.edits.push((ticket, edit, Cx::time_now()));
        self.dirty = true;
    }

    /// Whether something shown changed without an answer since the last call.
    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    /// Keeps changes not in a fresh snapshot yet on it; drops those it has, and old ones.
    pub(super) fn keep_edits(&mut self) {
        let now = Cx::time_now();
        let Some(snapshot) = self.snapshot.as_mut() else {
            return;
        };
        self.edits.retain(|(ticket, edit, since)| {
            now - since < 6.0 && !apply_edit(snapshot, *ticket, edit)
        });
    }

    /// Sends waiting requests side by side, a few at a time, and hides whole closes at once
    /// so the panels and the chart answer the press right away. A refused close comes back
    /// with the next snapshot.
    pub(super) fn pump_side(&mut self, cx: &mut Cx, bearer: Option<String>) {
        // The fast EA lets the terminal answer many at once; without it MT5 takes them in
        // turn anyway, so a few in flight is enough.
        let at_once = if self.fast_orders() { 24 } else { 6 };
        let now = Cx::time_now();
        for (_, ticket, whole) in &self.side_queue {
            if *whole && !self.closing.iter().any(|(one, _)| one == ticket) {
                self.closing.push((*ticket, now));
            }
        }
        self.hide_closing();
        while self.side_calls.len() < at_once {
            let Some((body, ticket, _)) = self.side_queue.pop_front() else {
                break;
            };
            let Some((path, body)) = self.route(body) else {
                self.side_queue.clear();
                break;
            };
            let body = serde_json::to_vec(&body).unwrap_or_default();
            let call = self
                .core
                .send(cx, HttpMethod::POST, &path, body, bearer.clone());
            self.side_calls.push((call, ticket));
            self.note = Some(Note::Sending);
        }
    }

    /// Takes positions being closed out of the snapshot shown.
    pub(super) fn hide_closing(&mut self) {
        let now = Cx::time_now();
        // Hidden for at most a few seconds: a close that did not happen shows again.
        self.closing.retain(|(_, since)| now - since < 6.0);
        let closing = &self.closing;
        if let Some(snapshot) = self.snapshot.as_mut() {
            snapshot
                .positions
                .retain(|one| !closing.iter().any(|(ticket, _)| *ticket == one.ticket));
            snapshot
                .orders
                .retain(|one| !closing.iter().any(|(ticket, _)| *ticket == one.ticket));
        }
    }

    /// All of a position, or `quantity` lots of it.
    pub fn close(
        &mut self,
        cx: &mut Cx,
        ticket: i64,
        quantity: Option<f64>,
        bearer: Option<String>,
    ) {
        if self.replay_command(Command::Close(ticket, quantity)) {
            return;
        }
        let Some(account) = self.account() else {
            return;
        };
        let id = self.request_id();
        let body = trading::close(&account, ticket, quantity, &id);
        if quantity.is_none() {
            self.closing.push((ticket, Cx::time_now()));
            self.hide_closing();
            self.dirty = true;
        }
        self.send(cx, body, bearer);
    }

    pub fn cancel(&mut self, cx: &mut Cx, ticket: i64, bearer: Option<String>) {
        if self.replay_command(Command::Cancel(ticket)) {
            return;
        }
        let Some(account) = self.account() else {
            return;
        };
        let id = self.request_id();
        let body = trading::cancel(&account, ticket, &id);
        self.closing.push((ticket, Cx::time_now()));
        self.hide_closing();
        self.dirty = true;
        self.send(cx, body, bearer);
    }

    /// New brackets of a position, or a new entry and brackets of a pending order.
    pub fn modify(
        &mut self,
        cx: &mut Cx,
        ticket: i64,
        order: bool,
        prices: [Option<f64>; 3],
        bearer: Option<String>,
    ) {
        if self.replay_command(Command::Modify(ticket, order, prices)) {
            return;
        }
        let Some(account) = self.account() else {
            return;
        };
        let id = self.request_id();
        let [price, stop, target] = prices;
        let body = match order {
            true => trading::modify_order(&account, ticket, price, stop, target, &id),
            false => trading::modify_position(&account, ticket, stop, target, &id),
        };
        let edit = Edit::Brackets {
            order,
            price,
            stop,
            target,
        };
        self.remember(ticket, edit);
        self.send(cx, body, bearer);
    }

    pub fn set_be_trigger(
        &mut self,
        cx: &mut Cx,
        ticket: i64,
        trigger: Option<f64>,
        bearer: Option<String>,
    ) {
        if self.replay_command(Command::SetBeTrigger(ticket, trigger)) {
            return;
        }
        let Some(account) = self.account() else {
            return;
        };
        let id = self.request_id();
        let body = trading::set_be_trigger(&account, ticket, trigger, &id);
        self.remember(ticket, Edit::BreakEven(trigger));
        self.send(cx, body, bearer);
    }

    pub fn set_partial_targets(
        &mut self,
        cx: &mut Cx,
        ticket: i64,
        targets: Vec<trading::PartialTarget>,
        bearer: Option<String>,
    ) {
        if self.replay_command(Command::SetPartialTargets(ticket, targets.clone())) {
            return;
        }
        let Some(account) = self.account() else {
            return;
        };
        let id = self.request_id();
        let body = trading::set_partial_targets(&account, ticket, &targets, &id);
        self.remember(ticket, Edit::Targets(targets));
        self.send(cx, body, bearer);
    }

    /// Paper or live: Core refuses live without the grant.
    pub fn set_mode(&mut self, cx: &mut Cx, live: bool, bearer: Option<String>) {
        if self.replay.is_some() || self.device_active() {
            return;
        }
        let mode = if live { "live" } else { "paper" };
        let body = serde_json::to_vec(&json!({ "mode": mode })).unwrap_or_default();
        let call = self
            .core
            .send(cx, HttpMethod::PUT, "/api/trading/session", body, bearer);
        self.changing = Some(call);
    }

    pub fn reset_paper(&mut self, cx: &mut Cx, bearer: Option<String>) {
        if self.replay_command(Command::Reset) {
            return;
        }
        let body = serde_json::to_vec(&json!({})).unwrap_or_default();
        let path = "/api/trading/paper/reset";
        self.changing = Some(self.core.send(cx, HttpMethod::POST, path, body, bearer));
    }

    pub fn add_journal(&mut self, cx: &mut Cx, deal: &Deal, bearer: Option<String>) {
        if self.local() {
            return;
        }
        let Some(account) = self.account() else {
            return;
        };
        let login = account.login.to_string();
        let body = journal_of(&login, deal);
        let body = serde_json::to_vec(&body).unwrap_or_default();
        let path = "/api/trading/journal";
        self.changing = Some(
            self.core
                .send(cx, HttpMethod::POST, path, body, bearer.clone()),
        );
        // Also eagerly refresh the journal list once the server answers.
        let list_path = format!("/api/trading/journal?accountId={login}&limit=100");
        self.asking_journal = Some(self.core.get(cx, &list_path, bearer));
    }

    pub fn delete_journal(&mut self, cx: &mut Cx, id: &str, bearer: Option<String>) {
        if self.local() {
            return;
        }
        let path = format!("/api/trading/journal/{id}");
        let call = self
            .core
            .send(cx, HttpMethod::DELETE, &path, Vec::new(), bearer);
        self.changing = Some(call);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_journal(
        &mut self,
        cx: &mut Cx,
        id: &str,
        notes: &str,
        emotion: &str,
        rating: Option<i64>,
        tags: &[String],
        bearer: Option<String>,
    ) {
        if self.local() {
            return;
        }
        let body = zt_application::panels::journal_update(notes, emotion, rating, tags);
        let body = serde_json::to_vec(&body).unwrap_or_default();
        let path = format!("/api/trading/journal/{id}");
        let call = self.core.send(cx, HttpMethod::PATCH, &path, body, bearer);
        self.changing = Some(call);
        self.wants_renewal = true;
    }

    pub(super) fn send(&mut self, cx: &mut Cx, body: Value, bearer: Option<String>) {
        // One answer at a time keeps the order of changes; the next waits, it is not lost.
        if self.sending.is_some() && self.replay.is_none() {
            self.queue.push_back(body);
            return;
        }
        if let Some((path, body)) = self.route(body) {
            self.send_to(cx, &path, body, bearer);
        }
    }

    /// Where an order goes, with the symbol of the account that trades it; `None` (with a
    /// note) when that symbol is not matched yet.
    fn route(&mut self, mut body: Value) -> Option<(String, Value)> {
        if let Some(inst) = self.target_instance.clone() {
            let mut unresolved = false;
            if let Some(obj) = body.as_object_mut() {
                if let Some(sym) = obj
                    .get("symbol")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                {
                    if let Some(mapped) = self
                        .symbol_route
                        .as_ref()
                        .filter(|r| {
                            r.instance_id == inst
                                && r.data_symbol == sym
                                && !r.trade_symbol.is_empty()
                        })
                        .map(|r| r.trade_symbol.clone())
                    {
                        if inst.starts_with("conn:") {
                            obj.insert("symbol".into(), Value::String(mapped.clone()));
                        }
                        obj.insert("tradeSymbol".into(), Value::String(mapped));
                    } else {
                        unresolved = true;
                    }
                }
            }
            if unresolved {
                self.note = Some(Note::Refused(
                    "Match trade symbol before placing orders.".into(),
                ));
                return None;
            }
            let path = if let Some(cid) = inst.strip_prefix("conn:") {
                format!("/api/connector/{cid}/mt5/trade")
            } else {
                format!("/api/trading/instances/{inst}/trade")
            };
            return Some((path, body));
        }
        Some(("/api/trading/trade".into(), body))
    }

    fn send_to(&mut self, cx: &mut Cx, path: &str, body: Value, bearer: Option<String>) {
        if self.local() {
            return;
        }
        if self.sending.is_some() {
            return;
        }
        let body = serde_json::to_vec(&body).unwrap_or_default();
        let call = self.core.send(cx, HttpMethod::POST, path, body, bearer);
        self.sending = Some(call);
        self.note = Some(Note::Sending);
    }
}
