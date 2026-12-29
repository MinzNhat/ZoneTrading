use crate::app::*;

impl App {
    pub(in crate::app) fn refresh_market_closed(&mut self, cx: &mut Cx) {
        let place = self.place(cx);
        let symbol = self.market.symbol(place).to_string();
        let found = self.instrument(&symbol);
        let source = found
            .map(|one| one.source.as_str())
            .unwrap_or_else(|| source_of(&symbol));
        let category = found.and_then(|one| one.category.as_deref()).unwrap_or("");
        let name = found
            .map(|one| one.name.as_str())
            .unwrap_or_else(|| short_name(&symbol));
        let market = Market::of(source, category, name);
        let now = Cx::time_now() as i64;
        let show = if self.page == Page::Chart && self.replay.until.is_none() {
            if let Some((week_id, secs)) = market.weekend_closed(now) {
                let key = format!("{}:{week_id}", short_name(&symbol));
                if self.desk.closed_dismissed.contains(&key) {
                    None
                } else {
                    let days = secs / 86_400;
                    let hours = (secs % 86_400) / 3_600;
                    let mins = (secs % 3_600) / 60;
                    let countdown = if days > 0 {
                        format!("{days}d {hours}h")
                    } else {
                        format!("{hours}h {mins}m")
                    };
                    Some(format!(
                        "{} · {} {countdown}",
                        self.locale.text(Message::MarketClosed),
                        self.locale.text(Message::MarketClosedReopens)
                    ))
                }
            } else {
                None
            }
        } else {
            None
        };
        self.ui
            .view(cx, ids!(market_closed))
            .set_visible(cx, show.is_some());
        if let Some(label) = show {
            self.ui
                .widget(cx, ids!(market_closed_text))
                .set_text(cx, &label);
            self.ui
                .zt_button(cx, ids!(market_closed_close))
                .set_tooltip(cx, self.locale.text(Message::MarketClosedDismiss));
        }
    }

    pub(in crate::app) fn dismiss_market_closed(&mut self, cx: &mut Cx) {
        let place = self.place(cx);
        let symbol = self.market.symbol(place).to_string();
        let found = self.instrument(&symbol);
        let source = found
            .map(|one| one.source.as_str())
            .unwrap_or_else(|| source_of(&symbol));
        let category = found.and_then(|one| one.category.as_deref()).unwrap_or("");
        let name = found
            .map(|one| one.name.as_str())
            .unwrap_or_else(|| short_name(&symbol));
        let market = Market::of(source, category, name);
        if let Some((week_id, _)) = market.weekend_closed(Cx::time_now() as i64) {
            let key = format!("{}:{week_id}", short_name(&symbol));
            if !self.desk.closed_dismissed.contains(&key) {
                self.desk.closed_dismissed.push(key);
                if let Ok(bytes) = serde_json::to_vec(&self.desk.closed_dismissed) {
                    self.desk.closed_store.save(cx, &bytes);
                }
            }
        }
        self.refresh_market_closed(cx);
    }
}
