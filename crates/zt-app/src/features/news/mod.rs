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
        centered, rect, Icon, MenuEntry, MenuItem, Painter, Trailing, Weight, ZtButtonWidgetExt,
        ZtInputWidgetExt, ZtLabelWidgetExt, ZtLoaderWidgetExt, ZtMenuWidgetRefExt,
    },
    tokens::{alpha, rgb, Palette, Rgba, Theme},
};

const REFRESH_SECS: f64 = 45.0;
/// Height of the calendar's open filter row: two 26 px lines, their gap, padding and edge.
const FILTER_ROOM: f64 = 73.0;
const SPLIT_WIDTH: f64 = 900.0;
const NARROW_WIDTH: f64 = 680.0;
/// A page this wide gets a lead story and a time column.
const WIDE_PAGE: f64 = 640.0;
const LEAD_HEIGHT: f64 = 176.0;
const TIME_COLUMN: f64 = 58.0;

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
            board_host := View{
                width: Fill height: Fill
                flow: Overlay
                board := NewsBoard{}
                row_cal := ZtPanel{
                    visible: false
                    width: 300 height: Fit
                    flow: Down spacing: 6
                    surface: Surface.Card
                    edges: Inset{bottom: 1}
                    padding: Inset{left: 8 right: 8 top: 7 bottom: 7}
                    cal_line1 := View{
                        width: Fill height: Fit
                        flow: Right spacing: 6
                        align: Align{x: 0.0 y: 0.5}
                        cal_search := ZtField{
                            width: Fill height: 26 radius: 5
                            surface: Surface.Field
                            icon.icon: IconName.Search
                        }
                        cur_pop := ZtPopover{
                            offset: 4
                            cur_btn := DropBtn{ width: Fit }
                            content := DropMenu{ width: 140 }
                        }
                        cal_reset := ZtButton{
                            height: 26 radius: 5 padding_x: 8
                            variant: ButtonVariant.Ghost
                            size: 11 weight: Weight.Medium
                        }
                    }
                    cal_line2 := View{
                        width: Fill height: Fit
                        flow: Right spacing: 6
                        align: Align{x: 0.0 y: 0.5}
                        imp_high := ImpactChip{}
                        imp_medium := ImpactChip{}
                        imp_low := ImpactChip{}
                        holiday_chip := ImpactChip{}
                        View{ width: Fill height: 1 }
                        cal_count := ZtLabel{ width: Fit size: 11 tone: Tone.Muted }
                    }
                }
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
    /// Whether the offsets were measured for a wide page.
    #[rust]
    wire_wide: bool,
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
    /// The calendar's filter button in its header, and whether it shows as on.
    #[rust]
    filter_button: Rect,
    #[rust]
    filter_on: bool,
    /// Room the open filter row takes under the calendar's header.
    #[rust]
    filter_room: f64,
    /// Where the calendar card was drawn last.
    #[rust]
    cal_area: Rect,
    /// The month view's button, whether the month shows, its day cells and the day picked.
    #[rust]
    month_button: Rect,
    #[rust]
    cal_month: bool,
    #[rust]
    day_cells: Vec<(Rect, String)>,
    #[rust]
    cal_day: Option<String>,
    /// Months moved away from the one the view opened on, and its back and forward arrows.
    #[rust]
    month_shift: i32,
    #[rust]
    month_arrows: [Rect; 2],
}

/// What the news board reports to its page.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum NewsBoardAction {
    /// The calendar's filter button was pressed.
    ToggleFilter,
    #[default]
    None,
}

impl NewsBoard {
    fn split_layout(&self, bounds: Rect) -> (Option<Rect>, Option<Rect>) {
        // As much room around and between the cards as the market map keeps.
        let pad = if bounds.size.x < NARROW_WIDTH {
            4.0
        } else {
            6.0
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

    /// The height of one story: the first one leads the page when there is room.
    fn row_height(item: &NewsItem, index: usize, wide: bool) -> f64 {
        if index == 0 && wide {
            LEAD_HEIGHT
        } else if item.summary.is_empty() {
            74.0
        } else {
            94.0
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

        let hover_bg = alpha(palette.foreground, 0.035);
        let border = palette.border;
        let fg = palette.foreground;
        let muted = palette.muted;

        // One page, like a newspaper's: stories under each other, split by hairlines.
        self.paint.outlined(cx, area, palette.surface, 6.0, border);
        let page = rect(
            area.pos.x + 1.0,
            area.pos.y + 1.0,
            (area.size.x - 2.0).max(0.0),
            (area.size.y - 2.0).max(0.0),
        );
        cx.push_clip_rect(page);

        let hover_pos = self.hover_pos;
        let items = std::mem::take(&mut self.items);
        let now_secs = self.now_secs;
        let wide = page.size.x >= WIDE_PAGE;
        // Where each story starts: only the stories in view are painted (virtual scroll).
        if self.wire_offsets.len() != items.len() + 1 || self.wire_wide != wide {
            self.wire_wide = wide;
            self.wire_offsets.clear();
            let mut at = 0.0;
            self.wire_offsets.push(at);
            for (index, item) in items.iter().enumerate() {
                at += Self::row_height(item, index, wide);
                self.wire_offsets.push(at);
            }
        }
        let total_h = self.wire_offsets.last().copied().unwrap_or(0.0);
        let top = self.wire_scroll - 20.0;
        let first = self
            .wire_offsets
            .partition_point(|o| *o <= top)
            .saturating_sub(1);

        for (index, item) in items.iter().enumerate().skip(first) {
            let row_h = Self::row_height(item, index, wide);
            let y = page.pos.y - self.wire_scroll + self.wire_offsets[index];
            if y > page.pos.y + page.size.y + 20.0 {
                break;
            }
            let row = rect(page.pos.x, y, page.size.x, row_h);
            let accent = Self::category_color(&palette, item);
            if hover_pos.is_some_and(|p| row.contains(p)) {
                self.paint.face(cx, row, hover_bg, 0.0);
            }
            if index + 1 < items.len() {
                let rule = rect(
                    row.pos.x + 14.0,
                    row.pos.y + row_h - 1.0,
                    row.size.x - 28.0,
                    1.0,
                );
                self.paint.face(cx, rule, border, 0.0);
            }
            let age = relative_time(item.published_secs, now_secs, vi);
            let picture = (!item.image.is_empty())
                .then(|| format!("{}{}", crate::adapters::logos::PICTURE_PREFIX, item.image));
            let lead = index == 0 && wide;

            // The picture: large on the lead story, small on the right of the others. The
            // lead shows the source's initials when its feed sent none (never another logo).
            let (pic_w, pic_h) = if lead {
                ((page.size.x * 0.36).clamp(220.0, 360.0), row_h - 28.0)
            } else if wide {
                (112.0, row_h - 24.0)
            } else {
                (72.0, 52.0)
            };
            let mut right = row.pos.x + row.size.x - 14.0;
            if picture.is_some() || lead {
                let pic = rect(
                    right - pic_w,
                    row.pos.y + 12.0 + if lead { 2.0 } else { 0.0 },
                    pic_w,
                    pic_h,
                );
                let shown = picture
                    .as_ref()
                    .is_some_and(|key| self.paint.logo(cx, key, pic, 6.0));
                if !shown {
                    self.paint.face(cx, pic, alpha(accent, 0.12), 6.0);
                    let initials: String = item
                        .source_label
                        .split_whitespace()
                        .filter_map(|word| word.chars().next())
                        .take(2)
                        .collect::<String>()
                        .to_uppercase();
                    let size = if lead { 28.0 } else { 15.0 };
                    self.paint
                        .text(cx, &initials, pic, 0.5, (size, Weight::Semibold, accent));
                }
                right -= pic_w + 16.0;
            }

            // A time column on the left of a wide page; the lead says its age in the kicker.
            let mut lx = row.pos.x + 16.0;
            if wide && !lead {
                self.paint.text(
                    cx,
                    &age,
                    rect(lx, row.pos.y + 12.0, TIME_COLUMN - 10.0, 16.0),
                    0.0,
                    (10.0, Weight::Medium, muted),
                );
                lx += TIME_COLUMN;
            }
            if item.breaking {
                self.paint.face(
                    cx,
                    rect(row.pos.x + 1.0, row.pos.y + 12.0, 2.0, row_h - 24.0),
                    accent,
                    1.0,
                );
            }
            let text_w = (right - lx).max(80.0);

            // Kicker: BREAKING · CATEGORY · Source · tickers (· age when there is no column).
            let mut kicker = Vec::new();
            if item.breaking {
                kicker.push(if vi {
                    "TIN NÓNG".to_string()
                } else {
                    "BREAKING".to_string()
                });
            }
            kicker.push(item.category.tag().to_string());
            let lead_words = kicker.join("  ·  ");
            let lead_w = (lead_words.chars().count() as f64 * 7.4 + 4.0).min(text_w);
            let ky = row.pos.y + 12.0;
            self.paint.text(
                cx,
                &lead_words,
                rect(lx, ky, lead_w, 16.0),
                0.0,
                (9.5, Weight::Semibold, accent),
            );
            let mut rest = vec![item.source_label.clone()];
            rest.extend(item.tickers.iter().take(3).cloned());
            if !wide || lead {
                rest.push(age.clone());
            }
            let rest = rest
                .into_iter()
                .filter(|one| !one.is_empty())
                .collect::<Vec<_>>()
                .join("  ·  ");
            let rest_w = (text_w - lead_w - 10.0).max(0.0);
            if rest_w > 30.0 {
                let chars = ((rest_w / 5.9) as usize).max(4);
                self.paint.text(
                    cx,
                    &format!("·  {}", clip_line(&rest, chars)),
                    rect(lx + lead_w + 8.0, ky, rest_w, 16.0),
                    0.0,
                    (10.0, Weight::Regular, muted),
                );
            }

            // Headline over two lines (three on the lead), then the summary.
            let (size, line_h, lines) = if lead {
                (17.0, 23.0, 3)
            } else {
                (13.0, 18.0, 2)
            };
            let per_line = ((text_w / (size * 0.56)) as usize).max(16);
            let headline = wrap_lines(&item.title, per_line, lines);
            let mut hy = row.pos.y + if lead { 36.0 } else { 32.0 };
            for line in &headline {
                self.paint.text(
                    cx,
                    line,
                    rect(lx, hy, text_w, line_h),
                    0.0,
                    (size, Weight::Semibold, fg),
                );
                hy += line_h;
            }
            if !item.summary.is_empty() {
                let room_lines = if lead { 3 } else { 1 };
                let chars = ((text_w / 5.9) as usize).max(24);
                for line in wrap_lines(&item.summary, chars, room_lines) {
                    if hy + 16.0 > row.pos.y + row_h - 6.0 {
                        break;
                    }
                    self.paint.text(
                        cx,
                        &line,
                        rect(lx, hy + 2.0, text_w, 16.0),
                        0.0,
                        (11.0, Weight::Regular, muted),
                    );
                    hy += 16.0;
                }
            }

            if !item.url.is_empty() {
                self.hit_cards.push(HitCard {
                    rect: row,
                    url: item.url.clone(),
                });
            }
        }
        let area = page;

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

    /// The month of this week's events as a grid, like a wall calendar: each day shows its
    /// number and a dot per event by impact (up to four, then a count). Answers the height
    /// it took.
    fn paint_month(&mut self, cx: &mut Cx2d, area: Rect, palette: Palette) -> f64 {
        let vi = self.locale == Locale::Vi;
        // A week can span two months: the one holding today, when it has events.
        let dates: Vec<(i64, u32, u32)> = self
            .calendar
            .iter()
            .filter_map(|ev| ymd_of(&ev.date))
            .collect();
        let today = ymd_of_secs(self.now_secs);
        let chosen = today
            .filter(|(y, m, _)| dates.iter().any(|(dy, dm, _)| dy == y && dm == m))
            .or_else(|| dates.first().copied());
        let Some((year, month, _)) = chosen else {
            return 0.0;
        };
        let (year, month) = shift_month(year, month, self.month_shift);
        let start = days_from_civil(year, month, 1);
        // Monday first.
        let lead = (start + 3).rem_euclid(7) as usize;
        let length = days_in_month(year, month);
        let rows = (lead + length).div_ceil(7);
        let pad = 8.0;
        let cell_w = ((area.size.x - pad * 2.0) / 7.0).max(10.0);
        let cell_h = 30.0;
        let title_h = 22.0;
        let names: [&str; 7] = if vi {
            ["T2", "T3", "T4", "T5", "T6", "T7", "CN"]
        } else {
            ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"]
        };
        let top = area.pos.y + 6.0;
        let label = if vi {
            format!("Tháng {month}/{year}")
        } else {
            const MONTHS: [&str; 12] = [
                "January",
                "February",
                "March",
                "April",
                "May",
                "June",
                "July",
                "August",
                "September",
                "October",
                "November",
                "December",
            ];
            format!(
                "{} {year}",
                MONTHS[(month as usize).saturating_sub(1).min(11)]
            )
        };
        self.paint.text(
            cx,
            &label,
            rect(
                area.pos.x + pad + 2.0,
                top,
                area.size.x - pad * 2.0 - 56.0,
                18.0,
            ),
            0.0,
            (11.0, Weight::Semibold, palette.foreground),
        );
        let next = rect(area.pos.x + area.size.x - pad - 24.0, top - 3.0, 24.0, 24.0);
        let back = rect(next.pos.x - 26.0, next.pos.y, 24.0, 24.0);
        for (button, icon) in [(back, Icon::ChevronLeft), (next, Icon::ChevronRight)] {
            let over = self.hover_pos.is_some_and(|p| button.contains(p));
            if over {
                self.paint
                    .face(cx, button, alpha(palette.foreground, 0.12), 5.0);
            }
            let ink = if over {
                palette.foreground
            } else {
                palette.muted
            };
            self.paint.icon(cx, icon, centered(button, 14.0), 1.7, ink);
        }
        self.month_arrows = [back, next];
        for (index, name) in names.iter().enumerate() {
            let at = rect(
                area.pos.x + pad + index as f64 * cell_w,
                top + title_h,
                cell_w,
                16.0,
            );
            self.paint
                .text(cx, name, at, 0.5, (9.5, Weight::Medium, palette.muted));
        }
        let grid_top = top + title_h + 18.0;
        for day in 1..=length {
            let slot = lead + day - 1;
            let (col, row) = (slot % 7, slot / 7);
            let cell = rect(
                area.pos.x + pad + col as f64 * cell_w + 1.0,
                grid_top + row as f64 * cell_h + 1.0,
                cell_w - 2.0,
                cell_h - 2.0,
            );
            let key = format!("{year:04}-{month:02}-{day:02}");
            let events: Vec<&CalendarEvent> = self
                .calendar
                .iter()
                .filter(|ev| ev.date.starts_with(&key))
                .collect();
            let picked = self.cal_day.as_deref() == Some(key.as_str());
            let over = self.hover_pos.is_some_and(|at| cell.contains(at));
            if picked {
                self.paint.face(cx, cell, alpha(palette.accent, 0.18), 5.0);
            } else if over && !events.is_empty() {
                self.paint
                    .face(cx, cell, alpha(palette.foreground, 0.06), 5.0);
            } else if !events.is_empty() {
                self.paint
                    .face(cx, cell, alpha(palette.foreground, 0.03), 5.0);
            }
            let is_today = today == Some((year, month, day as u32));
            let ink = if picked || is_today {
                palette.accent
            } else if events.is_empty() {
                alpha(palette.muted, 0.6)
            } else {
                palette.foreground
            };
            let weight = if is_today {
                Weight::Semibold
            } else {
                Weight::Medium
            };
            self.paint.text(
                cx,
                &day.to_string(),
                rect(cell.pos.x, cell.pos.y + 2.0, cell.size.x, 14.0),
                0.5,
                (10.0, weight, ink),
            );
            if !events.is_empty() {
                let shown = events.len().min(4);
                let dots = shown as f64 * 6.0 - 2.0;
                let mut x = cell.pos.x + (cell.size.x - dots) * 0.5;
                if events.len() > 4 {
                    self.paint.text(
                        cx,
                        &events.len().to_string(),
                        rect(cell.pos.x, cell.pos.y + 16.0, cell.size.x, 11.0),
                        0.5,
                        (8.5, Weight::Semibold, palette.muted),
                    );
                } else {
                    for ev in events.iter().take(shown) {
                        let dot = rect(x, cell.pos.y + 19.0, 4.0, 4.0);
                        self.paint
                            .face(cx, dot, Self::impact_color(&ev.impact), 2.0);
                        x += 6.0;
                    }
                }
                self.day_cells.push((cell, key));
            }
        }
        let used = grid_top + rows as f64 * cell_h + 6.0 - area.pos.y;
        self.paint.face(
            cx,
            rect(area.pos.x, area.pos.y + used - 1.0, area.size.x, 1.0),
            palette.border,
            0.0,
        );
        used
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
        self.cal_area = area;
        // The filter button, at the header's right end.
        let button = rect(
            header.pos.x + header.size.x - 34.0,
            header.pos.y + 5.0,
            24.0,
            24.0,
        );
        self.filter_button = button;
        let over = self.hover_pos.is_some_and(|at| button.contains(at));
        if self.filter_on || over {
            let tint = if self.filter_on {
                palette.accent
            } else {
                palette.foreground
            };
            self.paint.face(cx, button, alpha(tint, 0.12), 5.0);
        }
        let ink = if self.filter_on {
            palette.accent
        } else if over {
            palette.foreground
        } else {
            palette.muted
        };
        self.paint
            .icon(cx, Icon::ListFilter, centered(button, 14.0), 1.7, ink);
        // Buttons 2 px apart and the count as far from the first icon as the icons are apart.
        let month = rect(button.pos.x - 26.0, button.pos.y, 24.0, 24.0);
        self.month_button = month;
        let over_month = self.hover_pos.is_some_and(|at| month.contains(at));
        if self.cal_month || over_month {
            let tint = if self.cal_month {
                palette.accent
            } else {
                palette.foreground
            };
            self.paint.face(cx, month, alpha(tint, 0.12), 5.0);
        }
        let month_ink = if self.cal_month {
            palette.accent
        } else if over_month {
            palette.foreground
        } else {
            palette.muted
        };
        self.paint.icon(
            cx,
            Icon::CalendarDays,
            centered(month, 14.0),
            1.7,
            month_ink,
        );
        let count_txt = format!("{}", self.calendar.len());
        self.paint.text(
            cx,
            &count_txt,
            rect(month.pos.x - 41.0, header.pos.y, 34.0, 34.0),
            1.0,
            (10.5, Weight::Medium, palette.muted),
        );

        let room = self.filter_room;
        let body = rect(
            area.pos.x + 1.0,
            area.pos.y + 35.0 + room,
            (area.size.x - 2.0).max(0.0),
            (area.size.y - 36.0 - room).max(0.0),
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

        let mut body = body;
        self.day_cells.clear();
        if self.cal_month {
            let used = self.paint_month(cx, body, palette);
            body.pos.y += used;
            body.size.y = (body.size.y - used).max(0.0);
        }
        let day = self.cal_day.clone();
        let listed: Vec<&CalendarEvent> = self
            .calendar
            .iter()
            .filter(|ev| day.as_deref().is_none_or(|one| ev.date.starts_with(one)))
            .collect();
        cx.push_clip_rect(body);
        let row_h = 54.0;
        let total_h = listed.len() as f64 * row_h;
        // Rows have one height: only the rows in view are painted (virtual scroll).
        let first = (self.cal_scroll / row_h).floor().max(0.0) as usize;
        let visible = (body.size.y / row_h).ceil() as usize + 2;
        let events: Vec<CalendarEvent> = listed
            .into_iter()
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
                let over_card = self.hit_cards.iter().any(|c| c.rect.contains(f.abs))
                    || self.filter_button.contains(f.abs)
                    || self.month_button.contains(f.abs)
                    || (self.cal_month && self.month_arrows.iter().any(|a| a.contains(f.abs)))
                    || self.day_cells.iter().any(|(cell, _)| cell.contains(f.abs));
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
            Hit::FingerUp(f)
                if f.is_over && f.is_primary_hit() && self.filter_button.contains(f.abs) =>
            {
                cx.widget_action(self.uid, NewsBoardAction::ToggleFilter);
            }
            Hit::FingerUp(f)
                if f.is_over && f.is_primary_hit() && self.month_button.contains(f.abs) =>
            {
                self.cal_month = !self.cal_month;
                self.month_shift = 0;
                if !self.cal_month {
                    self.cal_day = None;
                }
                self.cal_scroll = 0.0;
                self.redraw(cx);
            }
            Hit::FingerUp(f)
                if f.is_over
                    && f.is_primary_hit()
                    && self.cal_month
                    && self.month_arrows.iter().any(|a| a.contains(f.abs)) =>
            {
                let step = if self.month_arrows[0].contains(f.abs) {
                    -1
                } else {
                    1
                };
                self.month_shift = (self.month_shift + step).clamp(-12, 12);
                self.cal_day = None;
                self.cal_scroll = 0.0;
                self.redraw(cx);
            }
            Hit::FingerUp(f)
                if f.is_over
                    && f.is_primary_hit()
                    && self.day_cells.iter().any(|(cell, _)| cell.contains(f.abs)) =>
            {
                if let Some((_, key)) = self.day_cells.iter().find(|(cell, _)| cell.contains(f.abs))
                {
                    let key = key.clone();
                    self.cal_day = (self.cal_day.as_deref() != Some(key.as_str())).then_some(key);
                    self.cal_scroll = 0.0;
                    self.redraw(cx);
                }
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
    /// Bank holidays show whatever currencies are picked.
    holidays: bool,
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
        let kept_holiday = self.holidays && event.impact == "Holiday";
        if !kept_holiday && !self.currencies.is_empty() && !self.currencies.contains(&event.country)
        {
            return false;
        }
        let query = self.query.trim().to_lowercase();
        query.is_empty()
            || event.title.to_lowercase().contains(&query)
            || event.country.to_lowercase().contains(&query)
    }

    fn is_default(&self) -> bool {
        self.query.trim().is_empty()
            && self.hidden == [false; 3]
            && self.currencies.is_empty()
            && !self.holidays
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
            // A field is not a plain view: it is looked up as a widget to be hidden at all.
            self.view
                .widget(cx, ids!(search_wide))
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
        if let Some(mut board) = self.view.news_board(cx, ids!(board)).borrow_mut() {
            board.filter_on = self.cal.open || !self.cal.is_default();
            board.filter_room = if self.cal.open { FILTER_ROOM } else { 0.0 };
            board.redraw(cx);
        }
        self.view
            .widget(cx, ids!(row_cal))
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
        let holiday = self.view.zt_button(cx, ids!(holiday_chip));
        holiday.set_text(
            cx,
            if vi {
                "Giữ ngày nghỉ"
            } else {
                "Keep holidays"
            },
        );
        holiday.set_active(cx, self.cal.holidays);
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
                let mut item = MenuItem::new(LiveId((i + 1) as u64), Icon::None, *code)
                    .trailing(Trailing::Check);
                item.active = self.cal.currencies.contains(*code);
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
            let board_uid = self.view.news_board(cx, ids!(board)).widget_uid();
            let toggled = actions
                .filter_widget_actions_cast::<NewsBoardAction>(board_uid)
                .any(|action| action == NewsBoardAction::ToggleFilter);
            if toggled {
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
            if self.view.zt_button(cx, ids!(holiday_chip)).clicked(actions) {
                self.cal.holidays = !self.cal.holidays;
                cal_changed = true;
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
        // The filter row lies inside the calendar card, under its header.
        if self.cal.open {
            let cal = self
                .view
                .news_board(cx, ids!(board))
                .borrow()
                .map(|board| board.cal_area)
                .unwrap_or_default();
            if cal.size.x > 0.0 {
                let row = self.view.widget(cx, ids!(row_cal));
                let at = cal.pos + dvec2(1.0, 34.0);
                let wide = (cal.size.x - 2.0).max(0.0);
                if row.walk(cx).abs_pos != Some(at) || row.area().rect(cx).size.x != wide {
                    if let Some(mut panel) = row.borrow_mut::<zt_ui::components::ZtPanel>() {
                        panel.put_at(at);
                        panel.set_width(wide);
                    }
                }
            }
        }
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

/// The month `by` months away from `month` of `year`.
fn shift_month(year: i64, month: u32, by: i32) -> (i64, u32) {
    let index = year * 12 + i64::from(month) - 1 + i64::from(by);
    (index.div_euclid(12), index.rem_euclid(12) as u32 + 1)
}

/// Up to `lines` lines of about `per_line` characters, broken between words; the last one
/// ends with an ellipsis when the text runs on.
fn wrap_lines(text: &str, per_line: usize, lines: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut current = String::new();
    let words: Vec<&str> = text.split_whitespace().collect();
    for (index, word) in words.iter().enumerate() {
        let next = if current.is_empty() {
            word.chars().count()
        } else {
            current.chars().count() + 1 + word.chars().count()
        };
        if next > per_line && !current.is_empty() {
            out.push(std::mem::take(&mut current));
            if out.len() == lines {
                let last = out.pop().unwrap_or_default();
                let more = words[index..].join(" ");
                out.push(clip_line(&format!("{last} {more}"), per_line));
                return out;
            }
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }
    if !current.is_empty() {
        out.push(clip_line(&current, per_line));
    }
    out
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

/// Year, month and day at the start of a calendar date such as `2026-12-28T14:30:00-05:00`.
fn ymd_of(raw: &str) -> Option<(i64, u32, u32)> {
    let s = raw.trim();
    if !s.is_ascii() || s.len() < 10 || s.as_bytes()[4] != b'-' || s.as_bytes()[7] != b'-' {
        return None;
    }
    let year = s[0..4].parse().ok()?;
    let month = s[5..7].parse().ok().filter(|m| (1..=12).contains(m))?;
    let day = s[8..10].parse().ok().filter(|d| (1..=31).contains(d))?;
    Some((year, month, day))
}

/// Today's date (UTC) from Unix seconds.
fn ymd_of_secs(secs: i64) -> Option<(i64, u32, u32)> {
    (secs > 0).then(|| civil_from_days(secs.div_euclid(86_400)))
}

/// Days since 1970-01-01 of a date (proleptic Gregorian).
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = month as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The date of a day count since 1970-01-01.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

fn days_in_month(year: i64, month: u32) -> usize {
    let (next_year, next_month) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    (days_from_civil(next_year, next_month, 1) - days_from_civil(year, month, 1)) as usize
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
    fn kept_holidays_show_whatever_currencies_are_picked() {
        let holiday = CalendarEvent {
            title: "Bank Holiday".into(),
            country: "JPY".into(),
            impact: "Holiday".into(),
            ..CalendarEvent::default()
        };
        let mut filter = CalendarFilter::default();
        filter.currencies.insert("USD".into());
        assert!(!filter.keeps(&holiday));
        filter.holidays = true;
        assert!(filter.keeps(&holiday));
        assert!(!filter.is_default());
    }

    #[test]
    fn months_shift_across_years() {
        assert_eq!(super::shift_month(2026, 12, 1), (2027, 1));
        assert_eq!(super::shift_month(2027, 1, -1), (2026, 12));
        assert_eq!(super::shift_month(2026, 5, 0), (2026, 5));
    }

    #[test]
    fn month_grid_dates_are_right() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(civil_from_days(days_from_civil(2027, 1, 1)), (2027, 1, 1));
        assert_eq!(days_in_month(2026, 12), 31);
        assert_eq!(days_in_month(2028, 2), 29);
        // 2027-01-01 is a Friday: four days after the Monday that starts its week.
        assert_eq!((days_from_civil(2027, 1, 1) + 3).rem_euclid(7), 4);
        assert_eq!(ymd_of("2026-12-28T14:30:00-05:00"), Some((2026, 12, 28)));
        assert_eq!(ymd_of("not a date"), None);
    }

    #[test]
    fn short_cal_date_handles_iso_and_non_ascii_safely() {
        assert_eq!(short_cal_date("2026-12-28T14:30:00-05:00"), "28/12 14:30");
        // Byte 4 is '-' and byte 10 is 'T', with multi-byte UTF-8 around slice boundaries.
        let non_ascii = "2026-é-10T14:é0:00";
        assert_eq!(short_cal_date(non_ascii), non_ascii);
    }
}
