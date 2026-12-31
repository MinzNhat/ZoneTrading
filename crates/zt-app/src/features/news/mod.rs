//! Multi-market, multi-source News Terminal route (`Page::News`):
//! combines live breaking news across Crypto, Forex/Macro, US Stocks and VN Markets
//! alongside the Economic Calendar in a fast GPU-painted split terminal.
pub mod feed;

use crate::adapters::transport::{CallId, HttpCall, HttpEvent, Transport};
use crate::i18n::Locale;
use feed::{parse_rss, parse_tree_news, relative_time, NewsCategory, NewsItem, NewsSource};
use makepad_widgets::{popover::PopoverWidgetExt, text_input::TextInputAction, *};
use std::collections::HashSet;
use zt_application::panels::News as CalendarEvent;
use zt_ui::{
    components::{
        rect, Icon, MenuEntry, MenuItem, Painter, Trailing, Weight, ZtButtonWidgetExt,
        ZtInputWidgetExt, ZtLabelWidgetExt, ZtLoaderWidgetExt, ZtMenuWidgetRefExt,
    },
    tokens::{alpha, rgb, Palette, Rgba, Theme},
};

const REFRESH_SECS: f64 = 45.0;
const SPLIT_WIDTH: f64 = 900.0;
const NARROW_WIDTH: f64 = 680.0;
const CARD_GAP: f64 = 8.0;

pub fn script_mod(vm: &mut ScriptVm) {
    self::page_script_mod(vm);
}

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.NewsBoardBase = #(NewsBoard::register_widget(vm))
        mod.widgets.NewsBoard = set_type_default() do mod.widgets.NewsBoardBase{
            width: Fill height: Fill
        }

        let DropBtn = ZtButton{
            height: 26 radius: 5 padding_x: 8 gap: 5
            variant: ButtonVariant.Outline
            weight: Weight.Medium
            icon_end: IconName.ChevronDown
            justify: 0.0
        }
        let DropMenu = ZtPanel{
            width: 168
            padding: 4
            surface: Surface.Card
            edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
            radius: 6
            menu := ZtMenu{ row_height: 28 padding_x: 8 }
        }

        let ImpactChip = ZtButton{
            width: Fit height: 26 radius: 5 padding_x: 9
            variant: ButtonVariant.Outline
            size: 11 weight: Weight.Medium
        }

        mod.widgets.NewsPageBase = #(NewsPage::register_widget(vm))
        mod.widgets.NewsPage = set_type_default() do mod.widgets.NewsPageBase{
            width: Fill height: Fill
            flow: Down
            toolbar := ZtPanel{
                width: Fill height: Fit
                flow: Down
                surface: Surface.Bar
                edges: Inset{bottom: 1}
                row_main := View{
                    width: Fill height: 40
                    flow: Right spacing: 6
                    padding: Inset{left: 7 right: 7}
                    align: Align{x: 0.0 y: 0.5}
                    cat_pop := ZtPopover{
                        offset: 4
                        cat_btn := DropBtn{ width: Fit }
                        content := DropMenu{}
                    }
                    src_pop := ZtPopover{
                        offset: 4
                        src_btn := DropBtn{ width: Fit }
                        content := DropMenu{ width: 156 }
                    }
                    search_wide := ZtField{
                        width: Fill height: 26 radius: 5
                        surface: Surface.Field
                        icon.icon: IconName.Search
                    }
                    narrow_spacer := View{ visible: false width: Fill height: 1 }
                    stats_wide := View{
                        width: Fit height: Fit
                        flow: Right spacing: 6
                        margin: Inset{left: 10 right: 6}
                        align: Align{x: 0.0 y: 0.5}
                        stat_breaking := ZtLabel{ width: Fit size: 11 weight: Weight.Semibold tone: Tone.Error }
                        stat_sep := ZtLabel{ width: Fit size: 11 tone: Tone.Muted }
                        stat_total := ZtLabel{ width: Fit size: 11 weight: Weight.Medium tone: Tone.Muted }
                    }
                    cal_filter := ZtIconButton{
                        width: 26 height: 26 radius: 5
                        icon: IconName.ListFilter icon_size: 14 icon_stroke: 1.7
                        tone: Tone.Muted
                    }
                    cal_toggle := ZtIconButton{
                        visible: false
                        width: 26 height: 26 radius: 5
                        icon: IconName.CalendarDays icon_size: 14 icon_stroke: 1.7
                        tone: Tone.Muted
                    }
                    refresh := ZtIconButton{
                        width: 26 height: 26 radius: 5
                        icon: IconName.Reload icon_size: 14 icon_stroke: 1.7
                        tone: Tone.Muted
                    }
                }
                row_narrow := View{
                    visible: false
                    width: Fill height: 34
                    flow: Right spacing: 6
                    padding: Inset{left: 7 right: 7 bottom: 6}
                    align: Align{x: 0.0 y: 0.5}
                    search_narrow := ZtField{
                        width: Fill height: 26 radius: 5
                        surface: Surface.Field
                        icon.icon: IconName.Search
                    }
                    stats_narrow := View{
                        width: Fit height: Fit
                        flow: Right spacing: 5
                        margin: Inset{left: 4 right: 2}
                        align: Align{x: 0.0 y: 0.5}
                        stat_breaking_n := ZtLabel{ width: Fit size: 10.5 weight: Weight.Semibold tone: Tone.Error }
                        stat_sep_n := ZtLabel{ width: Fit size: 10.5 tone: Tone.Muted }
                        stat_total_n := ZtLabel{ width: Fit size: 10.5 weight: Weight.Medium tone: Tone.Muted }
                    }
                }
            }
            row_cal := ZtPanel{
                visible: false
                width: Fill height: 36
                flow: Right spacing: 6
                surface: Surface.Bar
                edges: Inset{bottom: 1}
                padding: Inset{left: 7 right: 7}
                align: Align{x: 0.0 y: 0.5}
                cal_search := ZtField{
                    width: Fill height: 26 radius: 5
                    surface: Surface.Field
                    icon.icon: IconName.Search
                }
                imp_high := ImpactChip{}
                imp_medium := ImpactChip{}
                imp_low := ImpactChip{}
                cur_pop := ZtPopover{
                    offset: 4
                    cur_btn := DropBtn{ width: Fit }
                    content := DropMenu{ width: 140 }
                }
                cal_count := ZtLabel{ width: Fit size: 11 tone: Tone.Muted }
                cal_reset := ZtButton{
                    height: 26 radius: 5 padding_x: 8
                    variant: ButtonVariant.Ghost
                    size: 11 weight: Weight.Medium
                }
            }
            board_host := View{
                width: Fill height: Fill
                flow: Overlay
                board := NewsBoard{}
                loader := ZtLoader{}
            }
        }
    }
}
use dsl::script_mod as page_script_mod;

#[derive(Clone, Debug)]
struct HitCard {
    rect: Rect,
    url: String,
}

#[derive(Script, ScriptHook, Widget)]
pub struct NewsBoard {
    #[uid]
    uid: WidgetUid,
    #[source]
    source: ScriptObjectRef,
    #[walk]
    walk: Walk,
    #[layout]
    layout: Layout,
    #[redraw]
    #[rust]
    area: Area,
    #[live]
    paint: Painter,
    #[rust]
    palette: Option<Palette>,
    #[rust]
    items: Vec<NewsItem>,
    #[rust]
    calendar: Vec<CalendarEvent>,
    #[rust]
    wire_scroll: f64,
    #[rust]
    wire_max_scroll: f64,
    /// Top of each news card in the list, plus the end; rebuilt when the list changes.
    #[rust]
    wire_offsets: Vec<f64>,
    #[rust]
    cal_scroll: f64,
    #[rust]
    cal_max_scroll: f64,
    #[rust]
    hit_cards: Vec<HitCard>,
    #[rust]
    hover_pos: Option<DVec2>,
    #[rust]
    loading: bool,
    #[rust]
    error: bool,
    #[rust]
    locale: Locale,
    #[rust]
    now_secs: i64,
    #[rust]
    last_bounds: Rect,
    #[rust]
    mobile_calendar: bool,
}

impl NewsBoard {
    fn split_layout(&self, bounds: Rect) -> (Option<Rect>, Option<Rect>) {
        let pad = if bounds.size.x < NARROW_WIDTH {
            8.0
        } else {
            12.0
        };
        if bounds.size.x >= SPLIT_WIDTH {
            let cal_w = (bounds.size.x * 0.30).clamp(290.0, 380.0);
            let wire_w = (bounds.size.x - cal_w - pad * 3.0).max(200.0);
            let wire = rect(
                bounds.pos.x + pad,
                bounds.pos.y + pad,
                wire_w,
                (bounds.size.y - pad * 2.0).max(0.0),
            );
            let cal = rect(
                wire.pos.x + wire.size.x + pad,
                bounds.pos.y + pad,
                cal_w,
                (bounds.size.y - pad * 2.0).max(0.0),
            );
            (Some(wire), Some(cal))
        } else {
            let full = rect(
                bounds.pos.x + pad,
                bounds.pos.y + pad,
                (bounds.size.x - pad * 2.0).max(0.0),
                (bounds.size.y - pad * 2.0).max(0.0),
            );
            if self.mobile_calendar {
                (None, Some(full))
            } else {
                (Some(full), None)
            }
        }
    }

    fn category_color(palette: &Palette, item: &NewsItem) -> Rgba {
        if item.breaking {
            return rgb(0xef4444);
        }
        match item.category {
            NewsCategory::Crypto => rgb(0xf59e0b),
            NewsCategory::Macro => rgb(0x3b82f6),
            NewsCategory::Stocks => rgb(0x8b5cf6),
            NewsCategory::Vn => rgb(0x10b981),
            NewsCategory::Breaking => rgb(0xef4444),
            NewsCategory::All => palette.accent,
        }
    }

    fn impact_color(impact: &str) -> Rgba {
        match impact.to_ascii_lowercase().as_str() {
            "high" => rgb(0xef4444),
            "medium" => rgb(0xf59e0b),
            "low" => rgb(0x3b82f6),
            _ => rgb(0x6b7280),
        }
    }

    fn card_height(item: &NewsItem) -> f64 {
        if item.summary.is_empty() {
            62.0
        } else {
            82.0
        }
    }

    fn paint_wire(&mut self, cx: &mut Cx2d, area: Rect, palette: Palette) {
        let vi = self.locale == Locale::Vi;
        self.hit_cards.clear();

        if self.items.is_empty() {
            if !self.loading {
                let msg = if self.error {
                    if vi {
                        "Không thể tải tin tức. Bấm tải lại để thử."
                    } else {
                        "Could not load news feeds. Press Reload to retry."
                    }
                } else if vi {
                    "Không có tin nào khớp bộ lọc."
                } else {
                    "No headlines match the current filter."
                };
                self.paint
                    .text(cx, msg, area, 0.5, (12.0, Weight::Regular, palette.muted));
            }
            self.wire_max_scroll = 0.0;
            return;
        }

        let card_bg = palette.surface;
        let hover_bg = palette.secondary;
        let border = palette.border;
        let fg = palette.foreground;
        let muted = palette.muted;

        cx.push_clip_rect(area);

        let hover_pos = self.hover_pos;
        let items = std::mem::take(&mut self.items);
        let now_secs = self.now_secs;
        // Where each card starts: only the cards in view are painted (virtual scroll).
        if self.wire_offsets.len() != items.len() + 1 {
            self.wire_offsets.clear();
            let mut at = 0.0;
            self.wire_offsets.push(at);
            for item in &items {
                at += Self::card_height(item) + CARD_GAP;
                self.wire_offsets.push(at);
            }
        }
        let total_h = self.wire_offsets.last().copied().unwrap_or(0.0);
        let top = self.wire_scroll - 20.0;
        let first = self
            .wire_offsets
            .partition_point(|o| *o <= top)
            .saturating_sub(1);
        let thumb_room = if area.size.x >= 420.0 { 1.0 } else { 0.0 };

        for (index, item) in items.iter().enumerate().skip(first) {
            let has_summary = !item.summary.is_empty();
            let card_h = Self::card_height(item);
            let y = area.pos.y - self.wire_scroll + self.wire_offsets[index];
            if y > area.pos.y + area.size.y + 20.0 {
                break;
            }
            let card = rect(area.pos.x, y, area.size.x, card_h);

            let hovered = hover_pos.is_some_and(|p| card.contains(p));
            let bg = if hovered { hover_bg } else { card_bg };
            let accent = Self::category_color(&palette, item);

            self.paint.outlined(cx, card, bg, 1.0, border);
            // Left vertical category/breaking accent bar.
            self.paint.face(
                cx,
                rect(card.pos.x + 1.0, card.pos.y + 6.0, 3.0, card.size.y - 12.0),
                accent,
                1.5,
            );

            // The article's picture, or the source's initials in its own tile (no third-party
            // logos are shown in their place).
            let thumb_size = (card_h - 16.0) * thumb_room;
            if thumb_size > 0.0 {
                let thumb = rect(card.pos.x + 12.0, card.pos.y + 8.0, thumb_size, thumb_size);
                let shown = !item.image.is_empty()
                    && self.paint.logo(
                        cx,
                        &format!("{}{}", crate::adapters::logos::PICTURE_PREFIX, item.image),
                        thumb,
                        6.0,
                    );
                if !shown {
                    self.paint.face(cx, thumb, alpha(accent, 0.14), 6.0);
                    let initials: String = item
                        .source_label
                        .split_whitespace()
                        .filter_map(|word| word.chars().next())
                        .take(2)
                        .collect::<String>()
                        .to_uppercase();
                    self.paint
                        .text(cx, &initials, thumb, 0.5, (13.0, Weight::Semibold, accent));
                }
            }
            let lx = card.pos.x
                + 14.0
                + if thumb_size > 0.0 {
                    thumb_size + 10.0
                } else {
                    0.0
                };

            // Top metadata row: [BREAKING] [CATEGORY] Source · Tickers ... [Relative Time]
            let mut mx = lx;
            let my = card.pos.y + 9.0;
            if item.breaking {
                let bw = 62.0;
                let pill = rect(mx, my, bw, 16.0);
                self.paint.face(cx, pill, alpha(rgb(0xef4444), 0.18), 4.0);
                self.paint.text(
                    cx,
                    "BREAKING",
                    pill,
                    0.5,
                    (9.0, Weight::Semibold, rgb(0xf87171)),
                );
                mx += bw + 6.0;
            }
            let tag = item.category.tag();
            let tw = (tag.len() as f64 * 6.4 + 12.0).max(36.0);
            let tpill = rect(mx, my, tw, 16.0);
            self.paint.face(cx, tpill, alpha(accent, 0.14), 4.0);
            self.paint
                .text(cx, tag, tpill, 0.5, (9.0, Weight::Semibold, accent));
            mx += tw + 8.0;

            let avail_src = (card.pos.x + card.size.x - 86.0 - mx).max(0.0);
            if avail_src >= 28.0 {
                let src_w = (item.source_label.len() as f64 * 6.2 + 8.0)
                    .min(130.0)
                    .min(avail_src);
                let max_src_chars = ((src_w / 6.2) as usize).max(4);
                let src_txt = clip_line(&item.source_label, max_src_chars);
                self.paint.text(
                    cx,
                    &src_txt,
                    rect(mx, my, src_w, 16.0),
                    0.0,
                    (10.0, Weight::Medium, muted),
                );
                mx += src_w + 6.0;
            }

            for ticker in item.tickers.iter().take(3) {
                let chip_w = (ticker.len() as f64 * 6.4 + 10.0).max(30.0);
                if mx + chip_w > card.pos.x + card.size.x - 86.0 {
                    break;
                }
                let chip = rect(mx, my, chip_w, 16.0);
                self.paint.face(cx, chip, alpha(fg, 0.08), 4.0);
                self.paint
                    .text(cx, ticker, chip, 0.5, (9.5, Weight::Semibold, fg));
                mx += chip_w + 4.0;
            }

            let age = relative_time(item.published_secs, now_secs, vi);
            if !age.is_empty() {
                self.paint.text(
                    cx,
                    &age,
                    rect(card.pos.x + card.size.x - 84.0, my, 72.0, 16.0),
                    1.0,
                    (10.0, Weight::Regular, muted),
                );
            }

            // Headline
            let text_w = (card.pos.x + card.size.x - 12.0 - lx).max(80.0);
            let max_chars = ((text_w / 6.8) as usize).max(24);
            let headline = clip_line(&item.title, max_chars);
            self.paint.text(
                cx,
                &headline,
                rect(lx, card.pos.y + 30.0, text_w, 20.0),
                0.0,
                (12.0, Weight::Semibold, fg),
            );

            if has_summary {
                let sum_chars = ((text_w / 5.9) as usize).max(28);
                let summary = clip_line(&item.summary, sum_chars);
                self.paint.text(
                    cx,
                    &summary,
                    rect(lx, card.pos.y + 53.0, text_w, 18.0),
                    0.0,
                    (10.5, Weight::Regular, muted),
                );
            }

            if !item.url.is_empty() {
                self.hit_cards.push(HitCard {
                    rect: card,
                    url: item.url.clone(),
                });
            }
        }

        self.items = items;
        self.wire_max_scroll = (total_h - area.size.y).max(0.0);
        self.wire_scroll = self.wire_scroll.clamp(0.0, self.wire_max_scroll);

        // Subtle overlay scrollbar thumb.
        if self.wire_max_scroll > 1.0 {
            let ratio = (area.size.y / total_h).clamp(0.08, 1.0);
            let thumb_h = (area.size.y * ratio).max(24.0);
            let t = self.wire_scroll / self.wire_max_scroll;
            let ty = area.pos.y + t * (area.size.y - thumb_h);
            self.paint.face(
                cx,
                rect(area.pos.x + area.size.x - 4.0, ty, 3.0, thumb_h),
                alpha(fg, 0.22),
                1.5,
            );
        }

        cx.pop_clip_rect();
    }

    fn paint_calendar(&mut self, cx: &mut Cx2d, area: Rect, palette: Palette) {
        let vi = self.locale == Locale::Vi;
        self.paint
            .outlined(cx, area, palette.surface, 1.0, palette.border);

        let header = rect(area.pos.x, area.pos.y, area.size.x, 34.0);
        self.paint.face(
            cx,
            rect(area.pos.x + 1.0, area.pos.y + 33.0, area.size.x - 2.0, 1.0),
            palette.border,
            0.0,
        );
        let title = if vi {
            "Lịch kinh tế"
        } else {
            "Economic Calendar"
        };
        self.paint.text(
            cx,
            title,
            rect(
                header.pos.x + 12.0,
                header.pos.y,
                header.size.x - 24.0,
                34.0,
            ),
            0.0,
            (11.5, Weight::Semibold, palette.foreground),
        );
        let count_txt = format!("{}", self.calendar.len());
        self.paint.text(
            cx,
            &count_txt,
            rect(
                header.pos.x + header.size.x - 44.0,
                header.pos.y,
                32.0,
                34.0,
            ),
            1.0,
            (10.5, Weight::Medium, palette.muted),
        );

        let body = rect(
            area.pos.x + 1.0,
            area.pos.y + 35.0,
            (area.size.x - 2.0).max(0.0),
            (area.size.y - 36.0).max(0.0),
        );
        if self.calendar.is_empty() {
            let empty = if vi {
                "Chưa có lịch kinh tế tuần này."
            } else {
                "No scheduled economic events."
            };
            self.paint
                .text(cx, empty, body, 0.5, (11.0, Weight::Regular, palette.muted));
            self.cal_max_scroll = 0.0;
            return;
        }

        cx.push_clip_rect(body);
        let row_h = 54.0;
        let total_h = self.calendar.len() as f64 * row_h;
        // Rows have one height: only the rows in view are painted (virtual scroll).
        let first = (self.cal_scroll / row_h).floor().max(0.0) as usize;
        let visible = (body.size.y / row_h).ceil() as usize + 2;
        let events: Vec<CalendarEvent> = self
            .calendar
            .iter()
            .skip(first)
            .take(visible)
            .cloned()
            .collect();
        for (offset, ev) in events.iter().enumerate() {
            let y = body.pos.y - self.cal_scroll + (first + offset) as f64 * row_h;
            let row = rect(body.pos.x, y, body.size.x, row_h);
            let dot_col = Self::impact_color(&ev.impact);
            // Impact dot
            self.paint.face(
                cx,
                rect(row.pos.x + 11.0, row.pos.y + 13.0, 7.0, 7.0),
                dot_col,
                3.5,
            );
            // Currency badge
            let cur_pill = rect(row.pos.x + 24.0, row.pos.y + 8.0, 34.0, 16.0);
            self.paint.face(cx, cur_pill, alpha(dot_col, 0.14), 4.0);
            self.paint.text(
                cx,
                &ev.country,
                cur_pill,
                0.5,
                (9.5, Weight::Semibold, dot_col),
            );
            // Title
            let title_w = (row.size.x - 74.0).max(60.0);
            let max_c = ((title_w / 6.1) as usize).max(14);
            self.paint.text(
                cx,
                &clip_line(&ev.title, max_c),
                rect(row.pos.x + 64.0, row.pos.y + 7.0, title_w, 18.0),
                0.0,
                (11.0, Weight::Medium, palette.foreground),
            );
            // Bottom line: Forecast / Previous / Actual
            let mut meta = Vec::new();
            if !ev.actual.is_empty() {
                meta.push(format!("Act {}", ev.actual));
            }
            if !ev.forecast.is_empty() {
                meta.push(format!("Fcst {}", ev.forecast));
            }
            if !ev.previous.is_empty() {
                meta.push(format!("Prev {}", ev.previous));
            }
            let sub = if meta.is_empty() {
                short_cal_date(&ev.date)
            } else {
                format!("{}  ·  {}", short_cal_date(&ev.date), meta.join(" · "))
            };
            self.paint.text(
                cx,
                &clip_line(&sub, ((row.size.x - 36.0) / 5.5) as usize),
                rect(row.pos.x + 24.0, row.pos.y + 29.0, row.size.x - 34.0, 16.0),
                0.0,
                (10.0, Weight::Regular, palette.muted),
            );
            // Row divider
            self.paint.face(
                cx,
                rect(
                    row.pos.x + 10.0,
                    row.pos.y + row_h - 1.0,
                    row.size.x - 20.0,
                    1.0,
                ),
                alpha(palette.border, 0.65),
                0.0,
            );
        }
        self.cal_max_scroll = (total_h - body.size.y).max(0.0);
        self.cal_scroll = self.cal_scroll.clamp(0.0, self.cal_max_scroll);
        cx.pop_clip_rect();
    }
}

impl Widget for NewsBoard {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, _scope: &mut Scope) {
        match event.hits(cx, self.area) {
            Hit::FingerHoverIn(f) | Hit::FingerHoverOver(f) => {
                self.hover_pos = Some(f.abs);
                let over_card = self.hit_cards.iter().any(|c| c.rect.contains(f.abs));
                cx.set_cursor(if over_card {
                    MouseCursor::Hand
                } else {
                    MouseCursor::Default
                });
                self.redraw(cx);
            }
            Hit::FingerHoverOut(_) => {
                self.hover_pos = None;
                cx.set_cursor(MouseCursor::Default);
                self.redraw(cx);
            }
            Hit::FingerUp(f) if f.is_over && f.is_primary_hit() => {
                if let Some(card) = self.hit_cards.iter().find(|c| c.rect.contains(f.abs)) {
                    let safe_url = feed::sanitize_news_url(&card.url);
                    if !safe_url.is_empty() {
                        cx.open_url(&safe_url, OpenUrlInPlace::No);
                    }
                }
            }
            _ => {}
        }
        if let Event::Scroll(scroll) = event {
            if self.last_bounds.contains(scroll.abs) {
                let (_, cal_rect) = self.split_layout(self.last_bounds);
                if cal_rect.is_some_and(|r| r.contains(scroll.abs)) {
                    self.cal_scroll =
                        (self.cal_scroll + scroll.scroll.y).clamp(0.0, self.cal_max_scroll);
                } else {
                    self.wire_scroll =
                        (self.wire_scroll + scroll.scroll.y).clamp(0.0, self.wire_max_scroll);
                }
                self.redraw(cx);
            }
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, _scope: &mut Scope, walk: Walk) -> DrawStep {
        let bounds = cx.walk_turtle(walk);
        self.last_bounds = bounds;
        let palette = Theme::current(cx).palette();
        self.palette = Some(palette);
        self.paint.face(cx, bounds, palette.background, 0.0);
        let (wire_rect, cal_rect) = self.split_layout(bounds);
        if let Some(wire) = wire_rect {
            self.paint_wire(cx, wire, palette);
        } else {
            self.hit_cards.clear();
        }
        if let Some(cal) = cal_rect {
            self.paint_calendar(cx, cal, palette);
        }
        cx.add_aligned_rect_area(&mut self.area, bounds);
        DrawStep::done()
    }
}

struct PendingFeed {
    id: CallId,
    source: NewsSource,
    body: Vec<u8>,
}

#[derive(Script, ScriptHook, Widget)]
pub struct NewsPage {
    #[deref]
    view: View,
    #[rust]
    transport: Transport,
    #[rust]
    pending: Vec<PendingFeed>,
    #[rust]
    by_source: Vec<(NewsSource, Vec<NewsItem>)>,
    #[rust]
    calendar: Vec<CalendarEvent>,
    #[rust]
    category: NewsCategory,
    #[rust]
    source_filter: NewsSource,
    #[rust]
    query: String,
    #[rust]
    locale: Locale,
    #[rust]
    active: bool,
    #[rust]
    narrow: bool,
    #[rust]
    split_collapsed: bool,
    #[rust]
    mobile_calendar: bool,
    #[rust]
    loaded_once: bool,
    #[rust]
    any_error: bool,
    #[rust]
    refresh_timer: Timer,
    /// The calendar's own filters, shown on demand.
    #[rust]
    cal: CalendarFilter,
}

/// Which calendar events show: a search, impact levels and currencies.
#[derive(Clone, Debug, Default)]
struct CalendarFilter {
    open: bool,
    query: String,
    /// High, Medium, Low turned off (all on by default).
    hidden: [bool; 3],
    /// Empty shows every currency.
    currencies: HashSet<String>,
}

/// Currencies offered in the calendar's menu, in the feed's codes.
const CAL_CURRENCIES: [&str; 9] = [
    "USD", "EUR", "GBP", "JPY", "AUD", "CAD", "CHF", "NZD", "CNY",
];

impl CalendarFilter {
    fn impact_index(impact: &str) -> Option<usize> {
        match impact {
            "High" => Some(0),
            "Medium" => Some(1),
            "Low" => Some(2),
            _ => None,
        }
    }

    fn keeps(&self, event: &CalendarEvent) -> bool {
        if let Some(index) = Self::impact_index(&event.impact) {
            if self.hidden[index] {
                return false;
            }
        }
        if !self.currencies.is_empty() && !self.currencies.contains(&event.country) {
            return false;
        }
        let query = self.query.trim().to_lowercase();
        query.is_empty()
            || event.title.to_lowercase().contains(&query)
            || event.country.to_lowercase().contains(&query)
    }

    fn is_default(&self) -> bool {
        self.query.trim().is_empty() && self.hidden == [false; 3] && self.currencies.is_empty()
    }
}

impl NewsPage {
    fn active_feeds() -> &'static [NewsSource] {
        #[cfg(target_arch = "wasm32")]
        {
            &[
                NewsSource::TreeNews,
                NewsSource::FinancialJuice,
                NewsSource::MarketWatch,
            ]
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            &NewsSource::FEEDS
        }
    }

    fn fetch_all(&mut self, cx: &mut Cx) {
        for old in self.pending.drain(..) {
            self.transport.cancel(cx, old.id);
        }
        self.any_error = false;
        for &src in Self::active_feeds() {
            // `blocking_http` rejects `User-Agent` as a reserved header; send no custom headers.
            let call = HttpCall {
                method: HttpMethod::GET,
                url: src.url().to_string(),
                headers: Vec::new(),
                body: Vec::new(),
                idle: std::time::Duration::from_secs(15),
                max_body: 2 * 1024 * 1024,
            };
            let id = self.transport.start(cx, call);
            self.pending.push(PendingFeed {
                id,
                source: src,
                body: Vec::new(),
            });
        }
        if !self.loaded_once {
            let loader = self.view.zt_loader(cx, ids!(loader));
            loader.start(cx);
            loader.set_progress(0.6);
        }
        self.sync_board(cx);
    }

    fn merged_items(&self) -> Vec<NewsItem> {
        let mut all: Vec<NewsItem> = self
            .by_source
            .iter()
            .flat_map(|(_, list)| list.iter().cloned())
            .collect();
        all.sort_by_key(|a| std::cmp::Reverse(a.published_secs));
        let mut seen = HashSet::new();
        all.retain(|item| seen.insert(item.title.to_ascii_lowercase()));

        let q = self.query.trim().to_ascii_lowercase();
        all.retain(|item| {
            let cat_ok = match self.category {
                NewsCategory::All => true,
                NewsCategory::Breaking => item.breaking,
                other => item.category == other,
            };
            let src_ok = self.source_filter == NewsSource::All || item.source == self.source_filter;
            let q_ok = q.is_empty()
                || item.title.to_ascii_lowercase().contains(&q)
                || item.summary.to_ascii_lowercase().contains(&q)
                || item
                    .tickers
                    .iter()
                    .any(|t| t.to_ascii_lowercase().contains(&q))
                || item.source_label.to_ascii_lowercase().contains(&q);
            cat_ok && src_ok && q_ok
        });
        all
    }

    fn apply_responsive(&mut self, cx: &mut Cx, width: f64) {
        if width <= 1.0 {
            return;
        }
        let next_narrow = width < NARROW_WIDTH;
        let next_split = width < SPLIT_WIDTH;
        if next_narrow != self.narrow {
            self.narrow = next_narrow;
            self.view
                .view(cx, ids!(search_wide))
                .set_visible(cx, !next_narrow);
            self.view
                .view(cx, ids!(stats_wide))
                .set_visible(cx, !next_narrow);
            self.view
                .view(cx, ids!(narrow_spacer))
                .set_visible(cx, next_narrow);
            self.view
                .view(cx, ids!(row_narrow))
                .set_visible(cx, next_narrow);
            if next_narrow {
                self.view
                    .zt_input(cx, ids!(search_narrow.input))
                    .set_text(cx, &self.query);
            } else {
                self.view
                    .zt_input(cx, ids!(search_wide.input))
                    .set_text(cx, &self.query);
            }
        }
        if next_split != self.split_collapsed {
            self.split_collapsed = next_split;
            self.view
                .zt_button(cx, ids!(cal_toggle))
                .set_visible(cx, next_split);
            if !next_split && self.mobile_calendar {
                self.mobile_calendar = false;
                self.sync_board(cx);
            }
        }
    }

    fn sync_menus(&self, cx: &mut Cx) {
        let vi = self.locale == Locale::Vi;
        self.view
            .zt_button(cx, ids!(cat_btn))
            .set_text(cx, self.category.label(vi));
        self.view
            .zt_button(cx, ids!(src_btn))
            .set_text(cx, self.source_filter.label(vi));
        let placeholder = if vi {
            "Lọc tiêu đề, mã coin, cặp tiền..."
        } else {
            "Filter headline, coin, or ticker..."
        };
        self.view
            .zt_input(cx, ids!(search_wide.input))
            .set_placeholder(cx, placeholder);
        self.view
            .zt_input(cx, ids!(search_narrow.input))
            .set_placeholder(cx, placeholder);

        self.sync_calendar_controls(cx);

        let cat_entries: Vec<MenuEntry> = NewsCategory::ALL
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let icon = if *c == NewsCategory::Breaking {
                    Icon::Bolt
                } else {
                    Icon::Newspaper
                };
                let mut item = MenuItem::new(LiveId((i + 1) as u64), icon, c.label(vi));
                if *c == self.category {
                    item = item.trailing(Trailing::Check);
                }
                MenuEntry::Row(item)
            })
            .collect();
        self.view
            .popover(cx, ids!(cat_pop))
            .content()
            .zt_menu(cx, ids!(menu))
            .set_entries(cx, cat_entries);

        let src_entries: Vec<MenuEntry> = NewsSource::FILTERS
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let mut item = MenuItem::new(LiveId((i + 1) as u64), Icon::None, s.label(vi));
                if *s == self.source_filter {
                    item = item.trailing(Trailing::Check);
                }
                MenuEntry::Row(item)
            })
            .collect();
        self.view
            .popover(cx, ids!(src_pop))
            .content()
            .zt_menu(cx, ids!(menu))
            .set_entries(cx, src_entries);
    }

    /// Labels, states and the currency menu of the calendar's filter row.
    fn sync_calendar_controls(&self, cx: &mut Cx) {
        let vi = self.locale == Locale::Vi;
        self.view
            .zt_button(cx, ids!(cal_filter))
            .set_active(cx, self.cal.open || !self.cal.is_default());
        self.view.zt_button(cx, ids!(cal_filter)).set_tooltip(
            cx,
            if vi {
                "Lọc lịch kinh tế"
            } else {
                "Filter the calendar"
            },
        );
        self.view
            .view(cx, ids!(row_cal))
            .set_visible(cx, self.cal.open);
        self.view
            .zt_input(cx, ids!(cal_search.input))
            .set_placeholder(
                cx,
                if vi {
                    "Tìm sự kiện..."
                } else {
                    "Search events..."
                },
            );
        let names = if vi {
            ["Cao", "Trung bình", "Thấp"]
        } else {
            ["High", "Medium", "Low"]
        };
        for (index, id) in [ids!(imp_high), ids!(imp_medium), ids!(imp_low)]
            .into_iter()
            .enumerate()
        {
            let chip = self.view.zt_button(cx, id);
            chip.set_text(cx, names[index]);
            chip.set_active(cx, !self.cal.hidden[index]);
        }
        let label = match self.cal.currencies.len() {
            0 if vi => "Mọi tiền tệ".to_string(),
            0 => "All currencies".to_string(),
            1 => self
                .cal
                .currencies
                .iter()
                .next()
                .cloned()
                .unwrap_or_default(),
            n if vi => format!("{n} tiền tệ"),
            n => format!("{n} currencies"),
        };
        self.view.zt_button(cx, ids!(cur_btn)).set_text(cx, &label);
        let entries: Vec<MenuEntry> = CAL_CURRENCIES
            .iter()
            .enumerate()
            .map(|(i, code)| {
                let mut item = MenuItem::new(LiveId((i + 1) as u64), Icon::None, *code);
                if self.cal.currencies.contains(*code) {
                    item = item.trailing(Trailing::Check);
                }
                MenuEntry::Row(item)
            })
            .collect();
        self.view
            .popover(cx, ids!(cur_pop))
            .content()
            .zt_menu(cx, ids!(menu))
            .set_entries(cx, entries);
        self.view
            .zt_button(cx, ids!(cal_reset))
            .set_text(cx, if vi { "Đặt lại" } else { "Reset" });
        self.view
            .widget(cx, ids!(cal_reset))
            .set_visible(cx, !self.cal.is_default());
    }

    fn sync_board(&mut self, cx: &mut Cx) {
        let vi = self.locale == Locale::Vi;
        let items = self.merged_items();
        let breaking = items.iter().filter(|i| i.breaking).count();
        let total = items.len();
        let loading = !self.loaded_once && !self.pending.is_empty();

        let breaking_txt = if vi {
            format!("{breaking} Tin nóng")
        } else {
            format!("{breaking} Breaking")
        };
        let total_txt = if vi {
            format!("{total} tin")
        } else {
            format!("{total} live")
        };
        self.view
            .zt_label(cx, ids!(stat_breaking))
            .set_text(cx, &breaking_txt);
        self.view.zt_label(cx, ids!(stat_sep)).set_text(cx, "·");
        self.view
            .zt_label(cx, ids!(stat_total))
            .set_text(cx, &total_txt);
        self.view
            .zt_label(cx, ids!(stat_breaking_n))
            .set_text(cx, &breaking_txt);
        self.view.zt_label(cx, ids!(stat_sep_n)).set_text(cx, "·");
        self.view
            .zt_label(cx, ids!(stat_total_n))
            .set_text(cx, &total_txt);

        if !loading {
            self.view.zt_loader(cx, ids!(loader)).set_progress(1.0);
        }

        let shown = self.calendar.iter().filter(|e| self.cal.keeps(e)).count();
        let count = if vi {
            format!("{shown}/{} sự kiện", self.calendar.len())
        } else {
            format!("{shown}/{} events", self.calendar.len())
        };
        self.view.zt_label(cx, ids!(cal_count)).set_text(cx, &count);

        let now_secs = current_unix_secs();
        let board = self.view.news_board(cx, ids!(board));
        if let Some(mut inner) = board.borrow_mut() {
            inner.items = items;
            inner.wire_offsets.clear();
            inner.calendar = self
                .calendar
                .iter()
                .filter(|event| self.cal.keeps(event))
                .cloned()
                .collect();
            inner.loading = loading;
            inner.error = self.any_error && !self.loaded_once;
            inner.locale = self.locale;
            inner.now_secs = now_secs;
            inner.mobile_calendar = self.mobile_calendar;
            inner.redraw(cx);
        };
    }
}

impl Widget for NewsPage {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        if self.active && self.refresh_timer.is_event(event).is_some() {
            self.fetch_all(cx);
        }

        let mut updated = false;
        for (id, ev) in self.transport.poll(event) {
            match ev {
                HttpEvent::Chunk(bytes) => {
                    if let Some(slot) = self.pending.iter_mut().find(|p| p.id == id) {
                        slot.body.extend_from_slice(&bytes);
                    }
                }
                HttpEvent::Done { status } => {
                    if let Some(pos) = self.pending.iter().position(|p| p.id == id) {
                        let done = self.pending.swap_remove(pos);
                        if (200..300).contains(&status) {
                            let parsed = match done.source {
                                NewsSource::TreeNews => parse_tree_news(&done.body),
                                _ => parse_rss(&done.body, done.source),
                            };
                            if !parsed.is_empty() {
                                self.loaded_once = true;
                                if let Some((_, slot)) =
                                    self.by_source.iter_mut().find(|(s, _)| *s == done.source)
                                {
                                    *slot = parsed;
                                } else {
                                    self.by_source.push((done.source, parsed));
                                }
                            }
                        } else {
                            self.any_error = true;
                        }
                        updated = true;
                    }
                }
                HttpEvent::Failed(_) => {
                    if let Some(pos) = self.pending.iter().position(|p| p.id == id) {
                        self.pending.swap_remove(pos);
                        self.any_error = true;
                        updated = true;
                    }
                }
            }
        }
        if updated {
            self.sync_board(cx);
        }

        self.view.handle_event(cx, event, scope);

        if let Event::Actions(actions) = event {
            let cat_pop = self.view.popover(cx, ids!(cat_pop));
            if let Some(id) = cat_pop.content().zt_menu(cx, ids!(menu)).selected(actions) {
                let idx = (id.0 as usize).saturating_sub(1);
                if let Some(&cat) = NewsCategory::ALL.get(idx) {
                    self.category = cat;
                    cat_pop.close(cx);
                    self.sync_menus(cx);
                    self.sync_board(cx);
                }
            }
            let src_pop = self.view.popover(cx, ids!(src_pop));
            if let Some(id) = src_pop.content().zt_menu(cx, ids!(menu)).selected(actions) {
                let idx = (id.0 as usize).saturating_sub(1);
                if let Some(&src) = NewsSource::FILTERS.get(idx) {
                    self.source_filter = src;
                    src_pop.close(cx);
                    self.sync_menus(cx);
                    self.sync_board(cx);
                }
            }
            for input_id in [ids!(search_wide.input), ids!(search_narrow.input)] {
                let input_uid = self.view.zt_input(cx, input_id).widget_uid();
                for action in actions.filter_widget_actions_cast::<TextInputAction>(input_uid) {
                    if let TextInputAction::Changed(text) = action {
                        self.query = text;
                        self.sync_board(cx);
                    }
                }
            }
            if self.view.zt_button(cx, ids!(cal_filter)).clicked(actions) {
                self.cal.open = !self.cal.open;
                self.sync_calendar_controls(cx);
                self.view.redraw(cx);
            }
            let mut cal_changed = false;
            for (index, id) in [ids!(imp_high), ids!(imp_medium), ids!(imp_low)]
                .into_iter()
                .enumerate()
            {
                if self.view.zt_button(cx, id).clicked(actions) {
                    self.cal.hidden[index] = !self.cal.hidden[index];
                    cal_changed = true;
                }
            }
            let cur_pop = self.view.popover(cx, ids!(cur_pop));
            if let Some(id) = cur_pop.content().zt_menu(cx, ids!(menu)).selected(actions) {
                let idx = (id.0 as usize).saturating_sub(1);
                if let Some(code) = CAL_CURRENCIES.get(idx) {
                    let code = code.to_string();
                    if !self.cal.currencies.remove(&code) {
                        self.cal.currencies.insert(code);
                    }
                    cal_changed = true;
                }
            }
            let search_uid = self.view.zt_input(cx, ids!(cal_search.input)).widget_uid();
            for action in actions.filter_widget_actions_cast::<TextInputAction>(search_uid) {
                if let TextInputAction::Changed(text) = action {
                    self.cal.query = text;
                    cal_changed = true;
                }
            }
            if self.view.zt_button(cx, ids!(cal_reset)).clicked(actions) {
                self.cal = CalendarFilter {
                    open: self.cal.open,
                    ..CalendarFilter::default()
                };
                self.view
                    .zt_input(cx, ids!(cal_search.input))
                    .set_text(cx, "");
                cal_changed = true;
            }
            if cal_changed {
                self.sync_calendar_controls(cx);
                self.sync_board(cx);
            }
            if self.view.zt_button(cx, ids!(cal_toggle)).clicked(actions) {
                self.mobile_calendar = !self.mobile_calendar;
                self.sync_board(cx);
            }
            if self.view.zt_button(cx, ids!(refresh)).clicked(actions) {
                self.fetch_all(cx);
            }
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let width = cx.peek_walk_turtle(walk).size.x;
        self.apply_responsive(cx, width);
        self.view.draw_walk(cx, scope, walk)
    }
}

impl NewsPageRef {
    pub fn show(&self, cx: &mut Cx, active: bool, locale: Locale, calendar: &[CalendarEvent]) {
        let Some(mut inner) = self.borrow_mut() else {
            return;
        };
        let became_active = active && !inner.active;
        let locale_changed = inner.locale != locale;
        let cal_changed = inner.calendar.as_slice() != calendar;
        inner.active = active;
        inner.locale = locale;
        if cal_changed {
            inner.calendar = calendar.to_vec();
        }
        if active {
            if became_active {
                inner.refresh_timer = cx.start_interval(REFRESH_SECS);
                inner.sync_menus(cx);
                if !inner.loaded_once && inner.pending.is_empty() {
                    inner.fetch_all(cx);
                } else {
                    inner.sync_board(cx);
                }
            } else if locale_changed || cal_changed {
                inner.sync_menus(cx);
                inner.sync_board(cx);
            }
        } else if !became_active {
            cx.stop_timer(inner.refresh_timer);
            inner.refresh_timer = Timer::empty();
        }
    }
}

fn clip_line(s: &str, max_chars: usize) -> String {
    if max_chars == 0 || s.chars().count() <= max_chars {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// Compact `YYYY-MM-DDTHH:MM:SS...` -> `DD/MM HH:MM`.
fn short_cal_date(raw: &str) -> String {
    let s = raw.trim();
    if s.is_ascii()
        && s.len() >= 16
        && s.as_bytes().get(4) == Some(&b'-')
        && s.as_bytes().get(10) == Some(&b'T')
    {
        let month = &s[5..7];
        let day = &s[8..10];
        let hm = &s[11..16];
        return format!("{day}/{month} {hm}");
    }
    s.to_string()
}

fn current_unix_secs() -> i64 {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
    }
    #[cfg(target_arch = "wasm32")]
    {
        makepad_widgets::Cx::time_now() as i64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_cal_date_handles_iso_and_non_ascii_safely() {
        assert_eq!(short_cal_date("2026-12-28T14:30:00-05:00"), "28/12 14:30");
        // Byte 4 is '-' and byte 10 is 'T', with multi-byte UTF-8 around slice boundaries.
        let non_ascii = "2026-é-10T14:é0:00";
        assert_eq!(short_cal_date(non_ascii), non_ascii);
    }
}
