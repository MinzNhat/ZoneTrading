//! Smooth GPU 2D-texture heatmap renderer: uploads a compact intensity-smoothed BGRA
//! texture and draws the entire heatmap surface in one bilinearly-filtered GPU quad.
use makepad_widgets::*;

script_mod! {
    use mod.prelude.widgets_internal.*

    mod.widgets.DrawHeatmapBase = #(DrawHeatmap::script_component(vm))
    set_type_default() do #(DrawHeatmap::script_shader(vm)){
        ..mod.draw.DrawQuad
        tex: texture_2d(float)

        pixel: fn() {
            return self.tex.sample(self.pos)
        }
    }
}

#[derive(Script, ScriptHook)]
#[repr(C)]
pub struct DrawHeatmap {
    #[deref]
    draw_super: DrawQuad,
}

impl DrawHeatmap {
    /// Uploads premultiplied BGRA pixels into `slot` (creating or updating the GPU texture)
    /// and draws one hardware-bilinearly-filtered quad covering `at`.
    pub fn draw(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        slot: &mut Option<Texture>,
        at: Rect,
        width: usize,
        height: usize,
        pixels: Vec<u32>,
    ) {
        if width == 0 || height == 0 || pixels.len() != width * height {
            return;
        }
        let format = TextureFormat::VecBGRAu8_32 {
            width,
            height,
            data: Some(pixels),
            updated: TextureUpdated::Full,
        };
        let texture = match slot {
            Some(tex) => {
                *tex.get_format(cx) = format;
                tex.clone()
            }
            None => {
                let tex = Texture::new_with_format(cx, format);
                *slot = Some(tex.clone());
                tex
            }
        };
        if self.draw_super.draw_vars.texture_slots[0]
            .as_ref()
            .map(|t| t.texture_id())
            != Some(texture.texture_id())
        {
            self.draw_super.new_draw_call(cx);
        }
        self.draw_super.draw_vars.set_texture(0, &texture);
        self.draw_super.draw_abs(cx, at);
    }
}

/// Packs straight RGBA (`0.0..=1.0`) into premultiplied little-endian BGRA (`0xAA_RR_GG_BB`)
/// so hardware bilinear filtering between transparent and glowing regions never creates dark fringes.
#[inline]
pub fn pack_premul_bgra(rgba: [f32; 4]) -> u32 {
    let a = rgba[3].clamp(0.0, 1.0);
    let r = (rgba[0].clamp(0.0, 1.0) * a * 255.0 + 0.5) as u32;
    let g = (rgba[1].clamp(0.0, 1.0) * a * 255.0 + 0.5) as u32;
    let b = (rgba[2].clamp(0.0, 1.0) * a * 255.0 + 0.5) as u32;
    let au = (a * 255.0 + 0.5) as u32;
    (au << 24) | (r << 16) | (g << 8) | b
}

/// Composites `src` (straight RGBA) over `dst` (straight RGBA) and returns premultiplied BGRA.
#[inline]
pub fn composite_premul_bgra(dst: [f32; 4], src: [f32; 4]) -> u32 {
    let sa = src[3].clamp(0.0, 1.0);
    let da = dst[3].clamp(0.0, 1.0);
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 1e-5 {
        return 0;
    }
    let inv = 1.0 - sa;
    let r = (src[0] * sa + dst[0] * da * inv).clamp(0.0, 1.0);
    let g = (src[1] * sa + dst[1] * da * inv).clamp(0.0, 1.0);
    let b = (src[2] * sa + dst[2] * da * inv).clamp(0.0, 1.0);
    let ru = (r * 255.0 + 0.5) as u32;
    let gu = (g * 255.0 + 0.5) as u32;
    let bu = (b * 255.0 + 0.5) as u32;
    let au = (out_a.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
    (au << 24) | (ru << 16) | (gu << 8) | bu
}
