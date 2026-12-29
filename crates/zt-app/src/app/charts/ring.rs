use crate::app::*;

impl App {
    /// Every chart learns what the places of its quick ring show.
    pub(in crate::app) fn refresh_ring(&mut self, cx: &mut Cx) {
        use zt_application::preferences::quick_ring::{Ring, PLACES};
        let mut labels: [String; PLACES] = Default::default();
        for (slot, held) in self.prefs.ring.slots.iter().enumerate() {
            labels[Ring::place_of(slot)] = match held {
                zt_application::preferences::quick_ring::Slot::ChartSettings => {
                    crate::features::quick_ring::CHART_SETTINGS_MARK.to_string()
                }
                zt_application::preferences::quick_ring::Slot::Tool(id) => {
                    format!("{}{id}", crate::features::quick_ring::TOOL_MARK)
                }
                other => crate::features::quick_ring::slot_label(other, self.locale),
            };
        }
        for place in 0..self.charts(cx).len() {
            let labels = labels.clone();
            self.with_chart(cx, place, |cx, chart| chart.set_ring_labels(cx, labels));
        }
    }

    /// A place of the quick ring was picked on the chart at `place`.
    pub(in crate::app) fn pick_ring(&mut self, cx: &mut Cx, place: usize, at: usize) {
        use zt_application::preferences::quick_ring::Ring;
        use zt_application::preferences::quick_ring::Slot;
        use zt_core::drawings::Tool;
        self.activate(cx, place);
        let Some(slot) = Ring::slot_at(at) else {
            return self.open_ring_settings(cx);
        };
        match self.prefs.ring.slots[slot].clone() {
            Slot::Empty => self.open_ring_settings(cx),
            Slot::Timeframe(timeframe) => self.pick_timeframe(cx, timeframe),
            Slot::Tool(id) => {
                self.chart.hand.tool = Tool::of(id);
                self.refresh_tools(cx);
            }
            Slot::Symbol(name) => self.pick_symbol(cx, name),
            Slot::ChartSettings => {
                let dialog = self.ui.chart_settings_dialog(cx, ids!(chart_settings));
                dialog.open(cx);
            }
        }
    }

    pub(crate) fn open_ring_settings(&mut self, cx: &mut Cx) {
        let mut symbols: Vec<String> = Vec::new();
        for place in 0..self.charts(cx).len() {
            let one = self.market.symbol(place).to_string();
            if !one.is_empty() && !symbols.contains(&one) {
                symbols.push(one);
            }
        }
        for one in &self.desk.favourites {
            if !symbols.contains(one) {
                symbols.push(one.clone());
            }
        }
        // Then the recent ones and every symbol the data sources list, the MT5 ones first.
        for one in self.market.recent() {
            if !symbols.contains(one) {
                symbols.push(one.clone());
            }
        }
        let mut seen: std::collections::HashSet<String> = symbols.iter().cloned().collect();
        let mut listed: Vec<&zt_core::market::symbols::Symbol> =
            self.market.symbols().unwrap_or_default().iter().collect();
        listed.sort_by_key(|one| !one.source.starts_with("mt5"));
        for one in listed {
            if seen.insert(one.id.clone()) {
                symbols.push(one.id.clone());
            }
        }
        let ring = self.prefs.ring.clone();
        self.ui
            .quick_ring_dialog(cx, ids!(quick_ring))
            .open(cx, &ring, symbols, self.locale);
    }
}
