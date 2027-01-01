//! Event polling and HTTP response handling for TradingController.
use super::*;

impl TradingController {
    /// Returns whether there is something new to show.
    pub fn handle_event(&mut self, cx: &mut Cx, event: &Event, bearer: Option<String>) -> bool {
        if !self.kept.store.is_loaded() && !self.kept.store.is_loading() {
            self.kept.store.load(cx);
        }
        if let Some(bytes) = self.kept.store.poll(cx, event) {
            self.kept.id = String::from_utf8(bytes).ok().filter(|id| !id.is_empty());
        }
        let changed = self.handle_answers(cx, event, bearer.clone());
        self.restore_target(cx, bearer);
        // Every refusal the ticket shows is also a notification: the ticket may be closed.
        let note = self.note.clone();
        if note != self.told {
            if let Some(problem @ (Note::Refused(_) | Note::Wrong(_))) = &note {
                self.events.push(TradeEvent::Problem(problem.clone()));
            }
            self.told = note;
        }
        changed
    }

    /// Trades on the account picked before the reload once the user's accounts are known.
    fn restore_target(&mut self, cx: &mut Cx, bearer: Option<String>) {
        if self.kept.settled || !self.kept.store.is_loaded() {
            return;
        }
        let Some(id) = self.kept.id.clone() else {
            self.kept.settled = true;
            return;
        };
        if self.target_instance.is_some() {
            self.kept.settled = true;
            return;
        }
        if self
            .all_trade_accounts()
            .iter()
            .any(|one| one.instance_id == id)
        {
            self.kept.settled = true;
            self.select_target_instance(cx, Some(id), bearer);
        }
    }

    /// The account's state as read (or pushed by the connector).
    fn take_state(&mut self, body: &[u8]) {
        self.wants_renewal = false;
        self.paper_fallback_tried = false;
        self.snapshot = read_snapshot(body);
        // Closed ones the snapshot no longer has are done; the others stay hidden.
        let present: Vec<i64> = self
            .snapshot
            .iter()
            .flat_map(|one| &one.positions)
            .map(|one| one.ticket)
            .collect();
        let pending: Vec<i64> = self
            .side_calls
            .iter()
            .map(|(_, ticket)| *ticket)
            .chain(self.side_queue.iter().map(|(_, ticket, _)| *ticket))
            .collect();
        let orders: Vec<i64> = self
            .snapshot
            .iter()
            .flat_map(|one| &one.orders)
            .map(|one| one.ticket)
            .collect();
        self.closing.retain(|(ticket, _)| {
            present.contains(ticket) || orders.contains(ticket) || pending.contains(ticket)
        });
        self.hide_closing();
        self.keep_edits();
        self.marks = self
            .snapshot
            .iter()
            .flat_map(|one| &one.positions)
            .filter(|one| one.current > 0.0)
            .map(|one| (one.symbol.clone(), one.current))
            .collect();
    }

    /// Prices Binance pushed for the rows a list shows. The panel hears of them a few times a
    /// second at most: a busy symbol changes far more often than anyone reads.
    fn take_pushed_prices(&mut self, cx: &mut Cx, event: &Event) -> bool {
        if self.replay.is_some() {
            self.watch_stream.stop(cx);
            return false;
        }
        for (symbol, bid, ask) in self.watch_stream.poll(cx, event) {
            self.device_quote(&symbol, bid, ask);
            self.ticks.insert(symbol, Tick { bid, ask });
            self.watch_unsaid = true;
        }
        let now = Cx::monotonic_now();
        if self.watch_unsaid && now - self.watch_said_at >= WATCH_SAY_SECONDS {
            self.watch_unsaid = false;
            self.watch_said_at = now;
            return true;
        }
        false
    }

    fn handle_answers(&mut self, cx: &mut Cx, event: &Event, bearer: Option<String>) -> bool {
        let mut heard = false;
        for push in self.live.poll(cx, event) {
            match push {
                Push::State(body) if !self.switching => {
                    self.take_state(&body);
                    heard = true;
                }
                // Read as before until it is back.
                Push::Offline => self.look(cx, bearer.clone(), false),
                Push::Tick { symbol, data } => {
                    let id = direct_feed::connector_id(self.live.connector(), &symbol);
                    if let Some(tick) = read_tick(&data) {
                        self.device_quote(&id, tick.bid, tick.ask);
                        self.ticks.insert(id, tick);
                        heard = true;
                    }
                }
                _ => {}
            }
        }
        if self.timer.is_event(event).is_some() && self.active {
            self.beat += 1;
            if self.beat.is_multiple_of(2) {
                self.look(cx, bearer.clone(), false);
            }
            self.feed(cx, bearer.clone());
        }
        let mut changed = heard;
        changed |= self.take_pushed_prices(cx, event);
        for (call, answer) in self.feeds.poll(event) {
            changed = true;
            self.handle_feed_answer(call, answer);
        }
        for (call, answer) in self.core.poll(event) {
            changed = true;
            if Some(call) == self.asking {
                self.handle_state_answer(cx, answer, bearer.clone());
            } else if Some(call) == self.asking_history {
                self.asking_history = None;
                if let Some(answer) = answer.ok().filter(|one| one.status == 200) {
                    self.history = read_history(&answer.body);
                }
            } else if Some(call) == self.asking_journal {
                self.asking_journal = None;
                if let Some(answer) = answer.ok().filter(|one| one.status == 200) {
                    self.journal = read_journal(&answer.body);
                }
            } else if Some(call) == self.asking_summary {
                self.asking_summary = None;
                if let Some(answer) = answer.ok().filter(|one| one.status == 200) {
                    self.trade_accounts = read_trade_accounts(&answer.body);
                    if self.target_instance.as_ref().is_some_and(|id| {
                        !self
                            .all_trade_accounts()
                            .iter()
                            .any(|a| &a.instance_id == id)
                    }) {
                        self.target_instance = None;
                        self.symbol_route = None;
                    }
                }
            } else if self
                .asking_conn_symbols
                .as_ref()
                .is_some_and(|(id, _)| *id == call)
            {
                let (_, inst) = self.asking_conn_symbols.take().unwrap();
                if let Some(answer) = answer.ok().filter(|one| one.status == 200) {
                    let syms = read_connector_symbols(&answer.body);
                    self.connector_symbols.insert(inst.clone(), syms);
                    let active_sym = self.wants.active_symbol.clone();
                    if !active_sym.is_empty()
                        && self.target_instance.as_deref() == Some(inst.as_str())
                    {
                        self.resolve_connector_symbol(&inst, &active_sym);
                    }
                }
            } else if self
                .asking_resolve
                .as_ref()
                .is_some_and(|(id, _, _)| *id == call)
            {
                let (_, inst, sym) = self.asking_resolve.take().unwrap();
                self.handle_resolve_answer(inst, sym, answer);
            } else if self
                .asking_suggest
                .as_ref()
                .is_some_and(|(id, _, _)| *id == call)
            {
                let (_, inst, sym) = self.asking_suggest.take().unwrap();
                if let Some(answer) = answer.ok().filter(|one| one.status == 200) {
                    let candidates = read_candidates(&answer.body);
                    let route = self.symbol_route.get_or_insert_with(|| SymbolRoute {
                        instance_id: inst,
                        data_symbol: sym,
                        ..Default::default()
                    });
                    route.candidates = candidates;
                }
            } else if Some(call) == self.changing {
                self.handle_changing_answer(cx, answer, bearer.clone());
            } else if let Some(at) = self.side_calls.iter().position(|(one, _)| *one == call) {
                let (_, ticket) = self.side_calls.remove(at);
                self.handle_side_call_answer(cx, ticket, answer, bearer.clone());
            } else if Some(call) == self.sending {
                self.handle_sending_answer(cx, answer, bearer.clone());
            }
        }
        changed
    }

    /// Processes a completed depth, news, or quote-tick feed HTTP response.
    fn handle_feed_answer(&mut self, call: CallId, answer: Result<Answer, HttpFailure>) {
        let status = answer.as_ref().ok().map(|one| one.status);
        let body = answer
            .ok()
            .filter(|one| one.status == 200)
            .map(|one| one.body);
        if Some(call) == self.asking_depth {
            self.asking_depth = None;
            let direct = self.depth_direct;
            self.depth_direct = false;
            self.depth = body
                .map(|one| {
                    if direct {
                        direct_feed::read_binance_depth(&one)
                    } else {
                        read_depth(&one)
                    }
                })
                .unwrap_or_default();
        } else if Some(call) == self.asking_news {
            self.asking_news = None;
            let news = body.map(|one| read_news(&one)).unwrap_or_default();
            if !news.is_empty() {
                self.news = news;
            } else if self.news_direct {
                // The device's own ask failed: the host's copy, right away.
                self.news_from_host = true;
            } else if self.news.is_empty() {
                // Nothing to show yet: ask again soon rather than after the usual wait.
                self.news_at = Cx::time_now() - NEWS_EVERY + NEWS_RETRY;
            }
        } else if let Some(at) = self.asking_ticks.iter().position(|one| one.0 == call) {
            let (_, symbol) = self.asking_ticks.remove(at);
            if status == Some(404) && direct_feed::book_ticker_url(&symbol).is_none() {
                self.no_host_ticks = true;
            }
            let tick = body.and_then(|one| {
                read_tick(&one)
                    .or_else(|| direct_feed::book_ticker(&one).map(|(bid, ask)| Tick { bid, ask }))
            });
            if let Some(tick) = tick {
                self.device_quote(&symbol, tick.bid, tick.ask);
                self.ticks.insert(symbol, tick);
            }
        }
    }

    /// Processes the response to the active trading-state snapshot request (`self.asking`).
    fn handle_state_answer(
        &mut self,
        cx: &mut Cx,
        answer: Result<Answer, HttpFailure>,
        bearer: Option<String>,
    ) {
        self.asking = None;
        if self.switching {
            match &answer {
                Ok(one) if one.status == 200 => {
                    self.switching = false;
                    self.events.push(TradeEvent::Switched);
                }
                Ok(one) if one.status == 401 && bearer.is_some() => {}
                Ok(one) => {
                    self.switching = false;
                    let why = refusal_text(one.status, &one.body)
                        .err()
                        .unwrap_or_else(|| format!("HTTP {}", one.status));
                    self.events.push(TradeEvent::SwitchFailed(why));
                }
                Err(failure) => {
                    self.switching = false;
                    self.events
                        .push(TradeEvent::SwitchFailed(format!("{failure:?}")));
                }
            }
        }
        match answer {
            Ok(one) if one.status == 200 => {
                self.wants_renewal = false;
                self.paper_fallback_tried = false;
                self.take_state(&one.body);
            }
            Ok(one) if one.status == 401 && bearer.is_some() => {
                self.wants_renewal = true;
            }
            Ok(one) if matches!(one.status, 403 | 409 | 503) => {
                self.snapshot = None;
                if !self.paper_fallback_tried && self.changing.is_none() {
                    self.paper_fallback_tried = true;
                    self.set_mode(cx, false, bearer.clone());
                }
            }
            Ok(one) if one.status == 401 => {
                self.snapshot = None;
            }
            _ => {}
        }
        if std::mem::take(&mut self.look_again) {
            self.look(cx, bearer, false);
        }
    }

    /// Processes the response to a connector symbol-resolution request (`self.asking_resolve`).
    fn handle_resolve_answer(
        &mut self,
        inst: String,
        sym: String,
        answer: Result<Answer, HttpFailure>,
    ) {
        match answer {
            Ok(one) if one.status == 200 => {
                let trade_sym = serde_json::from_slice::<Value>(&one.body)
                    .ok()
                    .and_then(|v| v.get("tradeSymbol")?.as_str().map(str::to_string))
                    .unwrap_or_default();
                self.symbol_route = Some(SymbolRoute {
                    instance_id: inst,
                    data_symbol: sym,
                    trade_symbol: trade_sym,
                    candidates: self
                        .symbol_route
                        .as_ref()
                        .map(|r| r.candidates.clone())
                        .unwrap_or_default(),
                    error: None,
                });
            }
            Ok(one) => {
                let msg = refusal_text(one.status, &one.body)
                    .err()
                    .unwrap_or_else(|| format!("HTTP {}", one.status));
                self.symbol_route = Some(SymbolRoute {
                    instance_id: inst,
                    data_symbol: sym,
                    trade_symbol: String::new(),
                    candidates: Vec::new(),
                    error: Some(msg),
                });
            }
            Err(_) => {}
        }
    }

    /// Processes the response to an account or mode change request (`self.changing`).
    fn handle_changing_answer(
        &mut self,
        cx: &mut Cx,
        answer: Result<Answer, HttpFailure>,
        bearer: Option<String>,
    ) {
        self.changing = None;
        if self.switching {
            if let Ok(one) = answer
                .as_ref()
                .map_err(|_| ())
                .and_then(|one| (one.status >= 300).then_some(one).ok_or(()))
            {
                self.switching = false;
                let why = refusal_text(one.status, &one.body)
                    .err()
                    .unwrap_or_else(|| format!("HTTP {}", one.status));
                self.events.push(TradeEvent::SwitchFailed(why));
            }
        }
        self.note = match answer {
            Ok(one) if one.status < 300 => None,
            Ok(one) => Some(match refusal_text(one.status, &one.body) {
                Ok(known) => Note::Wrong(known),
                Err(words) => Note::Refused(words),
            }),
            Err(failure) => Some(Note::Refused(format!("{failure:?}"))),
        };
        self.look(cx, bearer, true);
    }

    /// Processes one parallel side-call (close/cancel) response and advances the side queue.
    fn handle_side_call_answer(
        &mut self,
        cx: &mut Cx,
        ticket: i64,
        answer: Result<Answer, HttpFailure>,
        bearer: Option<String>,
    ) {
        let refused = match answer {
            Ok(one) if one.status < 300 => None,
            Ok(one) => Some(match refusal_text(one.status, &one.body) {
                Ok(known) => Note::Wrong(known),
                Err(words) => Note::Refused(words),
            }),
            Err(failure) => Some(Note::Refused(format!("{failure:?}"))),
        };
        if let Some(note) = refused {
            // It is still open: show it again and say why.
            self.closing.retain(|(one, _)| *one != ticket);
            self.note = Some(note);
        }
        self.pump_side(cx, bearer.clone());
        if self.side_calls.is_empty() && self.side_queue.is_empty() {
            if !matches!(self.note, Some(Note::Wrong(_) | Note::Refused(_))) {
                self.note = Some(Note::Sent);
            }
            self.look(cx, bearer, true);
        }
    }

    /// Processes the response to a serial order send/modify request (`self.sending`).
    fn handle_sending_answer(
        &mut self,
        cx: &mut Cx,
        answer: Result<Answer, HttpFailure>,
        bearer: Option<String>,
    ) {
        self.sending = None;
        let note = match answer {
            Ok(one) if one.status < 300 => Note::Sent,
            Ok(one) => match refusal_text(one.status, &one.body) {
                Ok(known) => Note::Wrong(known),
                Err(words) => Note::Refused(words),
            },
            Err(failure) => Note::Refused(format!("{failure:?}")),
        };
        if note != Note::Sent {
            self.queue.clear();
            // What was shown ahead did not happen: the next snapshot shows the truth.
            self.edits.clear();
            self.closing.clear();
        }
        self.note = Some(note);
        match self.queue.pop_front() {
            Some(body) => self.send(cx, body, bearer),
            None => self.look(cx, bearer, true),
        }
    }
}

fn read_trade_accounts(body: &[u8]) -> Vec<TradeAccount> {
    let Ok(val) = serde_json::from_slice::<Value>(body) else {
        return Vec::new();
    };
    val.get("tradeAccounts")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|one| {
                    let instance_id = one.get("instanceId")?.as_str()?.to_string();
                    let name = one
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or(&instance_id)
                        .to_string();
                    let server = one
                        .get("server")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let connected = one
                        .get("connected")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let algo_enabled = one
                        .get("algoTradingEnabled")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    Some(TradeAccount {
                        instance_id,
                        name,
                        server,
                        connected,
                        algo_enabled,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn read_candidates(body: &[u8]) -> Vec<String> {
    let Ok(val) = serde_json::from_slice::<Value>(body) else {
        return Vec::new();
    };
    val.get("suggestions")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(|one| one.get("candidates"))
        .and_then(Value::as_array)
        .map(|cands| {
            cands
                .iter()
                .filter_map(|c| c.get("symbol")?.as_str().map(str::to_string))
                .take(6)
                .collect()
        })
        .unwrap_or_default()
}

fn read_connector_symbols(body: &[u8]) -> Vec<String> {
    let Ok(val) = serde_json::from_slice::<Value>(body) else {
        return Vec::new();
    };
    let arr = val
        .as_array()
        .or_else(|| val.get("symbols").and_then(Value::as_array));
    let Some(arr) = arr else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|item| {
            item.as_str()
                .or_else(|| item.get("code").and_then(Value::as_str))
                .or_else(|| item.get("id").and_then(Value::as_str))
                .or_else(|| item.get("name").and_then(Value::as_str))
                .or_else(|| item.get("symbol").and_then(Value::as_str))
                .map(|s| s.rsplit(':').next().unwrap_or(s).to_string())
        })
        .collect()
}
