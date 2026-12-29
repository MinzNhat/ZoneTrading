//! Picks a day on a month calendar and a time of day, like the date and time fields of
//! TradingView: arrows step through the months, a click picks a day, the hour and minute have
//! their own steppers (and follow the mouse wheel). The value is seconds since 1970 read as a
//! wall clock; the caller decides which zone that clock is in.
use super::{
    paint::{Painter, Weight},
    rect, DrawBox, Icon,
};
use crate::tokens::{alpha, Theme, CLEAR, WHITE};
use makepad_widgets::*;

const HEAD: f64 = 30.0;
const DAYS: f64 = 22.0;
const CELL: f64 = 30.0;
const GAP: f64 = 8.0;
const TIME: f64 = 32.0;
const FOOT: f64 = 30.0;
/// Its whole height.
pub const DATE_TIME_HEIGHT: f64 = HEAD + DAYS + CELL * 6.0 + GAP + TIME + GAP + FOOT;

script_mod! {
    use mod.prelude.widgets_internal.*
    use mod.widgets.*

    mod.widgets.ZtDateTimeBase = #(ZtDateTime::register_widget(vm))
    mod.widgets.ZtDateTime = set_type_default() do mod.widgets.ZtDateTimeBase{
        width: Fill
        height: #(DATE_TIME_HEIGHT)
    }
}

/// What the date and time picker reports.
#[derive(Clone, Debug, Default)]
pub enum ZtDateTimeAction {
    /// The chosen moment, as seconds of the wall clock.
    Picked(i64),
    /// The moment was cleared.
    Cleared,
    /// Nothing happened.
    #[default]
    None,
}

/// Days since 1970-01-01 of a civil date (proleptic Gregorian).
pub fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let month = i64::from(month);
    let doy = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The civil date of a count of days since 1970-01-01.
pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

fn month_days(year: i64, month: u32) -> u32 {
    let next = if month == 12 {
        days_from_civil(year + 1, 1, 1)
    } else {
        days_from_civil(year, month + 1, 1)
    };
    (next - days_from_civil(year, month, 1)) as u32
}

#[derive(Clone, Copy, PartialEq)]
enum Spot {
    Back,
    Forth,
    Day(i64),
    HourDown,
    HourUp,
    MinuteDown,
    MinuteUp,
    Hour,
    Minute,
    Now,
    Clear,
    Apply,
}

#[derive(Script, ScriptHook, Widget)]
pub struct ZtDateTime {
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
    /// The month shown: its first day, in days since 1970.
    #[rust]
    shown: (i64, u32),
    /// The chosen day, in days since 1970, and the minute of that day.
    #[rust]
    day: Option<i64>,
    #[rust]
    minute: i64,
    #[rust]
    pointed: Option<Spot>,
    #[rust]
    spots: Vec<(Rect, Spot)>,
    /// Where the picker was laid out when its spots were drawn; a popover may show it
    /// elsewhere, so a pointer is read against where it really is.
    #[rust]
    drawn_at: DVec2,
    /// The weekday initials from Monday, and the words of the buttons.
    #[rust]
    words: Option<([String; 7], [String; 3])>,
    /// Today in days since 1970, as the caller's clock has it.
    #[rust]
    today: Option<i64>,
}

impl ZtDateTime {
    fn words(&self) -> ([String; 7], [String; 3]) {
        self.words.clone().unwrap_or_else(|| {
            (
                ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"].map(String::from),
                ["Now", "Clear", "Apply"].map(String::from),
            )
        })
    }

    fn set(&mut self, seconds: Option<i64>, today: i64) {
        self.today = Some(today);
        match seconds {
            Some(at) => {
                let day = at.div_euclid(86_400);
                self.day = Some(day);
                self.minute = at.rem_euclid(86_400) / 60;
                let (year, month, _) = civil_from_days(day);
                self.shown = (year, month);
            }
            None => {
                self.day = None;
                let (year, month, _) = civil_from_days(today);
                self.shown = (year, month);
            }
        }
    }

    fn value(&self) -> Option<i64> {
        Some(self.day? * 86_400 + self.minute * 60)
    }

    fn step_month(&mut self, by: i32) {
        let (year, month) = self.shown;
        let index = year * 12 + i64::from(month) - 1 + i64::from(by);
        self.shown = (index.div_euclid(12), (index.rem_euclid(12) + 1) as u32);
    }

    fn press(&mut self, cx: &mut Cx, spot: Spot) {
        match spot {
            Spot::Back => self.step_month(-1),
            Spot::Forth => self.step_month(1),
            Spot::Day(day) => {
                self.day = Some(day);
                let (year, month, _) = civil_from_days(day);
                self.shown = (year, month);
            }
            Spot::HourDown => self.minute = (self.minute - 60).rem_euclid(1440),
            Spot::HourUp => self.minute = (self.minute + 60).rem_euclid(1440),
            Spot::MinuteDown => self.minute = (self.minute - 1).rem_euclid(1440),
            Spot::MinuteUp => self.minute = (self.minute + 1).rem_euclid(1440),
            Spot::Hour | Spot::Minute => {}
            Spot::Now => {
                let now = Cx::time_now() as i64;
                let today = self.today.unwrap_or(now.div_euclid(86_400));
                self.day = Some(today);
                let (year, month, _) = civil_from_days(today);
                self.shown = (year, month);
            }
            Spot::Clear => {
                self.day = None;
                cx.widget_action(self.uid, ZtDateTimeAction::Cleared);
            }
            Spot::Apply => {
                if self.day.is_none() {
                    self.day = self.today;
                }
                if let Some(at) = self.value() {
                    cx.widget_action(self.uid, ZtDateTimeAction::Picked(at));
                }
            }
        }
        self.redraw(cx);
    }

    fn spot_at(&self, cx: &Cx, at: DVec2) -> Option<Spot> {
        let at = at - self.draw_area.area().rect(cx).pos + self.drawn_at;
        self.spots
            .iter()
            .find(|(place, _)| place.contains(at))
            .map(|(_, spot)| *spot)
    }
}

impl Widget for ZtDateTime {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, _scope: &mut Scope<'_, '_>) {
        match event.hits(cx, self.draw_area.area()) {
            Hit::FingerHoverIn(hover) | Hit::FingerHoverOver(hover) => {
                let spot = self.spot_at(cx, hover.abs);
                if spot.is_some() {
                    cx.set_cursor(MouseCursor::Hand);
                }
                if spot != self.pointed {
                    self.pointed = spot;
                    self.redraw(cx);
                }
            }
            Hit::FingerHoverOut(_) => {
                self.pointed = None;
                self.redraw(cx);
            }
            Hit::FingerScroll(scroll) => {
                let step = if scroll.scroll.y > 0.0 { -1 } else { 1 };
                match self.spot_at(cx, scroll.abs) {
                    Some(Spot::Hour | Spot::HourDown | Spot::HourUp) => {
                        self.minute = (self.minute + 60 * step).rem_euclid(1440);
                    }
                    Some(Spot::Minute | Spot::MinuteDown | Spot::MinuteUp) => {
                        self.minute = (self.minute + step).rem_euclid(1440);
                    }
                    _ => self.step_month(step as i32),
                }
                self.redraw(cx);
            }
            Hit::FingerUp(press) if press.is_over && !press.cancelled => {
                if let Some(spot) = self.spot_at(cx, press.abs) {
                    self.press(cx, spot);
                }
            }
            _ => {}
        }
    }

    fn draw_walk(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        _scope: &mut Scope<'_, '_>,
        mut walk: Walk,
    ) -> DrawStep {
        walk.height = Size::Fixed(DATE_TIME_HEIGHT);
        let look = Theme::current(cx).palette();
        let at = cx.walk_turtle(walk);
        self.draw_area.draw_abs(cx, at);
        self.drawn_at = at.pos;
        self.paint.layer(cx);
        self.spots.clear();
        let (days, buttons) = self.words();
        let width = at.size.x;
        let (x, mut y) = (at.pos.x, at.pos.y);
        let today = self
            .today
            .unwrap_or((Cx::time_now() as i64).div_euclid(86_400));
        if self.shown == (0, 0) {
            let (year, month, _) = civil_from_days(self.day.unwrap_or(today));
            self.shown = (year, month);
        }
        let veil = alpha(look.foreground, 0.07);
        let lit = |spot: Spot, pointed: Option<Spot>| pointed == Some(spot);
        // The month and its arrows.
        let back = rect(x, y + 3.0, 24.0, 24.0);
        let forth = rect(x + width - 24.0, y + 3.0, 24.0, 24.0);
        for (place, spot, icon) in [
            (back, Spot::Back, Icon::ChevronLeft),
            (forth, Spot::Forth, Icon::ChevronRight),
        ] {
            if lit(spot, self.pointed) {
                self.paint.face(cx, place, veil, 5.0);
            }
            let mark = rect(place.pos.x + 5.0, place.pos.y + 5.0, 14.0, 14.0);
            self.paint.icon(cx, icon, mark, 1.6, look.foreground);
            self.spots.push((place, spot));
        }
        let (year, month) = self.shown;
        let title = format!("{month:02} / {year}");
        let title_at = rect(x, y, width, HEAD);
        self.paint.text(
            cx,
            &title,
            title_at,
            0.5,
            (12.0, Weight::Semibold, look.foreground),
        );
        y += HEAD;
        let column = width / 7.0;
        for (number, word) in days.iter().enumerate() {
            let place = rect(x + column * number as f64, y, column, DAYS);
            self.paint
                .text(cx, word, place, 0.5, (10.0, Weight::Medium, look.muted));
        }
        y += DAYS;
        // Six weeks from the Monday on or before the first of the month.
        let first = days_from_civil(year, month, 1);
        let weekday = (first + 3).rem_euclid(7);
        let start = first - weekday;
        let count = i64::from(month_days(year, month));
        for cell in 0..42 {
            let day = start + cell;
            let (row, col) = (cell / 7, cell % 7);
            let place = rect(
                x + column * col as f64 + 2.0,
                y + CELL * row as f64 + 2.0,
                column - 4.0,
                CELL - 4.0,
            );
            let inside = (first..first + count).contains(&day);
            let chosen = self.day == Some(day);
            if chosen {
                self.paint.face(cx, place, look.accent, 6.0);
            } else if lit(Spot::Day(day), self.pointed) {
                self.paint.face(cx, place, veil, 6.0);
            } else if day == today {
                self.paint.outlined(cx, place, CLEAR, 6.0, look.border);
            }
            let ink = if chosen {
                WHITE
            } else if inside {
                look.foreground
            } else {
                alpha(look.muted, 0.6)
            };
            let (_, _, number) = civil_from_days(day);
            self.paint.text(
                cx,
                &number.to_string(),
                place,
                0.5,
                (11.0, Weight::Regular, ink),
            );
            self.spots.push((place, Spot::Day(day)));
        }
        y += CELL * 6.0 + GAP;
        // The time: hours and minutes, each between its two arrows.
        let line = rect(x, y - GAP * 0.5, width, 0.0);
        self.paint.hairline(cx, line, &look);
        let (hour, minute) = (self.minute / 60, self.minute % 60);
        let piece = 98.0_f64.min((width - 16.0) * 0.5);
        let left = x + (width - piece * 2.0 - 16.0) * 0.5;
        for (number, (value, down, up, middle)) in [
            (hour, Spot::HourDown, Spot::HourUp, Spot::Hour),
            (minute, Spot::MinuteDown, Spot::MinuteUp, Spot::Minute),
        ]
        .into_iter()
        .enumerate()
        {
            let from = left + number as f64 * (piece + 16.0);
            let field = rect(from, y + 2.0, piece, TIME - 4.0);
            self.paint
                .outlined(cx, field, look.secondary, 6.0, look.border);
            let less = rect(from, y + 2.0, 26.0, TIME - 4.0);
            let more = rect(from + piece - 26.0, y + 2.0, 26.0, TIME - 4.0);
            for (place, spot, icon) in [(less, down, Icon::Minus), (more, up, Icon::Plus)] {
                if lit(spot, self.pointed) {
                    self.paint.face(cx, place, veil, 6.0);
                }
                let mark = rect(place.pos.x + 7.0, place.pos.y + 7.0, 12.0, 12.0);
                self.paint.icon(cx, icon, mark, 1.6, look.muted);
                self.spots.push((place, spot));
            }
            let words = rect(from + 26.0, y + 2.0, piece - 52.0, TIME - 4.0);
            self.paint.text(
                cx,
                &format!("{value:02}"),
                words,
                0.5,
                (13.0, Weight::Semibold, look.foreground),
            );
            self.spots.push((words, middle));
        }
        let colon = rect(left + piece, y, 16.0, TIME);
        self.paint
            .text(cx, ":", colon, 0.5, (13.0, Weight::Semibold, look.muted));
        y += TIME + GAP;
        // Now, Clear and Apply.
        let [now, clear, apply] = buttons;
        let mut right = x + width;
        let wide = |paint: &mut Painter, cx: &mut Cx2d<'_, '_>, text: &str| {
            paint.measure(cx, text, 11.0, Weight::Medium).x + 22.0
        };
        let apply_wide = wide(&mut self.paint, cx, &apply);
        right -= apply_wide;
        let apply_at = rect(right, y, apply_wide, FOOT - 2.0);
        let fill = if lit(Spot::Apply, self.pointed) {
            look.accent_hover
        } else {
            look.accent
        };
        self.paint.face(cx, apply_at, fill, 6.0);
        self.paint
            .text(cx, &apply, apply_at, 0.5, (11.0, Weight::Medium, WHITE));
        self.spots.push((apply_at, Spot::Apply));
        let clear_wide = wide(&mut self.paint, cx, &clear);
        right -= clear_wide + 6.0;
        let clear_at = rect(right, y, clear_wide, FOOT - 2.0);
        let now_wide = wide(&mut self.paint, cx, &now);
        let now_at = rect(x, y, now_wide, FOOT - 2.0);
        for (place, spot, text) in [(clear_at, Spot::Clear, &clear), (now_at, Spot::Now, &now)] {
            let fill = if lit(spot, self.pointed) { veil } else { CLEAR };
            self.paint.outlined(cx, place, fill, 6.0, look.border);
            self.paint.text(
                cx,
                text,
                place,
                0.5,
                (11.0, Weight::Medium, look.foreground),
            );
            self.spots.push((place, spot));
        }
        DrawStep::done()
    }
}

impl ZtDateTimeRef {
    /// Shows `seconds` (or today with nothing chosen), in the zone the caller reads them in.
    pub fn show(&self, cx: &mut Cx, seconds: Option<i64>, today: i64) {
        if let Some(mut inner) = self.borrow_mut() {
            inner.set(seconds, today);
            inner.redraw(cx);
        }
    }

    /// The weekday initials from Monday, and the words of Now, Clear and Apply.
    pub fn set_words(&self, days: [String; 7], buttons: [String; 3]) {
        if let Some(mut inner) = self.borrow_mut() {
            inner.words = Some((days, buttons));
        }
    }

    pub fn picked(&self, actions: &Actions) -> Option<ZtDateTimeAction> {
        let item = actions.find_widget_action(self.widget_uid())?;
        match item.cast() {
            ZtDateTimeAction::None => None,
            other => Some(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_days_go_both_ways() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(
            civil_from_days(days_from_civil(2026, 12, 22)),
            (2026, 12, 22)
        );
        assert_eq!(civil_from_days(days_from_civil(2024, 2, 29)), (2024, 2, 29));
        assert_eq!(month_days(2024, 2), 29);
        assert_eq!(month_days(2026, 2), 28);
        // 2026-12-21 is a Monday.
        assert_eq!((days_from_civil(2026, 12, 21) + 3).rem_euclid(7), 0);
    }
}
