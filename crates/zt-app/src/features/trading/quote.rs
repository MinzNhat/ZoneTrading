//! One side of the order ticket, like the old terminal's quote buttons: an arrow and
//! "Sell / Bid" or "Buy / Ask" over the price, tinted red or green when chosen.
use makepad_widgets::*;
use zt_ui::{
    components::{rect, DrawBox, Icon, Painter, Weight},
    tokens::{alpha, vec, Theme},
};

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.SideQuoteBase = #(SideQuote::register_widget(vm))
        mod.widgets.SideQuote = set_type_default() do mod.widgets.SideQuoteBase{
            width: Fill height: 48
        }
    }
}
use dsl::script_mod as quote_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    quote_script_mod(vm);
}

#[derive(Clone, Debug, Default)]
pub enum SideQuoteAction {
    Pressed,
    #[default]
    None,
}

#[derive(Script, ScriptHook, Widget)]
pub struct SideQuote {
    #[uid]
    uid: WidgetUid,
    #[source]
    source: ScriptObjectRef,
    #[walk]
    walk: Walk,
    #[layout]
    layout: Layout,
    #[redraw]
    #[live]
    draw_bg: DrawBox,
    #[live]
    paint: Painter,
    #[rust]
    buy: bool,
    #[rust]
    chosen: bool,
    #[rust]
    label: String,
    #[rust]
    price: String,
    #[rust]
    hover: bool,
}

impl Widget for SideQuote {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, _scope: &mut Scope) {
        match event.hits(cx, self.draw_bg.area()) {
            Hit::FingerHoverIn(_) => {
                cx.set_cursor(MouseCursor::Hand);
                self.hover = true;
                self.redraw(cx);
            }
            Hit::FingerHoverOut(_) => {
                self.hover = false;
                self.redraw(cx);
            }
            Hit::FingerUp(press) if press.is_over && press.was_tap() => {
                cx.widget_action(self.uid, SideQuoteAction::Pressed);
            }
            _ => {}
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, _scope: &mut Scope, walk: Walk) -> DrawStep {
        let look = Theme::current(cx).palette();
        let colour = if self.buy { look.up } else { look.down };
        let at = cx.walk_turtle(walk);
        let (ground, line, ink) = match (self.chosen, self.hover) {
            (true, _) => (alpha(colour, 0.09), alpha(colour, 0.6), colour),
            (false, true) => (alpha(look.foreground, 0.05), look.border, look.muted),
            (false, false) => (alpha(look.foreground, 0.03), look.border, look.muted),
        };
        self.draw_bg.color = vec(ground);
        self.draw_bg.border_color = vec(line);
        self.draw_bg.border = 1.0;
        self.draw_bg.radius = 5.0;
        self.draw_bg.draw_abs(cx, at);
        let small = (10.0, Weight::Regular, ink);
        let wide = self
            .paint
            .measure(cx, &self.label, 10.0, Weight::Regular)
            .x
            .ceil();
        let left = at.pos.x + (at.size.x - wide - 16.0) * 0.5;
        let top = at.pos.y + 7.0;
        let arrow = if self.buy {
            Icon::ArrowUp
        } else {
            Icon::ArrowDown
        };
        self.paint
            .icon(cx, arrow, rect(left, top + 1.0, 12.0, 12.0), 1.7, ink);
        let label = self.label.clone();
        self.paint.text(
            cx,
            &label,
            rect(left + 16.0, top, wide + 2.0, 14.0),
            0.0,
            small,
        );
        let price = self.price.clone();
        let place = rect(at.pos.x + 3.0, top + 17.0, at.size.x - 6.0, 18.0);
        self.paint
            .text(cx, &price, place, 0.5, (13.0, Weight::Semibold, colour));
        DrawStep::done()
    }
}

impl SideQuoteRef {
    pub fn set(&self, cx: &mut Cx, buy: bool, chosen: bool, label: &str, price: &str) {
        let Some(mut quote) = self.borrow_mut() else {
            return;
        };
        if quote.buy != buy
            || quote.chosen != chosen
            || quote.label != label
            || quote.price != price
        {
            quote.buy = buy;
            quote.chosen = chosen;
            quote.label = label.to_string();
            quote.price = price.to_string();
            quote.redraw(cx);
        }
    }

    pub fn pressed(&self, actions: &Actions) -> bool {
        actions
            .filter_widget_actions_cast::<SideQuoteAction>(self.widget_uid())
            .any(|one| matches!(one, SideQuoteAction::Pressed))
    }
}
