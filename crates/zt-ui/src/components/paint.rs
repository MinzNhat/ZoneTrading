//! What the shared controls draw with: rounded boxes, icons and Inter text.
use super::{icon_art::DrawIcon, logo_art::DrawLogo, Icon};
use crate::tokens::{vec, Palette, Rgba};
use makepad_widgets::*;

/// Font sizes are given in pixels, like the CSS they come from; the SDK counts in points.
const POINTS_PER_PIXEL: f64 = 0.75;

script_mod! {
    use mod.prelude.widgets_internal.*

    mod.widgets.Weight = set_type_default() do #(Weight::script_api(vm))

    mod.widgets.DrawBoxBase = #(DrawBox::script_component(vm))
    set_type_default() do #(DrawBox::script_shader(vm)){
        ..mod.draw.DrawQuad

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
            let half = size * 0.5
            let side = step(0.5, self.pos.x)
            let top = mix(self.square.x, self.square.y, side)
            let bottom = mix(self.square.w, self.square.z, side)
            let round = 1.0 - mix(top, bottom, step(0.5, self.pos.y))
            let r = min(self.radius, min(half.x, half.y)) * round
            let q = abs(self.pos * size - half) - half + vec2(r, r)
            let d = min(max(q.x, q.y), 0.0) + length(max(q, vec2(0.0, 0.0))) - r
            let scale = self.draw_pass.dpi_factor
            let snap = step(scale, 1.99) * step(0.001, self.border)
            let border = mix(self.border, max(1.0, floor(self.border * scale + 0.5)) / scale, snap)
            let outer = clamp(0.5 - d * scale, 0.0, 1.0)
            let ring = (outer - clamp(0.5 - (d + border) * scale, 0.0, 1.0)) * self.border_color.w
            let body = outer * self.color.w * (1.0 - ring)
            return vec4(self.color.xyz * body + self.border_color.xyz * ring, body + ring)
        }
    }

    // Inter replaces the first font of the theme's family; its fallbacks stay behind it.
    let inter = crate_resource("makepad_widgets:resources/Inter.ttf")
    mod.widgets.InterRegular = theme.font_regular{
        font_family +: {ibm_plex_text := FontMember{res: inter weight: 400.0 asc: 0.0 desc: 0.0}}
        line_spacing: 1.0
    }
    let InterMedium = theme.font_regular{
        font_family +: {ibm_plex_text := FontMember{res: inter weight: 500.0 asc: 0.0 desc: 0.0}}
        line_spacing: 1.0
    }
    let InterSemibold = theme.font_regular{
        font_family +: {ibm_plex_text := FontMember{res: inter weight: 600.0 asc: 0.0 desc: 0.0}}
        line_spacing: 1.0
    }
    mod.widgets.DrawRotatedTextBase = #(DrawRotatedText::script_component(vm))
    set_type_default() do #(DrawRotatedText::script_shader(vm)){
        ..mod.draw.DrawText

        vertex: fn() {
            let use_slug = if self.texture_index > 2.5 {1.0} else {0.0}
            let dpi = max(self.draw_pass.dpi_factor, 0.0001)
            let baseline = self.rect_pos.y + self.baseline_y + self.draw_list.view_shift.y
            let quad_pos = vec2(self.rect_pos.x, self.rect_pos.y + floor(baseline * dpi + 0.5) / dpi - baseline)

            let p_raster = mix(quad_pos, quad_pos + self.rect_size, self.geom.pos)
            let p_clipped_raster = clamp(p_raster, self.draw_clip.xy, self.draw_clip.zw) + self.draw_list.view_shift
            let p_normalized_raster = (p_clipped_raster - self.draw_list.view_shift - quad_pos) / self.rect_size

            let pad_lpx = self.aa_pad_px / dpi
            let content_rect_pos = quad_pos + vec2(pad_lpx, pad_lpx)
            let content_rect_size = vec2(
                max(self.rect_size.x - 2.0 * pad_lpx, 0.0001),
                max(self.rect_size.y - 2.0 * pad_lpx, 0.0001)
            )
            let p_slug = mix(content_rect_pos, content_rect_pos + content_rect_size, self.geom.pos)
            let jac = vec4(1.0 / content_rect_size.x, 0.0, 0.0, 1.0 / content_rect_size.y)
            let corner = self.geom.pos * 2.0 - 1.0
            let normal = if dot(corner, corner) > 0.000001 {
                corner
            } else {
                vec2(1.0, 0.0)
            }
            let dilated = self.slug_dilate(p_slug, self.geom.pos, jac, normal)
            let p_clipped_slug = clamp(dilated.zw, self.draw_clip.xy, self.draw_clip.zw) + self.draw_list.view_shift
            let p_sample_slug = p_clipped_slug - self.draw_list.view_shift
            let pos_slug = vec2(
                dilated.x + (p_sample_slug.x - dilated.z) * jac.x,
                dilated.y + (p_sample_slug.y - dilated.w) * jac.w
            )

            self.pos = mix(p_normalized_raster, pos_slug, use_slug)
            self.set_atlas_uvs(p_normalized_raster.xy)
            let base_pos = mix(p_clipped_raster, p_clipped_slug, use_slug)
            let c = cos(self.angle)
            let s = sin(self.angle)
            let rel = base_pos - self.pivot
            let rotated = vec2(rel.x * c - rel.y * s, rel.x * s + rel.y * c) + self.pivot
            let final_pos = clamp(rotated, self.draw_list.view_clip.xy, self.draw_list.view_clip.zw)
            self.world = self.draw_list.view_transform * vec4(
                final_pos.x,
                final_pos.y,
                self.glyph_depth + self.draw_call.zbias,
                1.
            )
            self.vertex_pos = self.draw_pass.camera_projection * (self.draw_pass.camera_view * self.world)
        }
    }

    mod.widgets.PainterBase = #(Painter::script_component(vm))
    mod.widgets.Painter = set_type_default() do mod.widgets.PainterBase{
        regular +: { text_style: mod.widgets.InterRegular }
        medium +: { text_style: InterMedium }
        semibold +: { text_style: InterSemibold crisp: 1.0 }
        mono +: { text_style: theme.font_code{line_spacing: 1.0} }
        rotated_regular +: { text_style: mod.widgets.InterRegular }
        rotated_semibold +: { text_style: InterSemibold crisp: 1.0 }
    }
}

/// Which face of the font text is drawn in.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Script, ScriptHook)]
pub enum Weight {
    /// Regular.
    #[pick]
    #[default]
    Regular,
    /// Medium.
    Medium,
    /// Semibold.
    Semibold,
    /// Monospaced.
    Mono,
}

/// A filled rounded box with an optional inner border.
#[derive(Script, ScriptHook)]
#[repr(C)]
pub struct DrawBox {
    #[deref]
    draw_super: DrawQuad,
    /// Fill colour.
    #[live]
    pub color: Vec4f,
    /// Colour of the inner border.
    #[live]
    pub border_color: Vec4f,
    /// Corner radius in pixels.
    #[live]
    pub radius: f32,
    /// Border width in pixels.
    #[live]
    pub border: f32,
    /// 1 makes a corner square: top left, top right, bottom right, bottom left.
    #[live]
    pub square: Vec4f,
}

#[derive(Script, ScriptHook)]
#[repr(C)]
pub struct DrawRotatedText {
    #[deref]
    draw_super: DrawText,
    #[live]
    pub pivot: Vec2f,
    #[live]
    pub angle: f32,
}

/// Draws boxes, icons, logos and text for widgets that paint themselves.
#[derive(Script, ScriptHook)]
pub struct Painter {
    #[live]
    face: DrawBox,
    #[live]
    glyph: DrawIcon,
    #[live]
    logo: DrawLogo,
    #[live]
    art: DrawSvg,
    #[live]
    regular: DrawText,
    #[live]
    medium: DrawText,
    #[live]
    semibold: DrawText,
    #[live]
    mono: DrawText,
    #[live]
    rotated_regular: DrawRotatedText,
    #[live]
    rotated_semibold: DrawRotatedText,
    /// Texts cut to fit a width, as found: a list scrolling draws the same cuts every frame.
    #[rust]
    cuts: std::collections::HashMap<CutKey, (String, Vec2d)>,
}

/// A text, its size and face in hundredths of a pixel, and the width it was cut to.
type CutKey = (String, u32, Weight, u32);

/// The most cuts kept before they are all forgotten and found again.
const MOST_CUTS: usize = 2048;

/// A rectangle at `x`, `y` of this size, in pixels.
pub fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
    Rect {
        pos: dvec2(x, y),
        size: dvec2(width, height),
    }
}

/// A square of `size` in the middle of `outer`.
pub fn centered(outer: Rect, size: f64) -> Rect {
    let pos = outer.pos + (outer.size - dvec2(size, size)) * 0.5;
    rect(pos.x, pos.y, size, size)
}

/// How a line of text looks: size in pixels, weight and colour.
pub type Ink = (f64, Weight, Rgba);

impl Painter {
    fn font(&mut self, weight: Weight, px: f64) -> &mut DrawText {
        let font = match weight {
            Weight::Regular => &mut self.regular,
            Weight::Medium => &mut self.medium,
            Weight::Semibold => &mut self.semibold,
            Weight::Mono => &mut self.mono,
        };
        font.text_style.font_size = (px * POINTS_PER_PIXEL) as f32;
        font
    }

    /// Puts everything drawn next above what is already drawn in this list.
    pub fn layer(&mut self, cx: &mut Cx2d<'_, '_>) {
        self.face.new_draw_call(cx);
        for font in [
            &mut self.regular,
            &mut self.medium,
            &mut self.semibold,
            &mut self.mono,
        ] {
            font.new_draw_call(cx);
        }
        self.rotated_regular.new_draw_call(cx);
        self.rotated_semibold.new_draw_call(cx);
        self.glyph.layer(cx);
        self.logo.layer(cx);
    }

    /// Draws a filled rounded box.
    pub fn face(&mut self, cx: &mut Cx2d<'_, '_>, at: Rect, fill: Rgba, radius: f64) {
        self.outlined(cx, at, fill, radius, [0.0; 4]);
    }

    /// A filled box where only the corners marked `true` are round: top left, top right,
    /// bottom right, bottom left.
    pub fn cell(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        at: Rect,
        fill: Rgba,
        radius: f64,
        round: [bool; 4],
    ) {
        let square = round.map(|round| if round { 0.0 } else { 1.0 });
        self.face.square = vec(square);
        self.face(cx, at, fill, radius);
        self.face.square = vec([0.0; 4]);
    }

    /// The thinnest line the screen can show without blurring, up to one pixel. `at` gives its
    /// place and length; the smaller side becomes its thickness.
    pub fn hairline(&mut self, cx: &mut Cx2d<'_, '_>, at: Rect, look: &Palette) {
        let scale = cx.current_dpi_factor().max(1.0);
        let thin = (0.5 * scale).round().max(1.0) / scale;
        // A whole pixel stands in for the half pixel of the design, so it is drawn weaker.
        let colour = if thin > 0.75 {
            look.separator
        } else {
            look.border
        };
        let snap = |value: f64| (value * scale).round() / scale;
        let place = if at.size.x < at.size.y {
            rect(snap(at.pos.x), at.pos.y, thin, at.size.y)
        } else {
            rect(at.pos.x, snap(at.pos.y), at.size.x, thin)
        };
        self.face(cx, place, colour, 0.0);
    }

    /// A box with a one pixel border.
    pub fn outlined(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        at: Rect,
        fill: Rgba,
        radius: f64,
        line: Rgba,
    ) {
        self.bordered(cx, at, fill, radius, (line, 1.0));
    }

    /// A box with a border of any width.
    pub fn bordered(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        at: Rect,
        fill: Rgba,
        radius: f64,
        (line, width): (Rgba, f64),
    ) {
        if fill[3] <= 0.0 && line[3] <= 0.0 {
            return;
        }
        self.face.color = vec(fill);
        self.face.radius = radius as f32;
        self.face.border_color = vec(line);
        self.face.border = width as f32;
        self.face.draw_abs(cx, at);
    }

    /// Draws an icon in `at` with lines `stroke` pixels wide.
    pub fn icon(&mut self, cx: &mut Cx2d<'_, '_>, icon: Icon, at: Rect, stroke: f64, colour: Rgba) {
        if icon == Icon::None {
            return;
        }
        self.glyph.draw(cx, icon, at, stroke, colour);
    }

    /// Draws a fetched broker or symbol logo if ready; queues a fetch and returns `false` otherwise.
    pub fn logo(&mut self, cx: &mut Cx2d<'_, '_>, key: &str, at: Rect, radius: f64) -> bool {
        self.logo.draw(cx, key, at, radius)
    }

    /// Draws a document of `size` with its own colours, scaled to fit `at`.
    pub fn picture(&mut self, cx: &mut Cx2d<'_, '_>, svg: &str, size: Vec2d, at: Rect) {
        self.art.color = vec4(-1.0, -1.0, -1.0, -1.0);
        self.svg(cx, svg, size, at);
    }

    fn svg(&mut self, cx: &mut Cx2d<'_, '_>, svg: &str, size: Vec2d, at: Rect) {
        self.art.load_from_str(svg);
        // The SDK scales the ink to the box; icons need their own margins kept.
        self.art.content_bounds = (0.0, 0.0, size.x as f32, size.y as f32);
        self.art.content_size = size;
        self.art.draw_abs(cx, at);
    }

    /// Size of `text` at `px` pixels in this weight.
    pub fn measure(&mut self, cx: &mut Cx2d<'_, '_>, text: &str, px: f64, weight: Weight) -> Vec2d {
        if text.is_empty() {
            return dvec2(0.0, 0.0);
        }
        let size = self
            .font(weight, px)
            .layout(cx, 0.0, 0.0, None, false, Align::default(), text)
            .size_in_lpxs;
        dvec2(size.width as f64, size.height as f64)
    }

    /// Breaks a text between words into lines of at most `room`.
    pub fn wrap(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        text: &str,
        room: f64,
        px: f64,
        weight: Weight,
    ) -> Vec<String> {
        // A line break in the text always starts a new line.
        let mut lines = Vec::new();
        for paragraph in text.split('\n') {
            lines.push(String::new());
            for word in paragraph.split_whitespace() {
                let line = lines
                    .last_mut()
                    .expect("a line was pushed for this paragraph");
                let longer = if line.is_empty() {
                    word.to_string()
                } else {
                    format!("{line} {word}")
                };
                if line.is_empty() || self.measure(cx, &longer, px, weight).x <= room {
                    *line = longer;
                } else {
                    lines.push(word.to_string());
                }
            }
        }
        lines
    }

    /// One line, centred vertically in `at`, placed by `align` (0 left to 1 right) and cut with
    /// an ellipsis when it does not fit.
    pub fn text(&mut self, cx: &mut Cx2d<'_, '_>, text: &str, at: Rect, align: f64, ink: Ink) {
        let (px, weight, colour) = ink;
        let mut size = self.measure(cx, text, px, weight);
        let mut shown = std::borrow::Cow::Borrowed(text);
        if size.x > at.size.x + 0.5 {
            let Some((cut, cut_size)) = self.cut_to_fit(cx, text, at.size.x, px, weight) else {
                return;
            };
            size = cut_size;
            shown = cut.into();
        }
        if size.x <= 0.0 {
            return;
        }
        let dpi = cx.current_dpi_factor().max(1.0);
        let snap = |v: f64| (v * dpi).round() / dpi;
        let pos = dvec2(
            snap(at.pos.x + (at.size.x - size.x).max(0.0) * align),
            snap(at.pos.y + (at.size.y - size.y) * 0.5),
        );
        let font = self.font(weight, px);
        if px <= 9.5 {
            font.stem_darken = 0.36;
            font.aa_2x2 = 1.0;
        } else {
            font.stem_darken = 0.2;
            font.aa_2x2 = 0.0;
        }
        font.color = vec(colour);
        font.draw_abs(cx, pos, &shown);
    }

    /// The longest start of `text` with an ellipsis that fits in `room`, and its size; none
    /// when not even one letter fits. Found in a few measures and remembered.
    fn cut_to_fit(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        text: &str,
        room: f64,
        px: f64,
        weight: Weight,
    ) -> Option<(String, Vec2d)> {
        let key = (
            text.to_string(),
            (px * 100.0).round() as u32,
            weight,
            (room * 2.0).floor().max(0.0) as u32,
        );
        if let Some(found) = self.cuts.get(&key) {
            return (!found.0.is_empty()).then(|| found.clone());
        }
        let ends: Vec<usize> = text.char_indices().map(|(at, _)| at).skip(1).collect();
        let shorter = |count: usize| format!("{}…", text[..ends[count - 1]].trim_end());
        // How many letters stay: the most that still fit, by halves.
        let (mut low, mut high) = (0, ends.len());
        let mut best = None;
        while low < high {
            let middle = (low + high).div_ceil(2);
            let candidate = shorter(middle);
            let size = self.measure(cx, &candidate, px, weight);
            if size.x <= room {
                best = Some((candidate, size));
                low = middle;
            } else {
                high = middle - 1;
            }
        }
        if self.cuts.len() >= MOST_CUTS {
            self.cuts.clear();
        }
        let kept = best.clone().unwrap_or((String::new(), Vec2d::default()));
        self.cuts.insert(key, kept);
        best
    }

    /// One line of text rotated by `angle` radians around `pivot`.
    #[allow(clippy::too_many_arguments)]
    pub fn text_rotated(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        text: &str,
        at: Rect,
        align: f64,
        ink: Ink,
        pivot: Vec2d,
        angle: f64,
    ) {
        if angle.abs() < 1e-4 {
            self.text(cx, text, at, align, ink);
            return;
        }
        let (px, weight, colour) = ink;
        let size = self.measure(cx, text, px, weight);
        if size.x <= 0.0 {
            return;
        }
        let pos = dvec2(
            at.pos.x + (at.size.x - size.x).max(0.0) * align,
            at.pos.y + (at.size.y - size.y) * 0.5,
        );
        let font = match weight {
            Weight::Semibold | Weight::Medium => &mut self.rotated_semibold,
            Weight::Regular | Weight::Mono => &mut self.rotated_regular,
        };
        font.text_style.font_size = (px * POINTS_PER_PIXEL) as f32;
        if px <= 9.5 {
            font.stem_darken = 0.36;
            font.aa_2x2 = 1.0;
        } else {
            font.stem_darken = 0.2;
            font.aa_2x2 = 0.0;
        }
        font.color = vec(colour);
        font.pivot = vec2(pivot.x as f32, pivot.y as f32);
        font.angle = angle as f32;
        font.draw_abs(cx, pos, text);
    }
}
