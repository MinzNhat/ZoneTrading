//! The profit calendar of the History tab: closed trades added up per day of a month, or per
//! month of a year, as trading apps show them. Days are UTC days, as the chart's times.
use makepad_widgets::*;
use zt_ui::{
    components::{rect, DrawBox, Icon, Painter, Weight},
    tokens::{alpha, Palette, Rgba, Theme},
};

const WEEKDAYS: f64 = 18.0;
const GAP: f64 = 3.0;
const DAY: i64 = 86_400;

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.ProfitCalendarBase = #(ProfitCalendar::register_widget(vm))
        mod.widgets.ProfitCalendar = set_type_default() do mod.widgets.ProfitCalendarBase{
            width: Fill height: Fill
        }
    }
}
use dsl::script_mod as calendar_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    calendar_script_mod(vm);
}

#[derive(Clone, Debug, Default)]
pub enum CalendarAction {
    /// The trades closed from the first second until before the last are wanted in the list.
    Range(i64, i64),
    #[default]
    None,
}

#[derive(Clone, Copy, PartialEq)]
enum Spot {
    Back,
    Next,
    Month,
    Year,
    Range,
    /// A day or a month, from its first second until before the next.
    Cell(i64, i64),
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum View {
    #[default]
    Month,
    Year,
    Range,
}

/// What a period came to.
#[derive(Default)]
struct Figures {
    sum: f64,
    count: usize,
    wins: usize,
    best: f64,
    worst: f64,
}

#[derive(Script, ScriptHook, Widget)]
pub struct ProfitCalendar {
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
    /// Close time and profit of each trade.
    #[rust]
    trades: Vec<(i64, f64)>,
    #[rust]
    vi: bool,
    #[rust]
    view: View,
    /// The history filter's period, when it has one.
    #[rust]
    range: Option<(i64, i64)>,
    /// The month shown, as year and month 1 to 12; 0 until the first trades come.
    #[rust]
    shown: (i64, u32),
    #[rust]
    spots: Vec<(Rect, Spot)>,
    /// Where the calendar was laid out when the spots were drawn; the popup may show it
    /// elsewhere, so a pointer is read against the place it is really shown.
    #[rust]
    drawn_at: DVec2,
    #[rust]
    hovered: Option<usize>,
}

/// Year, month 1 to 12 and day 1 to 31 of a count of days since 1970-01-01.
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// Days since 1970-01-01 of a date.
fn days_of(year: i64, month: u32, day: u32) -> i64 {
    let year = year - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let yoe = year.rem_euclid(400);
    let month = i64::from(month);
    let doy = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn next_month((year, month): (i64, u32)) -> (i64, u32) {
    if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    }
}

/// `+1.2k`, `-35.40`: short enough for a cell.
fn amount(value: f64) -> String {
    let sign = if value > 0.0 {
        "+"
    } else if value < 0.0 {
        "-"
    } else {
        ""
    };
    let size = value.abs();
    match size {
        s if s >= 1_000_000.0 => format!("{sign}{:.1}M", s / 1_000_000.0),
        s if s >= 10_000.0 => format!("{sign}{:.1}k", s / 1_000.0),
        s => format!("{sign}{s:.2}"),
    }
}

const MONTHS_EN: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const SHORT_EN: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

impl ProfitCalendar {
    fn month_name(&self, month: u32, short: bool) -> String {
        let index = (month.clamp(1, 12) - 1) as usize;
        match (self.vi, short) {
            (true, true) => format!("Th{month}"),
            (true, false) => format!("Tháng {month}"),
            (false, true) => SHORT_EN[index].to_string(),
            (false, false) => MONTHS_EN[index].to_string(),
        }
    }

    fn words(&self, en: &'static str, vi: &'static str) -> &'static str {
        if self.vi {
            vi
        } else {
            en
        }
    }

    /// Profit and number of trades closed in `[from, to)`.
    fn total(&self, from: i64, to: i64) -> (f64, usize) {
        self.trades
            .iter()
            .filter(|(at, _)| *at >= from && *at < to)
            .fold((0.0, 0), |(sum, count), (_, profit)| {
                (sum + profit, count + 1)
            })
    }

    /// Totals of `[from, to)`, with its best and worst day.
    fn figures(&self, from: i64, to: i64) -> Figures {
        let mut figures = Figures::default();
        let mut by_day: std::collections::BTreeMap<i64, f64> = Default::default();
        for (at, profit) in self.trades.iter().filter(|(at, _)| *at >= from && *at < to) {
            figures.sum += profit;
            figures.count += 1;
            figures.wins += usize::from(*profit > 0.0);
            *by_day.entry(at.div_euclid(DAY)).or_default() += profit;
        }
        figures.best = by_day.values().copied().fold(0.0, f64::max);
        figures.worst = by_day.values().copied().fold(0.0, f64::min);
        figures
    }

    /// The spot under a pointer at `point` on screen, with the calendar shown at `shown`.
    fn spot_at(&self, point: Vec2d, shown: Rect) -> Option<usize> {
        let local = point - shown.pos + self.drawn_at;
        self.spots.iter().position(|(at, _)| at.contains(local))
    }

    fn press(&mut self, cx: &mut Cx, spot: Spot) {
        match spot {
            Spot::Back | Spot::Next => {
                let forward = spot == Spot::Next;
                let (year, month) = self.shown;
                self.shown = match (self.view == View::Year, forward) {
                    (true, true) => (year + 1, month),
                    (true, false) => (year - 1, month),
                    (false, true) => next_month(self.shown),
                    (false, false) if month == 1 => (year - 1, 12),
                    (false, false) => (year, month - 1),
                };
            }
            Spot::Month => self.view = View::Month,
            Spot::Year => self.view = View::Year,
            Spot::Range => self.view = View::Range,
            Spot::Cell(from, to) => {
                cx.widget_action(self.uid, CalendarAction::Range(from, to));
            }
        }
        self.redraw(cx);
    }

    /// One cell: its label at the top left, the profit in the middle, the count below.
    #[allow(clippy::too_many_arguments)]
    fn cell(
        &mut self,
        cx: &mut Cx2d,
        at: Rect,
        label: &str,
        (profit, count): (f64, usize),
        biggest: f64,
        today: bool,
        hovered: bool,
    ) {
        let look = Theme::current(cx).palette();
        let ink = if profit > 0.0 { look.up } else { look.down };
        let ground: Rgba = if count == 0 {
            alpha(look.foreground, if hovered { 0.05 } else { 0.025 })
        } else {
            // Stronger for bigger days, as the old apps' heat calendars.
            let part = (profit.abs() / biggest.max(f64::EPSILON)).clamp(0.0, 1.0) as f32;
            alpha(ink, 0.10 + 0.22 * part + if hovered { 0.06 } else { 0.0 })
        };
        let line = if today { look.accent } else { ground };
        self.paint.outlined(cx, at, ground, 4.0, line);
        let small = (10.0, Weight::Regular, look.muted);
        self.paint.text(
            cx,
            label,
            rect(at.pos.x + 5.0, at.pos.y + 2.0, at.size.x - 10.0, 14.0),
            0.0,
            small,
        );
        if count == 0 {
            return;
        }
        let room = at.size.y - 16.0;
        let big = if at.size.y >= 46.0 { 12.0 } else { 11.0 };
        let middle = rect(
            at.pos.x + 3.0,
            at.pos.y + 14.0,
            at.size.x - 6.0,
            room * 0.55,
        );
        self.paint.text(
            cx,
            &amount(profit),
            middle,
            0.5,
            (big, Weight::Semibold, ink),
        );
        if at.size.y >= 40.0 {
            let trades = if at.size.x < 76.0 {
                // A phone's narrow cell: the number alone.
                count.to_string()
            } else if count == 1 {
                self.words("1 trade", "1 lệnh").to_string()
            } else if self.vi {
                format!("{count} lệnh")
            } else {
                format!("{count} trades")
            };
            let below = rect(
                at.pos.x + 3.0,
                middle.pos.y + middle.size.y,
                at.size.x - 6.0,
                13.0,
            );
            self.paint.text(cx, &trades, below, 0.5, small);
        }
    }

    /// Paints the calendar navigation arrows, period title, and Month/Year/Range switcher.
    fn draw_header(&mut self, cx: &mut Cx2d, ctx: &CalendarPaintCtx<'_>, year: i64, month: u32) {
        let lit = |index: usize| ctx.hovered == Some(index);
        let y = ctx.inner.pos.y;
        let mut x = ctx.inner.pos.x;
        let arrows = self.view != View::Range;
        if arrows {
            for (icon, spot) in [
                (Icon::ChevronLeft, Spot::Back),
                (Icon::ChevronRight, Spot::Next),
            ] {
                let place = rect(x, y + 3.0, 24.0, 24.0);
                let index = self.spots.len();
                let ground = if lit(index) {
                    alpha(ctx.look.foreground, 0.08)
                } else {
                    alpha(ctx.look.foreground, 0.03)
                };
                self.paint.face(cx, place, ground, 5.0);
                let mark = rect(place.pos.x + 5.0, place.pos.y + 5.0, 14.0, 14.0);
                self.paint.icon(cx, icon, mark, 1.7, ctx.look.foreground);
                self.spots.push((place, spot));
                x += 28.0;
            }
        }
        let title = match self.view {
            View::Year => year.to_string(),
            View::Month => format!("{} {year}", self.month_name(month, false)),
            View::Range => {
                let (fy, fm, fd) = civil(ctx.from.div_euclid(DAY));
                let (ty, tm, td) = civil((ctx.to - 1).div_euclid(DAY));
                format!("{fd:02}/{fm:02}/{fy} – {td:02}/{tm:02}/{ty}")
            }
        };
        let views: Vec<(&str, Spot, View)> = [
            (self.words("Month", "Tháng"), Spot::Month, View::Month),
            (self.words("Year", "Năm"), Spot::Year, View::Year),
            (self.words("Range", "Khoảng chọn"), Spot::Range, View::Range),
        ]
        .into_iter()
        .filter(|one| one.2 != View::Range || self.range.is_some())
        .collect();
        let segment = if ctx.narrow { 62.0 } else { 78.0 };
        let group_w = segment * views.len() as f64 + 4.0;
        let group = rect(
            ctx.inner.pos.x + ctx.inner.size.x - group_w,
            y + 2.0,
            group_w,
            26.0,
        );
        self.paint
            .face(cx, group, alpha(ctx.look.foreground, 0.04), 6.0);
        let title_room = (group.pos.x - x - 12.0).max(40.0);
        self.paint.text(
            cx,
            &title,
            rect(x + 4.0, y, title_room, 30.0),
            0.0,
            (13.0, Weight::Semibold, ctx.look.foreground),
        );
        for (index, (label, spot, view)) in views.into_iter().enumerate() {
            let place = rect(
                group.pos.x + 2.0 + index as f64 * segment,
                group.pos.y + 2.0,
                segment,
                22.0,
            );
            let at_index = self.spots.len();
            let on = self.view == view;
            if on {
                self.paint.face(cx, place, ctx.look.surface, 5.0);
                self.paint
                    .outlined(cx, place, ctx.look.surface, 5.0, ctx.look.border);
            } else if lit(at_index) {
                self.paint
                    .face(cx, place, alpha(ctx.look.foreground, 0.05), 5.0);
            }
            let ink = if on {
                ctx.look.foreground
            } else {
                ctx.look.muted
            };
            self.paint
                .text(cx, label, place, 0.5, (10.5, Weight::Medium, ink));
            self.spots.push((place, spot));
        }
    }

    /// Paints the period's summary statistic cards (Net P&L, Trades, Win rate, Best/Worst day).
    fn draw_summary_cards(&mut self, cx: &mut Cx2d, ctx: &CalendarPaintCtx<'_>, stats_top: f64) {
        let stats = self.figures(ctx.from, ctx.to);
        let cards = if ctx.narrow { 3 } else { 5 };
        let card_w = (ctx.inner.size.x - GAP * 2.0 * (cards - 1) as f64) / cards as f64;
        let money = |value: f64| (amount(value), sign_ink(ctx.look, value));
        let rows: Vec<(&str, (String, Rgba))> = vec![
            (self.words("Net P&L", "Lãi/lỗ ròng"), money(stats.sum)),
            (
                self.words("Trades", "Số lệnh"),
                (stats.count.to_string(), ctx.look.foreground),
            ),
            (
                self.words("Win rate", "Tỉ lệ thắng"),
                (
                    if stats.count == 0 {
                        "—".to_string()
                    } else {
                        format!("{:.0}%", stats.wins as f64 * 100.0 / stats.count as f64)
                    },
                    ctx.look.foreground,
                ),
            ),
            (self.words("Best day", "Ngày tốt nhất"), money(stats.best)),
            (self.words("Worst day", "Ngày tệ nhất"), money(stats.worst)),
        ];
        for (index, (label, (value, ink))) in rows.into_iter().take(cards).enumerate() {
            let place = rect(
                ctx.inner.pos.x + index as f64 * (card_w + GAP * 2.0),
                stats_top,
                card_w,
                46.0,
            );
            self.paint.outlined(
                cx,
                place,
                alpha(ctx.look.foreground, 0.025),
                6.0,
                ctx.look.border,
            );
            let small = (10.0, Weight::Regular, ctx.look.muted);
            self.paint.text(
                cx,
                label,
                rect(place.pos.x + 10.0, place.pos.y + 6.0, card_w - 20.0, 14.0),
                0.0,
                small,
            );
            self.paint.text(
                cx,
                &value,
                rect(place.pos.x + 10.0, place.pos.y + 21.0, card_w - 20.0, 20.0),
                0.0,
                (14.0, Weight::Semibold, ink),
            );
        }
    }

    /// Paints the day-by-week or month grid and records clickable cell spots.
    fn draw_grid(&mut self, cx: &mut Cx2d, ctx: &CalendarPaintCtx<'_>, grid_top: f64) {
        let lit = |index: usize| ctx.hovered == Some(index);
        let days = (ctx.to - ctx.from).div_euclid(DAY);
        let by_months = self.view == View::Year || (self.view == View::Range && days > 98);
        let mut cells: Vec<(String, i64, i64)> = Vec::new();
        let mut lead = 0usize;
        if by_months {
            let (mut cy, mut cm, _) = civil(ctx.from.div_euclid(DAY));
            loop {
                let start = (days_of(cy, cm, 1) * DAY).max(ctx.from);
                let (ny, nm) = next_month((cy, cm));
                let end = (days_of(ny, nm, 1) * DAY).min(ctx.to);
                if start >= ctx.to {
                    break;
                }
                let label = if self.view == View::Year {
                    self.month_name(cm, true)
                } else {
                    format!("{} {cy}", self.month_name(cm, true))
                };
                cells.push((label, start, end));
                (cy, cm) = (ny, nm);
                if cells.len() >= 36 {
                    break;
                }
            }
        } else {
            let first = ctx.from.div_euclid(DAY);
            let last = (ctx.to - 1).div_euclid(DAY);
            lead = (first + 3).rem_euclid(7) as usize;
            for d in first..=last {
                let (_, m, day) = civil(d);
                let label = if self.view == View::Range && (day == 1 || d == first) {
                    format!("{day}/{m}")
                } else {
                    day.to_string()
                };
                cells.push((label, d * DAY, (d + 1) * DAY));
            }
        }
        let columns = if by_months {
            if ctx.narrow {
                3
            } else {
                4
            }
        } else {
            7
        };
        let mut top = grid_top;
        if !by_months {
            let names: [&str; 7] = if self.vi {
                ["T2", "T3", "T4", "T5", "T6", "T7", "CN"]
            } else {
                ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
            };
            let cw = (ctx.inner.size.x - GAP * 6.0) / 7.0;
            for (column, name) in names.iter().enumerate() {
                let place = rect(
                    ctx.inner.pos.x + column as f64 * (cw + GAP),
                    top,
                    cw,
                    WEEKDAYS,
                );
                self.paint
                    .text(cx, name, place, 0.5, (10.0, Weight::Medium, ctx.look.muted));
            }
            top += WEEKDAYS + 4.0;
        }
        let slots = lead + cells.len();
        let rows_n = slots.div_ceil(columns).max(1);
        let cw = (ctx.inner.size.x - GAP * (columns - 1) as f64) / columns as f64;
        let ch = ((ctx.inner.pos.y + ctx.inner.size.y - top - GAP * (rows_n - 1) as f64)
            / rows_n as f64)
            .max(28.0);
        let totals: Vec<(f64, usize)> = cells.iter().map(|one| self.total(one.1, one.2)).collect();
        let biggest = totals.iter().map(|one| one.0.abs()).fold(0.0, f64::max);
        for (index, (label, start, end)) in cells.into_iter().enumerate() {
            let slot = lead + index;
            let place = rect(
                ctx.inner.pos.x + (slot % columns) as f64 * (cw + GAP),
                top + (slot / columns) as f64 * (ch + GAP),
                cw,
                ch,
            );
            let spot_index = self.spots.len();
            let current = ctx.now >= start && ctx.now < end;
            self.cell(
                cx,
                place,
                &label,
                totals[index],
                biggest,
                current,
                lit(spot_index),
            );
            self.spots.push((place, Spot::Cell(start, end)));
        }
    }
}

/// Shared read-only layout, palette, and period bounds for painting `ProfitCalendar`.
struct CalendarPaintCtx<'a> {
    inner: Rect,
    look: &'a Palette,
    narrow: bool,
    hovered: Option<usize>,
    from: i64,
    to: i64,
    now: i64,
}

impl Widget for ProfitCalendar {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, _scope: &mut Scope) {
        match event.hits(cx, self.draw_area.area()) {
            Hit::FingerHoverIn(hover) | Hit::FingerHoverOver(hover) => {
                let over = self.spot_at(hover.abs, hover.rect);
                cx.set_cursor(match over {
                    Some(_) => MouseCursor::Hand,
                    None => MouseCursor::Default,
                });
                if over != self.hovered {
                    self.hovered = over;
                    self.redraw(cx);
                }
            }
            Hit::FingerHoverOut(_) if self.hovered.is_some() => {
                self.hovered = None;
                self.redraw(cx);
            }
            Hit::FingerUp(press) if press.is_over && !press.cancelled => {
                if let Some(index) = self.spot_at(press.abs, press.rect) {
                    let spot = self.spots[index].1;
                    self.press(cx, spot);
                }
            }
            _ => {}
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, _scope: &mut Scope, walk: Walk) -> DrawStep {
        let at = cx.walk_turtle(walk);
        self.draw_area.color = vec4(0.0, 0.0, 0.0, 0.0);
        self.draw_area.draw_abs(cx, at);
        self.drawn_at = at.pos;
        let look = Theme::current(cx).palette();
        let now = Cx::time_now() as i64;
        if self.shown.1 == 0 {
            let (year, month, _) = civil(now.div_euclid(DAY));
            self.shown = (year, month);
        }
        if self.view == View::Range && self.range.is_none() {
            self.view = View::Month;
        }
        self.spots.clear();
        let pad = 12.0;
        let inner = rect(
            at.pos.x + pad,
            at.pos.y + 8.0,
            at.size.x - pad * 2.0,
            at.size.y - 16.0,
        );
        let hovered = self.hovered;
        let narrow = inner.size.x < 520.0;

        // The period: a month, a year or the filter's range.
        let (year, month) = self.shown;
        let (from, to) = match (self.view, self.range) {
            (View::Year, _) => (days_of(year, 1, 1) * DAY, days_of(year + 1, 1, 1) * DAY),
            (View::Range, Some(range)) => range,
            _ => {
                let (ny, nm) = next_month(self.shown);
                (days_of(year, month, 1) * DAY, days_of(ny, nm, 1) * DAY)
            }
        };
        let ctx = CalendarPaintCtx {
            inner,
            look: &look,
            narrow,
            hovered,
            from,
            to,
            now,
        };

        // Head: arrows and the period's name, then the three views.
        self.draw_header(cx, &ctx, year, month);
        // The period's figures, as small cards.
        let stats_top = inner.pos.y + 38.0;
        self.draw_summary_cards(cx, &ctx, stats_top);
        // The cells: days by week, or months.
        let grid_top = stats_top + 46.0 + 12.0;
        self.draw_grid(cx, &ctx, grid_top);
        DrawStep::done()
    }
}

/// Green for a gain, red for a loss, muted for nothing.
fn sign_ink(look: &Palette, value: f64) -> Rgba {
    if value > 0.0 {
        look.up
    } else if value < 0.0 {
        look.down
    } else {
        look.muted
    }
}

impl ProfitCalendarRef {
    /// The trades as close times (seconds) and profits.
    pub fn set(&self, cx: &mut Cx, trades: Vec<(i64, f64)>, range: Option<(i64, i64)>, vi: bool) {
        if let Some(mut calendar) = self.borrow_mut() {
            if calendar.trades != trades || calendar.vi != vi || calendar.range != range {
                calendar.trades = trades;
                calendar.vi = vi;
                calendar.range = range;
                calendar.redraw(cx);
            }
        }
    }

    /// Opening on the filter's period when there is one.
    pub fn start_with_range(&self, cx: &mut Cx) {
        if let Some(mut calendar) = self.borrow_mut() {
            if calendar.range.is_some() {
                calendar.view = View::Range;
            }
            calendar.redraw(cx);
        }
    }

    pub fn range(&self, actions: &Actions) -> Option<(i64, i64)> {
        actions
            .filter_widget_actions_cast::<CalendarAction>(self.widget_uid())
            .find_map(|action| match action {
                CalendarAction::Range(from, to) => Some((from, to)),
                CalendarAction::None => None,
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_days_agree() {
        for days in [-1, 0, 59, 365, 11_016, 20_810, 20_811] {
            let (y, m, d) = civil(days);
            assert_eq!(days_of(y, m, d), days);
        }
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(days_of(2026, 12, 23), 20_810);
        // 1970-01-01 was a Thursday: Monday-first column 3.
        assert_eq!((days_of(2026, 12, 21) + 3).rem_euclid(7), 0);
    }

    #[test]
    fn amounts_fit_a_cell() {
        assert_eq!(amount(12.345), "+12.35");
        assert_eq!(amount(-35.4), "-35.40");
        assert_eq!(amount(12_500.0), "+12.5k");
        assert_eq!(amount(0.0), "0.00");
    }
}
