//! A ground that hangs from the line above it in a left or right corner, like the open workspace
//! tab turned over: it flows into that line and into the side with hollow corners.
use crate::tokens::Theme;
use makepad_widgets::*;

/// How far the hollow corners reach beyond the ground, below it and beside it. The padding of a
/// notch must leave this much room there.
pub const NOTCH_FOOT: f64 = 7.0;
/// How tall one is without them, with the line at its lower end.
pub const NOTCH_HEIGHT: f64 = 33.0;

script_mod! {
    use mod.prelude.widgets_internal.*
    use mod.widgets.*

    mod.widgets.ZtNotchBase = #(ZtNotch::register_widget(vm))
    mod.widgets.ZtNotch = set_type_default() do mod.widgets.ZtNotchBase{
        width: Fit
        height: #(NOTCH_HEIGHT + NOTCH_FOOT)
        flow: Right
        align: Align{x: 0.0 y: 0.5}
        show_bg: true
        draw_bg: mod.draw.DrawQuad{
            face: uniform(vec4(0.0, 0.0, 0.0, 0.0))
            line: uniform(vec4(0.0, 0.0, 0.0, 0.0))
            /** 1 in the right corner */
            mirror: uniform(0.0)
            pixel: fn() {
                let foot = 7.0
                let round = 9.0
                let size = self.rect_size - vec2(foot, foot)
                let at = self.pos * self.rect_size
                let p = vec2(mix(at.x, self.rect_size.x - at.x, self.mirror), at.y)
                // Below zero inside, measured to the nearest part of the outline.
                let beside = foot - length(p - vec2(size.x + foot, foot))
                let below = foot - length(p - vec2(foot, size.y + foot))
                let q = p - size + vec2(round, round)
                let body = min(max(q.x, q.y), 0.0) + length(max(q, vec2(0.0, 0.0))) - round
                let side = mix(body, below, step(p.x, foot))
                let d = mix(side, beside, step(p.y, foot))
                let scale = self.draw_pass.dpi_factor
                let outer = clamp(0.5 - d * scale, 0.0, 1.0)
                let ring = (outer - clamp(0.5 - (d + 1.0) * scale, 0.0, 1.0)) * self.line.w
                let fill = outer * self.face.w * (1.0 - ring)
                return vec4(self.face.xyz * fill + self.line.xyz * ring, fill + ring)
            }
        }
    }
}

/// A control in a top corner of a panel, set in a notch with hollow rounding.
#[derive(Script, ScriptHook, Widget)]
pub struct ZtNotch {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    /// In the right corner instead of the left one.
    #[live]
    mirrored: bool,
}

impl ZtNotch {
    /// The height without the hollow corner, the room at both ends and between the children.
    pub fn set_shape(&mut self, tall: f64, room: f64, gap: f64) {
        self.view.walk.height = Size::Fixed(tall + NOTCH_FOOT);
        let foot = |there| if there { NOTCH_FOOT } else { 0.0 };
        self.view.layout.padding.left = room + foot(self.mirrored);
        self.view.layout.padding.right = room + foot(!self.mirrored);
        self.view.layout.padding.bottom = NOTCH_FOOT + 1.0;
        self.view.layout.spacing = gap;
    }
}

impl Widget for ZtNotch {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope<'_, '_>) {
        self.view.handle_event(cx, event, scope);
        // What lies behind must not feel the pointer.
        if self.view.visible() {
            event.hits(cx, self.view.area());
        }
    }

    fn draw_walk(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        scope: &mut Scope<'_, '_>,
        walk: Walk,
    ) -> DrawStep {
        let palette = Theme::current(cx).palette();
        let (face, line) = (palette.surface, palette.border);
        let vars = &mut self.view.draw_bg.draw_vars;
        vars.set_uniform(cx, live_id!(face), &face);
        vars.set_uniform(cx, live_id!(line), &line);
        let mirror = if self.mirrored { 1.0 } else { 0.0 };
        vars.set_uniform(cx, live_id!(mirror), &[mirror]);
        self.view.draw_walk(cx, scope, walk)
    }
}
