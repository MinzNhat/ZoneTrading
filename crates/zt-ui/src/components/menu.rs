//! A list of actions for popovers: headings, separators, rows with a second line, rows split in
//! a grid. It scrolls when the window is too short for it.
use super::{
    centered,
    paint::{DrawBox, Painter},
    rect,
    switch::{draw_switch, TRACK},
    Icon, Weight,
};
use crate::tokens::{alpha, Palette, Rgba, Theme, CLEAR};
use makepad_widgets::*;

const DRAG_START: f64 = 6.0;
/// The grid: room between its cells, above it and below it.
const GRID_GAP: f64 = 2.5;
const GRID_TOP: f64 = 6.0;
const GRID_BOTTOM: f64 = 2.0;
const GRID_RADIUS: f64 = 4.0;
/// The button at the end of a row.
const SIDE_ROOM: f64 = 30.0;
/// Marks that button among the parts a screen reader can press.
/// How wide one of the small buttons of a row is.
const TOOL_ROOM: f64 = 24.0;
const SWATCH: f64 = 8.0;
const SIDE_KEY: u64 = 1 << 32;

script_mod! {
    use mod.prelude.widgets_internal.*
    use mod.widgets.*

    mod.widgets.ZtMenuBase = #(ZtMenu::register_widget(vm))
    mod.widgets.ZtMenu = set_type_default() do mod.widgets.ZtMenuBase{
        width: Fill
        height: Fit
    }
}

/// What a menu row shows at its end.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Trailing {
    /// Nothing.
    #[default]
    None,
    /// Leads to another page or dialog.
    Chevron,
    /// The chosen one of a list.
    Check,
    /// An accent bar marking the open item.
    Bar,
    /// A value in an accent pill.
    Pill(String),
    /// A word in the accent colour.
    State(&'static str),
    /// Keyboard keys, each in a quiet key cap: `Ctrl+Z` and its alternatives.
    Keys(Vec<String>),
    /// An on/off switch at the end; pressing the row is pressing it.
    Switch(bool),
}

/// A small button at the end of a row, which reports `ZtMenuAction::Side`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    /// No button.
    #[default]
    None,
    /// A close button.
    Close,
    /// Whether it is one of the favourites.
    Star(bool),
}

/// One row of a menu.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuItem {
    /// Id the row reports.
    pub id: LiveId,
    /// Icon at its start.
    pub icon: Icon,
    /// A colour in the place of the icon.
    pub swatch: Option<Rgba>,
    /// Its text.
    pub label: String,
    /// A quieter second line.
    pub detail: String,
    /// What it shows at its end.
    pub trailing: Trailing,
    /// The chosen one of the menu.
    pub active: bool,
    /// A small button at its end.
    pub side: Side,
    /// The key that does the same, at the right.
    pub hint: String,
    /// Not on the chart now.
    pub faint: bool,
    /// A switch in the place of the icon; pressing the row is pressing it.
    pub switch: Option<bool>,
    /// Small buttons at the end of the row, reported as `ZtMenuAction::Tool`.
    pub tools: Vec<(LiveId, Icon)>,
    /// Takes something away: red under the pointer.
    pub danger: bool,
}

impl MenuItem {
    /// A row with this icon and text.
    pub fn new(id: LiveId, icon: Icon, label: impl Into<String>) -> Self {
        Self {
            id,
            icon,
            label: label.into(),
            ..Self::default()
        }
    }

    /// The same row with this at its end.
    pub fn trailing(self, trailing: Trailing) -> Self {
        Self { trailing, ..self }
    }
}

/// One entry of a menu.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuEntry {
    /// A small heading over the rows that follow.
    Heading(String),
    /// A line between groups.
    Separator,
    /// A row.
    Row(MenuItem),
    /// Items two by two, divided by hairlines; only the outer corners are round.
    Grid(Vec<MenuItem>),
}

#[derive(Clone, Debug, Default)]
pub enum ZtMenuAction {
    Selected(LiveId),
    Side(LiveId),
    /// The row and the tool that was pressed on it.
    Tool(LiveId, LiveId),
    #[default]
    None,
}

#[derive(Script, ScriptHook, Widget)]
pub struct ZtMenu {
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

    #[live(36.0)]
    row_height: f64,
    /// Height of a row with a second line.
    #[live(40.0)]
    detail_height: f64,
    #[live(24.0)]
    heading_height: f64,
    #[live(13.0)]
    separator_height: f64,
    /// Room between two entries.
    #[live(0.0)]
    row_gap: f64,
    #[live(11.0)]
    size: f64,
    #[live]
    weight: Weight,
    #[live(14.0)]
    icon_size: f64,
    #[live(10.0)]
    padding_x: f64,
    #[live(8.0)]
    gap: f64,
    #[live(5.0)]
    radius: f64,
    /// Window height kept free for what is above and below the list.
    #[live(120.0)]
    reserve: f64,
    /// Scrolls from this height on, however tall the window is.
    #[live(10000.0)]
    tallest: f64,

    #[rust]
    entries: Vec<MenuEntry>,
    /// The item under the pointer or chosen with the arrow keys.
    #[rust]
    pointed: Option<usize>,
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
    /// Takes the keyboard once it is on screen.
    #[rust]
    focus_next: bool,
}

impl ZtMenu {
    fn height_of(&self, entry: &MenuEntry) -> f64 {
        match entry {
            MenuEntry::Heading(_) => self.heading_height,
            MenuEntry::Separator => self.separator_height,
            MenuEntry::Row(item) if !item.detail.is_empty() => self.detail_height,
            MenuEntry::Row(_) => self.row_height,
            MenuEntry::Grid(items) => {
                let rows = items.len().div_ceil(2) as f64;
                GRID_TOP + rows * self.row_height + (rows - 1.0) * GRID_GAP + GRID_BOTTOM
            }
        }
    }

    fn content_height(&self) -> f64 {
        let gaps = self.entries.len().saturating_sub(1) as f64 * self.row_gap;
        let heights = self.entries.iter().map(|entry| self.height_of(entry));
        heights.sum::<f64>() + gaps
    }

    /// Every entry with its place, from the top of the unscrolled list.
    fn layout_entries(&self, width: f64) -> Vec<(Rect, &MenuEntry)> {
        let mut top = 0.0;
        self.entries
            .iter()
            .map(|entry| {
                let height = self.height_of(entry);
                let place = rect(0.0, top, width, height);
                top += height + self.row_gap;
                (place, entry)
            })
            .collect()
    }

    fn grid_cell(&self, grid: Rect, index: usize) -> Rect {
        let width = (grid.size.x - GRID_GAP) * 0.5;
        let (row, column) = ((index / 2) as f64, (index % 2) as f64);
        rect(
            grid.pos.x + column * (width + GRID_GAP),
            grid.pos.y + GRID_TOP + row * (self.row_height + GRID_GAP),
            width,
            self.row_height,
        )
    }

    fn items(&self, width: f64) -> Vec<(Rect, &MenuItem)> {
        let mut items = Vec::new();
        for (place, entry) in self.layout_entries(width) {
            match entry {
                MenuEntry::Row(item) => items.push((place, item)),
                MenuEntry::Grid(cells) => {
                    for (index, item) in cells.iter().enumerate() {
                        items.push((self.grid_cell(place, index), item));
                    }
                }
                MenuEntry::Heading(_) | MenuEntry::Separator => {}
            }
        }
        items
    }

    fn item_at(&self, cx: &Cx, point: Vec2d) -> Option<usize> {
        let area = self.draw_area.area().rect(cx);
        let local = point - area.pos + dvec2(0.0, self.scroll);
        self.items(area.size.x)
            .iter()
            .position(|(place, _)| place.contains(local))
    }

    fn scroll_to(&mut self, cx: &mut Cx, scroll: f64) {
        let shown = self.draw_area.area().rect(cx).size.y;
        self.scroll = scroll.clamp(0.0, (self.content_height() - shown).max(0.0));
        self.redraw(cx);
    }

    fn select(&mut self, cx: &mut Cx, index: usize) {
        let id = self.items(1.0).get(index).map(|(_, item)| item.id);
        if let Some(id) = id {
            self.pointed = None;
            cx.widget_action(self.uid, ZtMenuAction::Selected(id));
            self.redraw(cx);
        }
    }

    fn press_side(&mut self, cx: &mut Cx, index: usize) {
        let items = self.items(1.0);
        let id = items.get(index).filter(|(_, item)| item.side != Side::None);
        if let Some(id) = id.map(|(_, item)| item.id) {
            cx.widget_action(self.uid, ZtMenuAction::Side(id));
        }
    }

    /// The item whose side button is at `point`.
    fn side_at(&self, cx: &Cx, point: Vec2d) -> Option<usize> {
        let area = self.draw_area.area().rect(cx);
        let items = self.items(area.size.x);
        let index = self.item_at(cx, point)?;
        let (_, item) = items.get(index)?;
        let edge = area.pos.x + area.size.x - SIDE_ROOM;
        (item.side != Side::None && point.x >= edge).then_some(index)
    }

    /// The small button of an item at `point`.
    fn tool_at(&self, cx: &Cx, point: Vec2d) -> Option<(LiveId, LiveId)> {
        let area = self.draw_area.area().rect(cx);
        let items = self.items(area.size.x);
        let (_, item) = items.get(self.item_at(cx, point)?)?;
        let end = area.pos.x + area.size.x - self.padding_x;
        let from_end = ((end - point.x) / TOOL_ROOM).floor();
        let count = item.tools.len();
        let place = (from_end >= 0.0 && from_end < count as f64).then_some(from_end as usize)?;
        Some((item.id, item.tools[count - 1 - place].0))
    }

    fn step(&mut self, cx: &mut Cx, offset: isize) {
        let area = self.draw_area.area().rect(cx);
        let places: Vec<Rect> = self.items(area.size.x).iter().map(|(at, _)| *at).collect();
        if places.is_empty() {
            return;
        }
        let count = places.len() as isize;
        let start = if offset > 0 { -1 } else { 0 };
        let from = self.pointed.map_or(start, |index| index as isize);
        let index = (from + offset).rem_euclid(count) as usize;
        self.pointed = Some(index);
        let top = places[index].pos.y;
        let bottom = top + places[index].size.y;
        let scroll = self.scroll.min(top).max(bottom - area.size.y);
        self.scroll_to(cx, scroll);
    }

    fn draw_item(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        at: Rect,
        item: &MenuItem,
        pointed: bool,
        look: &Palette,
    ) {
        let warned = pointed && item.danger;
        let ground = if warned {
            alpha(look.error, 0.08)
        } else if pointed {
            alpha(look.foreground, 0.08)
        } else if item.active && item.trailing != Trailing::Check {
            alpha(look.foreground, 0.06)
        } else {
            CLEAR
        };
        self.paint.face(cx, at, ground, self.radius);
        let chosen = item.active && item.trailing == Trailing::Check;
        let (icon_ink, text_ink) = match () {
            _ if chosen => (look.accent, look.accent),
            _ if warned => (look.error, look.error),
            _ if item.faint => (alpha(look.muted, 0.6), look.muted),
            _ => (look.muted, look.foreground),
        };
        let mut left = at.pos.x + self.padding_x;
        let mut right = at.pos.x + at.size.x - self.padding_x;
        if let Some(colour) = item.swatch {
            let slot = rect(left, at.pos.y, SWATCH, at.size.y);
            self.paint
                .face(cx, centered(slot, SWATCH), colour, SWATCH * 0.5);
            left += SWATCH + self.gap;
        }
        if item.icon != Icon::None {
            let slot = rect(left, at.pos.y, self.icon_size, at.size.y);
            let place = centered(slot, self.icon_size);
            self.paint.icon(cx, item.icon, place, 1.7, icon_ink);
            left += self.icon_size + self.gap;
        }
        if let Some(on) = item.switch {
            let slot = rect(left, at.pos.y, TRACK.0, at.size.y);
            draw_switch(&mut self.paint, cx, slot, on, look);
            left += TRACK.0 + self.gap + 2.0;
        }
        if item.side != Side::None {
            right = at.pos.x + at.size.x - SIDE_ROOM;
            let place = centered(rect(right, at.pos.y, SIDE_ROOM, at.size.y), 13.0);
            let (icon, stroke) = match item.side {
                Side::Star(_) => (Icon::Star, 1.7),
                _ => (Icon::Close, 2.0),
            };
            let ink = match item.side {
                Side::Star(true) => look.accent,
                _ if pointed => look.foreground,
                Side::Star(false) => alpha(look.muted, 0.45),
                _ => look.muted,
            };
            self.paint.icon(cx, icon, place, stroke, ink);
        }
        for (_, icon) in item.tools.iter().rev() {
            right -= TOOL_ROOM;
            let place = centered(rect(right, at.pos.y, TOOL_ROOM, at.size.y), 14.0);
            let ink = if pointed { look.foreground } else { look.muted };
            self.paint.icon(cx, *icon, place, 1.7, ink);
        }
        match &item.trailing {
            Trailing::None => {}
            // Keeps the hints of all rows in one column.
            Trailing::Check if !item.active => right -= 12.0 + self.gap,
            Trailing::Chevron | Trailing::Check => {
                let (icon, ink) = match item.trailing {
                    Trailing::Check => (Icon::Check, look.accent),
                    _ => (Icon::ChevronRight, look.muted),
                };
                right -= 12.0;
                let place = centered(rect(right, at.pos.y, 12.0, at.size.y), 12.0);
                self.paint.icon(cx, icon, place, 2.0, ink);
                right -= self.gap;
            }
            Trailing::Bar => {
                if item.active {
                    let top = at.pos.y + (at.size.y - 16.0) * 0.5;
                    let edge = if item.side != Side::None {
                        right
                    } else {
                        at.pos.x + at.size.x
                    };
                    let bar = rect(edge - 10.0, top, 2.0, 16.0);
                    self.paint.face(cx, bar, look.accent, 1.0);
                }
                right -= self.gap;
            }
            Trailing::Pill(value) => {
                let ink = (self.size, Weight::Medium, look.accent);
                let width = self.paint.measure(cx, value, self.size, Weight::Medium).x + 12.0;
                right -= width;
                let pill = rect(right, at.pos.y + (at.size.y - 20.0) * 0.5, width, 20.0);
                self.paint
                    .outlined(cx, pill, look.accent_tint, 4.0, look.accent);
                self.paint.text(cx, value, pill, 0.5, ink);
                right -= self.gap;
            }
            Trailing::Keys(keys) => {
                let size = self.size - 1.0;
                let tall = 20.0;
                let top = at.pos.y + (at.size.y - tall) * 0.5;
                for (number, key) in keys.iter().enumerate().rev() {
                    let width = self.paint.measure(cx, key, size, Weight::Medium).x + 12.0;
                    right -= width;
                    let cap = rect(right, top, width, tall);
                    self.paint
                        .outlined(cx, cap, look.secondary, 4.0, look.border);
                    self.paint
                        .text(cx, key, cap, 0.5, (size, Weight::Medium, look.foreground));
                    if number > 0 {
                        let or = 14.0;
                        right -= or;
                        let place = rect(right, at.pos.y, or, at.size.y);
                        self.paint
                            .text(cx, "/", place, 0.5, (size, Weight::Regular, look.muted));
                    }
                }
                right -= self.gap;
            }
            Trailing::Switch(on) => {
                right -= TRACK.0;
                let slot = rect(right, at.pos.y, TRACK.0, at.size.y);
                draw_switch(&mut self.paint, cx, slot, *on, look);
                right -= self.gap;
            }
            Trailing::State(word) => {
                let ink = (self.size - 1.0, Weight::Medium, look.accent);
                let width = self.paint.measure(cx, word, ink.0, ink.1).x;
                right -= width;
                let place = rect(right, at.pos.y, width, at.size.y);
                self.paint.text(cx, word, place, 1.0, ink);
                right -= self.gap;
            }
        }
        if !item.hint.is_empty() {
            let ink = (self.size - 1.0, Weight::Regular, look.muted);
            let width = self.paint.measure(cx, &item.hint, ink.0, ink.1).x;
            right -= width;
            let place = rect(right, at.pos.y, width, at.size.y);
            self.paint.text(cx, &item.hint, place, 1.0, ink);
            right -= self.gap;
        }
        let width = (right - left).max(0.0);
        let label = (self.size, self.weight, text_ink);
        if item.detail.is_empty() {
            let place = rect(left, at.pos.y, width, at.size.y);
            self.paint.text(cx, &item.label, place, 0.0, label);
        } else {
            let middle = at.pos.y + at.size.y * 0.5;
            let place = rect(left, middle - 14.0, width, 14.0);
            let label = (self.size - 1.0, Weight::Medium, text_ink);
            self.paint.text(cx, &item.label, place, 0.0, label);
            let detail = (self.size - 2.0, Weight::Regular, look.muted);
            let place = rect(left, middle + 1.0, width, 13.0);
            self.paint.text(cx, &item.detail, place, 0.0, detail);
        }
    }

    /// One cell of a grid. Each also draws the part of the cross that follows it.
    fn draw_cell(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        at: Rect,
        item: &MenuItem,
        (cell, count): (usize, usize),
        pointed: bool,
        look: &Palette,
    ) {
        let (left, top) = (cell.is_multiple_of(2), cell < 2);
        let bottom = cell / 2 == (count - 1) / 2;
        if pointed {
            let round = [top && left, top && !left, bottom && !left, bottom && left];
            let veil = alpha(look.foreground, 0.05);
            self.paint.cell(cx, at, veil, GRID_RADIUS, round);
        }
        let icon = rect(at.pos.x + 10.0, at.pos.y, 15.0, at.size.y);
        self.paint
            .icon(cx, item.icon, centered(icon, 15.0), 1.7, look.muted);
        let start = at.pos.x + 33.0;
        let room = at.pos.x + at.size.x - 10.0 - start;
        let name = rect(start, at.pos.y, room.max(0.0), at.size.y);
        let ink = (self.size, Weight::Regular, look.foreground);
        self.paint.text(cx, &item.label, name, 0.0, ink);

        let middle = (GRID_GAP - 0.5) * 0.5;
        if left && cell + 1 < count {
            let x = at.pos.x + at.size.x + middle;
            let line = rect(x, at.pos.y + 2.0, 0.0, at.size.y - 4.0);
            self.paint.hairline(cx, line, look);
        }
        if !bottom {
            let y = at.pos.y + at.size.y + middle;
            let line = rect(at.pos.x + 2.0, y, at.size.x - 4.0, 0.0);
            self.paint.hairline(cx, line, look);
        }
    }

    fn draw_entries(&mut self, cx: &mut Cx2d<'_, '_>, area: Rect) {
        let look = Theme::current(cx).palette();
        let origin = area.pos - dvec2(0.0, self.scroll);
        let moved = |place: Rect| {
            rect(
                origin.x + place.pos.x,
                origin.y + place.pos.y,
                place.size.x,
                place.size.y,
            )
        };
        let entries = std::mem::take(&mut self.entries);
        let mut index = 0;
        let mut top = 0.0;
        for entry in &entries {
            let height = self.height_of(entry);
            let at = moved(rect(0.0, top, area.size.x, height));
            top += height + self.row_gap;
            // Only what shows is drawn: a long list (the indicators, the drawing tools) drew
            // every row on each frame it scrolled, most of them clipped away.
            let shown = at.pos.y + at.size.y >= area.pos.y && at.pos.y <= area.pos.y + area.size.y;
            if !shown {
                index += match entry {
                    MenuEntry::Row(_) => 1,
                    MenuEntry::Grid(items) => items.len(),
                    MenuEntry::Heading(_) | MenuEntry::Separator => 0,
                };
                continue;
            }
            match entry {
                MenuEntry::Heading(text) => {
                    let ink = (self.size - 1.0, Weight::Medium, look.muted);
                    let place = rect(at.pos.x + 6.0, at.pos.y, at.size.x - 12.0, at.size.y);
                    self.paint.text(cx, text, place, 0.0, ink);
                }
                MenuEntry::Separator => {
                    let line = rect(at.pos.x, at.pos.y + height * 0.5, at.size.x, 0.0);
                    self.paint.hairline(cx, line, &look);
                }
                MenuEntry::Row(item) => {
                    self.draw_item(cx, at, item, self.pointed == Some(index), &look);
                    index += 1;
                }
                MenuEntry::Grid(items) => {
                    for (cell, item) in items.iter().enumerate() {
                        let place = self.grid_cell(at, cell);
                        let pointed = self.pointed == Some(index);
                        self.draw_cell(cx, place, item, (cell, items.len()), pointed, &look);
                        index += 1;
                    }
                }
            }
        }
        self.entries = entries;
    }
}

impl Widget for ZtMenu {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, _scope: &mut Scope<'_, '_>) {
        if let Some((speed, last, next)) = self.glide {
            if next.is_event(event).is_some() {
                // As the symbol and news lists glide: the speed fades out in about a second.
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
                let pointed = self.item_at(cx, hover.abs);
                cx.set_cursor(match pointed {
                    Some(_) => MouseCursor::Hand,
                    None => MouseCursor::Default,
                });
                if pointed != self.pointed {
                    self.pointed = pointed;
                    self.redraw(cx);
                }
            }
            Hit::FingerHoverOut(_) => {
                self.pointed = None;
                self.redraw(cx);
            }
            Hit::FingerDown(press) if press.is_primary_hit() => {
                self.glide = None;
                self.pace = (press.abs.y, press.time, 0.0);
                self.drag = Some((self.scroll, false));
                self.pointed = self.item_at(cx, press.abs);
                cx.set_key_focus(self.draw_area.area());
                self.redraw(cx);
            }
            Hit::FingerMove(press) if press.device.is_touch() => {
                if let Some((start, dragging)) = self.drag {
                    let moved = press.abs_start.y - press.abs.y;
                    if dragging || moved.abs() > DRAG_START {
                        self.drag = Some((start, true));
                        self.pointed = None;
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
                let start = self.item_at(cx, press.abs_start);
                if !press.device.has_hovers() {
                    self.pointed = None;
                    self.redraw(cx);
                }
                if press.is_over && !press.cancelled && !dragged {
                    if let Some(index) = self.item_at(cx, press.abs) {
                        let side = self.side_at(cx, press.abs);
                        let tool = self.tool_at(cx, press.abs);
                        if let Some((row, tool)) = tool {
                            if self.tool_at(cx, press.abs_start) == Some((row, tool)) {
                                cx.widget_action(self.uid, ZtMenuAction::Tool(row, tool));
                            }
                        } else if side.is_some() && side == self.side_at(cx, press.abs_start) {
                            self.press_side(cx, index);
                        } else if start == Some(index) {
                            self.select(cx, index);
                        }
                    }
                }
            }
            Hit::FingerScroll(wheel) => {
                self.glide = None;
                self.scroll_to(cx, self.scroll + wheel.scroll.y);
            }
            Hit::KeyDown(key) => match key.key_code {
                KeyCode::ArrowDown => self.step(cx, 1),
                KeyCode::ArrowUp => self.step(cx, -1),
                KeyCode::Delete => {
                    if let Some(index) = self.pointed {
                        self.press_side(cx, index);
                    }
                }
                KeyCode::ReturnKey | KeyCode::NumpadEnter | KeyCode::Space if !key.is_repeat => {
                    if let Some(index) = self.pointed {
                        self.select(cx, index);
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }

    fn draw_walk(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        _scope: &mut Scope<'_, '_>,
        mut walk: Walk,
    ) -> DrawStep {
        if matches!(walk.height, Size::Fit { .. }) {
            let room = (cx.current_pass_size().y - self.reserve).max(self.row_height * 2.0);
            let room = room.min(self.tallest);
            walk.height = Size::Fixed(self.content_height().min(room));
        }
        cx.begin_turtle(
            walk,
            Layout {
                clip_x: true,
                clip_y: true,
                ..Layout::default()
            },
        );
        let area = cx.turtle().rect();
        self.draw_area.draw_abs(cx, area);
        cx.add_nav_stop(self.draw_area.area(), NavRole::DropDown, Inset::default());
        self.draw_entries(cx, area);
        cx.end_turtle();
        if std::mem::take(&mut self.focus_next) {
            cx.set_key_focus(self.draw_area.area());
        }
        DrawStep::done()
    }

    fn semantics(&self, _cx: &Cx, node: &mut a11y_tree::Node) {
        node.role = a11y_tree::Role::Menu;
        node.states = a11y_tree::States::FOCUSABLE;
        node.actions = a11y_tree::Actions::PRESS;
    }

    fn semantics_parts(&self, cx: &Cx, out: &mut Vec<(u64, Option<u64>, a11y_tree::Node)>) {
        let area = self.draw_area.area().rect(cx);
        for (index, (place, item)) in self.items(area.size.x).into_iter().enumerate() {
            let mut node = a11y_tree::Node {
                role: a11y_tree::Role::MenuItem,
                name: item.label.clone(),
                description: item.detail.clone(),
                actions: a11y_tree::Actions::PRESS,
                bounds: makepad_platform::a11y::semantic_rect(Rect {
                    pos: area.pos + place.pos - dvec2(0.0, self.scroll),
                    size: place.size,
                }),
                ..Default::default()
            };
            let pointed = self.pointed == Some(index);
            node.states.set(a11y_tree::States::SELECTED, pointed);
            let sign = match item.side {
                Side::None => "",
                Side::Close => "×",
                Side::Star(true) => "★",
                Side::Star(false) => "☆",
            };
            if !sign.is_empty() {
                let side = a11y_tree::Node {
                    role: a11y_tree::Role::Button,
                    name: format!("{sign} {}", item.label),
                    actions: a11y_tree::Actions::PRESS,
                    bounds: node.bounds,
                    ..Default::default()
                };
                out.push((index as u64 | SIDE_KEY, None, side));
            }
            out.push((index as u64, None, node));
        }
    }

    fn handle_action(
        &mut self,
        cx: &mut Cx,
        action: &a11y_tree::ActionRequest,
        _scope: &mut Scope<'_, '_>,
    ) -> a11y_tree::ActionResult {
        if action.action != a11y_tree::Actions::PRESS {
            return a11y_tree::ActionResult::Unhandled;
        }
        let part = cx.a11y.action_part_key(action.node);
        if let Some(key) = part.filter(|key| key & SIDE_KEY != 0) {
            self.press_side(cx, (key & !SIDE_KEY) as usize);
        } else if let Some(index) = part.map(|key| key as usize).or(self.pointed) {
            self.select(cx, index);
        }
        a11y_tree::ActionResult::Handled
    }
}

impl ZtMenuRef {
    pub fn set_entries(&self, cx: &mut Cx, entries: Vec<MenuEntry>) {
        if let Some(mut menu) = self.borrow_mut() {
            if menu.entries != entries {
                menu.entries = entries;
                menu.redraw(cx);
            }
        }
    }

    /// Where an item is in the window.
    pub fn place_of(&self, cx: &Cx, id: LiveId) -> Option<Rect> {
        let menu = self.borrow()?;
        let area = menu.draw_area.area().rect(cx);
        let items = menu.items(area.size.x);
        let (place, _) = items.iter().find(|(_, item)| item.id == id)?;
        let pos = area.pos + place.pos - dvec2(0.0, menu.scroll);
        Some(rect(pos.x, pos.y, place.size.x, place.size.y))
    }

    /// Lights the row `id` as if the pointer were on it (a guide's pointer, say); `None` clears it.
    pub fn point(&self, cx: &mut Cx, id: Option<LiveId>) {
        if let Some(mut menu) = self.borrow_mut() {
            let width = menu.draw_area.area().rect(cx).size.x;
            let index =
                id.and_then(|id| menu.items(width).iter().position(|(_, item)| item.id == id));
            if menu.pointed != index {
                menu.pointed = index;
                menu.redraw(cx);
            }
        }
    }

    /// Starts again at the top, ready for the arrow keys.
    pub fn focus(&self, cx: &mut Cx) {
        if let Some(mut menu) = self.borrow_mut() {
            menu.scroll = 0.0;
            menu.glide = None;
            menu.pointed = None;
            menu.focus_next = true;
            menu.redraw(cx);
        }
    }

    pub fn selected(&self, actions: &Actions) -> Option<LiveId> {
        actions
            .filter_widget_actions_cast::<ZtMenuAction>(self.widget_uid())
            .find_map(|action| match action {
                ZtMenuAction::Selected(id) => Some(id),
                _ => None,
            })
    }

    /// The item whose side button was pressed.
    pub fn side(&self, actions: &Actions) -> Option<LiveId> {
        actions
            .filter_widget_actions_cast::<ZtMenuAction>(self.widget_uid())
            .find_map(|action| match action {
                ZtMenuAction::Side(id) => Some(id),
                _ => None,
            })
    }

    /// The row and the small button that was pressed on it.
    pub fn tool(&self, actions: &Actions) -> Option<(LiveId, LiveId)> {
        actions
            .filter_widget_actions_cast::<ZtMenuAction>(self.widget_uid())
            .find_map(|action| match action {
                ZtMenuAction::Tool(row, tool) => Some((row, tool)),
                _ => None,
            })
    }
}
