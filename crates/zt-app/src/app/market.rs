use super::*;

impl App {
    /// Hands what arrived to the charts.
    pub(in crate::app) fn handle_market(&mut self, cx: &mut Cx) {
        if self.market.take_side_changed() {
            self.refresh_sides(cx);
        }
        self.handle_replayed(cx);
        let events = self.market.take_events();
        if events.is_empty() {
            return;
        }
        let charts = self.charts(cx);
        let mut changed = false;
        let mut tick_pnl_changed = false;
        for (place, event) in events {
            let Some(chart) = charts.get(place) else {
                continue;
            };
            let timeframe = chart.timeframe;
            let replaced = matches!(event, MarketEvent::Candles(_));
            if replaced && self.replay_keeps(cx, place, true) {
                continue;
            }
            if let MarketEvent::Quote(bid, ask) = event {
                let sym = self.market.symbol(place).to_string();
                let vpp = self
                    .instrument(&sym)
                    .and_then(zt_core::trading::order_planning::Spec::of)
                    .map_or(0.0, |s| s.value_per_price);
                // The positions move by the chart's prices, offset and all, like the orders.
                let mut offset = 0.0;
                self.with_chart(cx, place, |_, chart| offset = chart.decimals_shown().1);
                if self
                    .trading
                    .apply_live_tick(&sym, bid + offset, ask + offset, vpp)
                {
                    tick_pnl_changed = true;
                }
            }
            self.with_chart(cx, place, |cx, chart| match event {
                MarketEvent::Candles(candles) => chart.set_candles(cx, timeframe, candles),
                MarketEvent::Refreshed(candles) => chart.refresh_candles(cx, &candles),
                MarketEvent::Older(candles) => chart.prepend(cx, &candles),
                MarketEvent::OlderFailed => chart.older_failed(cx),
                MarketEvent::Newest(candle) => chart.set_newest(cx, candle),
                MarketEvent::Quote(bid, ask) => chart.set_quote(cx, bid, ask),
                MarketEvent::Footprint { bar_time, block } => {
                    chart.set_footprint(cx, bar_time, block);
                }
                MarketEvent::FootprintFailed(bar_time) => {
                    chart.footprint_failed(bar_time);
                }
                MarketEvent::FootprintDropped(bar_time) => chart.footprint_dropped(bar_time),
                MarketEvent::FootprintBusy(bar_time) => chart.footprint_busy(bar_time),
                MarketEvent::HeatmapDepth { time_secs, levels } => {
                    chart.record_heatmap_depth(cx, time_secs, &levels);
                }
                MarketEvent::HeatmapDiff {
                    time_secs,
                    bids,
                    asks,
                } => {
                    chart.apply_heatmap_diff(cx, time_secs, &bids, &asks);
                }
                MarketEvent::Changed => changed = true,
            });
        }
        if self.panels.trade_open || tick_pnl_changed {
            self.refresh_trading(cx);
        } else if self.quick_trade_mode(cx) != QuickTradePlace::Off {
            self.refresh_quick_trade_bar(cx);
        }
        if changed {
            let place = self.place(cx);
            let symbol = self.market.symbol(place).to_string();
            if self.chart.shown_symbol == symbol {
                self.refresh_panes(cx);
            } else {
                self.chart.shown_symbol = symbol;
                self.refresh(cx);
            }
            let search = self.ui.symbol_search(cx, ids!(symbol_search));
            if search.is_open(cx) {
                self.refresh_search(cx);
            }
        }
        self.request_footprints(cx);
    }

    pub(in crate::app) fn request_footprints(&mut self, cx: &mut Cx) {
        let count = self.charts(cx).len();
        let mut books = Vec::new();
        for place in 0..count {
            let symbol = self.market.symbol(place).to_string();
            let mut wanted = Vec::new();
            let mut wants_heatmap = false;
            let mut book = false;
            self.with_chart(cx, place, |_, chart| {
                wanted = chart.wanted_footprints();
                wants_heatmap = chart.wants_heatmap_depth();
                book = chart.wants_book_changes();
            });
            if book {
                books.push(symbol.clone());
            }
            for (bar_time, duration, step) in wanted {
                if self
                    .market
                    .ask_footprint(cx, place, &symbol, bar_time, duration, step)
                {
                    self.with_chart(cx, place, |_, chart| {
                        chart.mark_footprint_requested(bar_time);
                    });
                }
            }
            if wants_heatmap && self.market.ask_heatmap_depth(cx, place, &symbol) {
                self.with_chart(cx, place, |_, chart| {
                    chart.mark_heatmap_requested();
                });
            }
        }
        self.market.want_book_changes(cx, &books);
    }
}
