//! Chart trade level projection, dragging, and quick-trade bar sync.

use crate::app::{App, QuickTradePlace};
use crate::i18n::Message;
use makepad_widgets::*;
use zt_application::format::*;
use zt_ui::components::{ZtButtonWidgetRefExt, ZtInputWidgetRefExt};

mod fill;
mod moving;

impl App {
    /// Lightweight tick update for the mobile Buy/Sell bar and live trade-level PnL
    /// without rebuilding bottom tables on every incoming tick.
    pub(in crate::app) fn refresh_quick_trade_bar(&mut self, cx: &mut Cx) {
        let qt_mode = self.quick_trade_mode(cx);
        if qt_mode == QuickTradePlace::Off {
            return;
        }
        let locale = self.locale;
        let text = |message| locale.text(message);
        let quote = self.quick_quote(cx);
        let look = zt_ui::tokens::Theme::current(cx).palette();
        let bid_s = quote.0.map_or("—".to_string(), |(b, _)| price(b, quote.1));
        let ask_s = quote.0.map_or("—".to_string(), |(_, a)| price(a, quote.1));
        let bar = self.quick_bar(cx);
        let sell_btn = bar.zt_button(cx, ids!(qt_sell));
        sell_btn.set_text(cx, &format!("{}  {bid_s}", text(Message::TradeSell)));
        sell_btn.update(cx, |b| b.tint = Some(look.down));
        let buy_btn = bar.zt_button(cx, ids!(qt_buy));
        buy_btn.set_text(cx, &format!("{}  {ask_s}", text(Message::TradeBuy)));
        buy_btn.update(cx, |b| b.tint = Some(look.up));
        self.show_quick_lots(cx, &bar);
        self.refresh_level_sheet(cx);
        self.fill_levels(cx);
    }

    /// The quick bar's lots, unless they are being typed.
    pub(in crate::app) fn show_quick_lots(&self, cx: &mut Cx, bar: &WidgetRef) {
        let lot_input = bar.zt_input(cx, ids!(qt_lots));
        if lot_input.focused(cx) {
            return;
        }
        // On the Web the fonts can come after the lots were first set: the field then
        // keeps a layout of no height and shows nothing while the number stays the same.
        // A drawn field of no height lays its text out again.
        let place = bar.widget(cx, ids!(qt_lots)).area();
        if !place.is_empty() && place.rect(cx).size.y <= 0.0 {
            lot_input.set_text(cx, "");
        }
        lot_input.set_text(cx, &format!("{:.2}", self.desk.quick_trade_lots));
    }
}
