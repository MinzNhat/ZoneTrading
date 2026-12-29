//! Fetched broker and symbol logos, kept in a shared texture map keyed by `"source"` or
//! `"source|symbol"`. Until a PNG arrives from Core, callers fall back to their monogram.
use makepad_widgets::*;
use std::collections::{HashMap, HashSet};

script_mod! {
    use mod.prelude.widgets_internal.*

    mod.widgets.DrawLogoBase = #(DrawLogo::script_component(vm))
    set_type_default() do #(DrawLogo::script_shader(vm)){
        ..mod.draw.DrawQuad
        image: texture_2d(float)

        pixel: fn() {
            let half = self.rect_size * 0.5
            let r = min(self.radius, min(half.x, half.y))
            let q = abs(self.pos * self.rect_size - half) - half + vec2(r, r)
            let d = min(max(q.x, q.y), 0.0) + length(max(q, vec2(0.0, 0.0))) - r
            let mask = clamp(0.5 - d * self.draw_pass.dpi_factor, 0.0, 1.0)
            let sample = self.image.sample(self.pos)
            let a = sample.w * mask
            return vec4(sample.xyz * a, a)
        }
    }
}

/// Draws a fetched logo with rounded corners.
#[derive(Script, ScriptHook)]
#[repr(C)]
pub struct DrawLogo {
    #[deref]
    draw_super: DrawQuad,
    #[live]
    radius: f32,
}

#[derive(Default)]
struct LogoStore {
    textures: HashMap<String, Option<Texture>>,
    requested: HashSet<String>,
    pending: Vec<String>,
}

/// Saves a decoded logo texture under `key` and requests a redraw.
pub fn store(cx: &mut Cx, key: String, texture: Texture) {
    cx.global::<LogoStore>().textures.insert(key, Some(texture));
    cx.redraw_all();
}

/// Records that `key` has no remote logo so it is not fetched repeatedly.
pub fn mark_missing(cx: &mut Cx, key: String) {
    cx.global::<LogoStore>().textures.insert(key, None);
}

/// Releases a transient failure so the next draw can retry fetching `key`.
pub fn unmark_requested(cx: &mut Cx, key: &str) {
    cx.global::<LogoStore>().requested.remove(key);
}

/// Drops cached negative entries (e.g. after signing in) so missing logos can be retried.
pub fn clear_missing(cx: &mut Cx) {
    let store = cx.global::<LogoStore>();
    store.textures.retain(|key, slot| {
        if slot.is_some() {
            true
        } else {
            store.requested.remove(key);
            false
        }
    });
    cx.redraw_all();
}

/// Drains logo keys requested by widgets during drawing.
pub fn take_pending(cx: &mut Cx) -> Vec<String> {
    std::mem::take(&mut cx.global::<LogoStore>().pending)
}

impl DrawLogo {
    /// Starts a draw call of its own, so logos sit above what was drawn before.
    pub fn layer(&mut self, cx: &mut Cx2d<'_, '_>) {
        self.draw_super.new_draw_call(cx);
    }

    /// Draws the logo if already loaded; returns `false` (and queues a fetch) otherwise.
    pub fn draw(&mut self, cx: &mut Cx2d<'_, '_>, key: &str, at: Rect, radius: f64) -> bool {
        if key.is_empty() {
            return false;
        }
        let found = {
            let store = cx.global::<LogoStore>();
            if let Some(slot) = store.textures.get(key) {
                slot.clone()
            } else {
                if store.requested.insert(key.to_string()) {
                    store.pending.push(key.to_string());
                    SignalToUI::set_ui_signal();
                }
                None
            }
        };
        let Some(texture) = found else {
            return false;
        };
        self.radius = radius as f32;
        // Bind the texture slot BEFORE new_draw_call so the draw call captures this exact Texture.
        self.draw_super.draw_vars.set_texture(0, &texture);
        self.draw_super.new_draw_call(cx);
        self.draw_super.draw_abs(cx, at);
        true
    }
}
