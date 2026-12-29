//! The quick ring as it is set up: the ring itself on the right and, on wide screens, the
//! things that can go on it on the left (a search the dialog draws above, a switch between
//! intervals with tools and symbols, then a two-column table). Drag one onto a blade to put it
//! there; tap a blade to choose from the same table instead (the only way on a phone, where
//! just the ring shows). While choosing, the table fills the room and a tap picks.
use super::slot_label;
use crate::features::chart::{Blade, DrawSector};
use crate::i18n::{Locale, Message};
use makepad_widgets::*;
use zt_application::preferences::quick_ring::place_at;
use zt_application::preferences::quick_ring::Ring;
use zt_application::preferences::quick_ring::Slot;
use zt_application::preferences::quick_ring::PLACES;
use zt_application::preferences::quick_ring::SETTINGS;
use zt_core::drawings::GROUPS;
use zt_core::market::symbols::short_name;
use zt_core::market::Timeframe;
use zt_ui::{
    components::{rect, Icon, Painter, Weight},
    tokens::{alpha, Theme, WHITE},
};

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.RingEditorBase = #(RingEditor::register_widget(vm))
        mod.widgets.RingEditor = set_type_default() do mod.widgets.RingEditorBase{
            width: Fill height: Fill
        }
    }
}
use dsl::script_mod as editor_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    editor_script_mod(vm);
}

/// Width of the table on the left; the dialog sizes its search field to match.
pub const LEFT: f64 = 320.0;
/// Room left at the top for the dialog's search field.
pub const SEARCH: f64 = 38.0;
const SWITCH: f64 = 28.0;
const ROW: f64 = 30.0;
const GAP: f64 = 6.0;
const HEADING: f64 = 24.0;
/// How far a press travels before it drags.
const DRAG_AFTER: f64 = 5.0;

#[derive(Clone, Debug, Default)]
pub enum RingEditorAction {
    Changed(Ring),
    /// A blade was tapped: choose what it holds from the table.
    Pick(usize),
    /// A cell was tapped while choosing.
    Picked(Slot),
    /// The search field above was pressed: the editor lies over it and takes the press.
    Search,
    #[default]
    None,
}

#[derive(Clone, Debug)]
struct Cell {
    slot: Slot,
    words: String,
    icon: Icon,
    at: Rect,
}

#[derive(Clone, Debug)]
struct Press {
    cell: Option<usize>,
    blade: Option<usize>,
    from: DVec2,
    at: DVec2,
    dragging: bool,
}

#[derive(Script, ScriptHook, Widget)]
pub struct RingEditor {
    #[uid]
    uid: WidgetUid,
    #[source]
    source: ScriptObjectRef,
    #[walk]
    walk: Walk,
    #[redraw]
    #[rust]
    area: Area,
    #[live]
    paint: Painter,
    #[live]
    draw_sector: DrawSector,
    #[rust]
    ring: Ring,
    #[rust]
    locale: Locale,
    #[rust]
    symbols: Vec<String>,
    /// 0: intervals and tools, 1: symbols.
    #[rust]
    mode: usize,
    #[rust]
    query: String,
    /// Only the ring shows (a phone), unless choosing.
    #[rust]
    narrow: bool,
    /// Choosing for one blade: the table fills the room and a tap picks.
    #[rust]
    choosing: Option<usize>,
    #[rust]
    scroll: f64,
    #[rust]
    tall: f64,
    #[rust]
    switch: Vec<Rect>,
    #[rust]
    list: Rect,
    #[rust]
    cells: Vec<Cell>,
    #[rust]
    headings: Vec<(String, Rect)>,
    #[rust]
    split: Option<Rect>,
    #[rust]
    centre: DVec2,
    #[rust]
    inner: f64,
    #[rust]
    outer: f64,
    #[rust]
    press: Option<Press>,
    /// Where it was last drawn, in its own draw list: a dialog draws apart from the window, so
    /// pointer positions are moved by the difference before they are compared.
    #[rust]
    room: Rect,
}

impl RingEditor {
    pub fn set(&mut self, cx: &mut Cx, ring: &Ring, symbols: &[String], locale: Locale) {
        self.ring = ring.clone();
        self.symbols = symbols.to_vec();
        self.locale = locale;
        self.press = None;
        self.redraw(cx);
    }

    fn tell(&self, cx: &mut Cx, action: RingEditorAction) {
        cx.widget_action(self.uid, action);
    }

    fn words(&self, slot: &Slot) -> String {
        match slot {
            Slot::Empty => self.locale.text(Message::QuickRingEmpty).to_string(),
            Slot::Symbol(name) => short_name(name).to_string(),
            other => slot_label(other, self.locale),
        }
    }

    fn icon(slot: &Slot) -> Icon {
        match slot {
            Slot::Tool(id) => Icon::of_tool(id),
            Slot::Empty => Icon::Close,
            Slot::Symbol(_) => Icon::Search,
            Slot::ChartSettings => Icon::Sliders,
            Slot::Timeframe(_) => Icon::None,
        }
    }

    /// What the open side offers, in groups under headings, narrowed by the search.
    fn offer(&self) -> Vec<(Option<String>, Vec<Slot>)> {
        let locale = self.locale;
        let query = self.query.trim().to_lowercase();
        let keep =
            |slot: &Slot| query.is_empty() || self.words(slot).to_lowercase().contains(&query);
        let mut groups: Vec<(Option<String>, Vec<Slot>)> = Vec::new();
        if query.is_empty() {
            groups.push((None, vec![Slot::Empty, Slot::ChartSettings]));
        }
        match self.mode {
            0 => {
                let intervals: Vec<Slot> = Timeframe::all()
                    .map(Slot::Timeframe)
                    .filter(|one| keep(one))
                    .collect();
                groups.push((
                    Some(locale.text(Message::QuickRingInterval).to_string()),
                    intervals,
                ));
                for group in GROUPS.iter() {
                    let tools: Vec<Slot> = group
                        .tools
                        .iter()
                        .map(|tool| Slot::Tool(tool.id))
                        .filter(|one| keep(one))
                        .collect();
                    groups.push((Some(locale.drawing_group(group.id).to_string()), tools));
                }
            }
            _ => {
                let typed = self.query.trim().to_uppercase();
                let mut names: Vec<Slot> = Vec::new();
                let known = self.symbols.iter().any(|name| {
                    name.eq_ignore_ascii_case(&typed)
                        || short_name(name).eq_ignore_ascii_case(&typed)
                });
                if !typed.is_empty() && !known {
                    names.push(Slot::Symbol(typed));
                }
                // The open charts and the watchlist come first, then the source's list.
                let most = if query.is_empty() { 24 } else { 80 };
                names.extend(
                    self.symbols
                        .iter()
                        .map(|name| Slot::Symbol(name.clone()))
                        .filter(|one| keep(one))
                        .take(most),
                );
                groups.push((
                    Some(locale.text(Message::QuickRingSymbol).to_string()),
                    names,
                ));
            }
        }
        groups.retain(|(_, items)| !items.is_empty());
        groups
    }

    /// Lays out the switch, the table (scrolled) and the ring inside `room`.
    fn arrange(&mut self, cx: &mut Cx2d, room: Rect) {
        self.switch.clear();
        self.cells.clear();
        self.headings.clear();
        self.split = None;
        let table = self.choosing.is_some() || !self.narrow;
        let dial = match table {
            false => Some(room),
            true => {
                let wide = match self.choosing {
                    Some(_) => room.size.x,
                    None => LEFT.min(room.size.x),
                };
                let top = room.pos.y + SEARCH;
                let half = ((wide - 4.0) / 2.0).floor();
                self.switch.push(rect(room.pos.x, top, half, SWITCH));
                self.switch.push(rect(
                    room.pos.x + half + 4.0,
                    top,
                    wide - half - 4.0,
                    SWITCH,
                ));
                self.list = rect(
                    room.pos.x,
                    top + SWITCH + 8.0,
                    wide,
                    (room.size.y - SEARCH - SWITCH - 8.0).max(0.0),
                );
                let column = ((wide - GAP) / 2.0).floor();
                let mut y = self.list.pos.y - self.scroll;
                for (heading, items) in self.offer() {
                    if let Some(name) = heading {
                        self.headings
                            .push((name, rect(self.list.pos.x, y, wide, HEADING)));
                        y += HEADING;
                    }
                    for (index, slot) in items.into_iter().enumerate() {
                        let x = self.list.pos.x + (index % 2) as f64 * (column + GAP);
                        let row = y + (index / 2) as f64 * (ROW + GAP);
                        let words = self.words(&slot);
                        let icon = Self::icon(&slot);
                        self.cells.push(Cell {
                            slot,
                            words,
                            icon,
                            at: rect(x, row, column, ROW),
                        });
                    }
                    if let Some(last) = self.cells.last() {
                        y = y.max(last.at.pos.y + ROW + GAP);
                    }
                    y += 2.0;
                }
                self.tall = y + self.scroll - self.list.pos.y;
                match self.choosing {
                    Some(_) => None,
                    None => {
                        let line = room.pos.x + wide + 14.0;
                        self.split = Some(rect(line, room.pos.y, 1.0, room.size.y));
                        Some(rect(
                            line + 15.0,
                            room.pos.y,
                            room.pos.x + room.size.x - line - 15.0,
                            room.size.y,
                        ))
                    }
                }
            }
        };
        let _ = cx;
        match dial {
            Some(dial) => {
                self.centre = dial.pos + dial.size * 0.5;
                self.outer = ((dial.size.x.min(dial.size.y) * 0.5 - 6.0) * 0.8).clamp(60.0, 118.0);
                self.inner = self.outer * 0.36;
            }
            None => {
                self.outer = 0.0;
                self.inner = 0.0;
            }
        }
    }

    fn blade_at(&self, at: DVec2) -> Option<usize> {
        if self.outer <= 0.0 {
            return None;
        }
        let off = at - self.centre;
        let reach = off.length();
        (reach >= self.inner && reach <= self.outer)
            .then(|| place_at(off.x, off.y, 0.0))
            .flatten()
    }

    fn cell_at(&self, at: DVec2) -> Option<usize> {
        if self.switch.is_empty() || !self.list.contains(at) {
            return None;
        }
        self.cells.iter().position(|cell| cell.at.contains(at))
    }

    fn held(&self) -> Option<&Slot> {
        self.choosing.map(|slot| &self.ring.slots[slot])
    }

    fn paint_cell(&mut self, cx: &mut Cx2d, cell: &Cell, at: Rect, lifted: bool) {
        let palette = Theme::current(cx).palette();
        let current = !lifted && self.held() == Some(&cell.slot);
        let (fill, edge, ink) = match (lifted, current) {
            (true, _) => (
                alpha(palette.surface, 0.96),
                palette.accent,
                palette.foreground,
            ),
            (false, true) => (palette.accent_tint, palette.accent, palette.accent),
            (false, false) => (palette.secondary, palette.border, palette.foreground),
        };
        self.paint.outlined(cx, at, fill, 5.0, edge);
        let mut text = rect(at.pos.x + 10.0, at.pos.y, at.size.x - 14.0, at.size.y);
        if cell.icon != Icon::None {
            let icon = rect(at.pos.x + 9.0, at.pos.y + (ROW - 15.0) * 0.5, 15.0, 15.0);
            let tint = if matches!(cell.slot, Slot::Tool(_) | Slot::ChartSettings) {
                ink
            } else {
                palette.muted
            };
            self.paint.icon(cx, cell.icon, icon, 1.5, tint);
            text.pos.x += 21.0;
            text.size.x -= 21.0;
        }
        self.paint
            .text(cx, &cell.words, text, 0.0, (11.0, Weight::Medium, ink));
    }
}

impl RingEditor {
    fn local(&self, cx: &Cx, at: DVec2) -> DVec2 {
        at - (self.area.rect(cx).pos - self.room.pos)
    }
}

impl Widget for RingEditor {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, _scope: &mut Scope) {
        match event.hits(cx, self.area) {
            Hit::FingerHoverOver(hover) => {
                let at = self.local(cx, hover.abs);
                let over = self.cell_at(at).is_some()
                    || self.blade_at(at).is_some()
                    || self.switch.iter().any(|one| one.contains(at));
                if over {
                    cx.set_cursor(MouseCursor::Hand);
                }
            }
            Hit::FingerDown(finger) => {
                let at = self.local(cx, finger.abs);
                // The dialog's search field sits over the top of the table.
                if !self.switch.is_empty()
                    && at.y < self.room.pos.y + SEARCH
                    && at.x < self.list.pos.x + self.list.size.x
                {
                    self.tell(cx, RingEditorAction::Search);
                    return;
                }
                if let Some(mode) = self.switch.iter().position(|one| one.contains(at)) {
                    self.mode = mode;
                    self.scroll = 0.0;
                    self.redraw(cx);
                    return;
                }
                self.press = Some(Press {
                    cell: self.cell_at(at),
                    blade: self.blade_at(at),
                    from: at,
                    at,
                    dragging: false,
                });
            }
            Hit::FingerMove(finger) => {
                let at = self.local(cx, finger.abs);
                let choosing = self.choosing.is_some();
                if let Some(press) = self.press.as_mut() {
                    press.at = at;
                    if !choosing
                        && press.cell.is_some()
                        && (press.at - press.from).length() >= DRAG_AFTER
                    {
                        press.dragging = true;
                    }
                    if press.dragging {
                        cx.set_cursor(MouseCursor::Grabbing);
                        self.redraw(cx);
                    }
                }
            }
            Hit::FingerUp(finger) => {
                let Some(press) = self.press.take() else {
                    return;
                };
                let at = self.local(cx, finger.abs);
                let here = self.blade_at(at);
                if press.dragging {
                    let slot = here.and_then(Ring::slot_at);
                    if let (Some(slot), Some(cell)) = (slot, press.cell) {
                        self.ring.slots[slot] = self.cells[cell].slot.clone();
                        self.tell(cx, RingEditorAction::Changed(self.ring.clone()));
                    }
                } else if let Some(cell) = press.cell.filter(|one| self.cell_at(at) == Some(*one)) {
                    if self.choosing.is_some() {
                        let slot = self.cells[cell].slot.clone();
                        self.tell(cx, RingEditorAction::Picked(slot));
                    }
                } else if let Some(place) = press.blade.filter(|one| here == Some(*one)) {
                    if let Some(slot) = Ring::slot_at(place) {
                        self.tell(cx, RingEditorAction::Pick(slot));
                    }
                }
                self.redraw(cx);
            }
            Hit::FingerScroll(wheel) if self.list.contains(self.local(cx, wheel.abs)) => {
                let most = (self.tall - self.list.size.y).max(0.0);
                self.scroll = (self.scroll + wheel.scroll.y).clamp(0.0, most);
                self.redraw(cx);
            }
            _ => {}
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, _scope: &mut Scope, walk: Walk) -> DrawStep {
        let room = cx.walk_turtle_with_area(&mut self.area, walk);
        self.room = room;
        self.arrange(cx, room);
        let palette = Theme::current(cx).palette();
        let locale = self.locale;
        // The switch between intervals with tools and symbols.
        if let (Some(first), Some(last)) =
            (self.switch.first().copied(), self.switch.last().copied())
        {
            let whole = rect(
                first.pos.x,
                first.pos.y,
                last.pos.x + last.size.x - first.pos.x,
                SWITCH,
            );
            self.paint
                .outlined(cx, whole, palette.secondary, 6.0, palette.border);
            for (index, (side, message)) in self
                .switch
                .clone()
                .into_iter()
                .zip([Message::QuickRingTfTools, Message::QuickRingSymbol])
                .enumerate()
            {
                let open = index == self.mode;
                if open {
                    let inset = rect(
                        side.pos.x + 2.0,
                        side.pos.y + 2.0,
                        side.size.x - 4.0,
                        side.size.y - 4.0,
                    );
                    self.paint.face(cx, inset, palette.accent_tint, 4.0);
                }
                let ink = if open { palette.accent } else { palette.muted };
                self.paint.text(
                    cx,
                    locale.text(message),
                    side,
                    0.5,
                    (11.0, Weight::Medium, ink),
                );
            }
        }
        let dragging = self.press.as_ref().filter(|one| one.dragging).cloned();
        if !self.switch.is_empty() {
            cx.push_clip_rect(self.list);
            for (name, at) in self.headings.clone() {
                self.paint
                    .text(cx, &name, at, 0.0, (10.0, Weight::Medium, palette.muted));
            }
            for cell in self.cells.clone() {
                if cell.at.pos.y + cell.at.size.y < self.list.pos.y
                    || cell.at.pos.y > self.list.pos.y + self.list.size.y
                {
                    continue;
                }
                self.paint_cell(cx, &cell, cell.at, false);
            }
            cx.pop_clip_rect();
            if self.mode == 1 && self.cells.len() <= 1 && self.query.trim().is_empty() {
                let note = rect(
                    self.list.pos.x,
                    self.list.pos.y + 44.0,
                    self.list.size.x,
                    20.0,
                );
                self.paint.text(
                    cx,
                    locale.text(Message::QuickRingSymbolHint),
                    note,
                    0.0,
                    (10.0, Weight::Regular, palette.muted),
                );
            }
        }
        if let Some(split) = self.split {
            self.paint.face(cx, split, palette.border, 0.0);
        }
        if self.outer > 0.0 {
            // The ring: while something is dragged every blade it can go to is a drop zone,
            // the one under the pointer the strongest.
            let target = dragging.as_ref().and_then(|one| self.blade_at(one.at));
            let step = std::f64::consts::TAU / PLACES as f64;
            self.draw_sector.new_draw_call(cx);
            for place in 0..PLACES {
                let takes = dragging.is_some() && place != SETTINGS;
                let (fill, edge) = match (target == Some(place) && takes, takes) {
                    (true, _) => (palette.accent, palette.accent),
                    (false, true) => (alpha(palette.accent, 0.12), alpha(palette.accent, 0.7)),
                    (false, false) => (palette.secondary, palette.border),
                };
                let blade = Blade {
                    inner: self.inner,
                    outer: self.outer,
                    mid: step * place as f64,
                    half: step * 0.5,
                    gap: 4.0,
                    fill,
                    edge,
                    fade: 1.0,
                };
                self.draw_sector.blade(cx, self.centre, &blade);
            }
            self.paint.layer(cx);
            // A touch past the middle of the blade, toward its outer edge, so it looks centred.
            let reach = (self.inner + self.outer) * 0.5 + 3.0;
            for place in 0..PLACES {
                let turn = step * place as f64;
                let middle = self.centre + dvec2(turn.sin(), -turn.cos()) * reach;
                let lit = target == Some(place) && place != SETTINGS;
                let ink = if lit { WHITE } else { palette.foreground };
                if place == SETTINGS {
                    let icon = rect(middle.x - 8.0, middle.y - 8.0, 16.0, 16.0);
                    self.paint
                        .icon(cx, Icon::Settings, icon, 1.6, palette.muted);
                    continue;
                }
                let Some(slot) = Ring::slot_at(place) else {
                    continue;
                };
                let held = self.ring.slots[slot].clone();
                let spot = rect(middle.x - 30.0, middle.y - 10.0, 60.0, 20.0);
                if held == Slot::ChartSettings {
                    let icon = rect(middle.x - 8.0, middle.y - 8.0, 16.0, 16.0);
                    self.paint.icon(cx, Icon::Sliders, icon, 1.6, ink);
                    continue;
                }
                if let Slot::Tool(id) = held {
                    let icon = rect(middle.x - 9.0, middle.y - 9.0, 18.0, 18.0);
                    self.paint.icon(cx, Icon::of_tool(id), icon, 1.5, ink);
                    continue;
                }
                let (words, ink) = match held {
                    Slot::Empty => ("–".to_string(), palette.muted),
                    other => (slot_label(&other, locale), ink),
                };
                self.paint
                    .text(cx, &words, spot, 0.5, (11.0, Weight::Semibold, ink));
            }
        }
        // What is being dragged follows the pointer.
        if let (Some(press), Some(cell)) = (dragging, self.press.as_ref().and_then(|one| one.cell))
        {
            if let Some(cell) = self.cells.get(cell).cloned() {
                let at = rect(
                    press.at.x - cell.at.size.x * 0.5,
                    press.at.y - ROW * 0.5,
                    cell.at.size.x,
                    ROW,
                );
                self.paint_cell(cx, &cell, at, true);
            }
        }
        DrawStep::done()
    }
}

impl RingEditorRef {
    pub fn set(&self, cx: &mut Cx, ring: &Ring, symbols: &[String], locale: Locale) {
        if let Some(mut inner) = self.borrow_mut() {
            inner.set(cx, ring, symbols, locale);
        }
    }

    /// Only the ring on a phone; `choosing` shows the table for that blade instead.
    pub fn set_layout(&self, cx: &mut Cx, narrow: bool, choosing: Option<usize>) {
        if let Some(mut inner) = self.borrow_mut() {
            if inner.narrow != narrow || inner.choosing != choosing {
                if inner.choosing != choosing {
                    inner.scroll = 0.0;
                    inner.press = None;
                }
                inner.narrow = narrow;
                inner.choosing = choosing;
                inner.redraw(cx);
            }
        }
    }

    pub fn set_query(&self, cx: &mut Cx, query: &str) {
        if let Some(mut inner) = self.borrow_mut() {
            if inner.query != query {
                inner.query = query.to_string();
                inner.scroll = 0.0;
                inner.redraw(cx);
            }
        }
    }

    pub fn actions(&self, actions: &Actions) -> Vec<RingEditorAction> {
        actions
            .filter_widget_actions_cast::<RingEditorAction>(self.widget_uid())
            .collect()
    }
}
