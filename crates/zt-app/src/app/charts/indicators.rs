use crate::app::*;

impl App {
    /// The saved indicators of the chart at this place.
    pub(in crate::app) fn indicators_at(&self, cx: &mut Cx, place: usize) -> (String, Value) {
        let place = self.kept_place(cx, place);
        let layout = self.workspaces.tabs().active().layout();
        let found = layout::indicators_at(layout, place);
        found.map_or_else(Default::default, |(chart, all)| {
            (chart.to_string(), all.clone())
        })
    }

    pub(in crate::app) fn change_indicators(
        &mut self,
        cx: &mut Cx,
        place: usize,
        change: IndicatorChange,
    ) {
        let (_, list) = self.indicators_at(cx, place);
        let place = self.kept_place(cx, place);
        self.workspaces.edit(cx, |tabs| {
            let mut ids = Ids::new(random::seed());
            tabs.set_indicators(place, studies::change(&list, change, &mut ids))
        });
        self.refresh_indicators(cx);
    }

    /// Every chart draws the indicators of its interval, and the lists show them all.
    pub(in crate::app) fn refresh_indicators(&mut self, cx: &mut Cx) {
        let (active, locale) = (self.place(cx), self.locale);
        for (place, chart) in self.charts(cx).into_iter().enumerate() {
            let (_, list) = self.indicators_at(cx, place);
            let all = studies::read_all(&list);
            if place == active {
                let menu = self.ui.indicator_menu(cx, ids!(indicator_menu));
                menu.show(cx, &all, locale);
            }
            let timeframe = chart.timeframe.as_str();
            let shown = all.iter().filter(|one| one.is_shown(timeframe));
            let shown = shown.cloned().collect();
            self.with_pane(cx, place, |cx, pane| {
                pane.show_indicators(cx, &all, shown, locale);
            });
        }
        self.refresh_sides(cx);
    }

    /// Asks for the candles the studies read besides the charts' own, and hands them over.
    pub(in crate::app) fn refresh_sides(&mut self, cx: &mut Cx) {
        use studies::market::ict::{engine::SideCandles, wants};
        let interval = |seconds: i64| Timeframe::all().find(|one| one.seconds() == seconds);
        let mut wanted: Vec<((String, Timeframe), usize)> = Vec::new();
        let mut plans = Vec::new();
        for (place, chart) in self.charts(cx).into_iter().enumerate() {
            let (_, list) = self.indicators_at(cx, place);
            let symbol = self.market.symbol(place).to_string();
            let timeframe = chart.timeframe;
            let shown = studies::read_all(&list);
            let shown = shown.iter().filter(|one| one.is_shown(timeframe.as_str()));
            let (mut minutes, mut smt, mut frames) = (false, None, Vec::new());
            for one in shown {
                let want = wants(one, timeframe.seconds());
                minutes |= want.minutes;
                let resolved = want
                    .smt
                    .and_then(|ticker| self.market.resolve(&ticker, &symbol, None));
                smt = smt.or(resolved.filter(|other| *other != symbol));
                frames.extend(want.frames);
            }
            let minute = interval(60).filter(|_| minutes);
            let keys = minute.into_iter().map(|one| (symbol.clone(), one));
            let keys = keys.chain(smt.clone().map(|other| (other, timeframe)));
            let keys = keys.chain(
                frames
                    .iter()
                    .filter_map(|one| interval(*one))
                    .map(|one| (symbol.clone(), one)),
            );
            for key in keys {
                wanted.push((key, SIDE_LIMIT));
            }
            // What its Pine scripts ask for through `request.*`, found among the symbols.
            let mut asked = Vec::new();
            self.with_pane(cx, place, |cx, pane| asked = pane.pine_wants(cx));
            let mut pine = Vec::new();
            for (ticker, seconds) in asked {
                let Some(interval) = interval(seconds) else {
                    continue;
                };
                let found = match ticker.is_empty() {
                    true => Some(symbol.clone()),
                    false => self.market.resolve(&ticker, &symbol, None),
                };
                if let Some(found) = found {
                    wanted.push(((found.clone(), interval), PINE_SIDE_LIMIT));
                    pine.push((ticker, seconds, found, interval));
                }
            }
            plans.push((place, symbol, timeframe, minute, smt, frames, pine));
        }
        self.market.want_sides(cx, wanted);
        for (place, symbol, timeframe, minute, smt, frames, pine) in plans {
            let owned =
                |found: Option<&[Candle]>| found.map(<[Candle]>::to_vec).unwrap_or_default();
            let side = SideCandles {
                minutes: owned(minute.and_then(|one| self.market.side(&symbol, one))),
                correlated: owned(
                    smt.as_deref()
                        .and_then(|other| self.market.side(other, timeframe)),
                ),
                frames: frames
                    .iter()
                    .filter_map(|seconds| {
                        let found = self.market.side(&symbol, interval(*seconds)?)?;
                        Some((*seconds, found.to_vec()))
                    })
                    .collect(),
                pine: pine
                    .into_iter()
                    .filter_map(|(ticker, seconds, found, interval)| {
                        let candles = self.market.side(&found, interval)?;
                        Some((ticker, seconds, candles.to_vec()))
                    })
                    .collect(),
            };
            self.with_pane(cx, place, |cx, pane| pane.set_side(cx, side));
        }
    }

    pub(in crate::app) fn handle_indicators(
        &mut self,
        cx: &mut Cx,
        place: usize,
        action: IndicatorAction,
    ) {
        self.activate(cx, place);
        match action {
            IndicatorAction::Change(change) => self.change_indicators(cx, place, change),
            IndicatorAction::Settings(id) => {
                let (_, list) = self.indicators_at(cx, place);
                let mut all = studies::read_all(&list).into_iter();
                let Some(one) = all.find(|one| one.id() == id) else {
                    return;
                };
                (self.chart.open_thing, self.chart.open_indicator) = (id, true);
                let interval = self.workspaces.tabs().active().timeframe;
                let dialog = self.ui.settings_dialog(cx, ids!(thing_settings));
                let subject = Subject::Indicator(one);
                dialog.open(cx, subject, 0, interval, self.locale);
            }
            IndicatorAction::Code(id) => {
                let (_, list) = self.indicators_at(cx, place);
                let mut all = studies::read_all(&list).into_iter();
                let Some(one) = all.find(|one| one.id() == id) else {
                    return;
                };
                self.chart.pine_place = place;
                let target = Some((id, one.pine_title()));
                let context = self.pine_context(cx, place);
                let editor = self.ui.pine_editor(cx, ids!(pine_editor));
                editor.open(cx, one.pine_source(), target, &context, self.locale);
            }
            IndicatorAction::AddPine(source) => {
                self.change_indicators(cx, place, IndicatorChange::AddPine(source));
            }
            IndicatorAction::NewPine => {
                self.chart.pine_place = place;
                let editor = self.ui.pine_editor(cx, ids!(pine_editor));
                let source = zt_pine::DEFAULT_SOURCE;
                let context = self.pine_context(cx, place);
                editor.open(cx, source, None, &context, self.locale);
            }
            IndicatorAction::None => {}
        }
    }
}
