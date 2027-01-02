//! What is written over the candles: the corner with the prices of a candle, the labels at the
//! price axis with the time left, and the crosshair.
use super::{
    gestures::{Gesture, OWN_POINTER},
    paint::{color, decimals_of, side, Pixels, Style},
    theme_colour, CandleChart, AXIS_TEXT, PRICE_AXIS, TIME_AXIS, ZONE_WIDTH,
};
use makepad_widgets::*;
use zt_application::chart_settings::Dashes;
use zt_application::chart_settings::Key;
use zt_application::chart_settings::LineLook;
use zt_application::chart_settings::Look;
use zt_application::chart_settings::QuoteLook;
use zt_application::chart_settings::Side;
use zt_core::drawings::Cursor;
use zt_core::layout::viewport::PriceScale;
use zt_core::time::session::countdown;
use zt_core::time::session::time_left;
use zt_ui::{
    components::{centered, rect, Icon, Weight},
    tokens::{alpha, rgb, Rgba, WHITE},
};

/// Between the labels of the axis and the one of the last price when both are there.
const LABEL_GAP: f64 = 6.0;
const TAG_HEIGHT: f64 = 18.0;
const LEGEND: (f64, f64) = (12.0, 8.0);
const LEGEND_LINE: f64 = 16.0;
const LEGEND_SPACE: f64 = 8.0;
/// Two lines in the row of the corners stand closer, a little below its middle, off its top edge.
const TWO_LINES: f64 = 13.0;

fn two_lines(middle: f64) -> (f64, f64) {
    let first = middle - LEGEND_LINE * 0.5 - TWO_LINES * 0.5 + 1.5;
    (first, first + TWO_LINES)
}
/// The same between the corners, where there is less room.
const BESIDE_SPACE: f64 = 6.0;
/// About what the volume of a candle takes in the legend.
const VOLUME_ROOM: f64 = 64.0;
/// Smaller charts have no such line in their corner, or only while the pointer is over them.
const LEAST_LEGEND: (f64, f64) = (280.0, 160.0);
const LEAST_QUOTE: (f64, f64) = (280.0, 200.0);

/// One word of the corner: text, size, weight and colour.
type Word = (String, f64, Weight, Rgba);

/// `12,345.5`, with at most three decimals.
fn grouped(value: f64) -> String {
    let text = format!("{value:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    let (whole, rest) = text.split_once('.').unwrap_or((text, ""));
    let mut result = String::new();
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index).is_multiple_of(3) {
            result.push(',');
        }
        result.push(digit);
    }
    if !rest.is_empty() {
        result = format!("{result}.{rest}");
    }
    result
}

impl CandleChart {
    /// Everything above the candles.
    pub(super) fn paint_labels(&mut self, cx: &mut Cx2d, style: &Style, scale: &PriceScale) {
        let look = &style.look;
        self.paint.layer(cx);
        let taken = self.paint_quotes(cx, look, scale);
        self.paint_price(cx, style, scale, taken, true);
        self.paint_crosshair_lines(cx, look, scale);
        self.paint.layer(cx);
        self.paint_legend(cx, look);
    }

    /// The label of the last price covers the prices of the axis at this height.
    pub(super) fn price_label_room(&self, look: &Look) -> f64 {
        let label = &look.price_label;
        (label.size * 1.21 + label.padding[2] * 2.0) * 0.5 + 7.0
    }

    pub(super) fn tag(
        &mut self,
        cx: &mut Cx2d,
        at: Rect,
        text: &str,
        size: f64,
        colours: (Rgba, Rgba),
    ) {
        self.paint.face(cx, at, colours.0, 2.0);
        let ink = (size, Weight::Regular, colours.1);
        self.paint.text(cx, text, at, 0.5, ink);
    }

    /// The lines of bid and ask. Returns how much of the right side their labels take.
    fn paint_quotes(&mut self, cx: &mut Cx2d, look: &Look, scale: &PriceScale) -> f64 {
        let Some(quote) = self.quote else {
            return 0.0;
        };
        let plot = self.plot;
        let palette = self.palette;
        let colour = |own: Option<u32>, key| own.map_or(theme_colour(key, &palette, None), rgb);
        let one = |look: &QuoteLook, price: f64, line, ground| {
            let y = scale.y_of(price);
            let seen = look.line.shown && price > 0.0 && (0.0..=plot.size.y).contains(&y);
            let line = colour(look.line.colour, line);
            let ground = colour(look.ground, ground);
            seen.then(|| (look.clone(), price, y, line, ground))
        };
        // The ask is the higher one, so its label goes above when both are close.
        let quotes = [
            one(&look.ask, quote.1, Key::AskLine, Key::AskGround),
            one(&look.bid, quote.0, Key::BidLine, Key::BidGround),
        ];
        let mut middles = [0, 1].map(|at: usize| quotes[at].as_ref().map_or(0.0, |one| one.2));
        if let [Some(ask), Some(bid)] = &quotes {
            if ask.0.label && bid.0.label && (bid.2 - ask.2).abs() < TAG_HEIGHT {
                let middle = (bid.2 + ask.2) * 0.5;
                middles = [middle - TAG_HEIGHT * 0.5, middle + TAG_HEIGHT * 0.5];
            }
        }
        let mut taken: f64 = 0.0;
        for (quote, middle) in quotes.into_iter().zip(middles) {
            let Some((quote, price, y, line, ground)) = quote else {
                continue;
            };
            self.rule(cx, &quote.line, false, plot.pos.y + y, line);
            if !quote.label {
                taken = taken.max(PRICE_AXIS);
                continue;
            }
            let text = quote.text.map_or(WHITE, rgb);
            let right = plot.pos.x + plot.size.x;
            let top = plot.pos.y + (middle - TAG_HEIGHT * 0.5).max(self.corners[1]);
            let price = self.price_text(look, price);
            let at = rect(right, top, PRICE_AXIS, TAG_HEIGHT);
            self.tag(cx, at, &price, 11.0, (ground, text));
            let title = quote.title.trim();
            let wide = match title {
                "" => 0.0,
                _ => {
                    self.paint
                        .measure(cx, title, 11.0, Weight::Regular)
                        .x
                        .ceil()
                        + 12.0
                }
            };
            if wide > 0.0 {
                let at = rect(right - wide, top, wide, TAG_HEIGHT);
                self.tag(cx, at, title, 11.0, (ground, text));
            }
            taken = taken.max(PRICE_AXIS + wide);
        }
        if taken > 0.0 {
            taken += LABEL_GAP;
        }
        taken
    }

    /// The time left until the newest candle closes.
    fn time_left(&self) -> Option<String> {
        let open = self.candles.last()?.time.value();
        let timeframe = self.timeframe?;
        let left = match self.replay_until() {
            Some(until) => (open + timeframe.seconds() - until).max(0),
            None => time_left(open, timeframe, self.market, Cx::time_now() as i64)?,
        };
        Some(countdown(left))
    }

    /// Re-paints only the current price tag on top of trade-level price tags so live price is never hidden.
    pub(super) fn paint_current_price_top(
        &mut self,
        cx: &mut Cx2d,
        style: &Style,
        scale: &PriceScale,
    ) {
        if self.levels.is_empty() {
            return;
        }
        self.paint.layer(cx);
        self.paint_price(cx, style, scale, 0.0, false);
    }

    fn paint_price(
        &mut self,
        cx: &mut Cx2d,
        style: &Style,
        scale: &PriceScale,
        taken: f64,
        draw_line: bool,
    ) {
        let Some(last) = self.candles.last().copied() else {
            return;
        };
        let (plot, look) = (self.plot, &style.look);
        let y = scale.y_of(last.close);
        if !(0.0..=plot.size.y).contains(&y) {
            return;
        }
        let accent = style.direction[side(&last)];
        if draw_line && look.price_line.shown {
            let ink = look.price_line.colour.map_or(accent, rgb);
            self.rule(cx, &look.price_line, false, plot.pos.y + y, ink);
        }
        let label = &look.price_label;
        let text = label.text.map_or(WHITE, rgb);
        let price = self.price_text(look, last.close);
        let left = match label.countdown {
            true => self.time_left().unwrap_or_default(),
            false => String::new(),
        };
        let (bold, medium) = (Weight::Semibold, Weight::Medium);
        let first = self.paint.measure(cx, &price, label.size, bold);
        let mut second = self.paint.measure(cx, &left, label.countdown_size, medium);
        if !left.is_empty() {
            second.y += label.countdown_top;
        }
        // On a phone's narrow axis the countdown goes under the price unless a place was chosen.
        let phone = cx.current_pass_size().x < zt_ui::tokens::PHONE_WIDTH;
        let place = match (phone, label.countdown_place_chosen) {
            (true, false) => Side::Bottom,
            _ => label.countdown_place,
        };
        let stacked = matches!(place, Side::Top | Side::Bottom);
        // One above the other, the two lines sit closer than side by side.
        let gap = match (left.is_empty(), stacked) {
            (true, _) => 0.0,
            (false, true) => (label.gap * 0.4).round(),
            (false, false) => label.gap,
        };
        let inner = if stacked {
            dvec2(first.x.max(second.x), first.y + gap + second.y)
        } else {
            dvec2(first.x + gap + second.x, first.y.max(second.y))
        };
        let [pad_left, pad_right, pad_y] = label.padding;
        let min_w = if left.is_empty() { 0.0 } else { label.width };
        let wide = (inner.x + pad_left + pad_right).max(min_w).ceil();
        let tall = (inner.y + pad_y * 2.0).ceil();
        let mut right = plot.pos.x + plot.size.x + PRICE_AXIS - taken - label.margin;
        // Its price starts where the axis writes its prices, so both read as one column, and the
        // label is only as wide as what it says: longer prices grow it to the left.
        let aligned = taken <= 0.0 && matches!(place, Side::Left);
        if aligned {
            let column = plot.pos.x + plot.size.x + AXIS_TEXT;
            right = right.min(column + first.x + pad_right);
        }
        let top = plot.pos.y + (y - tall * 0.5).max(self.corners[1]);
        self.paint.layer(cx);
        let ground = label.ground.map_or(accent, rgb);
        let at = rect(right - wide, top, wide, tall);
        self.paint.face(cx, at, ground, 2.0);

        let room = wide - pad_left - pad_right;
        let start = dvec2(at.pos.x + pad_left, top + pad_y);
        let from = match aligned {
            true => at.pos.x + wide - pad_right - inner.x,
            false => start.x + (room - inner.x) * 0.5,
        };
        let (price_at, mut left_at) = match place {
            Side::Left => (
                rect(from + second.x + gap, start.y, first.x, inner.y),
                rect(from, start.y, second.x, inner.y),
            ),
            Side::Right => (
                rect(from, start.y, first.x, inner.y),
                rect(from + first.x + gap, start.y, second.x, inner.y),
            ),
            Side::Top => (
                rect(start.x, start.y + second.y + gap, room, first.y),
                rect(start.x, start.y, room, second.y),
            ),
            Side::Bottom => (
                rect(start.x, start.y, room, first.y),
                rect(start.x, start.y + first.y + gap, room, second.y),
            ),
        };
        let ink = (label.size, bold, text);
        self.paint.text(cx, &price, price_at, 0.5, ink);
        if !left.is_empty() {
            left_at.pos.y += label.countdown_top * 0.5;
            let ink = label.countdown_text.map_or(alpha(text, 0.8), rgb);
            let ink = (label.countdown_size, medium, ink);
            self.paint.text(cx, &left, left_at, 0.5, ink);
        }
    }

    /// The vertical line snaps to the nearest bar; the horizontal one follows the pointer.
    /// Drawn UNDER floating tables so full-span lines don't cut across tables.
    fn paint_crosshair_lines(&mut self, cx: &mut Cx2d, look: &Look, scale: &PriceScale) {
        let plot = self.plot;
        self.plus = None;
        // Over an indicator pane the time and the upright line still follow the pointer, as on
        // the candles: only the level and the price belong to the pane.
        if self.pointed().is_none() {
            if let Some(at) = self.pane_pointer() {
                let x = at.x - plot.pos.x;
                let index = self.view.index_at(x).round();
                let bar_x = plot.pos.x + self.view.x_of(index);
                let quiet = self.palette.crosshair;
                let vertical = &look.crosshair[0];
                if vertical.shown {
                    let ink = vertical.colour.map_or(quiet, rgb);
                    self.rule(cx, vertical, true, bar_x, ink);
                }
                self.paint.layer(cx);
                self.paint_crosshair_time(cx, look, index, bar_x);
            }
            return;
        }
        let Some((x, y)) = self.pointed() else {
            return;
        };
        let index = self.view.index_at(x).round();
        let bar_x = plot.pos.x + self.view.x_of(index);
        let quiet = self.palette.crosshair;
        let ink = |line: &LineLook| line.colour.map_or(quiet, rgb);
        let [vertical, horizontal] = &look.crosshair;
        for (line, upright, at) in [(vertical, true, bar_x), (horizontal, false, plot.pos.y + y)] {
            if line.shown {
                self.rule(cx, line, upright, at, ink(line));
            }
        }
        let horizontal = ink(horizontal);
        self.paint.layer(cx);
        let size = look.price_tag_size;
        let tall = size + TAG_HEIGHT - 11.0;
        let highest = self.corners[1];
        let lowest = (plot.size.y - tall).max(highest);
        let top = plot.pos.y + (y - tall * 0.5).clamp(highest, lowest);
        let price = self.price_text(look, scale.price_at(y));
        // The same right edge and text column as the current price's label.
        let label = &look.price_label;
        let [pad_left, pad_right, _] = label.padding;
        let text = self
            .paint
            .measure(cx, &price, size, Weight::Regular)
            .x
            .ceil();
        let column = plot.pos.x + plot.size.x + AXIS_TEXT;
        let right =
            (plot.pos.x + plot.size.x + PRICE_AXIS - label.margin).min(column + text + pad_right);
        let wide = (text + pad_left + pad_right).max(label.width).ceil();
        let left = right - wide;
        let at = rect(left, top, wide, tall);
        self.tag(cx, at, &price, size, (horizontal, WHITE));
        // A mouse can reach the price menu here; a finger has the long press.
        if !matches!(self.gesture, Gesture::Crosshair) {
            let plus = rect(left - tall - 2.0, top, tall, tall);
            self.paint.face(cx, plus, horizontal, 3.0);
            let mark = centered(plus, tall * 0.6);
            self.paint.icon(cx, Icon::Plus, mark, 1.8, WHITE);
            self.plus = Some(plus);
        }
        self.paint_crosshair_time(cx, look, index, bar_x);
    }

    /// The pointer when it rests over one of the indicator panes.
    pub(super) fn pane_pointer(&self) -> Option<Vec2d> {
        let at = self.crosshair?;
        self.pane_rects(self.studies.whole)
            .into_iter()
            .any(|one| one.contains(at))
            .then_some(at)
    }

    /// The time of the bar under the pointer, on the time axis.
    fn paint_crosshair_time(&mut self, cx: &mut Cx2d, look: &Look, index: f64, bar_x: f64) {
        let plot = self.plot;
        let time = self.time_at(index as i64, look.extend_time);
        let Some(time) = time else {
            return;
        };
        let time = self.time_label(time);
        let size = look.time_label_size;
        let text = self.paint.measure(cx, &time, size, Weight::Medium);
        let (wide, tall) = (text.x.ceil() + 16.0, text.y.ceil() + 4.0);
        let left = (bar_x - wide * 0.5)
            .min(plot.pos.x + plot.size.x - ZONE_WIDTH - wide)
            .max(plot.pos.x);
        let bottom = self.time_axis_top() + TIME_AXIS - look.time_label_bottom;
        let at = rect(left, bottom - tall, wide, tall);
        let palette = self.palette;
        let pick = |own: Option<u32>, key| own.map_or(theme_colour(key, &palette, None), rgb);
        let ground = pick(look.time_label_ground, Key::TimeLabelGround);
        let ink = pick(look.time_label_text, Key::TimeLabelText);
        self.paint.face(cx, at, ground, 2.0);
        let ink = (size, Weight::Medium, ink);
        self.paint.text(cx, &time, at, 0.5, ink);
    }

    /// Only the small center `+` pointer, drawn ON TOP of floating tables and popups.
    pub(super) fn paint_crosshair_pointer(&mut self, cx: &mut Cx2d, style: &Style) {
        if OWN_POINTER != MouseCursor::Hidden {
            // The browser draws the same pointer, in the colour and size of the settings.
            #[cfg(target_arch = "wasm32")]
            {
                let look = &style.look;
                let colour = look.pointer.map_or(self.palette.foreground, rgb);
                let css = pointer_css(colour, look.pointer_size);
                makepad_widgets::makepad_platform::os::web::from_wasm::set_crosshair_css(&css);
            }
            let _ = (cx, style);
            return;
        }
        let look = &style.look;
        let Some((x, y)) = self.pointed() else {
            return;
        };
        let plain = self.hand == Cursor::Free && !self.on_plus;
        if !plain || matches!(self.gesture, Gesture::Crosshair) {
            return;
        }
        self.paint.layer(cx);
        let plot = self.plot;
        let pixels = Pixels::new(cx);
        let pointer = look.pointer.map_or(self.palette.foreground, rgb);
        let long = pixels.snap(look.pointer_size);
        let half = long * 0.5;
        let (x, y) = (plot.pos.x + x, plot.pos.y + y);
        self.mark(cx, pixels.across(x - half, y, long), pointer);
        self.mark(cx, pixels.down(x, y - half, long), pointer);
    }

    /// The same small pointer over an indicator pane.
    pub(super) fn paint_pane_pointer(&mut self, cx: &mut Cx2d, style: &Style) {
        if OWN_POINTER != MouseCursor::Hidden {
            return;
        }
        let Some(at) = self.crosshair else {
            return;
        };
        let inside = self
            .pane_rects(self.studies.whole)
            .into_iter()
            .find(|one| one.contains(at));
        let Some(pane) = inside else {
            return;
        };
        let look = &style.look;
        self.paint.layer(cx);
        let pixels = Pixels::new(cx);
        let pointer = look.pointer.map_or(self.palette.foreground, rgb);
        let long = pixels.snap(look.pointer_size);
        let half = long * 0.5;
        // Kept inside the pane without a clip, which would cut the whole layer.
        let left = (at.x - half).max(pane.pos.x);
        let right = (at.x + half).min(pane.pos.x + pane.size.x);
        let top = (at.y - half).max(pane.pos.y);
        let bottom = (at.y + half).min(pane.pos.y + pane.size.y);
        self.paint
            .face(cx, pixels.across(left, at.y, right - left), pointer, 0.0);
        self.paint
            .face(cx, pixels.down(at.x, top, bottom - top), pointer, 0.0);
    }

    /// The candle under the crosshair, or the newest one.
    fn legend_words(&self, look: &Look) -> Vec<Word> {
        let palette = self.palette;
        let (text, quiet) = (palette.foreground, alpha(palette.foreground, 0.72));
        let mut words = Vec::new();
        if look.show_name && self.named {
            words.push((self.name.clone(), 13.0, Weight::Semibold, text));
            let timeframe = self.timeframe.map_or("", |one| one.as_str());
            words.push((timeframe.into(), 11.0, Weight::Medium, text));
        }
        if look.price_offset != 0.0 {
            let word = if self.locale == crate::i18n::Locale::Vi {
                "Lệch giá"
            } else {
                "Offset"
            };
            let offset = format!("{word} {:+}", look.price_offset);
            words.push((offset, 10.0, Weight::Medium, palette.warning));
        }
        let hovered = self
            .pointed()
            .map(|(x, _)| self.view.index_at(x).round())
            .filter(|index| *index >= 0.0)
            .and_then(|index| self.shown().get(index as usize));
        let candle = hovered.or(self.shown().last());
        if let Some(candle) = candle.filter(|_| look.show_ohlc) {
            let ink = [palette.up, palette.down][side(candle)];
            for (name, price) in [("O", candle.open), ("H", candle.high), ("L", candle.low)] {
                words.push((name.into(), 11.0, Weight::Regular, quiet));
                let price = self.price_text(look, price);
                words.push((price, 11.0, Weight::Medium, ink));
            }
            let open = candle.open + look.price_offset;
            let change = if open == 0.0 {
                0.0
            } else {
                (candle.close - candle.open) / open * 100.0
            };
            let ink = if change >= 0.0 {
                palette.up
            } else {
                palette.down
            };
            words.push((format!("{change:+.2}%"), 11.0, Weight::Semibold, ink));
            if hovered.is_some() && candle.volume > 0.0 {
                words.push(("V".into(), 11.0, Weight::Regular, quiet));
                let volume = grouped(candle.volume);
                words.push((volume, 11.0, Weight::Regular, alpha(text, 0.6)));
            }
        }
        words
    }

    fn quote_words(&self, look: &Look) -> Vec<Word> {
        let Some((bid, ask)) = self.quote.filter(|_| look.show_quote) else {
            return Vec::new();
        };
        let palette = self.palette;
        let name = |name: &str| {
            let ink = alpha(palette.muted, 0.75);
            (name.to_string(), 10.0, Weight::Regular, ink)
        };
        let value = |text, ink| (text, 10.0, Weight::Regular, alpha(ink, 0.8));
        let mut words = vec![name("Bid"), value(self.price_text(look, bid), palette.up)];
        if ask > 0.0 {
            let digits = look.decimals.or(self.digits).unwrap_or(decimals_of(bid));
            let spread = (ask - bid) * 10f64.powi(digits as i32);
            words.extend([
                name("Ask"),
                value(self.price_text(look, ask), palette.down),
                name("Spread"),
                value(format!("{spread:.1}"), palette.foreground),
            ]);
        }
        words
    }

    fn paint_legend(&mut self, cx: &mut Cx2d, look: &Look) {
        if self.paint_legend_beside(cx, look) {
            let top = self.plot.pos.y + self.corners[0] + LEGEND.1;
            self.paint_study_legend(cx, look, top);
            return;
        }
        let start = self.plot.pos + dvec2(LEGEND.0, LEGEND.1 + self.corners[0]);
        let end = self.plot.pos.x + self.plot.size.x - LEGEND.0;
        let mut y = start.y;
        // A very low chart keeps its room for the candles.
        let size = self.plot.size - dvec2(0.0, self.corners[0]);
        let fits = |least: (f64, f64)| size.x >= least.0 && size.y >= least.1;
        let first = if fits(LEAST_LEGEND) || self.pointed().is_some() {
            self.legend_words(look)
        } else {
            Vec::new()
        };
        let second = if fits(LEAST_QUOTE) {
            self.quote_words(look)
        } else {
            Vec::new()
        };
        for words in [first, second] {
            if words.is_empty() {
                continue;
            }
            let mut x = start.x;
            for (text, size, weight, ink) in words {
                let wide = self.paint.measure(cx, &text, size, weight).x.ceil();
                if x > start.x && x + wide > end {
                    (x, y) = (start.x, y + LEGEND_LINE);
                }
                let at = rect(x, y, wide + 1.0, LEGEND_LINE);
                self.paint.text(cx, &text, at, 0.0, (size, weight, ink));
                x += wide + LEGEND_SPACE;
            }
            y += LEGEND_LINE;
        }
        self.paint_study_legend(cx, look, y + 2.0);
    }

    /// In the row of the corners, between them: in one line, else in two. Says whether it fits.
    fn paint_legend_beside(&mut self, cx: &mut Cx2d, look: &Look) -> bool {
        if self.corners[0] <= 0.0 {
            return false;
        }
        let [left, right] = self.corner_widths;
        let start = self.plot.pos.x + left + LEGEND_SPACE;
        let end = self.plot.pos.x + self.plot.size.x - (right - PRICE_AXIS).max(0.0);
        let room = end - LEGEND_SPACE - start;
        let (first, second) = (self.legend_words(look), self.quote_words(look));
        let hovered = first.iter().any(|word| word.0 == "V");
        let one = self.words_width(cx, &first);
        let two = self.words_width(cx, &second);
        // The volume of a candle under the pointer must not change the lines.
        let volume = if hovered { 0.0 } else { VOLUME_ROOM };
        // The chart begins one pixel lower than its corners.
        let middle = self.plot.pos.y + (self.corners[0] - 1.0) * 0.5 - 1.0;
        let lines = if one + two + volume <= room {
            let all: Vec<Word> = first.into_iter().chain(second).collect();
            vec![(all, middle - LEGEND_LINE * 0.5)]
        } else if one.max(two) <= room && self.corners[0] >= LEGEND_LINE * 2.0 {
            if second.is_empty() {
                vec![(first, middle - LEGEND_LINE * 0.5)]
            } else {
                let (upper, lower) = two_lines(middle);
                vec![(first, upper), (second, lower)]
            }
        } else if self.corners[0] >= LEGEND_LINE * 2.0 {
            // A narrow chart: the prices above, the change and as many quotes as fit below.
            let mut prices = first;
            let change = prices.iter().position(|word| word.0.ends_with('%'));
            let rest = prices.split_off(change.unwrap_or(prices.len()));
            let mut below: Vec<Word> = rest.into_iter().take(1).chain(second).collect();
            while self.words_width(cx, &below) > room && below.len() > 2 {
                below.truncate(below.len() - 2);
            }
            if self
                .words_width(cx, &prices)
                .max(self.words_width(cx, &below))
                > room
            {
                return false;
            }
            let (upper, lower) = two_lines(middle);
            vec![(prices, upper), (below, lower)]
        } else {
            return false;
        };
        for (words, y) in lines {
            let mut x = start;
            for (text, size, weight, ink) in words {
                let wide = self.paint.measure(cx, &text, size, weight).x.ceil();
                let at = rect(x, y, wide + 1.0, LEGEND_LINE);
                self.paint.text(cx, &text, at, 0.0, (size, weight, ink));
                x += wide + BESIDE_SPACE;
            }
        }
        true
    }

    fn words_width(&mut self, cx: &mut Cx2d, words: &[Word]) -> f64 {
        let wide = |word: &Word| {
            let text = self.paint.measure(cx, &word.0, word.1, word.2);
            text.x.ceil() + BESIDE_SPACE
        };
        words.iter().map(wide).sum()
    }

    /// A line through the whole plot at `at`, whole or in pieces.
    pub(super) fn rule(
        &mut self,
        cx: &mut Cx2d,
        line: &LineLook,
        upright: bool,
        at: f64,
        ink: Rgba,
    ) {
        let plot = self.plot;
        let span = if upright {
            (plot.pos.y, plot.size.y)
        } else {
            (plot.pos.x, plot.size.x)
        };
        self.rule_in(cx, line, upright, at, ink, span);
    }

    /// A line of the given look along part of the chart: `span` is its start and length.
    pub(super) fn rule_in(
        &mut self,
        cx: &mut Cx2d,
        line: &LineLook,
        upright: bool,
        at: f64,
        ink: Rgba,
        span: (f64, f64),
    ) {
        let pixels = Pixels::new(cx);
        let thick = pixels.snap(line.width).max(pixels.size);
        let across = pixels.snap(at - thick * 0.5);
        let (start, whole) = span;
        let place = |from: f64, long: f64| {
            if upright {
                rect(across, start + from, thick, long)
            } else {
                rect(start + from, across, long, thick)
            }
        };
        // Drawn inside its own span, which may be an indicator pane below the candles.
        let end = start + whole;
        let put = |this: &mut Self, cx: &mut Cx2d, at: Rect| {
            let (from, to) = if upright {
                (at.pos.y, (at.pos.y + at.size.y).min(end))
            } else {
                (at.pos.x, (at.pos.x + at.size.x).min(end))
            };
            if to <= from {
                return;
            }
            let at = if upright {
                rect(at.pos.x, from, at.size.x, to - from)
            } else {
                rect(from, at.pos.y, to - from, at.size.y)
            };
            this.draw_mark.color = color(ink);
            this.draw_mark.draw_abs(cx, at);
        };
        if line.dashes == Dashes::Solid {
            return put(self, cx, place(0.0, whole));
        }
        let pattern = line.dashes.pattern(line.width);
        let (mut from, mut drawn) = (0.0, true);
        for long in pattern.iter().cycle() {
            if from >= whole {
                break;
            }
            let long = pixels.snap(*long).max(pixels.size);
            if drawn {
                put(self, cx, place(from, long));
            }
            drawn = !drawn;
            from += long;
        }
    }
}

/// A CSS cursor of the chart's small `+`: thin lines of `colour`, `size` points long.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn pointer_css(colour: Rgba, size: f64) -> String {
    // An odd size puts the lines on whole pixels, with the hot spot in the middle.
    let size = (size.round() as i64).clamp(5, 63) | 1;
    let half = size as f64 / 2.0;
    let hot = size / 2;
    let byte = |part: f32| (part.clamp(0.0, 1.0) * 255.0).round() as u8;
    let hex = format!(
        "%23{:02x}{:02x}{:02x}",
        byte(colour[0]),
        byte(colour[1]),
        byte(colour[2])
    );
    let opacity = colour[3].clamp(0.0, 1.0);
    // The same plus at one and at two device pixels per point: a screen with more pixels
    // takes the larger picture, so the lines stay sharp instead of being stretched.
    let picture = |scale: i64| {
        let side = size * scale;
        format!(
            "url(\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='{side}' \
             height='{side}' viewBox='0 0 {size} {size}'%3E%3Cpath d='M{half} 0v{size}M0 \
             {half}h{size}' stroke='{hex}' stroke-opacity='{opacity}'/%3E%3C/svg%3E\")"
        )
    };
    let (one, two) = (picture(1), picture(2));
    // The browser takes the first line it understands.
    [
        format!("image-set({one} 1x, {two} 2x) {hot} {hot}, crosshair"),
        format!("-webkit-image-set({one} 1x, {two} 2x) {hot} {hot}, crosshair"),
        format!("{one} {hot} {hot}, crosshair"),
    ]
    .join("\n")
}

#[cfg(test)]
mod tests {
    use super::grouped;

    #[test]
    fn volumes_are_grouped() {
        assert_eq!(grouped(1_234_567.5), "1,234,567.5");
        assert_eq!(grouped(100.0), "100");
        assert_eq!(grouped(0.125), "0.125");
    }

    #[test]
    fn pointer_css_draws_the_settings_plus_centred_on_whole_pixels() {
        let css = super::pointer_css([1.0, 0.0, 0.5, 1.0], 12.0);
        assert!(css.contains("width='13'"));
        assert!(css.contains("width='26'"));
        assert!(css.contains("viewBox='0 0 13 13'"));
        assert!(css.contains("%23ff0080"));
        assert!(css.contains("M6.5 0v13M0 6.5h13"));
        assert!(css.starts_with("image-set("));
        assert!(css.ends_with(") 6 6, crosshair"));
        assert_eq!(css.lines().count(), 3);
    }
}
