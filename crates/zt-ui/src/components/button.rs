//! The one button: icon, text, shortcut hint and trailing icon, each optional.
use super::{
    centered,
    paint::{DrawBox, Painter},
    rect,
    surface::Tone,
    Icon, Weight,
};
use crate::tokens::{alpha, vec, Palette, Rgba, Theme, CLEAR, WHITE};
use makepad_widgets::{tip::TipAction, *};

script_mod! {
    use mod.prelude.widgets_internal.*
    use mod.widgets.*

    mod.widgets.ButtonVariant = set_type_default() do #(ButtonVariant::script_api(vm))

    mod.widgets.ZtButtonBase = #(ZtButton::register_widget(vm))
    mod.widgets.ZtButton = set_type_default() do mod.widgets.ZtButtonBase{
        width: Fit
        height: 26
        weight: mod.widgets.Weight.Medium
    }
    /** A square button that shows only its icon; give it a tooltip. */
    mod.widgets.ZtIconButton = mod.widgets.ZtButton{
        width: 28
        height: 28
        padding_x: 0
    }
}

/// How a button is filled.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Script, ScriptHook)]
pub enum ButtonVariant {
    /// No ground until the pointer is over it.
    #[pick]
    #[default]
    Ghost,
    /// Filled with the neutral control colour.
    Secondary,
    /// Filled with the accent.
    Primary,
    /// The popup colour with a border, for selects.
    Outline,
    /// A faint ground with a faint ring: the account button.
    Soft,
    /// Like ghost, red under the pointer: closing a window.
    Close,
}

#[derive(Clone, Debug, Default)]
pub enum ZtButtonAction {
    Clicked {
        /// Enter or Space rather than a press.
        by_key: bool,
    },
    #[default]
    None,
}

#[derive(Script, ScriptHook, Widget)]
pub struct ZtButton {
    #[uid]
    uid: WidgetUid,
    #[source]
    source: ScriptObjectRef,
    #[walk]
    walk: Walk,
    #[layout]
    layout: Layout,
    /// The ground, and the area that takes presses.
    #[redraw]
    #[live]
    draw_bg: DrawBox,
    #[live]
    paint: Painter,

    #[live]
    text: ArcStringMut,
    /// Right-aligned shortcut, shown when there is room.
    #[live]
    pub hint: String,
    /// Also the name a screen reader says when there is no text.
    #[live]
    pub tooltip: String,
    #[live]
    pub icon: Icon,
    #[live]
    pub icon_end: Icon,
    /// Keeps `icon_end` at the right edge of a wide button, as selects do.
    #[live(true)]
    pub spread: bool,
    #[live]
    pub variant: ButtonVariant,
    /// Text and icon colour at rest; hover and the active state may change it.
    #[live]
    pub tone: Tone,

    #[live(11.0)]
    pub size: f64,
    #[live]
    pub weight: Weight,
    #[live(14.0)]
    pub icon_size: f64,
    #[live(12.0)]
    pub icon_end_size: f64,
    #[live(2.0)]
    pub icon_stroke: f64,
    #[live(6.0)]
    pub radius: f64,
    #[live(8.0)]
    pub padding_x: f64,
    #[live(6.0)]
    pub gap: f64,
    /// 0 keeps the content at the left, 0.5 centres it.
    #[live(0.5)]
    pub justify: f64,
    /// Diameter of a filled circle behind the content, for initials.
    #[live]
    pub disc: f64,
    /// Extra room around the button that a finger may hit.
    #[live]
    pub touch_margin: Inset,

    /// Shown as chosen, for segments and open popovers.
    #[live]
    pub active: bool,
    /// The chosen ground is drawn by a `ZtSlideTabs` around it, which slides it between tabs:
    /// the button itself shows only the chosen ink.
    #[live]
    pub slid: bool,
    #[live(true)]
    pub enabled: bool,
    #[live(true)]
    #[visible]
    visible: bool,

    /// Shows this colour instead of a text: the button of a colour setting.
    #[rust]
    pub swatch: Option<Rgba>,
    /// A faint ground, ring and text of one colour: the buy or sell side of an order.
    #[rust]
    pub tint: Option<Rgba>,

    #[rust]
    hover: bool,
    #[rust]
    down: bool,
    /// Focus that came from the keyboard gets a ring.
    #[rust]
    focus_ring: bool,
    /// How chosen it looks, 0 to 1: it follows `active` over a moment instead of jumping.
    #[rust]
    lit: f64,
    #[rust]
    lit_at: f64,
    #[rust]
    lit_drawn: bool,
    #[rust]
    lit_frame: NextFrame,
}

/// Seconds a button takes to look chosen, or no longer chosen.
const LIT_SECS: f64 = 0.16;

impl ZtButton {
    /// Ground, border and the colour of the content.
    fn look(&self, palette: &Palette) -> (Rgba, Rgba, Rgba) {
        let target = if self.active { 1.0 } else { 0.0 };
        if self.lit == target {
            return self.look_as(palette, self.active);
        }
        let (from, to) = (self.look_as(palette, false), self.look_as(palette, true));
        let t = (self.lit * self.lit * (3.0 - 2.0 * self.lit)) as f32;
        let mix = |a: Rgba, b: Rgba| -> Rgba { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t) };
        (mix(from.0, to.0), mix(from.1, to.1), mix(from.2, to.2))
    }

    /// Steps `lit` toward `active` by the time that passed; true while it still has a way to go.
    fn step_lit(&mut self, now: f64) -> bool {
        let target = if self.active { 1.0 } else { 0.0 };
        let step = (now - self.lit_at).max(0.0) / LIT_SECS;
        self.lit_at = now;
        self.lit = if self.lit < target {
            (self.lit + step).min(target)
        } else {
            (self.lit - step).max(target)
        };
        self.lit != target
    }

    fn look_as(&self, palette: &Palette, active: bool) -> (Rgba, Rgba, Rgba) {
        let ink = self.tone.colour(palette);
        let veil = |amount| alpha(palette.foreground, amount);
        match self.variant {
            ButtonVariant::Ghost if active && self.slid => (CLEAR, CLEAR, palette.accent),
            ButtonVariant::Ghost if active => (palette.accent_tint, CLEAR, palette.accent),
            ButtonVariant::Ghost if self.hover => {
                let amount = if self.down { 0.12 } else { 0.07 };
                (veil(amount), CLEAR, palette.foreground)
            }
            ButtonVariant::Close if self.hover => (palette.danger, CLEAR, WHITE),
            ButtonVariant::Ghost | ButtonVariant::Close => (CLEAR, CLEAR, ink),
            ButtonVariant::Secondary if self.hover || active => {
                (palette.secondary_hover, CLEAR, ink)
            }
            ButtonVariant::Secondary => (palette.secondary, CLEAR, ink),
            ButtonVariant::Primary if self.hover => (palette.accent_hover, CLEAR, WHITE),
            ButtonVariant::Primary => (palette.accent, CLEAR, WHITE),
            ButtonVariant::Soft if self.hover || active => (veil(0.10), veil(0.20), ink),
            ButtonVariant::Soft => (veil(0.05), veil(0.10), ink),
            ButtonVariant::Outline if active => {
                let line = alpha(palette.accent, 0.42);
                (palette.accent_tint, line, palette.accent)
            }
            ButtonVariant::Outline if self.hover => (veil(0.05), palette.border, ink),
            ButtonVariant::Outline => (palette.surface, palette.border, ink),
        }
    }

    /// Everything that shows on screen, to tell whether a change needs a draw: a button set to
    /// what it already shows (often, as screens refresh) asks for no frame.
    fn appearance(&self) -> String {
        format!(
            "{:?}",
            (
                (
                    self.text.as_ref(),
                    &self.hint,
                    &self.tooltip,
                    self.icon,
                    self.icon_end
                ),
                (self.spread, self.variant, self.tone, self.size, self.weight),
                (
                    self.icon_size,
                    self.icon_end_size,
                    self.icon_stroke,
                    self.radius
                ),
                (
                    self.padding_x,
                    self.gap,
                    self.justify,
                    self.disc,
                    self.touch_margin
                ),
                (
                    self.active,
                    self.enabled,
                    self.visible,
                    self.swatch,
                    self.tint
                ),
                (
                    self.hover,
                    self.down,
                    self.focus_ring,
                    self.walk,
                    self.layout
                ),
            )
        )
    }

    /// What another button like this one is made from.
    pub fn like(&self) -> ScriptObjectRef {
        self.source.clone()
    }

    pub fn set_width(&mut self, width: f64) {
        self.walk.width = Size::Fixed(width);
    }

    /// As wide as its text, or sharing the room left with its neighbours.
    pub fn set_fit(&mut self, fit: bool) {
        self.walk.width = if fit { Size::fit() } else { Size::fill() };
    }

    pub fn set_margin(&mut self, margin: Inset) {
        self.walk.margin = margin;
    }

    pub fn set_height(&mut self, height: f64) {
        self.walk.height = Size::Fixed(height);
    }

    /// Width of the text, and of everything with its gaps.
    fn content_width(&mut self, cx: &mut Cx2d<'_, '_>) -> (f64, f64) {
        let text = self.text.as_ref();
        let text = self.paint.measure(cx, text, self.size, self.weight).x;
        let mut parts = vec![text.ceil()];
        if self.icon != Icon::None {
            parts.push(self.icon_size);
        }
        if self.icon_end != Icon::None {
            parts.push(self.icon_end_size);
        }
        let shown = parts.iter().filter(|width| **width > 0.0).count();
        let gaps = self.gap * shown.saturating_sub(1) as f64;
        (text, parts.iter().sum::<f64>() + gaps)
    }

    fn click(&mut self, cx: &mut Cx, by_key: bool) {
        cx.widget_action(self.uid, ZtButtonAction::Clicked { by_key });
    }

    fn show_tooltip(&self, cx: &mut Cx, show: bool) {
        if !self.tooltip.is_empty() {
            let action = if show {
                TipAction::HoverIn(self.tooltip.clone(), self.draw_bg.area().rect(cx))
            } else {
                TipAction::HoverOut
            };
            cx.widget_action(self.uid, action);
        }
    }

    fn draw_content(&mut self, cx: &mut Cx2d<'_, '_>, at: Rect, ink: Rgba, palette: &Palette) {
        let (text_width, content) = self.content_width(cx);
        let (top, height) = (at.pos.y, at.size.y);
        let inner = (at.size.x - self.padding_x * 2.0).max(0.0);
        let mut x = at.pos.x + self.padding_x + (inner - content).max(0.0) * self.justify;
        let mut end = at.pos.x + self.padding_x + inner;
        if self.icon != Icon::None {
            let slot = rect(x, top, self.icon_size, height);
            let place = centered(slot, self.icon_size);
            self.paint.icon(cx, self.icon, place, self.icon_stroke, ink);
            x += self.icon_size + self.gap;
        }
        if self.icon_end != Icon::None {
            let (left, colour) = if self.spread {
                (end - self.icon_end_size, palette.muted)
            } else {
                (x + text_width.ceil() + self.gap, ink)
            };
            end = left;
            let slot = rect(left, top, self.icon_end_size, height);
            let place = centered(slot, self.icon_end_size);
            self.paint
                .icon(cx, self.icon_end, place, self.icon_stroke, colour);
            end -= self.gap;
        }
        if !self.hint.is_empty() {
            let width = self.paint.measure(cx, &self.hint, 10.0, Weight::Mono).x;
            if x + text_width + self.gap * 2.0 + width <= end {
                let place = rect(end - width, top, width + 1.0, height);
                let faint = (10.0, Weight::Mono, alpha(palette.muted, 0.6));
                self.paint.text(cx, &self.hint, place, 0.0, faint);
                end -= width + self.gap;
            }
        }
        let place = rect(x, top, (end - x).max(0.0), height);
        let ink = (self.size, self.weight, ink);
        self.paint.text(cx, self.text.as_ref(), place, 0.0, ink);
    }
}

impl Widget for ZtButton {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, _scope: &mut Scope<'_, '_>) {
        if self.lit_frame.is_event(event).is_some() {
            self.lit_frame = if self.step_lit(Cx::time_now()) {
                cx.new_next_frame()
            } else {
                NextFrame::default()
            };
            self.redraw(cx);
        }
        if !self.visible {
            return;
        }
        if self.hover && !self.down {
            if let Event::MouseMove(mm) = event {
                let r = self.draw_bg.area().rect(cx);
                if !r.contains(mm.abs) {
                    self.hover = false;
                    self.show_tooltip(cx, false);
                    self.redraw(cx);
                }
            }
        }
        let options = HitOptions::new().with_touch_margin(self.touch_margin);
        match event.hits_with_options(cx, self.draw_bg.area(), options) {
            Hit::FingerHoverIn(_) => {
                if self.enabled {
                    cx.set_cursor(MouseCursor::Hand);
                }
                self.hover = self.enabled;
                self.show_tooltip(cx, true);
                self.redraw(cx);
            }
            Hit::FingerHoverOut(_) => {
                self.hover = false;
                self.show_tooltip(cx, false);
                self.redraw(cx);
            }
            Hit::FingerDown(press) if self.enabled && press.is_primary_hit() => {
                self.down = true;
                self.hover = true;
                self.show_tooltip(cx, false);
                cx.set_key_focus(self.draw_bg.area());
                self.redraw(cx);
            }
            Hit::FingerUp(press) if self.down => {
                self.down = false;
                self.hover = press.is_over && press.device.has_hovers();
                self.redraw(cx);
                if press.is_over && !press.cancelled {
                    self.click(cx, false);
                }
            }
            Hit::KeyFocus(_) => {
                self.focus_ring = !self.down;
                self.redraw(cx);
            }
            Hit::KeyFocusLost(_) => {
                self.focus_ring = false;
                self.redraw(cx);
            }
            Hit::KeyDown(key) if self.enabled && !key.is_repeat => {
                let enter = [KeyCode::ReturnKey, KeyCode::NumpadEnter, KeyCode::Space];
                if enter.contains(&key.key_code) {
                    self.click(cx, true);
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
        if !self.visible {
            return DrawStep::done();
        }
        let palette = Theme::current(cx).palette();
        let target = if self.active { 1.0 } else { 0.0 };
        if !self.lit_drawn {
            // A button appears as it is; only later changes are eased.
            self.lit_drawn = true;
            self.lit = target;
        } else if self.lit != target && self.lit_frame == NextFrame::default() {
            self.lit_at = Cx::time_now();
            self.lit_frame = cx.new_next_frame();
        }
        let (mut ground, mut line, mut ink) = self.look(&palette);
        if let Some(tint) = self.tint {
            let amount = if self.hover { 0.15 } else { 0.09 };
            (ground, line, ink) = (alpha(tint, amount), alpha(tint, 0.45), tint);
        }
        if self.focus_ring {
            line = palette.accent;
        }
        if !self.enabled {
            ink = alpha(ink, 0.45);
            ground[3] *= 0.45;
        }
        if matches!(walk.width, Size::Fit { .. }) {
            walk.width = Size::Fixed(self.content_width(cx).1 + self.padding_x * 2.0);
        }
        let at = cx.walk_turtle(walk);
        self.draw_bg.color = vec(ground);
        self.draw_bg.border_color = vec(line);
        self.draw_bg.border = 1.0;
        self.draw_bg.radius = self.radius as f32;
        self.draw_bg.draw_abs(cx, at);
        cx.add_nav_stop(self.draw_bg.area(), NavRole::DropDown, Inset::default());
        if self.disc > 0.0 {
            let place = centered(at, self.disc);
            self.paint
                .face(cx, place, palette.secondary, self.disc * 0.5);
        }
        if let Some(colour) = self.swatch {
            let face = rect(
                at.pos.x + 4.0,
                at.pos.y + 4.0,
                at.size.x - 8.0,
                at.size.y - 8.0,
            );
            self.paint.outlined(cx, face, colour, 3.0, palette.border);
        }
        self.draw_content(cx, at, ink, &palette);
        DrawStep::done()
    }

    fn semantics(&self, _cx: &Cx, node: &mut a11y_tree::Node) {
        node.role = a11y_tree::Role::Button;
        let name = match self.text.as_ref() {
            "" => self.tooltip.as_str(),
            text => text,
        };
        makepad_platform::a11y::set_string(&mut node.name, name);
        node.actions = a11y_tree::Actions::PRESS;
        node.states.set(a11y_tree::States::DISABLED, !self.enabled);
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
        if !self.enabled {
            return a11y_tree::ActionResult::Disabled;
        }
        self.click(cx, true);
        a11y_tree::ActionResult::Handled
    }

    fn text(&self) -> String {
        self.text.as_ref().to_string()
    }

    fn set_text(&mut self, cx: &mut Cx, text: &str) {
        if self.text.as_ref() != text {
            self.text.as_mut_empty().push_str(text);
            self.redraw(cx);
        }
    }
}

impl ZtButtonRef {
    fn action(&self, actions: &Actions) -> Option<bool> {
        actions
            .filter_widget_actions_cast::<ZtButtonAction>(self.widget_uid())
            .find_map(|action| match action {
                ZtButtonAction::Clicked { by_key } => Some(by_key),
                ZtButtonAction::None => None,
            })
    }

    /// It was pressed, by the pointer or a key.
    pub fn clicked(&self, actions: &Actions) -> bool {
        self.action(actions).is_some()
    }

    /// Enter or Space. A popover opens by itself on a press, but not on a key.
    pub fn clicked_by_key(&self, actions: &Actions) -> bool {
        self.action(actions) == Some(true)
    }

    /// Changes the button, and redraws it when that changed what it shows.
    pub fn update(&self, cx: &mut Cx, change: impl FnOnce(&mut ZtButton)) {
        if let Some(mut button) = self.borrow_mut() {
            let before = button.appearance();
            change(&mut button);
            if button.appearance() != before {
                button.redraw(cx);
            }
        }
    }

    /// As if it was pressed, for a guide that offers to do so.
    pub fn press(&self, cx: &mut Cx) {
        cx.widget_action(self.widget_uid(), ZtButtonAction::Clicked { by_key: false });
    }

    /// Sets the hint shown when the pointer rests on it.
    pub fn set_tooltip(&self, cx: &mut Cx, tooltip: &str) {
        self.update(cx, |button| button.tooltip = tooltip.to_string());
    }

    /// Marks it as the chosen one, or not.
    pub fn set_active(&self, cx: &mut Cx, active: bool) {
        self.update(cx, |button| button.active = active);
    }

    /// Marks the button of a popover. The popover takes the pointer while it is open, so the
    /// button would not notice that the pointer has left.
    pub fn set_open(&self, cx: &mut Cx, open: bool) {
        self.update(cx, |button| {
            button.active = open;
            button.hover = false;
        });
    }
}
