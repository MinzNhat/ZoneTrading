//! What the watchlist tells about the chart's symbol, under the list: its name and where it
//! comes from, the last price and the day's change, then how it did over a week, months and a
//! year, from its daily candles.
use makepad_widgets::*;
use zt_ui::{
    components::{rect, DrawBox, Painter, Weight},
    tokens::{alpha, Rgba, Theme},
};

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.SymbolCardBase = #(SymbolCard::register_widget(vm))
        mod.widgets.SymbolCard = set_type_default() do mod.widgets.SymbolCardBase{
            width: Fill height: 195
        }
    }
}
use dsl::script_mod as card_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    card_script_mod(vm);
}

/// The periods of the tiles, by their names.
pub const PERIODS: [&str; 6] = ["1W", "1M", "3M", "6M", "YTD", "1Y"];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub name: String,
    pub about: String,
    pub source: String,
    pub logo_key: String,
    pub mark: String,
    pub mark_tint: Option<Rgba>,
    /// The last price, written out.
    pub price: String,
    /// The day's change, written out, and whether it went up.
    pub change: Option<(String, bool)>,
    /// How far it went over each of `PERIODS`, in percent.
    pub periods: [Option<f64>; 6],
    pub performance: String,
}

#[derive(Script, ScriptHook, Widget)]
pub struct SymbolCard {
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
    draw_area: DrawBox,
    #[live]
    paint: Painter,
    #[rust]
    card: Card,
    #[live(true)]
    #[visible]
    visible: bool,
}

impl Widget for SymbolCard {
    fn handle_event(&mut self, _cx: &mut Cx, _event: &Event, _scope: &mut Scope) {}

    fn draw_walk(&mut self, cx: &mut Cx2d, _scope: &mut Scope, walk: Walk) -> DrawStep {
        // Only under the watchlist: the other tabs take the room.
        if !self.visible {
            return DrawStep::done();
        }
        let area = cx.walk_turtle(walk);
        self.draw_area.draw_abs(cx, area);
        let look = Theme::current(cx).palette();
        let card = &self.card;
        let thin = 1.0 / cx.current_dpi_factor().max(1.0);
        self.paint.face(
            cx,
            rect(area.pos.x, area.pos.y, area.size.x, thin),
            look.separator,
            0.0,
        );
        let (left, wide) = (area.pos.x + 12.0, (area.size.x - 24.0).max(0.0));
        let mut y = area.pos.y + 12.0;
        // The logo, else the mark, beside two lines: the name with where it comes from in a
        // chip after it, then what it is.
        let badge = rect(left, y, 32.0, 32.0);
        let drawn = !card.logo_key.is_empty() && self.paint.logo(cx, &card.logo_key, badge, 16.0);
        if !drawn && !card.mark.is_empty() {
            let tint = card.mark_tint.unwrap_or(look.accent);
            self.paint
                .outlined(cx, badge, alpha(tint, 0.14), 16.0, alpha(tint, 0.42));
            self.paint
                .text(cx, &card.mark, badge, 0.5, (9.5, Weight::Semibold, tint));
        }
        let text_left = left + 42.0;
        let text_end = left + wide;
        let name_wide = self.paint.measure(cx, &card.name, 13.0, Weight::Semibold).x;
        let mut name_end = text_end;
        if !card.source.is_empty() {
            let size = self.paint.measure(cx, &card.source, 9.5, Weight::Medium);
            let chip_wide = size.x + 12.0;
            // Right after the name, or at the end when a long name leaves no room.
            let chip_left = (text_left + name_wide + 8.0).min(text_end - chip_wide);
            let chip = rect(chip_left, y, chip_wide, 16.0);
            self.paint
                .outlined(cx, chip, look.secondary, 4.0, look.border);
            self.paint.text(
                cx,
                &card.source,
                chip,
                0.5,
                (9.5, Weight::Medium, look.muted),
            );
            name_end = chip_left - 8.0;
        }
        let bold = (13.0, Weight::Semibold, look.foreground);
        self.paint.text(
            cx,
            &card.name,
            rect(text_left, y, (name_end - text_left).max(0.0), 16.0),
            0.0,
            bold,
        );
        let small = (10.5, Weight::Regular, look.muted);
        self.paint.text(
            cx,
            &card.about,
            rect(text_left, y + 18.0, (text_end - text_left).max(0.0), 14.0),
            0.0,
            small,
        );
        y += 44.0;
        // The last price, large, and the day's change beside it.
        let big = (20.0, Weight::Semibold, look.foreground);
        let price_wide = self
            .paint
            .measure(cx, &card.price, 20.0, Weight::Semibold)
            .x;
        self.paint
            .text(cx, &card.price, rect(left, y, wide, 24.0), 0.0, big);
        if let Some((change, up)) = &card.change {
            let tint = if *up { look.up } else { look.down };
            let place = rect(
                left + price_wide + 10.0,
                y + 5.0,
                (wide - price_wide - 10.0).max(0.0),
                16.0,
            );
            self.paint
                .text(cx, change, place, 0.0, (11.0, Weight::Medium, tint));
        }
        y += 34.0;
        // How it did: two rows of three tiles, tinted by how far it went.
        let title = (11.0, Weight::Semibold, look.foreground);
        self.paint
            .text(cx, &card.performance, rect(left, y, wide, 15.0), 0.0, title);
        y += 21.0;
        let gap = 4.0;
        let tile_w = ((wide - gap * 2.0) / 3.0).max(0.0);
        let tile_h = 34.0;
        for (index, (name, value)) in PERIODS.iter().zip(card.periods).enumerate() {
            let at = rect(
                left + (index % 3) as f64 * (tile_w + gap),
                y + (index / 3) as f64 * (tile_h + gap),
                tile_w,
                tile_h,
            );
            let (ground, ink) = match value {
                Some(value) => {
                    let tint = if value >= 0.0 { look.up } else { look.down };
                    let strength = (value.abs() / 20.0).clamp(0.0, 1.0) as f32;
                    (alpha(tint, 0.1 + 0.18 * strength), tint)
                }
                None => (look.secondary, look.muted),
            };
            self.paint.face(cx, at, ground, 4.0);
            let shown = value.map_or("—".to_string(), |one| format!("{one:+.2}%"));
            let top = rect(at.pos.x, at.pos.y + 4.0, at.size.x, 14.0);
            self.paint
                .text(cx, &shown, top, 0.5, (11.0, Weight::Semibold, ink));
            let under = rect(at.pos.x, at.pos.y + 18.0, at.size.x, 12.0);
            self.paint
                .text(cx, name, under, 0.5, (9.5, Weight::Regular, look.muted));
        }
        DrawStep::done()
    }
}

impl SymbolCardRef {
    pub fn set(&self, cx: &mut Cx, card: Card) {
        if let Some(mut inner) = self.borrow_mut() {
            if inner.card != card {
                inner.card = card;
                inner.draw_area.redraw(cx);
            }
        }
    }
}

/// How far the price went over each of `PERIODS`, from daily candles, oldest first, to `last`.
pub fn periods(daily: &[zt_core::market::Candle], last: f64) -> [Option<f64>; 6] {
    let mut found = [None; 6];
    let Some(newest) = daily.last() else {
        return found;
    };
    let now = newest.time.value();
    let day = 86_400;
    let back = |seconds: i64| {
        let at = now - seconds;
        // The close of the last day at or before then; none when the history starts later.
        let before = daily.iter().rposition(|one| one.time.value() <= at)?;
        let close = daily[before].close;
        (close > 0.0 && last > 0.0).then(|| (last / close - 1.0) * 100.0)
    };
    let days = [7, 30, 91, 182];
    for (slot, days) in found.iter_mut().zip(days) {
        *slot = back(days * day);
    }
    // Since the last close of the year before.
    let year = year_of(now);
    let before_year = daily
        .iter()
        .rposition(|one| year_of(one.time.value()) < year);
    found[4] = before_year
        .map(|at| daily[at].close)
        .filter(|close| *close > 0.0 && last > 0.0)
        .map(|close| (last / close - 1.0) * 100.0);
    found[5] = back(365 * day);
    found
}

/// The year of a time in UTC seconds.
fn year_of(seconds: i64) -> i64 {
    // Days to a civil date (Howard Hinnant's algorithm), keeping only the year.
    let days = seconds.div_euclid(86_400) + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    year_of_era + era * 400 + i64::from(month <= 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn years_of_times() {
        assert_eq!(year_of(0), 1970);
        // 2026-12-31 23:59:59 and 2027-01-01 00:00:00.
        assert_eq!(year_of(1_798_761_599), 2026);
        assert_eq!(year_of(1_798_761_600), 2027);
    }
}
