//! The picker of stickers behind the icon button of the drawing toolbar: tabs of sets along the
//! top, then every set in one list that scrolls, nine pictures a row. A tab scrolls to its set;
//! the tab of the set in view is lit. A press on a picture hands it back.
use crate::i18n::{Locale, Message};
use makepad_widgets::*;
use zt_core::drawings::STICKER_SETS;
use zt_ui::{
    components::{rect, DrawBox, Icon, Painter, Weight},
    tokens::{alpha, Theme},
};

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.StickerGridBase = #(StickerGrid::register_widget(vm))
        mod.widgets.StickerGrid = set_type_default() do mod.widgets.StickerGridBase{
            width: 304 height: 360
        }
    }
}
use dsl::script_mod as grid_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    grid_script_mod(vm);
}

/// Pictures in a row, the side of each, the room around them.
const COLUMNS: usize = 9;
const CELL: f64 = 32.0;
const PAD: f64 = 8.0;
/// The row of tabs and the title above each set.
const TABS: f64 = 38.0;
const TITLE: f64 = 28.0;
/// How far a finger moves before the list follows it rather than picking.
const DRAG_START: f64 = 6.0;

#[derive(Clone, Debug, Default)]
pub enum StickerGridAction {
    Pick(&'static str),
    #[default]
    None,
}

/// What the pointer is over.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Spot {
    Tab(usize),
    /// A picture: its set and its place in it.
    Picture(usize, usize),
}

#[derive(Script, ScriptHook, Widget)]
pub struct StickerGrid {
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
    locale: Locale,
    /// The picture the next sticker is, lit in the grid.
    #[rust]
    chosen: String,
    #[rust]
    scroll: f64,
    #[rust]
    pointed: Option<Spot>,
    /// Where a press began and the scroll then, and whether it became a drag.
    #[rust]
    drag: Option<(f64, bool)>,
    /// The last place, time and speed of a finger moving the list.
    #[rust]
    pace: (f64, f64, f64),
    /// A flick keeps the list going: its speed, when it last moved, its next frame.
    #[rust]
    glide: Option<(f64, f64, NextFrame)>,
    /// A tab scrolls to its set over a few frames: from where, to where, since when.
    #[rust]
    slide: Option<(f64, f64, f64, NextFrame)>,
}

fn rows(set: usize) -> usize {
    STICKER_SETS[set].emoji.len().div_ceil(COLUMNS)
}

/// Where each set begins in the list, and how tall the list is.
fn tops() -> ([f64; STICKER_SETS.len()], f64) {
    let mut tops = [0.0; STICKER_SETS.len()];
    let mut at = 0.0;
    for (set, top) in tops.iter_mut().enumerate() {
        *top = at;
        at += TITLE + rows(set) as f64 * CELL;
    }
    (tops, at + PAD)
}

fn title(set: usize) -> Message {
    match STICKER_SETS[set].id {
        "smileys" => Message::StickersSmileys,
        "nature" => Message::StickersNature,
        "food" => Message::StickersFood,
        "activity" => Message::StickersActivity,
        "travel" => Message::StickersTravel,
        "objects" => Message::StickersObjects,
        "symbols" => Message::StickersSymbols,
        _ => Message::StickersFlags,
    }
}

fn tab_icon(set: usize) -> Icon {
    match STICKER_SETS[set].id {
        "smileys" => Icon::Smile,
        "nature" => Icon::PawPrint,
        "food" => Icon::Apple,
        "activity" => Icon::Trophy,
        "travel" => Icon::Car,
        "objects" => Icon::Lightbulb,
        "symbols" => Icon::Heart,
        _ => Icon::Flag,
    }
}

impl StickerGrid {
    fn list_height(&self, cx: &Cx) -> f64 {
        (self.draw_area.area().rect(cx).size.y - TABS).max(0.0)
    }

    fn scroll_to(&mut self, cx: &mut Cx, scroll: f64) {
        let (_, all) = tops();
        let most = (all - self.list_height(cx)).max(0.0);
        let scroll = scroll.clamp(0.0, most);
        if (scroll - self.scroll).abs() > 1e-6 {
            self.scroll = scroll;
            self.draw_area.redraw(cx);
        }
    }

    /// The set at the top of the list: its tab is lit.
    fn current(&self) -> usize {
        let (tops, _) = tops();
        let at = self.scroll + 1.0;
        tops.iter().rposition(|top| *top <= at).unwrap_or(0)
    }

    fn tab_rect(area: Rect, set: usize) -> Rect {
        let wide = (area.size.x - PAD * 2.0) / STICKER_SETS.len() as f64;
        rect(
            area.pos.x + PAD + wide * set as f64,
            area.pos.y + 4.0,
            wide,
            TABS - 8.0,
        )
    }

    fn spot_at(&self, cx: &Cx, abs: Vec2d) -> Option<Spot> {
        let area = self.draw_area.area().rect(cx);
        if !area.contains(abs) {
            return None;
        }
        if abs.y < area.pos.y + TABS {
            return (0..STICKER_SETS.len())
                .find(|set| Self::tab_rect(area, *set).contains(abs))
                .map(Spot::Tab);
        }
        let y = abs.y - area.pos.y - TABS + self.scroll;
        let x = abs.x - area.pos.x - PAD;
        if x < 0.0 || x >= CELL * COLUMNS as f64 {
            return None;
        }
        let (tops, _) = tops();
        let set = tops.iter().rposition(|top| *top <= y)?;
        let inside = y - tops[set] - TITLE;
        if inside < 0.0 {
            return None;
        }
        let index = (inside / CELL) as usize * COLUMNS + (x / CELL) as usize;
        (index < STICKER_SETS[set].emoji.len()).then_some(Spot::Picture(set, index))
    }

    fn point_at(&mut self, cx: &mut Cx, spot: Option<Spot>) {
        if self.pointed != spot {
            self.pointed = spot;
            self.draw_area.redraw(cx);
        }
    }

    fn press(&mut self, cx: &mut Cx, spot: Spot) {
        match spot {
            Spot::Tab(set) => {
                let (tops, _) = tops();
                let now = Cx::time_now();
                self.glide = None;
                self.slide = Some((self.scroll, tops[set], now, cx.new_next_frame()));
            }
            Spot::Picture(set, index) => {
                let emoji = STICKER_SETS[set].emoji[index];
                self.chosen = emoji.to_string();
                cx.widget_action(self.uid, StickerGridAction::Pick(emoji));
                self.draw_area.redraw(cx);
            }
        }
    }

    fn animate(&mut self, cx: &mut Cx, event: &Event) {
        if let Some((from, to, since, next)) = self.slide {
            if next.is_event(event).is_some() {
                let t = ((Cx::time_now() - since) / 0.22).clamp(0.0, 1.0);
                let eased = 1.0 - (1.0 - t).powi(3);
                self.scroll_to(cx, from + (to - from) * eased);
                self.slide = (t < 1.0).then(|| (from, to, since, cx.new_next_frame()));
            }
        }
        if let Some((speed, last, next)) = self.glide {
            if next.is_event(event).is_some() {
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
    }
}

impl Widget for StickerGrid {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, _scope: &mut Scope) {
        self.animate(cx, event);
        match event.hits(cx, self.draw_area.area()) {
            Hit::FingerHoverIn(hover) | Hit::FingerHoverOver(hover) => {
                let spot = self.spot_at(cx, hover.abs);
                if spot.is_some() {
                    cx.set_cursor(MouseCursor::Hand);
                }
                self.point_at(cx, spot);
            }
            Hit::FingerHoverOut(_) => self.point_at(cx, None),
            Hit::FingerDown(press) if press.is_primary_hit() => {
                self.glide = None;
                self.slide = None;
                self.pace = (press.abs.y, press.time, 0.0);
                self.drag = Some((self.scroll, false));
                let spot = self.spot_at(cx, press.abs);
                self.point_at(cx, spot);
            }
            Hit::FingerMove(press) if press.device.is_touch() => {
                if let Some((start, dragging)) = self.drag {
                    let moved = press.abs_start.y - press.abs.y;
                    if dragging || moved.abs() > DRAG_START {
                        self.drag = Some((start, true));
                        self.point_at(cx, None);
                        self.scroll_to(cx, start + moved);
                    }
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
                let (_, last_at, speed) = self.pace;
                let still = press.time - last_at > 0.08;
                if dragged && press.device.is_touch() && !still && speed.abs() > 120.0 {
                    self.glide = Some((speed, Cx::time_now(), cx.new_next_frame()));
                }
                self.pace = (0.0, 0.0, 0.0);
                let spot = self.spot_at(cx, press.abs);
                if press.is_over && !press.cancelled && !dragged {
                    if let Some(spot) = spot.filter(|one| Some(*one) == self.pointed) {
                        self.press(cx, spot);
                    }
                }
                if !press.device.has_hovers() {
                    self.point_at(cx, None);
                }
            }
            Hit::FingerScroll(wheel) => {
                self.slide = None;
                self.scroll_to(cx, self.scroll + wheel.scroll.y);
                let spot = self.spot_at(cx, wheel.abs);
                self.point_at(cx, spot);
            }
            _ => {}
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, _scope: &mut Scope, walk: Walk) -> DrawStep {
        let area = cx.walk_turtle(walk);
        self.draw_area.draw_abs(cx, area);
        let look = Theme::current(cx).palette();
        let current = self.current();
        // The tabs, the one of the set in view lit and underlined.
        for set in 0..STICKER_SETS.len() {
            let at = Self::tab_rect(area, set);
            let lit = set == current;
            if self.pointed == Some(Spot::Tab(set)) && !lit {
                self.paint.face(cx, at, look.secondary_hover, 4.0);
            }
            let colour = if lit { look.accent } else { look.muted };
            let icon = rect(
                at.pos.x + (at.size.x - 17.0) / 2.0,
                at.pos.y + 6.0,
                17.0,
                17.0,
            );
            self.paint.icon(cx, tab_icon(set), icon, 1.6, colour);
            if lit {
                let line = rect(at.pos.x + 6.0, at.pos.y + at.size.y, at.size.x - 12.0, 2.0);
                self.paint.face(cx, line, look.accent, 1.0);
            }
        }
        let thin = 1.0 / cx.current_dpi_factor().max(1.0);
        let rule = rect(area.pos.x, area.pos.y + TABS, area.size.x, thin);
        self.paint.face(cx, rule, look.separator, 0.0);
        // The list, cut to its room.
        let list = rect(
            area.pos.x,
            area.pos.y + TABS + thin,
            area.size.x,
            (area.size.y - TABS - thin).max(0.0),
        );
        let layout = Layout {
            clip_x: true,
            clip_y: true,
            ..Layout::default()
        };
        cx.begin_turtle(Walk::abs_rect(list), layout);
        let (tops, all) = tops();
        let left = area.pos.x + PAD;
        for (set, top) in tops.iter().enumerate() {
            let y = list.pos.y + top - self.scroll;
            let bottom = y + TITLE + rows(set) as f64 * CELL;
            if bottom < list.pos.y || y > list.pos.y + list.size.y {
                continue;
            }
            let name = self.locale.text(title(set)).to_uppercase();
            let ink = (10.0, Weight::Semibold, look.muted);
            let heading = rect(left + 4.0, y + 8.0, CELL * COLUMNS as f64, TITLE - 10.0);
            self.paint.text(cx, &name, heading, 0.0, ink);
            for (index, emoji) in STICKER_SETS[set].emoji.iter().enumerate() {
                let cell_y = y + TITLE + (index / COLUMNS) as f64 * CELL;
                if cell_y + CELL < list.pos.y || cell_y > list.pos.y + list.size.y {
                    continue;
                }
                let cell = rect(left + (index % COLUMNS) as f64 * CELL, cell_y, CELL, CELL);
                let pointed = self.pointed == Some(Spot::Picture(set, index));
                if *emoji == self.chosen {
                    self.paint.face(cx, cell, look.accent_tint, 5.0);
                } else if pointed {
                    self.paint.face(cx, cell, look.secondary_hover, 5.0);
                }
                let ink = (19.0, Weight::Regular, look.foreground);
                self.paint.text(cx, emoji, cell, 0.5, ink);
            }
        }
        // The bar that says where the list is.
        if all > list.size.y && list.size.y > 0.0 {
            let tall = (list.size.y * list.size.y / all).max(28.0);
            let part = self.scroll / (all - list.size.y);
            let top = list.pos.y + part * (list.size.y - tall);
            let bar = rect(list.pos.x + list.size.x - 5.0, top, 3.0, tall);
            self.paint.face(cx, bar, alpha(look.foreground, 0.2), 1.5);
        }
        cx.end_turtle();
        DrawStep::done()
    }
}

impl StickerGridRef {
    /// Before it opens: its words, and the picture the next sticker is.
    pub fn show(&self, cx: &mut Cx, locale: Locale, chosen: &str) {
        if let Some(mut grid) = self.borrow_mut() {
            grid.locale = locale;
            grid.chosen = chosen.to_string();
            grid.pointed = None;
            grid.draw_area.redraw(cx);
        }
    }

    pub fn picked(&self, actions: &Actions) -> Option<&'static str> {
        actions
            .filter_widget_actions_cast::<StickerGridAction>(self.widget_uid())
            .find_map(|action| match action {
                StickerGridAction::Pick(emoji) => Some(emoji),
                StickerGridAction::None => None,
            })
    }
}
