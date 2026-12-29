use crate::app::*;

impl App {
    /// `XAUUSD · 15m`: the chart the editor applies to.
    pub(in crate::app) fn pine_context(&self, cx: &mut Cx, place: usize) -> String {
        let symbol = short_name(self.market.symbol(place));
        let charts = self.charts(cx);
        let timeframe = charts.get(place).map_or("", |one| one.timeframe.as_str());
        format!("{symbol} · {timeframe}")
    }

    /// A guest that Core gives no data source to.
    pub(in crate::app) fn gated(&self) -> bool {
        let closed = !self.auth.policy().guest_access || self.market.has_no_source();
        self.auth.account().is_none() && !self.auth.is_restoring() && closed
    }

    pub(in crate::app) fn handle_pine(&mut self, cx: &mut Cx, actions: &Actions) {
        if self.ui.zt_button(cx, ids!(tree_open)).clicked(actions) {
            let place = self.place(cx);
            let mut on = false;
            self.with_pane(cx, place, |cx, pane| {
                pane.toggle_tree(cx);
                on = pane.is_tree_open();
            });
            self.ui.zt_button(cx, ids!(tree_open)).set_active(cx, on);
        }
        if self
            .ui
            .zt_button(cx, ids!(fullscreen_open))
            .clicked(actions)
        {
            let window = self.ui.window(cx, ids!(main_window));
            if window.is_fullscreen(cx) {
                window.restore(cx);
            } else {
                window.fullscreen(cx);
            }
        }
        if self.ui.zt_button(cx, ids!(pine_open)).clicked(actions) {
            self.chart.pine_place = self.place(cx);
            let editor = self.ui.pine_editor(cx, ids!(pine_editor));
            let source = zt_pine::DEFAULT_SOURCE;
            let context = self.pine_context(cx, self.chart.pine_place);
            editor.open(cx, source, None, &context, self.locale);
        }
        let editor = self.ui.pine_editor(cx, ids!(pine_editor));
        for action in editor.actions(actions) {
            let place = self.chart.pine_place;
            match action {
                PineAction::Add(source) => {
                    self.change_indicators(cx, place, IndicatorChange::AddPine(source));
                }
                PineAction::Save(id, source) => {
                    let (_, list) = self.indicators_at(cx, place);
                    let mut all = studies::read_all(&list).into_iter();
                    let Some(mut one) = all.find(|one| one.id() == id) else {
                        continue;
                    };
                    let Ok(output) = studies::Indicator::probe(&source) else {
                        continue;
                    };
                    one.set_pine(&source, &output);
                    self.change_indicators(cx, place, IndicatorChange::Put(one));
                }
                PineAction::None => {}
            }
        }
    }
}
