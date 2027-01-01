//! The results: rows under group headings. Only what is on screen is drawn, so thousands cost
//! nothing.
use makepad_widgets::*;
use zt_application::workspaces::WorkspaceId;
use zt_ui::{
    components::{centered, rect, DrawBox, Icon, Painter, Weight},
    tokens::{alpha, Rgba, Theme, CLEAR},
};

const ROW: f64 = 44.0;
const HEADING: f64 = 34.0;
/// The ground of a row leaves room to the next one and to the edges.
const FACE: f64 = 42.0;
const SIDE: f64 = 8.0;
const DRAG_START: f64 = 6.0;
/// Below this width the kind of an instrument is not shown.
const WIDE: f64 = 480.0;

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.SymbolListBase = #(SymbolList::register_widget(vm))
        mod.widgets.SymbolList = set_type_default() do mod.widgets.SymbolListBase{
            width: Fill height: Fill
        }
    }
}
use dsl::script_mod as list_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    list_script_mod(vm);
}

#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    Symbol(String),
    Workspace(WorkspaceId),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub pick: Pick,
    pub icon: Icon,
    pub logo_key: String,
    pub mark: String,
    pub tint: Option<Rgba>,
    pub name: String,
    pub detail: String,
    /// In a small frame: the source, or that a workspace is open.
    pub badge: String,
    pub kind: String,
    pub open: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    Heading(String, usize),
    Entry(Entry),
}

impl Row {
    fn height(&self) -> f64 {
        match self {
            Self::Heading(..) => HEADING,
            Self::Entry(_) => ROW,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub enum ListAction {
    Picked(Pick),
    #[default]
    None,
}

#[derive(Script, ScriptHook, Widget)]
pub struct SymbolList {
    #[uid]
    uid: WidgetUid,
    #[source]
    source: ScriptObjectRef,
    #[walk]
    walk: Walk,
    #[layout]
    layout: Layout,
    /// The area that takes presses.
    #[redraw]
    #[live]
    draw_area: DrawBox,
    #[live]
    paint: Painter,
    #[rust]
    rows: Vec<Row>,
    /// Where each row begins, and the end of the last.
    #[rust]
    tops: Vec<f64>,
    /// The row Enter opens; never a heading.
    #[rust]
    pointed: usize,
    #[rust]
    scroll: f64,
    /// Scroll position when a finger went down, and whether it became a drag.
    #[rust]
    drag: Option<(f64, bool)>,
    /// The finger's last height and when it was there, and its speed (points a second,
    /// smoothed), for the glide after a flick.
    #[rust]
    pace: (f64, f64, f64),
    /// The list still gliding after a flick: its speed, the last step, the frame it waits on.
    #[rust]
    glide: Option<(f64, f64, NextFrame)>,
}

impl SymbolList {
    fn all(&self) -> f64 {
        self.tops.last().copied().unwrap_or(0.0)
    }

    fn scroll_to(&mut self, cx: &mut Cx, scroll: f64) {
        let shown = self.draw_area.area().rect(cx).size.y;
        self.scroll = scroll.clamp(0.0, (self.all() - shown).max(0.0));
        self.redraw(cx);
    }

    fn at_height(&self, y: f64) -> usize {
        self.tops.partition_point(|top| *top <= y).max(1) - 1
    }

    fn row_at(&self, cx: &Cx, point: Vec2d) -> Option<usize> {
        let area = self.draw_area.area().rect(cx);
        let row = self.at_height(point.y - area.pos.y + self.scroll);
        let entry = matches!(self.rows.get(row), Some(Row::Entry(_)));
        (area.contains(point) && entry).then_some(row)
    }

    fn point_at(&mut self, cx: &mut Cx, row: Option<usize>) {
        if let Some(row) = row.filter(|row| *row != self.pointed) {
            self.pointed = row;
            self.redraw(cx);
        }
    }

    fn pick(&mut self, cx: &mut Cx) {
        if let Some(Row::Entry(entry)) = self.rows.get(self.pointed) {
            cx.widget_action(self.uid, ListAction::Picked(entry.pick.clone()));
        }
    }

    fn step(&mut self, cx: &mut Cx, offset: isize) {
        let entry = |index: &usize| matches!(self.rows[*index], Row::Entry(_));
        for _ in 0..offset.unsigned_abs() {
            let next = if offset > 0 {
                (self.pointed + 1..self.rows.len()).find(entry)
            } else {
                (0..self.pointed.min(self.rows.len())).rev().find(entry)
            };
            let Some(next) = next else { break };
            self.pointed = next;
        }
        if let Some(top) = self.tops.get(self.pointed).copied() {
            let shown = self.draw_area.area().rect(cx).size.y;
            self.scroll_to(cx, self.scroll.min(top).max(top + ROW - shown));
        }
    }

    fn draw_heading(&mut self, cx: &mut Cx2d, at: Rect, name: &str, count: usize) {
        let ink = (11.0, Weight::Medium, Theme::current(cx).palette().muted);
        let place = rect(at.pos.x + 12.0, at.pos.y, at.size.x - 24.0, at.size.y);
        self.paint.text(cx, name, place, 0.0, ink);
        self.paint.text(cx, &count.to_string(), place, 1.0, ink);
    }

    fn draw_entry(&mut self, cx: &mut Cx2d, at: Rect, entry: &Entry, pointed: bool) {
        let look = Theme::current(cx).palette();
        let face = rect(at.pos.x + SIDE, at.pos.y, at.size.x - SIDE * 2.0, FACE);
        if pointed {
            let ground = alpha(look.accent, 0.08);
            self.paint
                .outlined(cx, face, ground, 6.0, alpha(look.accent, 0.35));
        }
        let left = face.pos.x + SIDE;
        let frame = rect(left, face.pos.y + 7.0, 28.0, 28.0);
        let tint = entry.tint.unwrap_or(look.accent);
        if !entry.logo_key.is_empty()
            && self
                .paint
                .logo(cx, &entry.logo_key, centered(frame, 20.0), 4.0)
        {
            self.paint.outlined(cx, frame, CLEAR, 6.0, look.border);
        } else if !entry.mark.is_empty() {
            self.paint
                .outlined(cx, frame, alpha(tint, 0.14), 6.0, alpha(tint, 0.42));
            let font_size = if entry.mark.len() >= 3 { 8.5 } else { 10.5 };
            self.paint.text(
                cx,
                &entry.mark,
                frame,
                0.5,
                (font_size, Weight::Semibold, tint),
            );
        } else {
            self.paint
                .outlined(cx, frame, look.secondary, 6.0, look.border);
            self.paint
                .icon(cx, entry.icon, centered(frame, 16.0), 2.0, tint);
        }

        let mut right = face.pos.x + face.size.x - SIDE;
        let mark = match () {
            _ if entry.open => Icon::Check,
            _ if pointed => Icon::Enter,
            _ => Icon::None,
        };
        if mark != Icon::None {
            let place = centered(rect(right - 14.0, face.pos.y, 14.0, FACE), 14.0);
            self.paint.icon(cx, mark, place, 2.0, look.accent);
            right -= 26.0;
        }
        let small = (10.0, Weight::Regular, look.muted);
        if !entry.kind.is_empty() && at.size.x >= WIDE {
            let wide = self.paint.measure(cx, &entry.kind, small.0, small.1).x;
            let wide = wide.ceil().min(120.0);
            let place = rect(right - wide, face.pos.y, wide, FACE);
            self.paint.text(cx, &entry.kind, place, 1.0, small);
            right -= wide + 12.0;
        }
        if !entry.badge.is_empty() {
            let chip = (10.0, Weight::Medium, look.muted);
            let wide = self.paint.measure(cx, &entry.badge, chip.0, chip.1).x;
            let wide = (wide.ceil() + 14.0).min((right - left) * 0.5);
            let place = rect(right - wide, face.pos.y + 12.5, wide, 17.0);
            self.paint.outlined(cx, place, CLEAR, 4.0, look.border);
            let text = rect(place.pos.x + 6.0, place.pos.y, wide - 12.0, 17.0);
            self.paint.text(cx, &entry.badge, text, 0.5, chip);
            right -= wide + 12.0;
        }
        let left = left + 40.0;
        let room = (right - left).max(0.0);
        let bold = (11.0, Weight::Semibold, look.foreground);
        let place = rect(left, face.pos.y + 6.0, room, 14.0);
        self.paint.text(cx, &entry.name, place, 0.0, bold);
        let place = rect(left, face.pos.y + 23.0, room, 13.0);
        self.paint.text(cx, &entry.detail, place, 0.0, small);
    }
}

impl Widget for SymbolList {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, _scope: &mut Scope) {
        if let Some((speed, last, next)) = self.glide {
            if next.is_event(event).is_some() {
                // As the news list glides: the speed fades out in about a second.
                let now = Cx::time_now();
                let dt = (now - last).clamp(0.0, 0.05);
                let before = self.scroll;
                self.scroll_to(cx, before + speed * dt);
                let speed = speed * (-dt * 3.5).exp();
                let stuck = (self.scroll - before).abs() < 1e-6 && dt > 0.0;
                self.glide =
                    (speed.abs() >= 20.0 && !stuck).then(|| (speed, now, cx.new_next_frame()));
            }
        }
        match event.hits(cx, self.draw_area.area()) {
            Hit::FingerHoverIn(hover) | Hit::FingerHoverOver(hover) => {
                let row = self.row_at(cx, hover.abs);
                if row.is_some() {
                    cx.set_cursor(MouseCursor::Hand);
                }
                self.point_at(cx, row);
            }
            Hit::FingerDown(press) if press.is_primary_hit() => {
                self.glide = None;
                self.pace = (press.abs.y, press.time, 0.0);
                self.drag = Some((self.scroll, false));
                let row = self.row_at(cx, press.abs);
                self.point_at(cx, row);
            }
            Hit::FingerMove(press) if press.device.is_touch() => {
                if let Some((start, dragging)) = self.drag {
                    let moved = press.abs_start.y - press.abs.y;
                    if dragging || moved.abs() > DRAG_START {
                        self.drag = Some((start, true));
                        self.scroll_to(cx, start + moved);
                    }
                    // By when each move was made: a browser hands several to one frame.
                    let (last_y, last_at, speed) = self.pace;
                    let dt = press.time - last_at;
                    if dt > 1e-3 {
                        let step = (last_y - press.abs.y) / dt;
                        self.pace = (press.abs.y, press.time, speed * 0.6 + step * 0.4);
                    }
                }
            }
            Hit::FingerUp(press) => {
                let dragged = self.drag.take().is_none_or(|(_, dragged)| dragged);
                // A flick keeps the list going, slowing down; a drag that stopped does not.
                let (_, last_at, speed) = self.pace;
                let still = press.time - last_at > 0.08;
                if dragged && press.device.is_touch() && !still && speed.abs() > 120.0 {
                    self.glide = Some((speed, Cx::time_now(), cx.new_next_frame()));
                }
                self.pace = (0.0, 0.0, 0.0);
                let same = self.row_at(cx, press.abs) == Some(self.pointed);
                if press.is_over && !press.cancelled && !dragged && same {
                    self.pick(cx);
                }
            }
            Hit::FingerScroll(wheel) => {
                self.scroll_to(cx, self.scroll + wheel.scroll.y);
                let row = self.row_at(cx, wheel.abs);
                self.point_at(cx, row);
            }
            _ => {}
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, _scope: &mut Scope, walk: Walk) -> DrawStep {
        let layout = Layout {
            clip_x: true,
            clip_y: true,
            ..Layout::default()
        };
        cx.begin_turtle(walk, layout);
        let area = cx.turtle().rect();
        self.draw_area.draw_abs(cx, area);
        let rows = std::mem::take(&mut self.rows);
        let first = self.at_height(self.scroll);
        for (index, row) in rows.iter().enumerate().skip(first) {
            let top = self.tops[index] - self.scroll;
            if top > area.size.y {
                break;
            }
            let at = rect(area.pos.x, area.pos.y + top, area.size.x, row.height());
            match row {
                Row::Heading(name, count) => self.draw_heading(cx, at, name, *count),
                Row::Entry(entry) => self.draw_entry(cx, at, entry, index == self.pointed),
            }
        }
        self.rows = rows;
        let all = self.all();
        if all > area.size.y && area.size.y > 0.0 {
            let tall = (area.size.y * area.size.y / all).max(28.0);
            let part = self.scroll / (all - area.size.y);
            let top = area.pos.y + part * (area.size.y - tall);
            let bar = rect(area.pos.x + area.size.x - 5.0, top, 3.0, tall);
            let look = Theme::current(cx).palette();
            self.paint.face(cx, bar, alpha(look.foreground, 0.2), 1.5);
        }
        cx.end_turtle();
        DrawStep::done()
    }
}

impl SymbolListRef {
    pub fn current_pick(&self) -> Option<Pick> {
        let list = self.borrow()?;
        match list.rows.get(list.pointed)? {
            Row::Entry(entry) => Some(entry.pick.clone()),
            Row::Heading(..) => None,
        }
    }

    /// Other results start at the top; the same ones stay where they are.
    pub fn set_rows(&self, cx: &mut Cx, rows: Vec<Row>) {
        if let Some(mut list) = self.borrow_mut() {
            if list.rows != rows {
                list.tops = vec![0.0];
                for row in &rows {
                    let top = list.all() + row.height();
                    list.tops.push(top);
                }
                let first = rows.iter().position(|row| matches!(row, Row::Entry(_)));
                list.pointed = first.unwrap_or(0);
                list.rows = rows;
                list.scroll = 0.0;
                list.redraw(cx);
            }
        }
    }

    /// The arrow keys, while the text field has the keyboard.
    pub fn step(&self, cx: &mut Cx, offset: isize) {
        if let Some(mut list) = self.borrow_mut() {
            list.step(cx, offset);
        }
    }

    pub fn picked(&self, actions: &Actions) -> Option<Pick> {
        actions
            .filter_widget_actions_cast::<ListAction>(self.widget_uid())
            .find_map(|action| match action {
                ListAction::Picked(pick) => Some(pick),
                ListAction::None => None,
            })
    }
}
