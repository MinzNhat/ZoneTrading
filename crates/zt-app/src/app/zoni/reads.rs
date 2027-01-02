use super::*;

impl App {
    /// What `get_state` answers: what is open, never keys, accounts or prices.
    /// What a reading tool answers, at once and without asking.
    pub(super) fn ensure_analysis_disclaimer(&mut self) {
        if !self.zoni.assistant.disclaimer_shown {
            self.zoni.assistant.disclaimer_shown = true;
            let note = text(Word::AnalysisDisclaimer, self.ai_vietnamese()).to_string();
            self.zoni.assistant.note(note, "");
        }
    }

    pub(super) fn current_target_stamp(&self, cx: &mut Cx, place: usize) -> Option<TargetStamp> {
        let open = self.workspaces.tabs().active();
        let chart = open.charts.get(place)?;
        let _ = cx;
        Some(TargetStamp {
            workspace_id: open.id,
            place,
            symbol: chart.symbol.clone(),
            timeframe: chart.timeframe,
            kind: chart.kind,
        })
    }

    pub(super) fn answer_read_call(&mut self, cx: &mut Cx, id: &str, content: String, error: bool) {
        let vietnamese = self.ai_vietnamese();
        match id
            .strip_prefix("mcp:")
            .and_then(|one| one.parse::<u64>().ok())
        {
            Some(call) => self.zoni.assistant.mcp.answer(cx, call, &content, error),
            None => self
                .zoni
                .assistant
                .resolve(cx, id, content, error, vietnamese),
        }
    }

    /// Buy/sell volume per bar from the footprints the chart already loaded; no new request.
    fn ai_get_order_flow(&mut self, cx: &mut Cx, command: &Command, count: usize) -> String {
        let place = self.command_place(cx, command);
        let Some(entry) = self.chart_entry(place) else {
            return serde_json::json!({ "error": "No chart at this index." }).to_string();
        };
        let mut bars = Vec::new();
        self.with_pane(cx, place, |cx, pane| {
            bars = pane.footprint_summary(cx, count)
        });
        let mut cumulative = 0.0;
        let rows: Vec<serde_json::Value> = bars
            .iter()
            .map(|(time, buy, sell, poc)| {
                let delta = buy - sell;
                cumulative += delta;
                serde_json::json!({
                    "time": time,
                    "buy": buy,
                    "sell": sell,
                    "delta": delta,
                    "cumulative_delta": cumulative,
                    "poc": poc,
                })
            })
            .collect();
        serde_json::json!({
            "symbol": entry.symbol,
            "timeframe": entry.timeframe.as_str(),
            "available": !rows.is_empty(),
            "bars": rows,
        })
        .to_string()
    }

    /// The week's economic calendar the app already holds, filtered; no new request.
    fn ai_get_calendar(&mut self, cx: &mut Cx, currencies: &[String], min_impact: &str) -> String {
        let wanted: Vec<String> = if currencies.is_empty() {
            let place = self.place(cx);
            self.chart_entry(place)
                .map(|entry| {
                    crate::features::news::feed::calendar_currencies_for_symbol(&entry.symbol)
                        .into_iter()
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default()
        } else {
            currencies.to_vec()
        };
        let rank = |impact: &str| match impact {
            "High" => 3,
            "Medium" => 2,
            "Low" => 1,
            _ => 0,
        };
        let floor = rank(min_impact);
        let events: Vec<serde_json::Value> = self
            .trading
            .news
            .iter()
            .filter(|one| rank(&one.impact) >= floor)
            .filter(|one| {
                wanted.is_empty() || wanted.iter().any(|c| c.eq_ignore_ascii_case(&one.country))
            })
            .take(80)
            .map(|one| {
                serde_json::json!({
                    "title": one.title,
                    "country": one.country,
                    "time": one.utc_seconds(),
                    "impact": one.impact,
                    "forecast": one.forecast,
                    "previous": one.previous,
                    "actual": one.actual,
                })
            })
            .collect();
        serde_json::json!({
            "currencies": wanted,
            "min_impact": min_impact,
            "loaded": !self.trading.news.is_empty(),
            "events": events,
        })
        .to_string()
    }

    /// Reads candles from in-memory panes, `Market::cache`, `Market::side`, or the 60s `AnalysisCandleCache`.
    fn lookup_cached_candles(
        &mut self,
        cx: &mut Cx,
        symbol: &str,
        tf: Timeframe,
        now: f64,
        data_now: Option<i64>,
    ) -> Option<Vec<Candle>> {
        let short = zt_core::market::symbols::short_name(symbol);
        // Stored candles (not a live pane) whose newest bar is too old for the market clock are
        // passed over, so the caller asks the server again instead of analysing old bars.
        let usable =
            |candles: &[Candle]| data_now.is_none_or(|clock| !candles_stale(candles, tf, clock));
        // 1. Check any open pane showing this (symbol, tf) — also match by bare symbol if connector ID rotated.
        let open = self.workspaces.tabs().active().clone();
        for (idx, chart) in open.charts.iter().enumerate() {
            let same_sym = chart.symbol == symbol
                || zt_core::market::symbols::short_name(&chart.symbol) == short;
            if same_sym && chart.timeframe == tf {
                let mut found = Vec::new();
                self.with_pane(cx, idx, |cx, pane| found = pane.visible_candles(cx));
                if !found.is_empty() {
                    return Some(found);
                }
            }
        }
        // 2. Check the 60-second page-memory analysis cache.
        if let Some(cached) = self.zoni.assistant.candle_cache.get(symbol, tf, now, None) {
            if usable(cached) {
                return Some(cached.to_vec());
            }
        }
        // 3. Check Market's existing in-memory chart cache (from read_ahead / previous chart switches).
        if let Some(cached) = self.market.cached_candles(symbol, tf).filter(|c| usable(c)) {
            let owned = cached.to_vec();
            self.zoni
                .assistant
                .candle_cache
                .put(symbol, tf, owned.clone(), now);
            return Some(owned);
        }
        // 4. Check Market's existing in-memory side candles.
        if let Some(side) = self.market.side(symbol, tf).filter(|c| usable(c)) {
            let owned = side.to_vec();
            self.zoni
                .assistant
                .candle_cache
                .put(symbol, tf, owned.clone(), now);
            return Some(owned);
        }
        None
    }

    /// The chart at `place` as the reads report it: the symbol the chart actually opened (the
    /// connector id may have been renewed since the workspace saved it), so get_state,
    /// get_chart_context and get_candles all name the same source.
    fn chart_entry(&self, place: usize) -> Option<zt_application::workspaces::Chart> {
        let mut entry = self.workspaces.tabs().active().charts.get(place).cloned()?;
        if let Some(open) = self.market.open_symbol(place).filter(|s| !s.is_empty()) {
            entry.symbol = open.to_string();
        }
        Some(entry)
    }

    pub(super) fn dispatch_read_call(&mut self, cx: &mut Cx, id: String, command: Command) {
        let now = Cx::monotonic_now();
        // A chart that is not open is an error, as for draw, not a quiet read of another one.
        let count = self.charts(cx).len();
        if let Some(asked) = command.chart().filter(|one| *one >= count) {
            let why = format!(
                "There is no chart {}: this workspace has {count} chart(s), numbered from 1.",
                asked + 1
            );
            self.answer_read_call(cx, &id, why, true);
            return;
        }
        match &command {
            Command::GetCandles {
                chart,
                timeframes,
                count,
                ..
            } => {
                self.ensure_analysis_disclaimer();
                let place = self.command_place(cx, &command);
                let _ = chart;
                let Some(entry) = self.chart_entry(place) else {
                    self.answer_read_call(cx, &id, "No active chart.".into(), true);
                    return;
                };
                let wanted: Vec<Timeframe> = if timeframes.is_empty() {
                    vec![entry.timeframe]
                } else {
                    timeframes.clone()
                };
                let data_now = market_clock();
                let mut missing = Vec::new();
                for tf in &wanted {
                    if self
                        .lookup_cached_candles(cx, &entry.symbol, *tf, now, data_now)
                        .is_none()
                    {
                        missing.push(*tf);
                        if self
                            .zoni
                            .assistant
                            .candle_cache
                            .begin_fetch(&entry.symbol, *tf)
                        {
                            self.market.fetch_analysis_candles(
                                cx,
                                &entry.symbol,
                                *tf,
                                *count,
                                true,
                            );
                        }
                    }
                }
                if !missing.is_empty() {
                    if self.zoni.assistant.pending_reads.is_empty() {
                        self.zoni.assistant.read_tick = cx.start_interval(0.25);
                    }
                    self.zoni.assistant.pending_reads.push(PendingRead {
                        failed: Vec::new(),
                        id,
                        command,
                        symbol: entry.symbol,
                        needed: missing,
                        started_at: now,
                    });
                    return;
                }
            }
            Command::ScreenshotChart { .. } => {
                if !id.starts_with("mcp:") {
                    let why = "Chart pictures go to an MCP chat only.".to_string();
                    self.answer_read_call(cx, &id, why, true);
                    return;
                }
                let place = self.command_place(cx, &command);
                let (mut plot, mut dpi) = (Rect::default(), 1.0);
                self.with_pane(cx, place, |cx, pane| {
                    plot = pane.plot_rect(cx);
                    dpi = pane.dpi(cx);
                });
                if plot.size.x < 20.0 || plot.size.y < 20.0 {
                    self.answer_read_call(cx, &id, "That chart is not on screen.".into(), true);
                    return;
                }
                // The plot with its price axis on the right and time axis below.
                let crop = Rect {
                    pos: plot.pos,
                    size: dvec2(plot.size.x + SHOT_PRICE_AXIS, plot.size.y + SHOT_TIME_AXIS),
                };
                if self.zoni.assistant.pending_reads.is_empty()
                    && self.zoni.assistant.shots.is_empty()
                {
                    self.zoni.assistant.read_tick = cx.start_interval(0.25);
                }
                // The chat and Zoni's pointers stay out of the picture.
                cx.global::<crate::features::assistant::ShotVeil>().on = true;
                cx.redraw_all();
                let capture = cx.capture_next_frame();
                self.zoni
                    .assistant
                    .shots
                    .push(crate::features::assistant::PendingShot {
                        id,
                        capture,
                        crop,
                        dpi,
                        started_at: now,
                    });
                return;
            }
            Command::GetMarketStructure {
                timeframe,
                timeframes,
                count,
                ..
            } => {
                self.ensure_analysis_disclaimer();
                let place = self.command_place(cx, &command);
                let Some(entry) = self.chart_entry(place) else {
                    self.answer_read_call(cx, &id, "No active chart.".into(), true);
                    return;
                };
                let wanted: Vec<Timeframe> = if !timeframes.is_empty() {
                    timeframes.clone()
                } else {
                    vec![timeframe.unwrap_or(entry.timeframe)]
                };
                let data_now = market_clock();
                let mut missing = Vec::new();
                for tf in &wanted {
                    if self
                        .lookup_cached_candles(cx, &entry.symbol, *tf, now, data_now)
                        .is_none()
                    {
                        missing.push(*tf);
                        if self
                            .zoni
                            .assistant
                            .candle_cache
                            .begin_fetch(&entry.symbol, *tf)
                        {
                            self.market.fetch_analysis_candles(
                                cx,
                                &entry.symbol,
                                *tf,
                                *count,
                                true,
                            );
                        }
                    }
                }
                if !missing.is_empty() {
                    if self.zoni.assistant.pending_reads.is_empty() {
                        self.zoni.assistant.read_tick = cx.start_interval(0.25);
                    }
                    self.zoni.assistant.pending_reads.push(PendingRead {
                        failed: Vec::new(),
                        id,
                        command,
                        symbol: entry.symbol,
                        needed: missing,
                        started_at: now,
                    });
                    return;
                }
            }
            Command::GetChartContext { .. } => {
                self.ensure_analysis_disclaimer();
                // Position plans are judged on one-minute candles, whatever the chart shows:
                // fetch them first when the chart has plans and they are not at hand.
                let place = self.command_place(cx, &command);
                if let Some(entry) = self.chart_entry(place) {
                    // The earliest plan start: cached one-minute candles must reach back to it.
                    let mut earliest = None::<i64>;
                    self.with_pane(cx, place, |cx, pane| {
                        earliest = pane
                            .board_drawings(cx)
                            .iter()
                            .filter(|one| is_position_plan(one))
                            .filter_map(|one| one.number("time").map(|at| at as i64))
                            .min();
                    });
                    let fine = status_timeframe();
                    let coarse = entry.timeframe.seconds() > fine.seconds();
                    let data_now = market_clock();
                    // A few cached bars (an earlier get_candles with a small count) are not
                    // enough: fetch again unless they reach the earliest plan or are all we get.
                    let short = |bars: &[Candle]| {
                        bars.len() < STATUS_CANDLES
                            && earliest.is_some_and(|start| {
                                bars.first().is_none_or(|bar| bar.time.value() > start)
                            })
                    };
                    let cached = self.lookup_cached_candles(cx, &entry.symbol, fine, now, data_now);
                    let missing = cached.as_deref().is_none_or(short);
                    let asked = self
                        .zoni
                        .assistant
                        .pending_reads
                        .iter()
                        .any(|one| one.id == id);
                    if earliest.is_some() && coarse && missing && !asked {
                        if self
                            .zoni
                            .assistant
                            .candle_cache
                            .begin_fetch(&entry.symbol, fine)
                        {
                            self.market.fetch_analysis_candles(
                                cx,
                                &entry.symbol,
                                fine,
                                STATUS_CANDLES,
                                true,
                            );
                        }
                        if self.zoni.assistant.pending_reads.is_empty() {
                            self.zoni.assistant.read_tick = cx.start_interval(0.25);
                        }
                        self.zoni.assistant.pending_reads.push(PendingRead {
                            failed: Vec::new(),
                            id,
                            command,
                            symbol: entry.symbol,
                            needed: vec![fine],
                            started_at: now,
                        });
                        return;
                    }
                }
            }
            _ => {}
        }
        let state = self.ai_read(cx, &command);
        self.answer_read_call(cx, &id, state, false);
    }

    /// Finishes `screenshot_chart` calls whose frame has been captured.
    fn poll_shots(&mut self, cx: &mut Cx) {
        let now = Cx::monotonic_now();
        let before = self.zoni.assistant.shots.len();
        for shot in std::mem::take(&mut self.zoni.assistant.shots) {
            let outcome = match shot.capture.take() {
                Some(result) => result.and_then(|png| crop_png(&png, shot.crop, shot.dpi)),
                None if now - shot.started_at > SHOT_WAIT_SECS => {
                    cx.cancel_frame_capture(shot.capture.request_id());
                    Err("This app cannot take a picture of its window here.".into())
                }
                None => {
                    self.zoni.assistant.shots.push(shot);
                    continue;
                }
            };
            let Some(call) = shot
                .id
                .strip_prefix("mcp:")
                .and_then(|one| one.parse::<u64>().ok())
            else {
                continue;
            };
            match outcome {
                Ok(png) => {
                    let images = [("image/png".to_string(), zt_assistant::base64(&png))];
                    let text = "A picture of the chart as it is on screen now.";
                    self.zoni
                        .assistant
                        .mcp
                        .answer_with_images(cx, call, text, &images);
                }
                Err(why) => self.zoni.assistant.mcp.answer(cx, call, &why, true),
            }
        }
        if before > 0 && self.zoni.assistant.shots.is_empty() {
            cx.global::<crate::features::assistant::ShotVeil>().on = false;
            cx.redraw_all();
        }
    }

    pub(super) fn poll_pending_reads(&mut self, cx: &mut Cx) {
        if !self.zoni.assistant.shots.is_empty() {
            self.poll_shots(cx);
        }
        if self.zoni.assistant.pending_reads.is_empty() && !self.zoni.assistant.shots.is_empty() {
            return;
        }
        if self.zoni.assistant.pending_reads.is_empty() {
            cx.stop_timer(self.zoni.assistant.read_tick);
            return;
        }
        let now = Cx::monotonic_now();
        let mut ready = Vec::new();
        let mut still = Vec::new();
        for mut pending in std::mem::take(&mut self.zoni.assistant.pending_reads) {
            let mut failed = Vec::new();
            let settled = now - pending.started_at > READ_SETTLE_SECS;
            pending.needed.retain(|tf| {
                // Wait for the answer that was asked for, not the old candles still stored.
                if self.market.side_loading(&pending.symbol, *tf) {
                    return true;
                }
                if let Some(side) = self.market.side(&pending.symbol, *tf) {
                    self.zoni
                        .assistant
                        .candle_cache
                        .put(&pending.symbol, *tf, side.to_vec(), now);
                    false
                } else if settled {
                    // Asked, answered, and still nothing: this source has no such candles.
                    failed.push(*tf);
                    false
                } else {
                    true
                }
            });
            pending.failed.extend(failed);
            let expired = now - pending.started_at >= 30.0;
            if pending.needed.is_empty() || expired {
                if expired {
                    for tf in &pending.needed {
                        self.zoni
                            .assistant
                            .candle_cache
                            .cancel_fetch(&pending.symbol, *tf);
                    }
                }
                ready.push(pending);
            } else {
                still.push(pending);
            }
        }
        self.zoni.assistant.pending_reads = still;
        for pending in ready {
            let answer = self.ai_read(cx, &pending.command);
            if pending.needed.is_empty() && pending.failed.is_empty() {
                self.answer_read_call(cx, &pending.id, answer, false);
            } else {
                // Always return pure JSON with structured `errors` so MCP callers never fail JSON.parse.
                let errs: Vec<serde_json::Value> = pending
                    .needed
                    .iter()
                    .map(|tf| {
                        serde_json::json!({
                            "timeframe": tf.as_str(),
                            "error": format!("Timed out loading candles for {} of {} after 30s", tf.as_str(), pending.symbol),
                        })
                    })
                    .chain(pending.failed.iter().map(|tf| {
                        serde_json::json!({
                            "timeframe": tf.as_str(),
                            "error": format!("{} has no {} candles from its source", pending.symbol, tf.as_str()),
                        })
                    }))
                    .collect();
                let mut payload = serde_json::from_str::<serde_json::Value>(&answer)
                    .unwrap_or_else(|_| serde_json::json!({ "raw": answer }));
                let all_empty = payload
                    .get("frames")
                    .and_then(serde_json::Value::as_array)
                    .is_some_and(|frames| {
                        frames.iter().all(|f| {
                            f.get("rows")
                                .and_then(serde_json::Value::as_array)
                                .is_some_and(Vec::is_empty)
                                && f.get("bars_used")
                                    .and_then(serde_json::Value::as_u64)
                                    .unwrap_or(0)
                                    == 0
                        })
                    });
                if let Some(obj) = payload.as_object_mut() {
                    obj.insert("errors".into(), serde_json::Value::Array(errs));
                }
                self.answer_read_call(cx, &pending.id, payload.to_string(), all_empty);
            }
        }
    }

    fn ai_read(&mut self, cx: &mut Cx, command: &Command) -> String {
        match command {
            Command::GetChartSettings { chart } => {
                let count = self.workspaces.tabs().active().charts.len();
                match chart {
                    Some(chart) if *chart >= count => {
                        format!("There is no chart {}: the layout has {count}.", chart + 1)
                    }
                    Some(chart) => {
                        // Read without moving the active chart.
                        let active = self.place(cx);
                        self.activate(cx, *chart);
                        let read = self.ai_chart_settings(cx).to_string();
                        self.activate(cx, active);
                        read
                    }
                    None => self.ai_chart_settings(cx).to_string(),
                }
            }
            Command::PineReference { search } => {
                crate::features::pine_editor::docs::reference_text(search.as_deref(), 60_000)
            }
            Command::DrawingTools => zt_assistant::analysis_tools::catalogue().to_string(),
            Command::GetCandles {
                timeframes,
                count,
                before,
                ..
            } => self.ai_get_candles(cx, command, timeframes, *count, *before),
            Command::GetChartContext {
                include_structure, ..
            } => self.ai_get_chart_context(cx, command, *include_structure),
            Command::GetMarketStructure { .. } => self.ai_get_market_structure(cx, command),
            Command::GetCalendar {
                currencies,
                min_impact,
            } => self.ai_get_calendar(cx, currencies, min_impact),
            Command::GetOrderFlow { count, .. } => self.ai_get_order_flow(cx, command, *count),
            _ => self.ai_state(cx).to_string(),
        }
    }

    fn ai_get_candles(
        &mut self,
        cx: &mut Cx,
        command: &Command,
        timeframes: &[Timeframe],
        count: usize,
        before: Option<i64>,
    ) -> String {
        let place = self.command_place(cx, command);
        let Some(entry) = self.chart_entry(place) else {
            return serde_json::json!({ "error": "No chart at this index." }).to_string();
        };
        let mut replay_now = None;
        self.with_pane(cx, place, |cx, pane| replay_now = pane.replay_cursor(cx));
        let chart_tf_secs = entry.timeframe.seconds();
        let wanted: Vec<Timeframe> = if timeframes.is_empty() {
            vec![entry.timeframe]
        } else {
            timeframes.to_vec()
        };
        let now = Cx::monotonic_now();
        let source = self
            .market
            .details_of(&entry.symbol)
            .map(|d| d.source.clone())
            .unwrap_or_else(|| "mt5".into());
        let tick_size = self
            .market
            .details_of(&entry.symbol)
            .and_then(|d| d.tick_size)
            .filter(|t| *t > 0.0)
            .unwrap_or(0.01);
        let data_now = market_clock();
        let mut frames = Vec::with_capacity(wanted.len());
        for tf in wanted {
            let raw = self
                .lookup_cached_candles(cx, &entry.symbol, tf, now, None)
                .unwrap_or_default();
            let mut filtered = filter_replay_candles(&raw, tf.seconds(), chart_tf_secs, replay_now);
            if let Some(upper) = before {
                filtered.retain(|c| c.time.value() <= upper);
            }
            // Closed only when the market clock has passed the end of the newest bar: a 5m bar
            // that stopped updating mid-way is still open, whatever chart it came from.
            let newest = filtered.last().map(|c| c.time.value());
            let last_closed = replay_now.is_some()
                || match (newest, data_now) {
                    (Some(open), Some(clock)) => open + tf.seconds() <= clock,
                    _ => false,
                };
            let stale = replay_now.is_none()
                && data_now.is_some_and(|clock| candles_stale(&filtered, tf, clock));
            frames.push(CandleFrameInput {
                stale,
                as_of: data_now,
                timeframe: tf.as_str().to_string(),
                symbol: entry.symbol.clone(),
                source: source.clone(),
                timezone: self.prefs.zone.clone(),
                tick_size,
                last_closed,
                candles: filtered,
            });
        }
        encode_candles_bundle(&frames, count, CANDLES_BUDGET_BYTES).to_string()
    }

    fn ai_get_market_structure(&mut self, cx: &mut Cx, command: &Command) -> String {
        let Command::GetMarketStructure {
            timeframe,
            timeframes,
            count,
            pivot_left,
            pivot_right,
            ..
        } = command
        else {
            return serde_json::json!({ "error": "Invalid command." }).to_string();
        };
        let (timeframe, count, pivot_left, pivot_right) =
            (*timeframe, *count, *pivot_left, *pivot_right);
        let place = self.command_place(cx, command);
        let Some(entry) = self.chart_entry(place) else {
            return serde_json::json!({ "error": "No chart at this index." }).to_string();
        };
        let mut replay_now = None;
        self.with_pane(cx, place, |cx, pane| replay_now = pane.replay_cursor(cx));
        let now = Cx::monotonic_now();
        let tick = self
            .market
            .details_of(&entry.symbol)
            .and_then(|d| d.tick_size)
            .filter(|t| *t > 0.0)
            .unwrap_or(0.01);
        let source = self
            .market
            .details_of(&entry.symbol)
            .map(|d| d.source.clone())
            .unwrap_or_else(|| "mt5".into());
        let bare = zt_core::market::symbols::short_name(&entry.symbol).to_string();
        let mut compute_one = |this: &mut Self, tf: Timeframe| -> serde_json::Value {
            let raw = this
                .lookup_cached_candles(cx, &entry.symbol, tf, now, None)
                .unwrap_or_default();
            let mut bars =
                filter_replay_candles(&raw, tf.seconds(), entry.timeframe.seconds(), replay_now);
            // Structure uses closed candles only. The bar still forming (by the clock, on any
            // timeframe) is kept apart: it counts for how far gaps and blocks were filled.
            let mut live = None;
            if replay_now.is_none() && bars.len() > 1 {
                let forming = match (bars.last(), market_clock()) {
                    (Some(last), Some(clock)) => last.time.value() + tf.seconds() > clock,
                    _ => tf == entry.timeframe,
                };
                if forming {
                    live = bars.pop();
                }
            }
            if bars.len() > count {
                bars = bars[bars.len() - count..].to_vec();
            }
            let ms = market_structure_with_live(&bars, live.as_ref(), pivot_left, pivot_right);
            serde_json::json!({
                "timeframe": tf.as_str(),
                "bars_used": bars.len(),
                "structure": ms.to_json(tick),
            })
        };
        if !timeframes.is_empty() {
            let frames: Vec<serde_json::Value> =
                timeframes.iter().map(|tf| compute_one(self, *tf)).collect();
            return serde_json::json!({
                "symbol": entry.symbol,
                "bare_symbol": bare,
                "source": source,
                "frames": frames,
            })
            .to_string();
        }
        let tf = timeframe.unwrap_or(entry.timeframe);
        let mut one = compute_one(self, tf);
        if let Some(obj) = one.as_object_mut() {
            obj.insert("symbol".into(), entry.symbol.into());
            obj.insert("bare_symbol".into(), bare.into());
            obj.insert("source".into(), source.into());
        }
        one.to_string()
    }

    fn ai_get_chart_context(
        &mut self,
        cx: &mut Cx,
        command: &Command,
        include_structure: bool,
    ) -> String {
        let place = self.command_place(cx, command);
        let Some(entry) = self.chart_entry(place) else {
            return serde_json::json!({ "error": "No chart at this index." }).to_string();
        };
        let mut visible = None;
        let mut tails = Vec::new();
        let mut drawings_raw = Vec::new();
        let mut candles = Vec::new();
        let mut replay_now = None;
        self.with_pane(cx, place, |cx, pane| {
            visible = pane.visible_bounds(cx);
            tails = pane.indicator_tails(cx);
            drawings_raw = pane.board_drawings(cx);
            candles = pane.visible_candles(cx);
            replay_now = pane.replay_cursor(cx);
        });
        let current_price = candles.last().map(|c| c.close);
        // Plans are judged on one-minute candles when the chart shows a longer timeframe, cut
        // at the replay's moment like the chart's own.
        let fine_tf = status_timeframe();
        let fine = (entry.timeframe.seconds() > fine_tf.seconds())
            .then(|| {
                self.lookup_cached_candles(
                    cx,
                    &entry.symbol,
                    fine_tf,
                    Cx::monotonic_now(),
                    market_clock(),
                )
            })
            .flatten()
            .map(|bars| {
                bars.into_iter()
                    .filter(|bar| replay_now.is_none_or(|at| bar.time.value() <= at))
                    .collect::<Vec<_>>()
            })
            .filter(|bars| !bars.is_empty());
        let drawings: Vec<serde_json::Value> = drawings_raw
            .iter()
            .map(|d| {
                serde_json::json!({
                    "id": d.id(),
                    "type": d.word("type").unwrap_or_default(),
                    "price": d.number("price"),
                    "price2": d.number("price2"),
                    "time": d.number("time"),
                    "time2": d.number("time2"),
                    "time3": d.number("time3"),
                    "price3": d.number("price3"),
                    "points": d.value().get("pathPoints").cloned(),
                    "tool": zt_core::drawings::Tool::made(d).map(|one| one.id),
                    "stopPrice": d.number("stopPrice"),
                    "targetPrice": d.number("targetPrice"),
                    "text": d.word("text"),
                    "color": d.word("color"),
                    "fillColor": d.word("fillColor"),
                    "fillOpacity": d.number("fillOpacity"),
                    "lineStyle": d.word("lineStyle"),
                    "width": d.number("width"),
                    "fontSize": d.number("fontSize"),
                    "extendLeft": d.flag("extendLeft", false),
                    "extendRight": d.flag("extendRight", false),
                    "extendFromCurrent": d.flag("extendFromCurrent", false),
                    "extendBars": d.number("extendBars"),
                    "fibLevels": d
                        .word("type")
                        .is_some_and(|kind| kind.starts_with("fib"))
                        .then(|| d.levels()),
                    "locked": d.is_locked(),
                    "author": if is_zoni_drawing(d) { "zoni" } else { "user" },
                    "position_status": position_status(d, fine.as_deref(), &candles),
                    "group": zt_assistant::analysis::zoni_group(d),
                    "alert": d.flag("alertEnabled", false),
                    "alertMessage": d.word("alertMessage"),
                })
            })
            .collect();
        let tick = self
            .market
            .details_of(&entry.symbol)
            .and_then(|d| d.tick_size)
            .filter(|t| *t > 0.0)
            .unwrap_or(0.01);
        let source = self
            .market
            .details_of(&entry.symbol)
            .map(|d| d.source.clone())
            .unwrap_or_else(|| "mt5".into());
        let bare_symbol = zt_core::market::symbols::short_name(&entry.symbol);
        let look = Look::new(self.settings.settings(), &entry.symbol, entry.timeframe);
        let theme_palette = self.theme.palette();
        let hex_of = |c: Option<u32>, fallback: [f32; 4]| -> String {
            match c {
                Some(v) => format!("#{:06x}", v & 0xff_ffff),
                None => format!(
                    "#{:02x}{:02x}{:02x}",
                    (fallback[0] * 255.0).round() as u8,
                    (fallback[1] * 255.0).round() as u8,
                    (fallback[2] * 255.0).round() as u8,
                ),
            }
        };
        let candle_up_color = hex_of(look.body[0], theme_palette.up);
        let candle_down_color = hex_of(look.body[1], theme_palette.down);
        let mut ctx = serde_json::json!({
            "chart": place + 1,
            "symbol": entry.symbol,
            "bare_symbol": bare_symbol,
            "source": source,
            "timeframe": entry.timeframe.as_str(),
            "timezone": self.prefs.zone,
            "theme": if self.theme == Theme::Light { "light" } else { "dark" },
            "candle_up_color": candle_up_color,
            "candle_down_color": candle_down_color,
            "replay": replay_now.is_some(),
            "current_price": current_price,
            "visible_range": visible.map(|(t0, t1, lo, hi)| serde_json::json!({
                "from_time": t0, "to_time": t1, "low": lo, "high": hi
            })),
            "indicators": tails,
            "drawings": drawings,
        });
        if include_structure {
            let mut closed = candles;
            if replay_now.is_none() && closed.len() > 1 {
                closed.pop();
            }
            if closed.len() > 250 {
                closed = closed[closed.len() - 250..].to_vec();
            }
            ctx["structure"] = market_structure(&closed, 3, 3).to_json(tick);
        }
        ctx.to_string()
    }

    fn ai_state(&mut self, cx: &mut Cx) -> serde_json::Value {
        let tabs = self.workspaces.tabs();
        let open = tabs.active();
        let charts: Vec<serde_json::Value> = open
            .charts
            .iter()
            .enumerate()
            .map(|(place, chart)| {
                let sym = self
                    .market
                    .open_symbol(place)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(chart.symbol.as_str());
                let src = self
                    .market
                    .details_of(sym)
                    .map(|d| d.source.as_str())
                    .unwrap_or("mt5");
                serde_json::json!({
                    "chart": place + 1,
                    "symbol": sym,
                    "bare_symbol": zt_core::market::symbols::short_name(sym),
                    "source": src,
                    "timeframe": chart.timeframe.as_str(),
                    "type": chart.kind.as_str(),
                })
            })
            .collect();
        let count = charts.len();
        let mut charts = charts;
        for (place, chart) in charts.iter_mut().enumerate().take(count) {
            let (_, list) = self.indicators_at(cx, place);
            let studies: Vec<serde_json::Value> = studies::read_all(&list)
                .iter()
                .map(|one| self.ai_indicator(one))
                .collect();
            chart["indicators"] = studies.into();
        }
        let favourites: Vec<&str> = Timeframe::all()
            .filter(|one| self.prefs.bar.has(*one))
            .map(Timeframe::as_str)
            .collect();
        let workspaces: Vec<&str> = tabs.all().iter().map(|one| one.name.as_str()).collect();
        let open_tabs: Vec<&str> = tabs.open().iter().map(|one| one.name.as_str()).collect();
        let quick = match self.desk.quick_trade_place {
            Some(QuickTradePlace::Top) => "top",
            Some(QuickTradePlace::Bottom) => "bottom",
            _ => "off",
        };
        let narrow = self.is_narrow(cx);
        // The script open in the Pine editor, so a change to it can start from it.
        let pine = self
            .ui
            .pine_editor(cx, ids!(pine_editor))
            .open_source(cx)
            .map(|source| source.chars().take(30_000).collect::<String>());
        serde_json::json!({
            "theme": if self.theme == Theme::Light { "light" } else { "dark" },
            "accent": self.prefs.accent.map_or("default".to_string(), |one| format!("#{one:06X}")),
            "language": if self.locale == Locale::Vi { "vi" } else { "en" },
            "interface_size": self.prefs.scale.text(),
            "workspaces": workspaces,
            "open_tabs": open_tabs,
            "open_workspace": open.name,
            "layout": open.preset.map_or("drawn", |one| one.as_str()),
            "charts": charts,
            "active_chart": open.place + 1,
            "zoomed_chart": self.with_grid(cx, |_, grid| grid.solo()).flatten().map(|one| one + 1),
            // Set by the person in the MCP tab; no tool changes it.
            "animations": if self.prefs.zoni_quick { "skipped by the person (read-only)" } else { "shown (read-only)" },
            "quick_trade_bar": quick,
            "time_zone": self.prefs.zone,
            "favourite_timeframes": favourites,
            "sources": self.market.source_kinds(),
            "phone": narrow,
            "pine_editor_open": pine.is_some(),
            "pine_editor_source": pine,
        })
    }

    /// One indicator as get_state lists it: what to call it by and its inputs.
    fn ai_indicator(&self, one: &zt_studies::Indicator) -> serde_json::Value {
        let name = one.label(self.locale.indicator(one.definition_id()));
        let inputs = if one.definition_id() == studies::PINE.id {
            let values = one.pine_values();
            let list: Vec<serde_json::Value> = one
                .pine_inputs()
                .iter()
                .map(|spec| {
                    let id = spec["id"].as_str().unwrap_or_default();
                    serde_json::json!({
                        "name": spec["title"],
                        "kind": spec["kind"],
                        "value": values.get(id).cloned().unwrap_or_else(|| spec["defval"].clone()),
                        "options": spec.get("options"),
                    })
                })
                .collect();
            serde_json::Value::from(list)
        } else {
            let list: serde_json::Map<String, serde_json::Value> = one
                .definition()
                .map(|definition| definition.inputs)
                .unwrap_or_default()
                .iter()
                .map(|input| {
                    let value = one.value()["inputs"]
                        .get(input.key)
                        .cloned()
                        .unwrap_or(serde_json::Value::Null);
                    (input.key.to_string(), value)
                })
                .collect();
            serde_json::Value::Object(list)
        };
        serde_json::json!({
            "id": one.id(),
            "name": name,
            "indicator": one.definition_id(),
            "enabled": one.is_enabled(),
            "inputs": inputs,
        })
    }
}

/// Whether the newest of `candles` (interval `tf`) is older than a live market allows at
/// `clock`: more than one whole bar behind the bar that should be forming.
fn candles_stale(candles: &[Candle], tf: Timeframe, clock: i64) -> bool {
    candles
        .last()
        .is_some_and(|newest| newest.time.value() + 2 * tf.seconds() <= clock)
}

/// The market clock, unix seconds in UTC: candles from the server are UTC (MT5 broker time
/// is converted there), so the computer's clock tells how old the newest bar really is.
/// A chart whose own feed stopped is caught too, which the chart's last bar cannot show.
fn market_clock() -> Option<i64> {
    #[cfg(not(target_arch = "wasm32"))]
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs() as i64);
    #[cfg(target_arch = "wasm32")]
    let now = Some(Cx::time_now() as i64);
    now.filter(|secs| *secs > 0)
}

/// The timeframe Position plans are judged on.
fn status_timeframe() -> Timeframe {
    Timeframe::parse("1m").expect("1m is a timeframe")
}

/// One-minute candles fetched to judge plans: the most one request returns (about 8 hours).
const STATUS_CANDLES: usize = 500;

/// Saved plans are `position` with a `side`; the tool names are accepted as well.
fn is_position_plan(drawing: &zt_core::drawings::Drawing) -> bool {
    drawing
        .word("type")
        .is_some_and(|kind| matches!(kind, "position" | "long-position" | "short-position"))
}

/// What the candles did with a Position plan: pending, filled (open), tp or sl. One-minute
/// candles decide when they reach back to the plan's start, so the answer is the same on
/// every timeframe; otherwise the chart's own candles do.
fn position_status(
    drawing: &zt_core::drawings::Drawing,
    fine: Option<&[Candle]>,
    candles: &[Candle],
) -> Option<serde_json::Value> {
    if !is_position_plan(drawing) {
        return None;
    }
    let start = drawing.number("time").unwrap_or(f64::MAX) as i64;
    let (bars, timeframe) = match fine {
        Some(fine) if fine.first().is_some_and(|bar| bar.time.value() <= start) => (fine, "1m"),
        _ => (candles, "chart"),
    };
    // Judged on the chart's own bars, a hit's time is only as exact as one of them.
    let note = (timeframe == "chart").then(|| {
        let reach = fine
            .and_then(|bars| bars.first())
            .map(|bar| bar.time.value());
        match reach {
            Some(at) => format!(
                "One-minute candles only reach back to {at}, after this plan's start, so it was \
                 judged on the chart's timeframe: the hit time may be off by up to one chart bar."
            ),
            None => "No one-minute candles were available, so this plan was judged on the \
                     chart's timeframe: the hit time may be off by up to one chart bar."
                .into(),
        }
    });
    let done = zt_core::drawings::position_progress(drawing, bars);
    let state = match (done.filled, done.exit) {
        (false, _) => "pending",
        (true, None) => "filled",
        (true, Some(true)) => "tp",
        (true, Some(false)) => "sl",
    };
    Some(serde_json::json!({
        "state": state,
        "last_price": done.last.map(|(price, _)| price),
        "last_time": done.last.map(|(_, at)| at as i64),
        "judged_on": timeframe,
        "note": note,
    }))
}

/// A timeframe whose fetch has finished this long after the call without candles failed.
const READ_SETTLE_SECS: f64 = 1.5;

/// Room below and beside the plot kept in a chart picture: the time and price axes.
const SHOT_PRICE_AXIS: f64 = 72.0;
const SHOT_TIME_AXIS: f64 = 26.0;
/// How long a picture may wait for its frame.
const SHOT_WAIT_SECS: f64 = 5.0;
/// Wider pictures are halved: plenty for a chat to read, and small to send.
const SHOT_MOST_WIDTH: usize = 1600;

/// Cuts the chart's area (layout points times `dpi`) out of a window PNG, as PNG.
fn crop_png(png: &[u8], crop: Rect, dpi: f64) -> Result<Vec<u8>, String> {
    let image = makepad_widgets::image_cache::decode_image_from_data(png)
        .map_err(|_| "The window picture could not be read.".to_string())?;
    let (width, height) = (image.width, image.height);
    let px = |v: f64, most: usize| ((v * dpi).round().max(0.0) as usize).min(most);
    let (x0, y0) = (px(crop.pos.x, width), px(crop.pos.y, height));
    let (x1, y1) = (
        px(crop.pos.x + crop.size.x, width),
        px(crop.pos.y + crop.size.y, height),
    );
    if x1 <= x0 + 8 || y1 <= y0 + 8 {
        return Err("The chart is outside the window picture.".into());
    }
    let step = if x1 - x0 > SHOT_MOST_WIDTH { 2 } else { 1 };
    let (w, h) = ((x1 - x0) / step, (y1 - y0) / step);
    let mut rgba = Vec::with_capacity(w * h * 4);
    for row in 0..h {
        for col in 0..w {
            let pixel = image.data[(y0 + row * step) * width + x0 + col * step];
            rgba.extend_from_slice(&[(pixel >> 16) as u8, (pixel >> 8) as u8, pixel as u8, 255]);
        }
    }
    Cx::encode_rgba_as_png(w as u32, h as u32, &rgba)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zt_core::market::UtcSeconds;

    fn bar(time: i64) -> Candle {
        Candle {
            time: UtcSeconds::new(time).expect("valid time"),
            open: 1.0,
            high: 1.0,
            low: 1.0,
            close: 1.0,
            volume: 1.0,
        }
    }

    #[test]
    fn a_five_minute_frame_stuck_for_fifty_minutes_is_stale() {
        let m5 = Timeframe::parse("5m").expect("5m is a timeframe");
        // Newest 5m bar opened 9:40, the clock reads 10:30: the feed stopped.
        let stuck = [bar(9 * 3600 + 40 * 60)];
        assert!(candles_stale(&stuck, m5, 10 * 3600 + 30 * 60));
        // At 9:44 the 9:40 bar is simply still forming.
        assert!(!candles_stale(&stuck, m5, 9 * 3600 + 44 * 60));
        assert!(!candles_stale(&[], m5, 10 * 3600));
    }
}
