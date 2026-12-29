//! A conversation as chat bubbles: one's own messages on the right in the accent's tint, the
//! other side's on the left on the card colour, each with a small line of time and state
//! under it. It is as tall as its bubbles; put it in a scroll view.
use super::{paint::Painter, rect, DrawBox, Icon, Weight};
use crate::tokens::{alpha, Theme};
use makepad_widgets::*;

const PAD_X: f64 = 10.0;
const PAD_Y: f64 = 7.0;
const LINE: f64 = 16.0;
const META: f64 = 19.0;
const META_GAP: f64 = 4.0;
const GAP: f64 = 10.0;
const SIDE: f64 = 4.0;
const TEXT: f64 = 12.0;
const STEP_TEXT: f64 = 11.0;
const STEP_LINE: f64 = 16.0;
const STEP_GAP: f64 = 2.0;
const TILE_W: f64 = 54.0;
const TILE_H: f64 = 44.0;
const TILE_GAP: f64 = 6.0;
const CODE_PAD_X: f64 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SpanStyle {
    Regular,
    Bold,
    Code,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TextSpan {
    text: String,
    style: SpanStyle,
}

impl SpanStyle {
    fn weight(self) -> Weight {
        match self {
            Self::Bold => Weight::Semibold,
            Self::Regular | Self::Code => Weight::Regular,
        }
    }
}

fn push_span(out: &mut Vec<TextSpan>, text: &str, style: SpanStyle) {
    if text.is_empty() {
        return;
    }
    if let Some(last) = out.last_mut() {
        if last.style == style && style != SpanStyle::Code {
            last.text.push_str(text);
            return;
        }
    }
    out.push(TextSpan {
        text: text.to_string(),
        style,
    });
}

/// Parses inline Markdown (`**bold**`, `` `code` ``, headings `#..####`, and `- `/` * ` bullets)
/// for a single logical line. Unclosed markers stay literal.
fn parse_markdown_line(line: &str) -> Vec<TextSpan> {
    if line.trim().is_empty() {
        return Vec::new();
    }
    let mut base_style = SpanStyle::Regular;
    let mut out = Vec::new();
    let trimmed = line.trim_start();
    let leading = &line[..line.len() - trimmed.len()];
    let rest = if let Some(after) = strip_heading(trimmed) {
        base_style = SpanStyle::Bold;
        after
    } else if let Some(after) = trimmed
        .strip_prefix("- ")
        .or_else(|| trimmed.strip_prefix("* "))
    {
        if !leading.is_empty() {
            push_span(&mut out, leading, SpanStyle::Regular);
        }
        push_span(&mut out, "• ", SpanStyle::Regular);
        after
    } else {
        line
    };

    let mut i = 0;
    let bytes = rest.as_bytes();
    while i < rest.len() {
        if rest[i..].starts_with("**") {
            if let Some(end_rel) = rest[i + 2..].find("**") {
                if end_rel > 0 {
                    let inner = &rest[i + 2..i + 2 + end_rel];
                    push_span(&mut out, inner, SpanStyle::Bold);
                    i += 2 + end_rel + 2;
                    continue;
                }
            }
        } else if bytes[i] == b'`' {
            if let Some(end_rel) = rest[i + 1..].find('`') {
                if end_rel > 0 {
                    let inner = &rest[i + 1..i + 1 + end_rel];
                    push_span(&mut out, inner, SpanStyle::Code);
                    i += 1 + end_rel + 1;
                    continue;
                }
            }
        }
        // Advance one UTF-8 character as plain text (at `base_style`).
        let Some(ch) = rest[i..].chars().next() else {
            break;
        };
        let next = i + ch.len_utf8();
        push_span(&mut out, &rest[i..next], base_style);
        i = next;
    }
    out
}

fn strip_heading(trimmed: &str) -> Option<&str> {
    let hashes = trimmed.bytes().take_while(|&b| b == b'#').count();
    if (1..=4).contains(&hashes) && trimmed.as_bytes().get(hashes) == Some(&b' ') {
        Some(&trimmed[hashes + 1..])
    } else {
        None
    }
}

fn span_width(paint: &mut Painter, cx: &mut Cx2d<'_, '_>, span: &TextSpan, size: f64) -> f64 {
    let w = paint.measure(cx, &span.text, size, span.style.weight()).x;
    if span.style == SpanStyle::Code {
        w + CODE_PAD_X * 2.0
    } else {
        w
    }
}

fn wrap_styled_line(
    paint: &mut Painter,
    cx: &mut Cx2d<'_, '_>,
    spans: &[TextSpan],
    room: f64,
    size: f64,
) -> Vec<Vec<TextSpan>> {
    if spans.is_empty() {
        return vec![Vec::new()];
    }
    let mut lines: Vec<Vec<TextSpan>> = Vec::new();
    let mut cur: Vec<TextSpan> = Vec::new();
    let mut cur_w = 0.0;

    for span in spans {
        // Inline code spans stay together unless wider than `room`.
        if span.style == SpanStyle::Code {
            let w = span_width(paint, cx, span, size);
            if !cur.is_empty() && cur_w + w > room {
                lines.push(std::mem::take(&mut cur));
                cur_w = 0.0;
            }
            cur.push(span.clone());
            cur_w += w;
            continue;
        }
        // Tokenize into alternating whitespace and non-whitespace runs.
        let mut idx = 0;
        let s = span.text.as_str();
        while let Some(first) = s[idx..].chars().next() {
            let is_ws = first.is_whitespace();
            let mut end = idx;
            for (off, ch) in s[idx..].char_indices() {
                if ch.is_whitespace() != is_ws {
                    break;
                }
                end = idx + off + ch.len_utf8();
            }
            let tok = &s[idx..end];
            idx = end;
            if is_ws && cur.is_empty() {
                continue;
            }
            let tok_w = paint.measure(cx, tok, size, span.style.weight()).x;
            if cur_w + tok_w <= room {
                push_span(&mut cur, tok, span.style);
                cur_w += tok_w;
                continue;
            }
            if !cur.is_empty() {
                lines.push(std::mem::take(&mut cur));
                cur_w = 0.0;
                if is_ws {
                    continue;
                }
            }
            // Single token wider than `room`: break by character.
            if tok_w > room {
                let mut piece = String::new();
                for ch in tok.chars() {
                    piece.push(ch);
                    let pw = paint.measure(cx, &piece, size, span.style.weight()).x;
                    if pw > room && piece.chars().count() > 1 {
                        piece.pop();
                        push_span(&mut cur, &piece, span.style);
                        lines.push(std::mem::take(&mut cur));
                        piece.clear();
                        piece.push(ch);
                    }
                }
                if !piece.is_empty() {
                    let pw = paint.measure(cx, &piece, size, span.style.weight()).x;
                    push_span(&mut cur, &piece, span.style);
                    cur_w = pw;
                }
            } else {
                push_span(&mut cur, tok, span.style);
                cur_w = tok_w;
            }
        }
    }
    if !cur.is_empty() || lines.is_empty() {
        lines.push(cur);
    }
    lines
}

script_mod! {
    use mod.prelude.widgets_internal.*
    use mod.widgets.*

    mod.widgets.DrawThumbBase = #(DrawThumb::script_component(vm))
    set_type_default() do #(DrawThumb::script_shader(vm)){
        ..mod.draw.DrawQuad
        image: texture_2d(float)

        pixel: fn() {
            let half = self.rect_size * 0.5
            let r = min(self.radius, min(half.x, half.y))
            let q = abs(self.pos * self.rect_size - half) - half + vec2(r, r)
            let d = min(max(q.x, q.y), 0.0) + length(max(q, vec2(0.0, 0.0))) - r
            let mask = clamp(0.5 - d * self.draw_pass.dpi_factor, 0.0, 1.0)
            let uv = self.uv_rect.xy + self.pos * self.uv_rect.zw
            let sample = self.image.sample(uv)
            let a = sample.w * mask
            return vec4(sample.xyz * a, a)
        }
    }

    mod.widgets.ZtChatBase = #(ZtChat::register_widget(vm))
    mod.widgets.ZtChat = set_type_default() do mod.widgets.ZtChatBase{
        width: Fill height: Fit
    }

    mod.widgets.ZtImageViewerBase = #(ZtImageViewer::register_widget(vm))
    mod.widgets.ZtImageViewer = set_type_default() do mod.widgets.ZtImageViewerBase{
        width: 0 height: 0
    }
}

#[derive(Script, ScriptHook)]
#[repr(C)]
pub struct DrawThumb {
    #[deref]
    draw_super: DrawQuad,
    #[live]
    radius: f32,
    /// UV sub-rectangle `(u0, v0, u_span, v_span)` for center-crop cover or full contain.
    #[live]
    uv_rect: Vec4f,
}

impl DrawThumb {
    fn draw_image(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        texture: &Texture,
        at: Rect,
        radius: f64,
        uv_rect: Vec4f,
    ) {
        self.radius = radius as f32;
        self.uv_rect = uv_rect;
        self.draw_super.draw_vars.set_texture(0, texture);
        self.draw_super.new_draw_call(cx);
        self.draw_super.draw_abs(cx, at);
    }
}

/// A decoded picture kept in page memory for chat thumbnails and full-size preview.
#[derive(Clone, Debug)]
pub struct ChatImage {
    /// Id of the picture in page memory.
    pub id: u64,
    /// The picture on the GPU, once it is made.
    pub texture: Option<Texture>,
    /// Width in pixels.
    pub width: usize,
    /// Height in pixels.
    pub height: usize,
}

impl PartialEq for ChatImage {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && self.width == other.width && self.height == other.height
    }
}

#[derive(Clone, Debug, Default)]
pub enum ZtChatAction {
    OpenImage(u64),
    #[default]
    None,
}

/// One bubble.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChatBubble {
    /// Written by the person using the app: drawn on the right.
    pub mine: bool,
    /// Its words.
    pub text: String,
    /// The small line under it: time, kind, state.
    pub meta: String,
    /// Pictures sent with it, shown as small tiles above its words.
    pub images: Vec<ChatImage>,
}

#[derive(Script, ScriptHook, Widget)]
pub struct ZtChat {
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
    thumb: DrawThumb,
    /// The other side writes on the ground, not in bubbles, as in an AI chat; its lines that
    /// start with ✓ or ✕ are small steps.
    #[live]
    flat: bool,
    #[rust]
    bubbles: Vec<ChatBubble>,
    #[rust]
    empty: String,
    #[rust]
    tile_hits: Vec<(Rect, ChatImage)>,
}

impl Widget for ZtChat {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, _scope: &mut Scope<'_, '_>) {
        if self.tile_hits.is_empty() {
            return;
        }
        match event.hits(cx, self.draw_area.area()) {
            Hit::FingerHoverIn(hover) | Hit::FingerHoverOver(hover) => {
                if self
                    .tile_hits
                    .iter()
                    .any(|(rect, _)| rect.contains(hover.abs))
                {
                    cx.set_cursor(MouseCursor::Hand);
                }
            }
            Hit::FingerUp(press) if !press.cancelled && press.is_over => {
                if let Some((_, image)) = self
                    .tile_hits
                    .iter()
                    .find(|(rect, _)| rect.contains(press.abs))
                {
                    cx.widget_action(self.uid, ZtChatAction::OpenImage(image.id));
                }
            }
            _ => {}
        }
    }

    fn draw_walk(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        _scope: &mut Scope<'_, '_>,
        walk: Walk,
    ) -> DrawStep {
        let look = Theme::current(cx).palette();
        let width = cx.turtle().max_width(walk).unwrap_or(320.0).max(160.0);
        let room = (width * 0.78 - PAD_X * 2.0).max(80.0);
        let wide_room = (width - SIDE * 2.0).max(80.0);
        let bubbles = self.bubbles.clone();
        let flat = self.flat;
        let step = |bubble: &ChatBubble| {
            flat && !bubble.mine && (bubble.text.starts_with('✓') || bubble.text.starts_with('✕'))
        };
        let plain = |bubble: &ChatBubble| flat && !bubble.mine;
        let laid: Vec<(Vec<Vec<TextSpan>>, f64)> = bubbles
            .iter()
            .map(|bubble| {
                let is_step = step(bubble);
                let (room, size) = match () {
                    _ if is_step => (wide_room, STEP_TEXT),
                    _ if plain(bubble) => (wide_room, TEXT),
                    _ => (room, TEXT),
                };
                let lines: Vec<Vec<TextSpan>> = bubble
                    .text
                    .lines()
                    .flat_map(|line| {
                        if line.trim().is_empty() {
                            vec![Vec::new()]
                        } else if is_step {
                            self.paint
                                .wrap(cx, line, room, size, Weight::Regular)
                                .into_iter()
                                .map(|text| {
                                    vec![TextSpan {
                                        text,
                                        style: SpanStyle::Regular,
                                    }]
                                })
                                .collect()
                        } else {
                            let parsed = parse_markdown_line(line);
                            wrap_styled_line(&mut self.paint, cx, &parsed, room, size)
                        }
                    })
                    .collect();
                let widest = lines
                    .iter()
                    .map(|spans| {
                        spans
                            .iter()
                            .map(|sp| span_width(&mut self.paint, cx, sp, size))
                            .sum::<f64>()
                    })
                    .fold(0.0, f64::max);
                (lines, widest)
            })
            .collect();
        let heights: Vec<f64> = laid
            .iter()
            .zip(&bubbles)
            .map(|((lines, _), bubble)| {
                let count = lines.len().max(1) as f64;
                let meta = if bubble.meta.is_empty() && flat {
                    0.0
                } else {
                    META
                };
                let tiles = if !bubble.images.is_empty() {
                    TILE_H + TILE_GAP
                } else {
                    0.0
                };
                if step(bubble) {
                    count * STEP_LINE
                } else if plain(bubble) {
                    count * LINE + meta
                } else {
                    PAD_Y * 2.0 + tiles + count * LINE + meta
                }
            })
            .collect();
        // Steps of one run sit close together.
        let gaps: Vec<f64> = (0..bubbles.len())
            .map(|index| match bubbles.get(index + 1) {
                Some(next) if step(&bubbles[index]) && step(next) => STEP_GAP,
                Some(_) => GAP,
                None => 0.0,
            })
            .collect();
        let total = if bubbles.is_empty() {
            64.0
        } else {
            heights.iter().sum::<f64>() + gaps.iter().sum::<f64>() + 4.0
        };
        let at = cx.walk_turtle(Walk {
            width: Size::Fixed(width),
            height: Size::Fixed(total),
            ..walk
        });
        self.draw_area.color = vec4(0.0, 0.0, 0.0, 0.0);
        self.draw_area.draw_abs(cx, at);
        if bubbles.is_empty() {
            let text = self.empty.clone();
            self.paint
                .text(cx, &text, at, 0.5, (11.0, Weight::Regular, look.muted));
            return DrawStep::done();
        }
        self.tile_hits.clear();
        let mut y = at.pos.y + 2.0;
        for (index, bubble) in bubbles.iter().enumerate() {
            let (lines, widest) = &laid[index];
            if step(bubble) || plain(bubble) {
                let small = step(bubble);
                let (size, line_h) = if small {
                    (STEP_TEXT, STEP_LINE)
                } else {
                    (TEXT, LINE)
                };
                let ink = match () {
                    _ if small && bubble.text.starts_with('✕') => look.error,
                    _ if small => look.muted,
                    _ => look.foreground,
                };
                let x = at.pos.x + SIDE;
                for (row, spans) in lines.iter().enumerate() {
                    let row_y = y + row as f64 * line_h;
                    let mut cursor_x = x;
                    for sp in spans {
                        let w = span_width(&mut self.paint, cx, sp, size);
                        if sp.style == SpanStyle::Code {
                            let pill = rect(cursor_x, row_y + 1.0, w, line_h - 2.0);
                            self.paint.face(cx, pill, alpha(look.foreground, 0.09), 3.0);
                            let inner_at =
                                rect(cursor_x + CODE_PAD_X, row_y, w - CODE_PAD_X * 2.0, line_h);
                            self.paint.text(
                                cx,
                                &sp.text,
                                inner_at,
                                0.0,
                                (size, sp.style.weight(), ink),
                            );
                        } else {
                            let span_at = rect(cursor_x, row_y, w + 1.0, line_h);
                            self.paint.text(
                                cx,
                                &sp.text,
                                span_at,
                                0.0,
                                (size, sp.style.weight(), ink),
                            );
                        }
                        cursor_x += w;
                    }
                }
                if !small && !bubble.meta.is_empty() {
                    let meta_at = rect(
                        x,
                        y + lines.len().max(1) as f64 * line_h + META_GAP,
                        wide_room,
                        META - META_GAP - 2.0,
                    );
                    self.paint.text(
                        cx,
                        &bubble.meta,
                        meta_at,
                        0.0,
                        (10.0, Weight::Regular, look.muted),
                    );
                }
                y += heights[index] + gaps[index];
                continue;
            }
            let meta_width = self
                .paint
                .measure(cx, &bubble.meta, 10.0, Weight::Regular)
                .x;
            let count = bubble.images.len() as f64;
            let tiles_w = (count * (TILE_W + TILE_GAP) - TILE_GAP).max(0.0);
            let tiles_h = if !bubble.images.is_empty() {
                TILE_H + TILE_GAP
            } else {
                0.0
            };
            let inner = widest.max(meta_width - PAD_X).max(tiles_w).max(24.0);
            let box_w = inner + PAD_X * 2.0;
            let box_h = PAD_Y * 2.0 + tiles_h + lines.len().max(1) as f64 * LINE;
            let x = if bubble.mine {
                at.pos.x + width - box_w - SIDE
            } else {
                at.pos.x + SIDE
            };
            let face = rect(x, y, box_w, box_h);
            // A tail on the sender's side: that corner stays square.
            let round = if bubble.mine {
                [true, true, false, true]
            } else {
                [true, true, true, false]
            };
            if bubble.mine {
                self.paint
                    .cell(cx, face, alpha(look.accent, 0.22), 10.0, round);
            } else {
                let fill = look.secondary;
                self.paint.cell(cx, face, fill, 10.0, round);
            }
            // The pictures: framed tiles with a picture mark, on the side of the words.
            let tiles_x = if bubble.mine {
                x + box_w - PAD_X - tiles_w
            } else {
                x + PAD_X
            };
            for (img_idx, image) in bubble.images.iter().enumerate() {
                let tile = rect(
                    tiles_x + img_idx as f64 * (TILE_W + TILE_GAP),
                    y + PAD_Y,
                    TILE_W,
                    TILE_H,
                );
                if let Some(texture) = image
                    .texture
                    .as_ref()
                    .filter(|_| image.width > 0 && image.height > 0)
                {
                    let img_aspect = image.width as f64 / image.height as f64;
                    let box_aspect = TILE_W / TILE_H;
                    let (u0, v0, uw, vh) = if img_aspect > box_aspect {
                        let uw = box_aspect / img_aspect;
                        ((1.0 - uw) * 0.5, 0.0, uw, 1.0)
                    } else {
                        let vh = img_aspect / box_aspect;
                        (0.0, (1.0 - vh) * 0.5, 1.0, vh)
                    };
                    self.thumb.draw_image(
                        cx,
                        texture,
                        tile,
                        6.0,
                        vec4(u0 as f32, v0 as f32, uw as f32, vh as f32),
                    );
                    self.paint
                        .outlined(cx, tile, [0.0; 4], 6.0, alpha(look.border, 0.9));
                } else {
                    self.paint
                        .outlined(cx, tile, alpha(look.background, 0.7), 6.0, look.border);
                    let mark = rect(
                        tile.pos.x + (TILE_W - 16.0) / 2.0,
                        tile.pos.y + (TILE_H - 16.0) / 2.0,
                        16.0,
                        16.0,
                    );
                    self.paint.icon(cx, Icon::ImageFile, mark, 1.6, look.muted);
                }
                self.tile_hits.push((tile, image.clone()));
            }
            for (row, spans) in lines.iter().enumerate() {
                let row_y = y + PAD_Y + tiles_h + row as f64 * LINE;
                let mut cursor_x = x + PAD_X;
                for sp in spans {
                    let w = span_width(&mut self.paint, cx, sp, TEXT);
                    if sp.style == SpanStyle::Code {
                        let pill = rect(cursor_x, row_y + 1.0, w, LINE - 2.0);
                        self.paint.face(cx, pill, alpha(look.foreground, 0.09), 3.0);
                        let inner_at =
                            rect(cursor_x + CODE_PAD_X, row_y, w - CODE_PAD_X * 2.0, LINE);
                        self.paint.text(
                            cx,
                            &sp.text,
                            inner_at,
                            0.0,
                            (TEXT, sp.style.weight(), look.foreground),
                        );
                    } else {
                        let span_at = rect(cursor_x, row_y, w + 1.0, LINE);
                        self.paint.text(
                            cx,
                            &sp.text,
                            span_at,
                            0.0,
                            (TEXT, sp.style.weight(), look.foreground),
                        );
                    }
                    cursor_x += w;
                }
            }
            let meta_at = rect(x, y + box_h + 1.0 + META_GAP, box_w, META - META_GAP - 2.0);
            let align = if bubble.mine { 1.0 } else { 0.0 };
            self.paint.text(
                cx,
                &bubble.meta,
                meta_at,
                align,
                (10.0, Weight::Regular, look.muted),
            );
            y += heights[index] + gaps[index];
        }
        DrawStep::done()
    }
}

impl ZtChatRef {
    /// The conversation, oldest first; `empty` shows when there is none.
    pub fn show(&self, cx: &mut Cx, bubbles: Vec<ChatBubble>, empty: &str) {
        if let Some(mut chat) = self.borrow_mut() {
            chat.bubbles = bubbles;
            chat.empty = empty.to_string();
            chat.redraw(cx);
        }
    }

    /// Returns the clicked thumbnail image, if any.
    pub fn opened_image(&self, actions: &Actions) -> Option<ChatImage> {
        let id = actions
            .filter_widget_actions_cast::<ZtChatAction>(self.widget_uid())
            .find_map(|action| match action {
                ZtChatAction::OpenImage(id) => Some(id),
                ZtChatAction::None => None,
            })?;
        let chat = self.borrow()?;
        chat.bubbles
            .iter()
            .flat_map(|b| b.images.iter())
            .find(|img| img.id == id)
            .cloned()
    }
}

/// Full-window image lightbox popup: shows a picture at full fitted size with a close button,
/// closing on Esc, close button click, or clicking outside the image.
#[derive(Script, Widget)]
pub struct ZtImageViewer {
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
    thumb: DrawThumb,
    #[rust]
    draw_list: Option<DrawList2d>,
    #[rust]
    image: Option<ChatImage>,
    #[rust]
    frame_rect: Rect,
    #[rust]
    close_rect: Rect,
    #[rust]
    close_hovered: bool,
}

impl ScriptHook for ZtImageViewer {
    fn on_after_new(&mut self, vm: &mut ScriptVm<'_>) {
        self.draw_list = Some(DrawList2d::script_new(vm));
    }
}

impl Widget for ZtImageViewer {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, _scope: &mut Scope<'_, '_>) {
        if self.image.is_none() {
            return;
        }
        match event {
            Event::KeyDown(key) if key.key_code == KeyCode::Escape => {
                self.image = None;
                self.redraw(cx);
                if let Some(list) = &self.draw_list {
                    list.redraw(cx);
                }
            }
            Event::MouseMove(moved) => {
                let over = self.close_rect.contains(moved.abs);
                if over {
                    cx.set_cursor(MouseCursor::Hand);
                }
                if over != self.close_hovered {
                    self.close_hovered = over;
                    self.redraw(cx);
                    if let Some(list) = &self.draw_list {
                        list.redraw(cx);
                    }
                }
            }
            Event::MouseDown(down)
                if down.button.is_primary()
                    && (self.close_rect.contains(down.abs)
                        || !self.frame_rect.contains(down.abs)) =>
            {
                self.image = None;
                self.close_hovered = false;
                self.redraw(cx);
                if let Some(list) = &self.draw_list {
                    list.redraw(cx);
                }
            }
            _ => {}
        }
    }

    fn draw_walk(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        _scope: &mut Scope<'_, '_>,
        walk: Walk,
    ) -> DrawStep {
        cx.walk_turtle(walk);
        let Some(mut list) = self.draw_list.take() else {
            return DrawStep::done();
        };
        list.begin_overlay_last(cx);
        if let Some(image) = self.image.clone() {
            let pass = cx.current_pass_size();
            let full = rect(0.0, 0.0, pass.x, pass.y);
            let look = Theme::current(cx).palette();
            self.paint.face(cx, full, [0.0, 0.0, 0.0, 0.72], 0.0);
            let max_w = (pass.x - 80.0).max(200.0);
            let max_h = (pass.y - 80.0).max(200.0);
            let (img_w, img_h) = if image.width > 0 && image.height > 0 {
                let scale = (max_w / image.width as f64)
                    .min(max_h / image.height as f64)
                    .min(1.0);
                (
                    (image.width as f64 * scale).max(120.0),
                    (image.height as f64 * scale).max(90.0),
                )
            } else {
                (320.0, 220.0)
            };
            let pad = 8.0;
            let frame_w = img_w + pad * 2.0;
            let frame_h = img_h + pad * 2.0;
            let frame = rect(
                (pass.x - frame_w) * 0.5,
                (pass.y - frame_h) * 0.5,
                frame_w,
                frame_h,
            );
            self.frame_rect = frame;
            self.paint
                .outlined(cx, frame, look.surface, 8.0, look.border);
            let img_rect = rect(frame.pos.x + pad, frame.pos.y + pad, img_w, img_h);
            if let Some(texture) = image.texture.as_ref() {
                self.thumb
                    .draw_image(cx, texture, img_rect, 4.0, vec4(0.0, 0.0, 1.0, 1.0));
            }
            let close = rect(
                frame.pos.x + frame.size.x - 32.0,
                frame.pos.y + 8.0,
                24.0,
                24.0,
            );
            self.close_rect = close;
            let bg = if self.close_hovered {
                look.secondary
            } else {
                alpha(look.surface, 0.92)
            };
            self.paint.outlined(cx, close, bg, 12.0, look.border);
            let icon = rect(close.pos.x + 5.0, close.pos.y + 5.0, 14.0, 14.0);
            self.paint.icon(cx, Icon::Close, icon, 1.8, look.foreground);
        }
        list.end(cx);
        self.draw_list = Some(list);
        DrawStep::done()
    }
}

impl ZtImageViewerRef {
    pub fn open(&self, cx: &mut Cx, image: ChatImage) {
        if let Some(mut viewer) = self.borrow_mut() {
            viewer.image = Some(image);
            viewer.close_hovered = false;
            viewer.redraw(cx);
            if let Some(list) = &viewer.draw_list {
                list.redraw(cx);
            }
        }
    }

    pub fn is_open(&self) -> bool {
        self.borrow().is_some_and(|viewer| viewer.image.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bold_code_headings_and_bullets() {
        assert_eq!(
            parse_markdown_line("**Hello**"),
            vec![TextSpan {
                text: "Hello".into(),
                style: SpanStyle::Bold,
            }]
        );
        assert_eq!(
            parse_markdown_line("Buy **XAUUSD** at `3650.5` now"),
            vec![
                TextSpan {
                    text: "Buy ".into(),
                    style: SpanStyle::Regular,
                },
                TextSpan {
                    text: "XAUUSD".into(),
                    style: SpanStyle::Bold,
                },
                TextSpan {
                    text: " at ".into(),
                    style: SpanStyle::Regular,
                },
                TextSpan {
                    text: "3650.5".into(),
                    style: SpanStyle::Code,
                },
                TextSpan {
                    text: " now".into(),
                    style: SpanStyle::Regular,
                },
            ]
        );
        assert_eq!(
            parse_markdown_line("## Cấu trúc **H4**"),
            vec![TextSpan {
                text: "Cấu trúc H4".into(),
                style: SpanStyle::Bold,
            }]
        );
        assert_eq!(
            parse_markdown_line("- **Entry**: `3642`"),
            vec![
                TextSpan {
                    text: "• ".into(),
                    style: SpanStyle::Regular,
                },
                TextSpan {
                    text: "Entry".into(),
                    style: SpanStyle::Bold,
                },
                TextSpan {
                    text: ": ".into(),
                    style: SpanStyle::Regular,
                },
                TextSpan {
                    text: "3642".into(),
                    style: SpanStyle::Code,
                },
            ]
        );
        assert_eq!(
            parse_markdown_line("Unclosed **bold stays literal"),
            vec![TextSpan {
                text: "Unclosed **bold stays literal".into(),
                style: SpanStyle::Regular,
            }]
        );
    }
}
