//! The rows of the bottom panel's Positions, Orders and History tabs: a header, one line per
//! item and the buttons at its right, like the old terminal's tables.
use makepad_widgets::{tip::TipAction, *};
use zt_ui::{
    components::{centered, rect, DrawBox, Icon, Painter, Weight},
    tokens::{alpha, Palette, Rgba, Theme},
};

const HEAD: f64 = 26.0;
const ROW: f64 = 28.0;
/// Rows with a second line, like the watchlist's name and description or news cards.
const TALL: f64 = 48.0;
const BUTTON: f64 = 24.0;
const EMPTY: f64 = 96.0;
/// A section header row (watchlist groups).
const SECTION: f64 = 22.0;

/// How far down the table the line under its first `rows` plain rows is.
pub fn line_after(rows: usize) -> f64 {
    HEAD + rows as f64 * ROW
}
/// The star column at the left of the watchlist.
const STAR: f64 = 30.0;

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.TradeTableBase = #(TradeTable::register_widget(vm))
        mod.widgets.TradeTable = set_type_default() do mod.widgets.TradeTableBase{
            width: Fill height: Fit
        }
    }
}
use dsl::script_mod as table_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    table_script_mod(vm);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tint {
    #[default]
    Plain,
    Muted,
    Up,
    Down,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    pub title: String,
    /// A share of the width left after the buttons.
    pub weight: f64,
    pub right: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Button {
    pub icon: Icon,
    pub tip: String,
    pub danger: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub cells: Vec<(String, Tint)>,
    pub buttons: Vec<Button>,
    /// A smaller second line under each cell.
    pub under: Vec<(String, Tint)>,
    /// A star at the left, filled when chosen: favourites of the watchlist.
    pub star: Option<bool>,
    /// Optional fetched PNG logo key (`"source|symbol"`) drawn beside the first column.
    pub logo_key: String,
    /// Optional monogram fallback when the remote PNG logo is still loading or unavailable.
    pub mark: String,
    pub mark_tint: Option<Rgba>,
    /// Render column 0 in medium weight (e.g. symbol names).
    pub bold_first: bool,
    /// Render tinted Up/Down numeric cells in medium weight (e.g. PnL).
    pub bold_tints: bool,
    /// Optional column index rendered as a compact tinted pill badge (e.g. BUY/SELL, Signal).
    pub badge_col: Option<usize>,
    /// Optional 3-column Market DOM volume bar fractions `(bid_frac, ask_frac)` in `0..=1`.
    pub dom_bars: Option<(f64, f64)>,
    /// Optional 3px vertical accent strip at the left edge (e.g. News impact).
    pub accent_bar: Option<Tint>,
    /// Section / day divider row (non-interactive, subtle secondary background).
    pub section_header: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum TableAction {
    Pressed(usize, usize),
    /// A press on a row beside its buttons.
    Row(usize),
    /// A press on a row's star.
    Star(usize),
    #[default]
    None,
}

/// Of rows stacked from `top` with these heights, the first and past the last that reach
/// between `from` and `to`; (0, 0) when none does.
fn rows_between(
    top: f64,
    heights: impl Iterator<Item = f64>,
    from: f64,
    to: f64,
) -> (usize, usize) {
    let (mut first, mut last, mut y) = (usize::MAX, 0, top);
    for (index, height) in heights.enumerate() {
        if y + height > from && y < to {
            first = first.min(index);
            last = index + 1;
        }
        y += height;
    }
    match first < last {
        true => (first, last),
        false => (0, 0),
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct TradeTable {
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
    columns: Vec<Column>,
    #[rust]
    rows: Vec<Row>,
    #[rust]
    empty: String,
    /// Buttons relative to the table: row and button.
    #[rust]
    spots: Vec<(Rect, (usize, usize))>,
    #[rust]
    pointed: Option<(usize, usize)>,
    #[rust]
    hovered_row: Option<usize>,
}

impl TradeTable {
    fn spot_at(&self, cx: &Cx, point: Vec2d) -> Option<(usize, usize)> {
        let point = point - self.draw_area.area().rect(cx).pos;
        let spot = self.spots.iter().find(|(place, _)| place.contains(point));
        spot.map(|(_, spot)| *spot)
    }

    fn row_height(&self) -> f64 {
        if self.rows.iter().any(|row| !row.under.is_empty()) {
            TALL
        } else {
            ROW
        }
    }

    /// The height a row is drawn at: section headers are shorter than the others.
    fn height_of(&self, row: &Row) -> f64 {
        if row.section_header {
            SECTION
        } else {
            self.row_height()
        }
    }

    fn row_at(&self, cx: &Cx, point: Vec2d) -> Option<usize> {
        let mut y = point.y - self.draw_area.area().rect(cx).pos.y - HEAD;
        if y < 0.0 {
            return None;
        }
        // Walk the rows as drawn, so the ones under a section header line up.
        for (index, row) in self.rows.iter().enumerate() {
            let tall = self.height_of(row);
            if y < tall {
                return Some(index);
            }
            y -= tall;
        }
        None
    }

    fn starred(&self) -> bool {
        self.rows.iter().any(|row| row.star.is_some())
    }

    fn on_star(&self, cx: &Cx, point: Vec2d) -> bool {
        self.starred() && point.x - self.draw_area.area().rect(cx).pos.x < STAR + 6.0
    }

    fn point_at(&mut self, cx: &mut Cx, spot: Option<(usize, usize)>, row: Option<usize>) {
        if spot == self.pointed && row == self.hovered_row {
            return;
        }
        let changed_spot = spot != self.pointed;
        self.pointed = spot;
        self.hovered_row = row;
        self.redraw(cx);
        if !changed_spot {
            return;
        }
        let tip = spot.and_then(|(row, button)| {
            let text = self.rows.get(row)?.buttons.get(button)?.tip.clone();
            let place = self.spots.iter().find(|(_, one)| Some(*one) == spot)?.0;
            Some((text, place))
        });
        let action = match tip {
            Some((text, place)) if !text.is_empty() => {
                let base = self.draw_area.area().rect(cx).pos;
                let anchor = Rect {
                    pos: place.pos + base,
                    size: place.size,
                };
                TipAction::HoverIn(text, anchor)
            }
            _ => TipAction::HoverOut,
        };
        cx.widget_action(self.uid, action);
    }

    fn places(&self, area: Rect, buttons: usize) -> Vec<(f64, f64)> {
        let star = if self.starred() { STAR } else { 0.0 };
        let room = (area.size.x - 16.0 - star - buttons as f64 * (BUTTON + 2.0)).max(0.0);
        let total: f64 = self
            .columns
            .iter()
            .map(|one| one.weight)
            .sum::<f64>()
            .max(1.0);
        let mut left = area.pos.x + 8.0 + star;
        self.columns
            .iter()
            .map(|one| {
                let wide = room * one.weight / total;
                let place = (left, wide);
                left += wide;
                place
            })
            .collect()
    }

    /// Paints the table header row, its separator, and the empty-state message when there are no rows.
    fn draw_header_and_empty(&mut self, cx: &mut Cx2d, ctx: &TablePaintCtx<'_>, is_dom: bool) {
        let head_bg = rect(ctx.area.pos.x, ctx.area.pos.y, ctx.area.size.x, HEAD);
        self.paint
            .face(cx, head_bg, alpha(ctx.look.foreground, 0.02), 0.0);
        let head = (10.0, Weight::Medium, ctx.look.muted);
        for (idx, (column, (left, wide))) in self.columns.clone().iter().zip(ctx.places).enumerate()
        {
            let place = rect(*left, ctx.area.pos.y, (*wide - 8.0).max(0.0), HEAD);
            let align = if is_dom && idx == 1 {
                0.5
            } else if column.right {
                1.0
            } else {
                0.0
            };
            self.paint.text(cx, &column.title, place, align, head);
        }
        let line = rect(
            ctx.area.pos.x,
            ctx.area.pos.y + HEAD - 1.0,
            ctx.area.size.x,
            1.0,
        );
        self.paint.face(cx, line, ctx.look.separator, 0.0);
        if self.rows.is_empty() {
            // Vertically centered empty state regardless of bottom-panel resize.
            let middle = ctx.area.pos.x + ctx.area.size.x * 0.5;
            let body_top = ctx.area.pos.y + HEAD;
            let body_h = (ctx.area.size.y - HEAD).max(EMPTY);
            let center_y = body_top + body_h * 0.5;
            let icon = rect(middle - 9.0, center_y - 20.0, 18.0, 18.0);
            self.paint
                .icon(cx, Icon::Inbox, icon, 1.5, alpha(ctx.look.muted, 0.8));
            let place = rect(ctx.area.pos.x, center_y + 2.0, ctx.area.size.x, 20.0);
            let ink = (11.0, Weight::Regular, ctx.look.muted);
            let text = self.empty.clone();
            self.paint.text(cx, &text, place, 0.5, ink);
        }
    }

    /// Paints a row's hover highlight, bottom rule, accent bar, DOM depth bars, and star icon.
    fn draw_row_chrome(
        &mut self,
        cx: &mut Cx2d,
        ctx: &TablePaintCtx<'_>,
        index: usize,
        row: &Row,
        top: f64,
    ) {
        let whole = rect(ctx.area.pos.x, top, ctx.area.size.x, ctx.row_height);
        if self.hovered_row == Some(index) {
            self.paint
                .face(cx, whole, alpha(ctx.look.foreground, 0.04), 0.0);
        }
        let rule = rect(
            ctx.area.pos.x,
            top + ctx.row_height - 0.5,
            ctx.area.size.x,
            0.5,
        );
        self.paint
            .face(cx, rule, alpha(ctx.look.separator, 0.5), 0.0);
        if let Some(tint) = row.accent_bar {
            let colour = match tint {
                Tint::Down => ctx.look.down,
                Tint::Up => ctx.look.up,
                _ => alpha(ctx.look.muted, 0.45),
            };
            let bar = rect(
                ctx.area.pos.x + 2.0,
                top + 6.0,
                2.5,
                (ctx.row_height - 12.0).max(6.0),
            );
            self.paint.face(cx, bar, colour, 1.5);
        }
        if let Some((bid_frac, ask_frac)) = row.dom_bars {
            if ctx.places.len() >= 3 {
                let (bid_left, bid_w) = ctx.places[0];
                let (price_left, price_w) = ctx.places[1];
                let (ask_left, ask_w) = ctx.places[2];
                let price_col = rect(price_left - 4.0, top, price_w, ctx.row_height);
                self.paint
                    .face(cx, price_col, alpha(ctx.look.foreground, 0.025), 0.0);
                self.paint.face(
                    cx,
                    rect(price_col.pos.x, top, 0.5, ctx.row_height),
                    alpha(ctx.look.separator, 0.55),
                    0.0,
                );
                self.paint.face(
                    cx,
                    rect(price_col.pos.x + price_col.size.x, top, 0.5, ctx.row_height),
                    alpha(ctx.look.separator, 0.55),
                    0.0,
                );
                if bid_frac > 0.0 {
                    let w = ((bid_w - 4.0) * bid_frac.clamp(0.0, 1.0)).max(2.0);
                    let bx = price_col.pos.x - w;
                    self.paint.face(
                        cx,
                        rect(bx, top + 2.0, w, (ctx.row_height - 4.0).max(4.0)),
                        alpha(ctx.look.up, 0.16),
                        2.5,
                    );
                }
                if ask_frac > 0.0 {
                    let w = ((ask_w - 4.0) * ask_frac.clamp(0.0, 1.0)).max(2.0);
                    let ax = price_col.pos.x + price_col.size.x + 0.5;
                    self.paint.face(
                        cx,
                        rect(ax, top + 2.0, w, (ctx.row_height - 4.0).max(4.0)),
                        alpha(ctx.look.down, 0.16),
                        2.5,
                    );
                }
                let _ = (bid_left, ask_left);
            }
        }
        if let Some(chosen) = row.star {
            let place = rect(
                ctx.area.pos.x + 12.0,
                top + (ctx.row_height - 13.0) * 0.5,
                13.0,
                13.0,
            );
            let ink = if chosen {
                ctx.look.warning
            } else {
                alpha(ctx.look.muted, 0.7)
            };
            if chosen {
                self.paint.icon(cx, Icon::Star, place, 1.6, ink);
                self.paint
                    .icon(cx, Icon::Star, centered(place, 7.0), 3.5, ink);
            } else {
                self.paint.icon(cx, Icon::Star, place, 1.5, ink);
            }
        }
    }

    /// Paints a row's text cells, optional symbol badge/logo, pill badges, and second-line subtitles.
    fn draw_row_cells(&mut self, cx: &mut Cx2d, ctx: &TablePaintCtx<'_>, row: &Row, top: f64) {
        let two = !row.under.is_empty();
        let first = if two {
            rect(0.0, top + 7.0, 0.0, 17.0)
        } else {
            rect(0.0, top, 0.0, ROW)
        };
        for (column, ((text, tint), (left, wide))) in row.cells.iter().zip(ctx.places).enumerate() {
            let colour = match tint {
                Tint::Plain => ctx.look.foreground,
                Tint::Muted => ctx.look.muted,
                Tint::Up => ctx.look.up,
                Tint::Down => ctx.look.down,
            };
            let right = self.columns.get(column).is_some_and(|one| one.right);
            let mut cell_left = *left;
            let mut cell_wide = (*wide - 8.0).max(0.0);
            if column == 0 && row.accent_bar.is_some() {
                cell_left += 4.0;
                cell_wide = (cell_wide - 4.0).max(0.0);
            }
            if column == 0 && (!row.logo_key.is_empty() || !row.mark.is_empty()) {
                let badge_size = 16.0;
                let badge = rect(
                    cell_left,
                    top + (ctx.row_height - badge_size) * 0.5,
                    badge_size,
                    badge_size,
                );
                if !row.logo_key.is_empty() && self.paint.logo(cx, &row.logo_key, badge, 3.5) {
                    // Real fetched PNG drawn.
                } else if !row.mark.is_empty() {
                    let tint = row.mark_tint.unwrap_or(ctx.look.accent);
                    self.paint
                        .outlined(cx, badge, alpha(tint, 0.14), 3.5, alpha(tint, 0.42));
                    let fsize = if row.mark.len() >= 3 { 6.5 } else { 7.5 };
                    self.paint
                        .text(cx, &row.mark, badge, 0.5, (fsize, Weight::Semibold, tint));
                }
                cell_left += badge_size + 9.0;
                cell_wide = (cell_wide - badge_size - 9.0).max(0.0);
            }
            let place = rect(cell_left, first.pos.y, cell_wide, first.size.y);
            if row.badge_col == Some(column) && !text.is_empty() {
                let tw = self.paint.measure(cx, text, 10.0, Weight::Medium).x.ceil();
                let pill_w = (tw + 10.0).min(cell_wide);
                let pill_h = 18.0;
                let pill_x = if right {
                    cell_left + cell_wide - pill_w
                } else {
                    cell_left
                };
                let pill_y = first.pos.y + (first.size.y - pill_h) * 0.5;
                let pill = rect(pill_x, pill_y, pill_w, pill_h);
                let bg = match tint {
                    Tint::Up => alpha(ctx.look.up, 0.13),
                    Tint::Down => alpha(ctx.look.down, 0.13),
                    _ => alpha(ctx.look.foreground, 0.06),
                };
                self.paint.face(cx, pill, bg, 3.5);
                self.paint
                    .text(cx, text, pill, 0.5, (10.0, Weight::Medium, colour));
            } else {
                let weight = if (two && column == 0)
                    || (row.bold_first && column == 0)
                    || (row.dom_bars.is_some() && column == 1)
                    || (row.bold_tints && matches!(tint, Tint::Up | Tint::Down))
                {
                    Weight::Medium
                } else {
                    Weight::Regular
                };
                let align = if row.dom_bars.is_some() && column == 1 {
                    0.5
                } else if right {
                    1.0
                } else {
                    0.0
                };
                let ink = (11.0, weight, colour);
                self.paint.text(cx, text, place, align, ink);
            }
            if let Some((text, tint)) = row.under.get(column) {
                let colour = match tint {
                    Tint::Plain => ctx.look.foreground,
                    Tint::Muted => ctx.look.muted,
                    Tint::Up => ctx.look.up,
                    Tint::Down => ctx.look.down,
                };
                let place = rect(cell_left, top + 25.0, cell_wide, 15.0);
                let ink = (10.0, Weight::Regular, colour);
                self.paint
                    .text(cx, text, place, if right { 1.0 } else { 0.0 }, ink);
            }
        }
    }

    /// Paints a row's right-aligned action buttons and records their hit spots.
    fn draw_row_buttons(
        &mut self,
        cx: &mut Cx2d,
        ctx: &TablePaintCtx<'_>,
        index: usize,
        row: &Row,
        top: f64,
    ) {
        let mut right = ctx.area.pos.x + ctx.area.size.x - 8.0;
        for (at, button) in row.buttons.iter().enumerate().rev() {
            let place = rect(
                right - BUTTON,
                top + (ctx.row_height - BUTTON) * 0.5,
                BUTTON,
                BUTTON,
            );
            right -= BUTTON + 2.0;
            let hot = self.pointed == Some((index, at));
            let ink = match (hot, button.danger) {
                (true, true) => ctx.look.down,
                (false, true) => alpha(ctx.look.down, 0.8),
                (true, false) => ctx.look.foreground,
                (false, false) => ctx.look.muted,
            };
            if hot {
                let bg = if button.danger {
                    alpha(ctx.look.down, 0.10)
                } else {
                    alpha(ctx.look.foreground, 0.06)
                };
                self.paint.face(cx, place, bg, 4.0);
            }
            self.paint
                .icon(cx, button.icon, centered(place, 13.0), 1.7, ink);
            let place = Rect {
                pos: place.pos - ctx.base,
                size: place.size,
            };
            self.spots.push((place, (index, at)));
        }
    }
}

/// Shared read-only layout and palette context for painting `TradeTable` rows.
struct TablePaintCtx<'a> {
    area: Rect,
    base: Vec2d,
    row_height: f64,
    look: &'a Palette,
    places: &'a [(f64, f64)],
}

impl Widget for TradeTable {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, _scope: &mut Scope) {
        match event.hits(cx, self.draw_area.area()) {
            Hit::FingerHoverIn(hover) | Hit::FingerHoverOver(hover) => {
                let spot = self.spot_at(cx, hover.abs);
                if spot.is_some() {
                    cx.set_cursor(MouseCursor::Hand);
                }
                let row = self.row_at(cx, hover.abs);
                self.point_at(cx, spot, row);
            }
            Hit::FingerHoverOut(_) => self.point_at(cx, None, None),
            Hit::FingerUp(press) if press.is_over && press.was_tap() => {
                if let Some((row, button)) = self.spot_at(cx, press.abs) {
                    cx.widget_action(self.uid, TableAction::Pressed(row, button));
                } else if let Some(row) = self
                    .row_at(cx, press.abs)
                    .filter(|_| self.on_star(cx, press.abs))
                {
                    cx.widget_action(self.uid, TableAction::Star(row));
                } else if let Some(row) = self.row_at(cx, press.abs) {
                    cx.widget_action(self.uid, TableAction::Row(row));
                }
            }
            _ => {}
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, _scope: &mut Scope, walk: Walk) -> DrawStep {
        let row_height = self.row_height();
        let has_sections = self.rows.iter().any(|r| r.section_header);
        let section_h = SECTION;
        let tall = HEAD
            + if self.rows.is_empty() {
                EMPTY
            } else if has_sections {
                self.rows
                    .iter()
                    .map(|r| {
                        if r.section_header {
                            section_h
                        } else {
                            row_height
                        }
                    })
                    .sum::<f64>()
            } else {
                self.rows.len() as f64 * row_height
            };
        let walk = Walk {
            height: if self.rows.is_empty() {
                Size::fill()
            } else {
                Size::Fixed(tall)
            },
            ..walk
        };
        cx.begin_turtle(walk, Layout::default());
        let area = cx.turtle().rect();
        let base = area.pos;
        self.draw_area.draw_abs(cx, area);
        self.spots.clear();
        let look = Theme::current(cx).palette();
        let most = self
            .rows
            .iter()
            .map(|row| row.buttons.len())
            .max()
            .unwrap_or(0);
        let places = self.places(area, most);
        let is_dom = self.rows.iter().any(|r| r.dom_bars.is_some());
        let ctx = TablePaintCtx {
            area,
            base,
            row_height,
            look: &look,
            places: &places,
        };
        self.draw_header_and_empty(cx, &ctx, is_dom);
        let rows = std::mem::take(&mut self.rows);
        // Virtualize: only paint rows intersecting the visible scroll viewport (plus 2 rows overscan).
        let (vis_top, vis_bottom) = cx.turtle_visible_y_range();
        let mut cur_y = area.pos.y + HEAD;
        for (index, row) in rows.iter().enumerate() {
            let h = if row.section_header {
                section_h
            } else {
                row_height
            };
            let top = cur_y;
            cur_y += h;
            if top + h < vis_top - row_height * 2.0 || top > vis_bottom + row_height * 2.0 {
                continue;
            }
            if row.section_header {
                let whole = rect(area.pos.x, top, area.size.x, h);
                self.paint
                    .face(cx, whole, alpha(look.foreground, 0.03), 0.0);
                let rule = rect(area.pos.x, top + h - 0.5, area.size.x, 0.5);
                self.paint.face(cx, rule, look.separator, 0.0);
                if let Some((title, _)) = row.cells.first() {
                    let place = rect(area.pos.x + 8.0, top, (area.size.x - 16.0).max(0.0), h);
                    self.paint
                        .text(cx, title, place, 0.0, (10.0, Weight::Semibold, look.muted));
                }
                continue;
            }
            self.draw_row_chrome(cx, &ctx, index, row, top);
            self.draw_row_cells(cx, &ctx, row, top);
            self.draw_row_buttons(cx, &ctx, index, row, top);
        }
        self.rows = rows;
        cx.end_turtle();
        DrawStep::done()
    }
}

impl TradeTableRef {
    pub fn set_rows(&self, cx: &mut Cx, columns: Vec<Column>, rows: Vec<Row>, empty: &str) {
        if let Some(mut table) = self.borrow_mut() {
            if table.columns != columns || table.rows != rows || table.empty != empty {
                table.columns = columns;
                table.rows = rows;
                table.empty = empty.to_string();
                table.redraw(cx);
            }
        }
    }

    pub fn pressed(&self, actions: &Actions) -> Option<(usize, usize)> {
        actions
            .filter_widget_actions_cast::<TableAction>(self.widget_uid())
            .find_map(|action| match action {
                TableAction::Pressed(row, button) => Some((row, button)),
                _ => None,
            })
    }

    pub fn star_pressed(&self, actions: &Actions) -> Option<usize> {
        actions
            .filter_widget_actions_cast::<TableAction>(self.widget_uid())
            .find_map(|action| match action {
                TableAction::Star(row) => Some(row),
                _ => None,
            })
    }

    pub fn row_pressed(&self, actions: &Actions) -> Option<usize> {
        actions
            .filter_widget_actions_cast::<TableAction>(self.widget_uid())
            .find_map(|action| match action {
                TableAction::Row(row) => Some(row),
                _ => None,
            })
    }

    /// The rows, first and past the last, that lie inside `view` on screen; (0, 0) for none.
    pub fn rows_within(&self, cx: &Cx, view: Rect) -> (usize, usize) {
        let Some(table) = self.borrow() else {
            return (0, 0);
        };
        let top = table.draw_area.area().rect(cx).pos.y + HEAD;
        let heights = table.rows.iter().map(|row| match row.section_header {
            true => SECTION,
            false => table.row_height(),
        });
        rows_between(top, heights, view.pos.y, view.pos.y + view.size.y)
    }
}

#[cfg(test)]
mod tests {
    use super::rows_between;

    #[test]
    fn rows_between_finds_the_rows_a_view_shows() {
        let heights = || std::iter::repeat_n(10.0, 20);
        // Rows start at 100: rows 3..7 reach into 130..170.
        assert_eq!(rows_between(100.0, heights(), 130.0, 170.0), (3, 7));
        // A row only partly inside counts.
        assert_eq!(rows_between(100.0, heights(), 135.0, 141.0), (3, 5));
        // Scrolled so far that the rows sit above the view.
        assert_eq!(rows_between(-500.0, heights(), 0.0, 100.0), (0, 0));
        assert_eq!(rows_between(0.0, std::iter::empty(), 0.0, 100.0), (0, 0));
    }
}
