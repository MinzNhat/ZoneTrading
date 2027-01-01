//! Panels, labels and icons in theme colours.
use super::{paint::Painter, DrawBox, Icon, Weight};
use crate::tokens::{alpha, vec, Palette, Rgba, Theme, CLEAR, WHITE};
use makepad_widgets::*;

script_mod! {
    use mod.prelude.widgets_internal.*
    use mod.widgets.*

    mod.widgets.Tone = set_type_default() do #(Tone::script_api(vm))
    mod.widgets.Surface = set_type_default() do #(Surface::script_api(vm))

    // Widgets built on the panel name this too: a new type does not inherit the panel's shader.
    mod.widgets.PanelGround = mod.draw.DrawQuad{
        face: uniform(vec4(0.0, 0.0, 0.0, 0.0))
        line: uniform(vec4(0.0, 0.0, 0.0, 0.0))
        /** border widths: top, right, bottom, left */
        sides: uniform(vec4(0.0, 0.0, 0.0, 0.0))
        corner: uniform(0.0)
        /** 1.0: only the two top corners are round (a band across the top of a card) */
        top_only: uniform(0.0)
        // On a desktop screen at 125% (not whole device pixels per point) a box at a fractional
        // place spread each edge over two rows of pixels: one edge crisp and thin, the next
        // soft and thick. Its corners go to whole device pixels, and (in the pixel shader) a
        // line is a whole number of them. Dense phone screens (2x and more) are left as they are.
        span: varying(vec2f)
        vertex: fn() {
            let dpi = max(self.draw_pass.dpi_factor, 0.0001)
            let shift = self.draw_list.view_shift
            let from = self.rect_pos + shift
            let to = from + self.rect_size
            let snap = step(dpi, 1.99)
            // The nearest pixel, as a neighbour's edge rounds the same way, but never past the
            // clip of the view around it (that cut a button's last line off).
            let clip_lo = ceil((self.draw_clip.xy + shift) * dpi - 0.02) / dpi
            let clip_hi = floor((self.draw_clip.zw + shift) * dpi + 0.02) / dpi
            let near_from = floor(from * dpi + 0.5) / dpi
            let inside_from = max(near_from, clip_lo)
            let inside_to = min(floor(to * dpi + 0.5) / dpi, clip_hi)
            // A hairline (a 1 point separator) clipped to itself would be pushed out of its
            // clip or round away to nothing: it keeps one pixel at its nearest place.
            let least = max(step(vec2(0.001, 0.001), self.rect_size) / dpi, vec2(0.0001, 0.0001))
            let thin = step(inside_to - inside_from, least * 0.5)
            let from_px = mix(from, mix(inside_from, near_from, thin), snap)
            let to_px = mix(to, mix(inside_to, near_from + least, thin), snap)
            self.span = max(to_px - from_px, least)
            self.vertex_pos = self.clip_and_transform_vertex(from_px - shift, self.span)
        }
        pixel: fn() {
            let size = self.span
            let p = self.pos * size
            let half = size * 0.5
            let dpi = max(self.draw_pass.dpi_factor, 0.0001)
            let snap = step(dpi, 1.99)
            let whole = max(vec4(1.0, 1.0, 1.0, 1.0), floor(self.sides * dpi + 0.5)) / dpi
            let sides = mix(self.sides, whole * step(vec4(0.001, 0.001, 0.001, 0.001), self.sides), snap)
            let lower = step(half.y, p.y) * self.top_only
            let r = min(self.corner, min(half.x, half.y)) * (1.0 - lower)
            let q = abs(p - half) - half + vec2(r, r)
            let d = min(max(q.x, q.y), 0.0) + length(max(q, vec2(0.0, 0.0))) - r
            let scale = self.draw_pass.dpi_factor
            let outer = clamp(0.5 - d * scale, 0.0, 1.0)
            let round_edge = outer - clamp(0.5 - (d + sides.x) * scale, 0.0, 1.0)
            let top = step(0.001, sides.x) * clamp(0.5 + (sides.x - p.y) * scale, 0.0, 1.0)
            let right = step(0.001, sides.y) * clamp(0.5 + (sides.y - size.x + p.x) * scale, 0.0, 1.0)
            let bottom = step(0.001, sides.z) * clamp(0.5 + (sides.z - size.y + p.y) * scale, 0.0, 1.0)
            let left = step(0.001, sides.w) * clamp(0.5 + (sides.w - p.x) * scale, 0.0, 1.0)
            let flat_edge = max(max(top, right), max(bottom, left))
            let ring = mix(flat_edge, round_edge, step(0.001, r)) * self.line.w
            let body = outer * self.face.w * (1.0 - ring)
            return vec4(self.face.xyz * body + self.line.xyz * ring, body + ring)
        }
    }

    mod.widgets.ZtPanelBase = #(ZtPanel::register_widget(vm))
    /** A view with a themed ground: `surface` picks its colour, `edges` the sides that get a line. */
    mod.widgets.ZtPanel = set_type_default() do mod.widgets.ZtPanelBase{
        width: Fill
        height: Fit
        show_bg: true
        draw_bg: mod.widgets.PanelGround{}
    }

    mod.widgets.ZtLabelBase = #(ZtLabel::register_widget(vm))
    mod.widgets.ZtLabel = set_type_default() do mod.widgets.ZtLabelBase{
        width: Fit
        height: Fit
    }

    mod.widgets.ZtIconBase = #(ZtIcon::register_widget(vm))
    mod.widgets.ZtIcon = set_type_default() do mod.widgets.ZtIconBase{
        width: 14
        height: 14
    }
}

/// The role a text or an icon plays; the theme decides its colour.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Script, ScriptHook)]
pub enum Tone {
    /// Main text.
    #[pick]
    #[default]
    Foreground,
    /// Quieter text.
    Muted,
    /// Accent on a filled control.
    AccentText,
    /// Text on the accent.
    OnAccent,
    /// Up, gains.
    Positive,
    /// Care.
    Warning,
    /// Errors.
    Error,
}

impl Tone {
    /// Its colour in this palette.
    pub fn colour(self, palette: &Palette) -> Rgba {
        match self {
            Self::Foreground => palette.foreground,
            Self::Muted => palette.muted,
            Self::AccentText => palette.accent_text,
            Self::OnAccent => WHITE,
            Self::Positive => palette.up,
            Self::Warning => palette.warning,
            Self::Error => palette.error,
        }
    }
}

/// What a panel is filled with.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Script, ScriptHook)]
pub enum Surface {
    /// Nothing.
    #[pick]
    #[default]
    Clear,
    /// The page behind everything.
    Page,
    /// Bars and toolbars.
    Bar,
    /// Cards and popovers.
    Card,
    /// The filled control colour.
    Filled,
    /// A faint veil over what is behind: text fields.
    Field,
    /// The same in red, with a red edge: error messages.
    Error,
    /// The chosen one of a list.
    Chosen,
    /// A chart docking target, matching the chart-swap highlight.
    DropTarget,
    /// The accent itself: a small mark.
    Accent,
    /// A faint amber ground with an amber edge: a notice to read before going on.
    Warning,
}

impl Surface {
    fn colour(self, palette: &Palette) -> Rgba {
        match self {
            Self::Clear => CLEAR,
            Self::Page => palette.background,
            Self::Bar => palette.bar,
            Self::Card => palette.surface,
            Self::Filled => palette.secondary,
            Self::Field => alpha(palette.foreground, 0.03),
            Self::Error => alpha(palette.error, 0.07),
            Self::Chosen => palette.accent_tint,
            Self::DropTarget => alpha(palette.accent, 0.16),
            Self::Accent => palette.accent,
            Self::Warning => alpha(palette.warning, 0.1),
        }
    }

    fn edge(self, palette: &Palette) -> Rgba {
        match self {
            Self::Error => alpha(palette.error, 0.2),
            Self::DropTarget => palette.accent,
            Self::Warning => palette.warning,
            _ => palette.border,
        }
    }
}

/// A view filled with a surface, with thin borders and round corners.
#[derive(Script, ScriptHook, Widget)]
pub struct ZtPanel {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    /// What it is filled with.
    #[live]
    pub surface: Surface,
    /// Border width on each side. With a radius the top width is used all round.
    #[live]
    edges: Inset,
    #[live]
    radius: f64,
    /// Rounds only the top corners: a band across the top of a card, square where it meets
    /// what is under it.
    #[live]
    round_top_only: bool,
    /// Draws the edges in the accent colour, for a field that has the keyboard.
    #[live]
    pub active: bool,
    /// The panel under everything else in the window. The window is wiped with its colour
    /// instead of a box as large as the screen being painted, the dearest thing there is to
    /// draw without a graphics card.
    #[live]
    ground: bool,
}

impl ZtPanel {
    /// Lies at this point of the window instead of its place in the layout.
    pub fn put_at(&mut self, at: Vec2d) {
        self.view.walk.abs_pos = Some(at);
    }

    /// Makes it this many pixels wide.
    pub fn set_width(&mut self, width: f64) {
        self.view.walk.width = Size::Fixed(width);
    }

    /// Gives it this width.
    pub fn set_walk_width(&mut self, width: Size) {
        self.view.walk.width = width;
    }

    /// Makes it this many pixels high.
    pub fn set_height(&mut self, height: f64) {
        self.view.walk.height = Size::Fixed(height);
    }

    /// A card of its own floating over the page (a border all round, round corners), or the
    /// flat strip it is when docked (one hairline on `docked_edges`).
    pub fn set_float_look(&mut self, cx: &mut Cx, float: bool) {
        let (edges, radius) = if float {
            (
                Inset {
                    top: 1.0,
                    right: 1.0,
                    bottom: 1.0,
                    left: 1.0,
                },
                6.0,
            )
        } else {
            (
                Inset {
                    top: 0.0,
                    right: 0.0,
                    bottom: 1.0,
                    left: 0.0,
                },
                0.0,
            )
        };
        if self.edges.left != edges.left || self.radius != radius {
            self.edges = edges;
            self.radius = radius;
            self.view.redraw(cx);
        }
    }

    /// Gap between the children and the room at both ends, for layouts that follow the width.
    pub fn set_spacing(&mut self, gap: f64, start: f64, end: f64) {
        self.view.layout.spacing = gap;
        self.view.layout.padding.left = start;
        self.view.layout.padding.right = end;
    }
}

impl Widget for ZtPanel {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope<'_, '_>) {
        self.view.handle_event(cx, event, scope);
    }

    fn draw_walk(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        scope: &mut Scope<'_, '_>,
        walk: Walk,
    ) -> DrawStep {
        let palette = Theme::current(cx).palette();
        if self.ground {
            let window = cx.current_pass_id();
            cx.passes[window].clear_color = vec(self.surface.colour(&palette));
            self.view.show_bg = false;
            return self.view.draw_walk(cx, scope, walk);
        }
        let edges = [
            self.edges.top as f32,
            self.edges.right as f32,
            self.edges.bottom as f32,
            self.edges.left as f32,
        ];
        let vars = &mut self.view.draw_bg.draw_vars;
        vars.set_uniform(cx, live_id!(face), &self.surface.colour(&palette));
        let line = if self.active {
            palette.accent
        } else {
            self.surface.edge(&palette)
        };
        vars.set_uniform(cx, live_id!(line), &line);
        vars.set_uniform(cx, live_id!(sides), &edges);
        vars.set_uniform(cx, live_id!(corner), &[self.radius as f32]);
        let top_only = if self.round_top_only { 1.0 } else { 0.0 };
        vars.set_uniform(cx, live_id!(top_only), &[top_only]);
        self.view.draw_walk(cx, scope, walk)
    }
}

/// One line of text. With `width: Fill` it ends in an ellipsis instead of running over, or
/// goes on in the next line with `wrap: true`.
#[derive(Script, ScriptHook, Widget)]
pub struct ZtLabel {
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
    #[live]
    text: ArcStringMut,
    #[live]
    tone: Tone,
    #[live]
    weight: Weight,
    #[live(11.0)]
    size: f64,
    /// 0 left, 0.5 centre, 1 right.
    #[live]
    justify: f64,
    #[live]
    wrap: bool,
    #[live(true)]
    #[visible]
    visible: bool,
}

impl Widget for ZtLabel {
    fn handle_event(&mut self, _cx: &mut Cx, _event: &Event, _scope: &mut Scope<'_, '_>) {}

    fn draw_walk(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        _scope: &mut Scope<'_, '_>,
        mut walk: Walk,
    ) -> DrawStep {
        if !self.visible {
            return DrawStep::done();
        }
        let text = self.text.as_ref();
        if matches!(walk.width, Size::Fit { .. }) {
            let width = self.paint.measure(cx, text, self.size, self.weight).x;
            walk.width = Size::Fixed(width.ceil());
        }
        let line = (self.size * 1.5).ceil();
        let lines = if self.wrap {
            let room = cx.peek_walk_turtle(walk).size.x;
            self.paint.wrap(cx, text, room, self.size, self.weight)
        } else {
            vec![text.to_string()]
        };
        if matches!(walk.height, Size::Fit { .. }) {
            walk.height = Size::Fixed(line * lines.len() as f64);
        }
        let mut rect = cx.walk_turtle(walk);
        self.draw_area.draw_abs(cx, rect);
        let colour = self.tone.colour(&Theme::current(cx).palette());
        let ink = (self.size, self.weight, colour);
        if self.wrap {
            rect.size.y = line;
        }
        for text in lines {
            self.paint.text(cx, &text, rect, self.justify, ink);
            rect.pos.y += line;
        }
        DrawStep::done()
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

#[derive(Script, ScriptHook, Widget)]
pub struct ZtIcon {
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
    #[live]
    icon: Icon,
    #[live]
    tone: Tone,
    #[live(2.0)]
    stroke: f64,
    #[live(true)]
    #[visible]
    visible: bool,
}

impl Widget for ZtIcon {
    fn handle_event(&mut self, _cx: &mut Cx, _event: &Event, _scope: &mut Scope<'_, '_>) {}

    fn draw_walk(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        _scope: &mut Scope<'_, '_>,
        walk: Walk,
    ) -> DrawStep {
        if !self.visible {
            return DrawStep::done();
        }
        let rect = cx.walk_turtle(walk);
        self.draw_area.draw_abs(cx, rect);
        let colour = self.tone.colour(&Theme::current(cx).palette());
        self.paint.icon(cx, self.icon, rect, self.stroke, colour);
        DrawStep::done()
    }
}

impl ZtLabelRef {
    pub fn set_width(&self, cx: &mut Cx, width: Size) {
        if let Some(mut label) = self.borrow_mut() {
            if label.walk.width != width {
                label.walk.width = width;
                label.redraw(cx);
            }
        }
    }

    pub fn set_tone(&self, cx: &mut Cx, tone: Tone) {
        if let Some(mut label) = self.borrow_mut() {
            label.tone = tone;
            label.redraw(cx);
        }
    }
}

impl ZtIconRef {
    pub fn set_icon(&self, cx: &mut Cx, icon: Icon) {
        if let Some(mut shown) = self.borrow_mut() {
            shown.icon = icon;
            shown.redraw(cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Surface;
    use crate::tokens::{alpha, Theme};

    #[test]
    fn warning_surface_uses_amber_tint_and_warning_edge() {
        for theme in [Theme::Dark, Theme::Light] {
            let palette = theme.palette();
            assert_eq!(
                Surface::Warning.colour(&palette),
                alpha(palette.warning, 0.1)
            );
            assert_eq!(Surface::Warning.edge(&palette), palette.warning);
        }
    }
}
