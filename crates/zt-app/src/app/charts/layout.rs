use crate::app::*;

impl App {
    /// Gives the settings dialog the settings of the active chart, and every chart its own.
    pub(in crate::app) fn refresh_settings(&mut self, cx: &mut Cx) {
        let place = self.place(cx);
        let symbol = self.market.symbol(place).to_string();
        let source = match self.market.details(place) {
            Some(one) => source_label(&one.source, one.source_name(), self.locale),
            None => source_label(source_of(&symbol), "", self.locale),
        };
        let state = DialogState {
            settings: self.settings.settings(),
            saved: self.settings.state(),
            symbol: &symbol,
            source,
            timeframe: self.workspaces.tabs().active().timeframe,
            bar: self.prefs.bar,
            zone: &self.prefs.zone,
            locale: self.locale,
            theme: self.theme,
        };
        self.ui
            .chart_settings_dialog(cx, ids!(chart_settings))
            .show(cx, state);
        self.refresh_panes(cx);
        self.refresh_rail(cx);
        self.request_footprints(cx);
    }

    /// Gives every chart on screen its place, before anything is told to it.
    pub(in crate::app) fn arrange_charts(&mut self, cx: &mut Cx) {
        let several = self.charts(cx).len() > 1;
        let open = self.workspaces.tabs().active();
        self.with_grid(cx, |cx, grid| {
            if several {
                grid.arrange(cx, &open.shape, &open.tracks);
            } else {
                let one = Shape::default();
                grid.arrange(cx, &one, one.tracks());
            }
        });
    }

    /// Charts beside each other tell where their time axis is while they share one.
    pub(in crate::app) fn link_charts(&mut self, cx: &mut Cx) {
        let count = self.charts(cx).len();
        let on = self.prefs.link_time && count > 1;
        // The active chart leads when they start sharing.
        let lead = self.place(cx);
        for place in 0..count {
            self.with_chart(cx, place, |cx, chart| {
                chart.set_time_link(on, place == lead);
                chart.redraw(cx);
            });
        }
    }

    /// Symbol, look and status of every chart on screen.
    pub(in crate::app) fn refresh_panes(&mut self, cx: &mut Cx) {
        self.arrange_charts(cx);
        let charts = self.charts(cx);
        let several = charts.len() > 1;
        let solo = self.with_grid(cx, |_, grid| grid.solo()).flatten();
        for (place, chart) in charts.iter().enumerate() {
            let symbol = self.market.symbol(place);
            let details = self.market.details(place);
            let status = self.market.status(place);
            let state = PaneState {
                symbol,
                timeframe: chart.timeframe,
                kind: chart.kind,
                look: Look::new(self.settings.settings(), symbol, chart.timeframe),
                digits: details.and_then(|one| one.digits).map(usize::from),
                market: details.map_or(Market::default(), |one| {
                    let category = one.category.as_deref().unwrap_or_default();
                    Market::of(&one.source, category, short_name(symbol))
                }),
                loading: self.market.loading_shown(place),
                problem: problem_of(status),
                server: &self.market.server_address(),
                several,
                replay_joined: self.replay.lead == Some(place)
                    || self.replay.lead.is_some() && self.replay.joined.contains(&place),
                replay_on: self.replay.lead.is_some(),
                solo: solo == Some(place),
                replay_lead: self.replay.lead == Some(place),
                bar: self.prefs.bar,
                palette: self.theme.palette(),
                locale: self.locale,
                zone: &self.prefs.zone,
            };
            self.with_pane(cx, place, |cx, pane| pane.show(cx, state));
        }
        self.link_charts(cx);
        self.refresh_drawings(cx);
        self.refresh_indicators(cx);
        // The toolbar's intervals of the first chart load ahead, so switching shows at once.
        let frames: Vec<Timeframe> = Timeframe::all()
            .filter(|one| self.prefs.bar.has(*one))
            .collect();
        self.market.read_ahead(cx, &frames);
    }

    pub(in crate::app) fn set_zone(&mut self, cx: &mut Cx, zone: String) {
        self.prefs.zone = zone;
        self.save_device(cx);
        self.refresh_settings(cx);
    }
}
