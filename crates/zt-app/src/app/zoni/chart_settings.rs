use super::*;

impl App {
    /// The toolbar's timeframes, as Chart settings would set them.
    pub(super) fn put_bar(&mut self, cx: &mut Cx, bar: BarTimeframes) {
        self.prefs.bar = bar;
        self.save_device(cx);
        self.refresh_bar(cx);
        self.refresh_panes(cx);
        self.refresh_settings(cx);
    }

    /// Every chart setting of the active chart, for the model.
    pub(super) fn ai_chart_settings(&mut self, cx: &mut Cx) -> serde_json::Value {
        use zt_application::chart_settings::KEYS;
        let place = self.place(cx);
        let symbol = self.market.symbol(place).to_string();
        let open = self.workspaces.tabs().active();
        let timeframe = open
            .charts
            .get(place)
            .map_or(open.timeframe, |one| one.timeframe);
        let chain = SettingScope::chain_for(&symbol, timeframe);
        let settings = self.settings.settings();
        let all: serde_json::Map<String, serde_json::Value> = KEYS
            .iter()
            .map(|key| {
                let (value, from) = settings.resolve(&chain, *key);
                let from = match from {
                    None => "default",
                    Some(SettingScope::General) => "all",
                    Some(SettingScope::Symbol(_)) => "symbol",
                    Some(SettingScope::Pair(..)) => "symbol_timeframe",
                };
                let one = serde_json::json!({
                    "value": value,
                    "from": from,
                    "takes": tools::kind_text(*key),
                    "scopes": tools::reach_text(*key),
                });
                (key.as_str().to_string(), one)
            })
            .collect();
        serde_json::json!({
            "chart": place + 1,
            "symbol": symbol,
            "timeframe": timeframe.as_str(),
            "settings": all,
        })
    }
}
