//! The row of workspace tabs with its "+" button, or only "+" in the compact bar. It draws what it is given and reports what
//! the user asks for; the app owns the tabs.
use crate::features::workspaces::SyncState;
use crate::i18n::{Locale, Message};
use makepad_widgets::{text_input::TextInputAction, tip::TipAction, *};
use zt_application::workspaces::WorkspaceId;
use zt_ui::{
    components::{centered, rect, DrawBox, Icon, Painter, Weight, ZtInputWidgetRefExt},
    tokens::{alpha, Palette, Rgba, Theme, CLEAR},
};

const DRAG_START: f64 = 6.0;
/// How far a tab's foot reaches beyond its straight side.
pub const FOOT: f64 = 8.5;
/// Room beside a tab's side. "+" has the same room below it, down to the bar's edge.
const SIDE: f64 = 6.0;
const TRAIL: f64 = SIDE - FOOT;
const MIN_ROOM: f64 = 60.0;

script_mod! {
    use mod.prelude.widgets_internal.*
    use mod.widgets.*

    mod.widgets.WorkspaceTabsBase = #(WorkspaceTabs::register_widget(vm))
    mod.widgets.WorkspaceTabs = set_type_default() do mod.widgets.WorkspaceTabsBase{
        width: 200
        height: Fill
        editor: mod.widgets.ZtInput{ height: Fit }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum TabsAction {
    Select(WorkspaceId),
    Close(WorkspaceId),
    Rename(WorkspaceId, String),
    /// Move to a neighbouring tab.
    Step(isize),
    Add,
    #[default]
    None,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Tab(usize),
    Close(usize),
    Add,
}

impl Part {
    fn key(self) -> u64 {
        match self {
            Part::Add => 0,
            Part::Tab(index) => index as u64 * 2 + 1,
            Part::Close(index) => index as u64 * 2 + 2,
        }
    }
}

fn sync_message(state: SyncState) -> Message {
    match state {
        SyncState::OnDevice => Message::TabOnDevice,
        SyncState::Loading => Message::Loading,
        SyncState::Saving => Message::Saving,
        SyncState::Saved => Message::TabSaved,
        SyncState::Offline => Message::TabOffline,
        SyncState::Conflict => Message::TabConflict,
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct WorkspaceTabs {
    #[uid]
    uid: WidgetUid,
    #[source]
    source: ScriptObjectRef,
    #[walk]
    walk: Walk,
    #[layout]
    layout: Layout,
    /// Covers only the tabs and "+", so the rest of the bar still drags the window.
    #[redraw]
    #[live]
    draw_area: DrawBox,
    #[live]
    paint: Painter,
    #[find]
    #[live]
    editor: WidgetRef,

    #[live(190.0)]
    tab_width: f64,
    #[live(108.0)]
    min_tab_width: f64,
    #[live(34.0)]
    tab_height: f64,
    #[live(0.0)]
    gap: f64,
    #[live(11.0)]
    size: f64,
    #[live(20.0)]
    close_size: f64,
    #[live(26.0)]
    add_size: f64,
    /// Room between a tab's side and its dot; the name starts 10 px further.
    #[live(16.5)]
    inset: f64,

    #[live(true)]
    #[visible]
    visible: bool,
    /// Shows only "+".
    #[rust]
    compact: bool,
    #[rust]
    tabs: Vec<(WorkspaceId, String)>,
    #[rust]
    active: usize,
    #[rust]
    locale: Locale,
    /// How far each tab is saved.
    #[rust]
    states: Vec<SyncState>,
    #[rust]
    renaming: Option<WorkspaceId>,
    #[rust]
    edit_next: bool,
    /// Where every part was drawn, from the corner of the drawn area.
    #[rust]
    spots: Vec<(Rect, Part)>,
    /// The corner of the drawn area on the window.
    #[rust]
    drawn_at: DVec2,
    #[rust]
    pointed: Option<Part>,
    #[rust]
    pressed: Option<Part>,
    #[rust]
    scroll: f64,
    #[rust]
    max_scroll: f64,
    /// Scroll position when the row was pressed, and whether it became a drag.
    #[rust]
    drag: Option<(f64, bool)>,
    /// The active tab changed and must be brought into view.
    #[rust(true)]
    reveal: bool,
}

/// One open stroke wraps both concave feet and the rounded tab top, as in the current app.
fn tab_svg(width: f64, height: f64, fill: Rgba, line: Rgba) -> String {
    let hex = |colour: Rgba| {
        let byte = |index: usize| (colour[index] * 255.0).round() as u8;
        format!("#{:02x}{:02x}{:02x}", byte(0), byte(1), byte(2))
    };
    let (left, right, bottom) = (8.5, width - 8.5, height - 0.5);
    let (foot, radius) = (8.0, 12.0);
    let path = format!(
        "M0.5 {bottom}A{foot} {foot} 0 0 0 {left} {}V{}Q{left} 0.5 {} 0.5H{}Q{right} 0.5 {right} \
         {}V{}A{foot} {foot} 0 0 0 {} {bottom}",
        bottom - foot,
        radius + 0.5,
        left + radius,
        right - radius,
        radius + 0.5,
        bottom - foot,
        width - 0.5,
    );
    format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {width} {height}' width='{width}' \
         height='{height}'><path d='{path}L{} {height}H0.5Z' fill='{}'/><path d='{path}' \
         fill='none' stroke='{}' stroke-width='1'/></svg>",
        width - 0.5,
        hex(fill),
        hex(line)
    )
}

impl WorkspaceTabs {
    fn part_at(&self, cx: &Cx, point: Vec2d) -> Option<Part> {
        let local = point - self.draw_area.area().rect(cx).pos;
        // The close button lies on its tab and is listed after it.
        self.spots
            .iter()
            .rev()
            .find(|(place, _)| place.contains(local))
            .map(|(_, part)| *part)
    }

    fn report(&self, cx: &mut Cx, action: TabsAction) {
        cx.widget_action(self.uid, action);
    }

    fn start_rename(&mut self, cx: &mut Cx, index: usize) {
        if let Some((id, name)) = self.tabs.get(index) {
            self.renaming = Some(*id);
            self.editor.set_text(cx, name);
            self.edit_next = true;
            self.redraw(cx);
        }
    }

    fn finish_rename(&mut self, cx: &mut Cx, keep: bool) {
        if let Some(id) = self.renaming.take() {
            if keep {
                self.report(cx, TabsAction::Rename(id, self.editor.text()));
            }
            cx.set_key_focus(self.draw_area.area());
            self.redraw(cx);
        }
    }

    fn activate(&mut self, cx: &mut Cx, part: Part) {
        let id = |index: usize| self.tabs.get(index).map(|(id, _)| *id);
        let action = match part {
            Part::Tab(index) => id(index).map(TabsAction::Select),
            Part::Close(index) => id(index).map(TabsAction::Close),
            Part::Add => Some(TabsAction::Add),
        };
        if let Some(action) = action {
            self.report(cx, action);
        }
    }

    fn point_at(&mut self, cx: &mut Cx, part: Option<Part>) {
        if part == self.pointed {
            return;
        }
        self.pointed = part;
        self.redraw(cx);
        let Some(Part::Tab(index)) = part else {
            cx.widget_action(self.uid, TipAction::HoverOut);
            return;
        };
        let base = self.draw_area.area().rect(cx).pos;
        let place = self.spots.iter().find(|(_, spot)| Some(*spot) == part);
        if let (Some((place, _)), Some((_, name))) = (place, self.tabs.get(index)) {
            let anchor = Rect {
                pos: place.pos + base,
                size: place.size,
            };
            let state = self.states.get(index).copied().unwrap_or_default();
            let text = format!("{name} · {}", self.locale.text(sync_message(state)));
            cx.widget_action(self.uid, TipAction::HoverIn(text, anchor));
        }
    }

    /// The close button sits symmetrically inside the tab's straight right side.
    fn close_left(&self, tab: f64) -> f64 {
        tab - FOOT - 6.0 - self.close_size
    }

    fn draw_tab(
        &mut self,
        cx: &mut Cx2d,
        scope: &mut Scope,
        index: usize,
        at: Rect,
        look: &Palette,
    ) {
        let active = index == self.active;
        let middle = at.pos.y + at.size.y * 0.5;
        if active {
            let svg = tab_svg(at.size.x, at.size.y, look.surface, look.border);
            self.paint.picture(cx, &svg, at.size, at);
            self.paint.layer(cx);
        } else if matches!(self.pointed, Some(Part::Tab(i) | Part::Close(i)) if i == index) {
            // The same curved frame as the selected tab, half as strong.
            let mix = |from: Rgba, to: Rgba, amount: f64| -> Rgba {
                let one =
                    |i: usize| (from[i] as f64 + (to[i] as f64 - from[i] as f64) * amount) as f32;
                [one(0), one(1), one(2), 1.0]
            };
            let fill = mix(look.bar, look.surface, 0.55);
            let line = mix(look.bar, look.border, 0.7);
            let svg = tab_svg(at.size.x, at.size.y, fill, line);
            self.paint.picture(cx, &svg, at.size, at);
            self.paint.layer(cx);
        }
        let dot = rect(at.pos.x + self.inset, middle - 2.0, 4.0, 4.0);
        let state = self.states.get(index).copied().unwrap_or_default();
        let ink = match state {
            SyncState::OnDevice | SyncState::Saved => look.up,
            SyncState::Loading | SyncState::Saving => look.warning,
            SyncState::Offline | SyncState::Conflict => look.danger,
        };
        self.paint.face(cx, dot, ink, 2.0);

        let close = rect(
            at.pos.x + self.close_left(at.size.x),
            middle - self.close_size * 0.5,
            self.close_size,
            self.close_size,
        );
        let left = at.pos.x + self.inset + 11.0;
        let name = rect(
            left,
            at.pos.y,
            (close.pos.x - left - 2.0).max(0.0),
            at.size.y,
        );
        let (id, label) = self.tabs[index].clone();
        if self.renaming == Some(id) {
            let height = 18.0;
            let place = rect(name.pos.x, middle - height * 0.5, name.size.x, height);
            self.paint
                .face(cx, place, alpha(look.foreground, 0.07), 3.0);
            let line = rect(place.pos.x + 3.0, middle - 7.0, place.size.x - 6.0, 14.0);
            self.editor.draw_walk_all(cx, scope, Walk::abs_rect(line));
            if std::mem::take(&mut self.edit_next) {
                self.editor.as_zt_input().edit(cx);
            }
        } else {
            let ink = if active {
                (self.size, Weight::Semibold, look.foreground)
            } else {
                (self.size, Weight::Medium, look.muted)
            };
            self.paint.text(cx, &label, name, 0.0, ink);
        }
        let over = self.pointed == Some(Part::Close(index));
        let ground = if over {
            alpha(look.foreground, 0.1)
        } else {
            CLEAR
        };
        self.paint.face(cx, close, ground, 5.0);
        let ink = if over { look.foreground } else { look.muted };
        self.paint
            .icon(cx, Icon::Close, centered(close, 12.0), 1.8, ink);
    }
}

impl Widget for WorkspaceTabs {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        if self.renaming.is_some() {
            self.editor.handle_event(cx, event, scope);
            if let Event::Actions(actions) = event {
                let editor = self.editor.widget_uid();
                for action in actions.filter_widget_actions_cast::<TextInputAction>(editor) {
                    match action {
                        TextInputAction::Returned(..) | TextInputAction::KeyFocusLost => {
                            self.finish_rename(cx, true)
                        }
                        TextInputAction::Escaped => self.finish_rename(cx, false),
                        _ => {}
                    }
                }
            }
        }
        match event.hits(cx, self.draw_area.area()) {
            Hit::FingerHoverIn(hover) | Hit::FingerHoverOver(hover) => {
                let part = self.part_at(cx, hover.abs);
                if part.is_some() {
                    cx.set_cursor(MouseCursor::Hand);
                }
                self.point_at(cx, part);
            }
            Hit::FingerHoverOut(_) => self.point_at(cx, None),
            Hit::FingerDown(press) if press.is_primary_hit() => {
                let part = self.part_at(cx, press.abs);
                self.pressed = part;
                self.drag = Some((self.scroll, false));
                cx.widget_action(self.uid, TipAction::HoverOut);
                match part {
                    Some(Part::Tab(index)) if press.tap_count == 2 => self.start_rename(cx, index),
                    Some(tab @ Part::Tab(_)) if !press.device.is_touch() => {
                        cx.set_key_focus(self.draw_area.area());
                        self.activate(cx, tab);
                    }
                    _ => {}
                }
            }
            Hit::FingerMove(press) => {
                if let Some((start, dragging)) = self.drag {
                    let moved = press.abs_start.x - press.abs.x;
                    if (dragging || moved.abs() > DRAG_START) && self.max_scroll > 0.0 {
                        self.drag = Some((start, true));
                        self.scroll = (start + moved).clamp(0.0, self.max_scroll);
                        self.redraw(cx);
                    }
                }
            }
            Hit::FingerUp(press) => {
                let dragged = self.drag.take().is_none_or(|(_, dragged)| dragged);
                let started = self.pressed.take();
                if !press.is_over || press.cancelled || dragged {
                    return;
                }
                let Some(part) = self.part_at(cx, press.abs) else {
                    return;
                };
                // A mouse already chose its tab when it went down.
                let chosen = matches!(part, Part::Tab(_)) && !press.device.is_touch();
                if started == Some(part) && self.renaming.is_none() && !chosen {
                    self.activate(cx, part);
                }
            }
            Hit::FingerScroll(wheel) => {
                let by = if wheel.scroll.x.abs() > wheel.scroll.y.abs() {
                    wheel.scroll.x
                } else {
                    wheel.scroll.y
                };
                self.scroll = (self.scroll + by).clamp(0.0, self.max_scroll);
                self.redraw(cx);
            }
            Hit::KeyDown(key) => match key.key_code {
                KeyCode::ArrowLeft => self.report(cx, TabsAction::Step(-1)),
                KeyCode::ArrowRight => self.report(cx, TabsAction::Step(1)),
                KeyCode::F2 => self.start_rename(cx, self.active),
                _ => {}
            },
            _ => {}
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        if !self.visible {
            return DrawStep::done();
        }
        let outer = cx.walk_turtle(walk);
        self.drawn_at = outer.pos;
        let look = Theme::current(cx).palette();
        let count = self.tabs.len().max(1) as f64;
        // Neighbouring tabs share one curved foot, so the step between them is a foot
        // shorter than a tab, the same room as between the first tab and the button before it.
        let gaps = (self.gap - FOOT) * (count - 1.0);
        let room = (outer.size.x - TRAIL - self.add_size).max(0.0);
        // Without tabs the workspace menu lists them all.
        let shows_tabs = !self.compact && room >= MIN_ROOM;
        let room = if shows_tabs { room } else { 0.0 };
        let trail = if shows_tabs { TRAIL } else { 0.0 };
        let tab = ((room - gaps) / count).clamp(self.min_tab_width.min(room), self.tab_width);
        let step = tab + self.gap - FOOT;
        let content = tab * count + gaps;
        let shown = content.min(room);
        self.max_scroll = content - shown;
        if std::mem::take(&mut self.reveal) {
            let left = step * self.active as f64;
            self.scroll = self.scroll.min(left).max(left + tab - shown);
        }
        self.scroll = self.scroll.clamp(0.0, self.max_scroll);

        let used = shown + trail + self.add_size;
        let area = rect(outer.pos.x, outer.pos.y, used, outer.size.y);
        self.draw_area.draw_abs(cx, area);
        cx.add_nav_stop(self.draw_area.area(), NavRole::DropDown, Inset::default());
        self.spots.clear();

        let strip = rect(outer.pos.x, outer.pos.y, shown, outer.size.y);
        cx.begin_turtle(
            Walk::abs_rect(strip),
            Layout {
                clip_x: true,
                clip_y: true,
                ..Layout::default()
            },
        );
        self.paint.layer(cx);
        let top = outer.size.y - self.tab_height;
        let drawn = if shows_tabs { self.tabs.len() } else { 0 };
        // Plain tabs first, then the pointed one, then the selected one on top: a pointed tab
        // shows whole over its plain neighbours but stays under the selected tab's foot.
        // Spots follow the same order, and the last one listed wins a press.
        let pointed = match self.pointed {
            Some(Part::Tab(i) | Part::Close(i)) if i != self.active => Some(i),
            _ => None,
        };
        let order = (0..drawn)
            .filter(|i| *i != self.active && Some(*i) != pointed)
            .chain(pointed.filter(|i| *i < drawn))
            .chain((self.active < drawn).then_some(self.active));
        let order: Vec<usize> = order.collect();
        for index in order {
            let left = step * index as f64 - self.scroll;
            if left + tab < 0.0 || left > shown {
                continue;
            }
            let at = rect(outer.pos.x + left, outer.pos.y + top, tab, self.tab_height);
            self.draw_tab(cx, scope, index, at, &look);
            // Only the visible part of a tab can be pressed.
            let clipped = |x: f64, width: f64| {
                let start = x.max(0.0);
                (start, (x + width).min(shown) - start)
            };
            let (x, width) = clipped(left, tab);
            let place = rect(x, 0.0, width.max(0.0), outer.size.y);
            self.spots.push((place, Part::Tab(index)));
            let (x, width) = clipped(left + self.close_left(tab) - 2.0, self.close_size + 4.0);
            let place = rect(x, 0.0, width.max(0.0), outer.size.y);
            self.spots.push((place, Part::Close(index)));
        }
        cx.end_turtle();

        self.paint.layer(cx);
        let left = shown + trail;
        let y = (outer.size.y - self.add_size) * 0.5;
        let add = rect(
            outer.pos.x + left,
            outer.pos.y + y,
            self.add_size,
            self.add_size,
        );
        let over = self.pointed == Some(Part::Add);
        let veil = |amount| alpha(look.foreground, amount);
        let (ground, line, ink) = if over {
            (veil(0.12), veil(0.16), look.foreground)
        } else {
            (veil(0.07), veil(0.10), look.muted)
        };
        self.paint.outlined(cx, add, ground, 6.0, line);
        self.paint
            .icon(cx, Icon::Plus, centered(add, 14.0), 2.0, ink);
        let place = rect(left - 2.0, 0.0, self.add_size + 2.0, outer.size.y);
        self.spots.push((place, Part::Add));
        DrawStep::done()
    }

    fn semantics(&self, _cx: &Cx, node: &mut a11y_tree::Node) {
        node.role = a11y_tree::Role::TabList;
        node.states = a11y_tree::States::FOCUSABLE;
        node.set_size = self.tabs.len() as u32;
    }

    fn semantics_parts(&self, cx: &Cx, out: &mut Vec<(u64, Option<u64>, a11y_tree::Node)>) {
        let base = self.draw_area.area().rect(cx).pos;
        for (place, part) in &self.spots {
            let name = |index: usize| self.tabs.get(index).map_or("", |(_, name)| name);
            let (role, name) = match *part {
                Part::Tab(index) => (a11y_tree::Role::Tab, name(index).to_string()),
                Part::Close(index) => (a11y_tree::Role::Button, format!("× {}", name(index))),
                Part::Add => (a11y_tree::Role::Button, "+".to_string()),
            };
            let mut node = a11y_tree::Node {
                role,
                name,
                actions: a11y_tree::Actions::PRESS,
                bounds: makepad_platform::a11y::semantic_rect(Rect {
                    pos: base + place.pos,
                    size: place.size,
                }),
                ..Default::default()
            };
            let active = *part == Part::Tab(self.active);
            node.states.set(a11y_tree::States::SELECTED, active);
            out.push((part.key(), None, node));
        }
    }

    fn handle_action(
        &mut self,
        cx: &mut Cx,
        action: &a11y_tree::ActionRequest,
        _scope: &mut Scope,
    ) -> a11y_tree::ActionResult {
        if action.action != a11y_tree::Actions::PRESS {
            return a11y_tree::ActionResult::Unhandled;
        }
        let key = cx.a11y.action_part_key(action.node);
        let part = self.spots.iter().map(|(_, part)| *part);
        if let Some(part) = part.into_iter().find(|part| Some(part.key()) == key) {
            self.activate(cx, part);
        }
        a11y_tree::ActionResult::Handled
    }
}

impl WorkspaceTabsRef {
    pub fn is_renaming(&self) -> bool {
        self.borrow().is_some_and(|row| row.renaming.is_some())
    }

    pub fn set_tabs(&self, cx: &mut Cx, tabs: Vec<(WorkspaceId, String)>, active: usize) {
        if let Some(mut row) = self.borrow_mut() {
            row.reveal |= row.active != active || row.tabs.len() != tabs.len();
            let renaming = row.renaming;
            if tabs.iter().all(|(id, _)| Some(*id) != renaming) {
                row.renaming = None;
            }
            row.tabs = tabs;
            row.active = active;
            row.pointed = None;
            row.redraw(cx);
        }
    }

    pub fn set_states(&self, cx: &mut Cx, states: Vec<SyncState>, locale: Locale) {
        if let Some(mut row) = self.borrow_mut() {
            row.states = states;
            row.locale = locale;
            row.redraw(cx);
        }
    }

    /// The room between the workspace button and the actions, or only "+" in the compact bar.
    pub fn set_space(&self, width: f64, compact: bool) {
        if let Some(mut row) = self.borrow_mut() {
            let width = if compact { row.add_size } else { width };
            row.reveal |= row.walk.width != Size::Fixed(width);
            row.walk.width = Size::Fixed(width);
            row.walk.margin.left = if compact { 0.0 } else { -FOOT };
            row.compact = compact;
            if compact {
                row.renaming = None;
            }
        }
    }

    /// Where "+" (or else the open tab) is on the window, while tabs are shown.
    pub fn spot(&self, add: bool) -> Option<Rect> {
        let row = self.borrow()?;
        let wanted = if add {
            Part::Add
        } else {
            Part::Tab(row.active)
        };
        let (place, _) = row.spots.iter().find(|(_, part)| *part == wanted)?;
        (place.size.x > 1.0).then_some(Rect {
            pos: place.pos + row.drawn_at,
            size: place.size,
        })
    }

    /// Where one workspace's tab (or its close x) is on the window, while it shows.
    pub fn spot_of(&self, id: WorkspaceId, close: bool) -> Option<Rect> {
        let row = self.borrow()?;
        let at = row.tabs.iter().position(|(one, _)| *one == id)?;
        let wanted = if close {
            Part::Close(at)
        } else {
            Part::Tab(at)
        };
        let (place, _) = row.spots.iter().find(|(_, part)| *part == wanted)?;
        (place.size.x > 1.0).then_some(Rect {
            pos: place.pos + row.drawn_at,
            size: place.size,
        })
    }

    /// Opens the open tab's name for automated typing (Zoni) without taking OS keyboard focus.
    pub fn begin_typing(&self, cx: &mut Cx) {
        if let Some(mut row) = self.borrow_mut() {
            let active = row.active;
            row.reveal = true;
            row.start_rename(cx, active);
            row.edit_next = false;
            row.editor.set_text(cx, "");
        }
    }

    /// Shows `typed` in the name being typed.
    pub fn type_text(&self, cx: &mut Cx, typed: &str) {
        if let Some(mut row) = self.borrow_mut() {
            if row.renaming.is_some() && row.editor.text() != typed {
                row.editor.set_text(cx, typed);
                row.redraw(cx);
            }
        }
    }

    /// Closes the typing without a rename of its own: the caller renames.
    pub fn end_typing(&self, cx: &mut Cx) {
        if let Some(mut row) = self.borrow_mut() {
            row.finish_rename(cx, false);
        }
    }

    pub fn rename_active(&self, cx: &mut Cx) {
        if let Some(mut row) = self.borrow_mut() {
            let active = row.active;
            row.reveal = true;
            row.start_rename(cx, active);
        }
    }

    pub fn action(&self, actions: &Actions) -> Option<TabsAction> {
        actions
            .filter_widget_actions_cast::<TabsAction>(self.widget_uid())
            .find(|action| *action != TabsAction::None)
    }
}
