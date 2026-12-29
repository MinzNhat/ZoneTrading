//! Market Map (Squarified Treemap) route: live Crypto Futures & Spot market heatmap
//! grouped by sector, sized by 24h quote volume, coloured by 24h % change, with hover
//! detail cards and one-click jump into the chart.
mod feed;
mod treemap;
mod voronoi;

use crate::adapters::transport::{CallId, HttpEvent, Transport};
use crate::features::chart::stroke::{DrawFace, DrawStroke};
use crate::i18n::{Locale, Message};
use feed::{format_pct, format_price, format_volume, MapMarket};
use makepad_widgets::{popover::PopoverWidgetExt, text_input::TextInputAction, *};
use treemap::{layout_sectors, tile_colour_with, MapPalette, MapTile, PlacedSector};
use voronoi::{layout_voronoi, point_in_polygon, VoronoiSector};
use zt_ui::{
    components::{
        rect, Icon, MenuEntry, MenuItem, Painter, Trailing, Weight, ZtButtonWidgetExt,
        ZtButtonWidgetRefExt, ZtChoice, ZtColourPickerWidgetRefExt, ZtInputWidgetExt,
        ZtLabelWidgetExt, ZtLabelWidgetRefExt, ZtLoaderWidgetExt, ZtMenuWidgetRefExt,
        ZtStripWidgetRefExt,
    },
    tokens::{alpha, rgb, Theme, WHITE},
};

const REFRESH_SECS: f64 = 60.0;
const NARROW_WIDTH: f64 = 680.0;
const COUNTS: [usize; 3] = [50, 100, 200];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MapLayout {
    #[default]
    Treemap,
    Voronoi,
}

pub fn script_mod(vm: &mut ScriptVm) {
    self::page_script_mod(vm);
}

#[derive(Clone, Debug, Default)]
pub enum MarketMapAction {
    #[default]
    None,
    /// User clicked a tile to open its chart directly.
    OpenSymbol(String),
}

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.MarketMapCanvasBase = #(MarketMapCanvas::register_widget(vm))
        mod.widgets.MarketMapCanvas = set_type_default() do mod.widgets.MarketMapCanvasBase{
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

        mod.widgets.MarketMapPageBase = #(MarketMapPage::register_widget(vm))
        mod.widgets.MarketMapPage = set_type_default() do mod.widgets.MarketMapPageBase{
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
                    market_pop := ZtPopover{
                        offset: 4
                        market_btn := DropBtn{ width: Fit }
                        content := DropMenu{}
                    }
                    layout_pop := ZtPopover{
                        offset: 4
                        layout_btn := DropBtn{ width: Fit }
                        content := DropMenu{ width: 132 }
                    }
                    count_pop := ZtPopover{
                        offset: 4
                        count_btn := DropBtn{ width: Fit }
                        content := DropMenu{ width: 112 }
                    }
                    filter_wide := ZtField{
                        width: Fill height: 26 radius: 5
                        surface: Surface.Field
                        icon.icon: IconName.Search
                    }
                    narrow_spacer := View{ visible: false width: Fill height: 1 }
                    breadth_wide := View{
                        width: Fit height: Fit
                        flow: Right spacing: 5
                        margin: Inset{left: 10 right: 6}
                        align: Align{x: 0.0 y: 0.5}
                        breadth_up := ZtLabel{ width: Fit size: 11 weight: Weight.Semibold tone: Tone.Positive }
                        breadth_sep := ZtLabel{ width: Fit size: 11 tone: Tone.Muted }
                        breadth_down := ZtLabel{ width: Fit size: 11 weight: Weight.Semibold tone: Tone.Error }
                    }
                    colors_pop := ZtPopover{
                        offset: 4
                        colors_btn := ZtIconButton{
                            width: 26 height: 26 radius: 5
                            icon: IconName.Palette icon_size: 14 icon_stroke: 1.7
                            tone: Tone.Muted
                        }
                        content := ZtPanel{
                            width: 244 height: Fit
                            flow: Down spacing: 8 padding: 10
                            surface: Surface.Card
                            edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                            radius: 8
                            colors_title := ZtLabel{ width: Fill size: 12 weight: Weight.Semibold }
                            preset_strip := ZtStrip{ width: Fill height: 24 size: 10 }
                            slot_strip := ZtStrip{ width: Fill height: 24 size: 10 }
                            color_picker := ZtColourPicker{}
                            colors_reset := ZtButton{ width: Fill height: 26 radius: 5 variant: ButtonVariant.Outline }
                        }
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
                    flow: Right spacing: 8
                    padding: Inset{left: 7 right: 7 bottom: 7}
                    align: Align{x: 0.0 y: 0.5}
                    filter_narrow := ZtField{
                        width: Fill height: 26 radius: 5
                        surface: Surface.Field
                        icon.icon: IconName.Search
                    }
                    View{
                        width: Fit height: Fit
                        flow: Right spacing: 5
                        margin: Inset{left: 4 right: 2}
                        align: Align{x: 0.0 y: 0.5}
                        breadth_up_n := ZtLabel{ width: Fit size: 11 weight: Weight.Semibold tone: Tone.Positive }
                        breadth_sep_n := ZtLabel{ width: Fit size: 11 tone: Tone.Muted }
                        breadth_down_n := ZtLabel{ width: Fit size: 11 weight: Weight.Semibold tone: Tone.Error }
                    }
                }
            }
            canvas_host := View{
                width: Fill height: Fill
                flow: Overlay
                padding: Inset{left: 6 right: 6 top: 6 bottom: 6}
                canvas := MarketMapCanvas{}
                loader := ZtLoader{}
            }
        }
    }
}
use dsl::script_mod as page_script_mod;

#[derive(Script, ScriptHook, Widget)]
pub struct MarketMapCanvas {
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
    draw_area: DrawColor,
    #[live]
    paint: Painter,
    #[live]
    draw_face: DrawFace,
    #[live]
    draw_stroke: DrawStroke,
    #[rust]
    mode: MapLayout,
    #[rust]
    is_vnd: bool,
    #[rust]
    is_mcap: bool,
    #[rust]
    clickable: bool,
    #[rust]
    palette: MapPalette,
    #[rust]
    tiles: Vec<MapTile>,
    #[rust]
    sectors: Vec<PlacedSector>,
    #[rust]
    voronoi_sectors: Vec<VoronoiSector>,
    #[rust]
    last_rect: Rect,
    #[rust]
    hover_pos: Option<DVec2>,
    #[rust]
    hovered_symbol: Option<String>,
    #[rust]
    loading: bool,
    #[rust]
    error: bool,
    #[rust]
    locale: Locale,
}

impl MarketMapCanvas {
    fn hit_tile(&self, pos: DVec2) -> Option<MapTile> {
        match self.mode {
            MapLayout::Treemap => {
                for sector in &self.sectors {
                    if !sector.rect.contains(pos) {
                        continue;
                    }
                    for tile in &sector.tiles {
                        if tile.rect.contains(pos) {
                            return Some(tile.tile.clone());
                        }
                    }
                }
                None
            }
            MapLayout::Voronoi => {
                for sector in &self.voronoi_sectors {
                    if !point_in_polygon(pos, &sector.polygon) {
                        continue;
                    }
                    for tile in &sector.tiles {
                        if point_in_polygon(pos, &tile.polygon) {
                            return Some(tile.tile.clone());
                        }
                    }
                }
                None
            }
        }
    }

    fn relayout_if_needed(&mut self, bounds: Rect) {
        let moved = (self.last_rect.pos - bounds.pos).length() > 0.5
            || (self.last_rect.size - bounds.size).length() > 0.5;
        let empty = match self.mode {
            MapLayout::Treemap => self.sectors.is_empty() && !self.tiles.is_empty(),
            MapLayout::Voronoi => self.voronoi_sectors.is_empty() && !self.tiles.is_empty(),
        };
        if moved || empty {
            self.last_rect = bounds;
            match self.mode {
                MapLayout::Treemap => {
                    self.sectors = layout_sectors(&self.tiles, bounds);
                }
                MapLayout::Voronoi => {
                    // Cap Voronoi at 80 cells so polygon clipping stays instant (<2ms).
                    let capped = &self.tiles[..self.tiles.len().min(80)];
                    self.voronoi_sectors = layout_voronoi(capped, bounds);
                }
            }
        }
    }

    fn fill_polygon(
        &mut self,
        cx: &mut Cx2d,
        center: DVec2,
        poly: &[DVec2],
        color: zt_ui::tokens::Rgba,
    ) {
        let n = poly.len();
        if n < 3 {
            return;
        }
        for i in 0..n {
            let a = poly[i];
            let b = poly[(i + 1) % n];
            self.draw_face.triangle(cx, [center, a, b], color);
        }
    }

    fn stroke_polygon(
        &mut self,
        cx: &mut Cx2d,
        poly: &[DVec2],
        width: f64,
        color: zt_ui::tokens::Rgba,
    ) {
        let n = poly.len();
        if n < 2 {
            return;
        }
        self.draw_stroke.set_dash([0.0; 4], 0.0);
        for i in 0..n {
            self.draw_stroke
                .line(cx, poly[i], poly[(i + 1) % n], width, color);
        }
    }
}

impl Widget for MarketMapCanvas {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, _scope: &mut Scope) {
        match event.hits(cx, self.area) {
            Hit::FingerHoverIn(h) | Hit::FingerHoverOver(h) => {
                self.hover_pos = Some(h.abs);
                let found = self.hit_tile(h.abs).map(|t| t.symbol_id);
                if found.is_some() && self.clickable {
                    cx.set_cursor(MouseCursor::Hand);
                } else {
                    cx.set_cursor(MouseCursor::Default);
                }
                if found != self.hovered_symbol {
                    self.hovered_symbol = found;
                    self.redraw(cx);
                } else if self.hovered_symbol.is_some() {
                    self.redraw(cx);
                }
            }
            Hit::FingerHoverOut(_) => {
                if self.hovered_symbol.is_some() || self.hover_pos.is_some() {
                    self.hovered_symbol = None;
                    self.hover_pos = None;
                    cx.set_cursor(MouseCursor::Default);
                    self.redraw(cx);
                }
            }
            Hit::FingerUp(up) if up.is_over && self.clickable => {
                if let Some(hit) = self.hit_tile(up.abs) {
                    cx.widget_action(self.uid, MarketMapAction::OpenSymbol(hit.symbol_id));
                }
            }
            _ => {}
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, _scope: &mut Scope, walk: Walk) -> DrawStep {
        let bounds = cx.walk_turtle(walk);
        let theme = Theme::current(cx);
        let dark = theme == Theme::Dark;
        let look = theme.palette();

        self.draw_area.color = vec4(0.0, 0.0, 0.0, 0.0);
        self.draw_area.draw_abs(cx, bounds);
        self.area = self.draw_area.area();
        self.paint.face(cx, bounds, look.background, 6.0);

        if self.tiles.is_empty() {
            if !self.loading {
                let msg = if self.error {
                    self.locale.text(Message::MarketMapFailed)
                } else {
                    self.locale.text(Message::MarketMapEmpty)
                };
                self.paint
                    .text(cx, msg, bounds, 0.5, (12.0, Weight::Regular, look.muted));
            }
            return DrawStep::done();
        }

        // Reserve a slim legend strip at the bottom.
        let legend_h = 24.0;
        let map_bounds = Rect {
            pos: bounds.pos,
            size: dvec2(bounds.size.x, (bounds.size.y - legend_h).max(20.0)),
        };
        self.relayout_if_needed(map_bounds);

        let sector_bg = if dark {
            alpha(look.surface, 0.92)
        } else {
            alpha(look.secondary, 0.90)
        };
        let header_bg = alpha(look.surface, 0.96);

        let mut hovered_card: Option<MapTile> = None;

        match self.mode {
            MapLayout::Voronoi => {
                let v_sectors = self.voronoi_sectors.clone();
                let hovered_sym = self.hovered_symbol.clone();
                let mut hovered_poly: Option<Vec<DVec2>> = None;
                // 1. Fill all Voronoi cells.
                for sector in &v_sectors {
                    for cell in &sector.tiles {
                        let fill = tile_colour_with(cell.tile.change_pct, self.palette, dark);
                        self.fill_polygon(cx, cell.centroid, &cell.polygon, fill);
                        if hovered_sym.as_deref() == Some(cell.tile.symbol_id.as_str()) {
                            hovered_card = Some(cell.tile.clone());
                            hovered_poly = Some(cell.polygon.clone());
                        }
                    }
                }
                // 2. Crisp cell borders + thicker sector borders.
                let cell_edge = alpha(look.background, 0.85);
                let sector_edge = if dark {
                    alpha(look.background, 0.98)
                } else {
                    alpha(look.border, 0.98)
                };
                for sector in &v_sectors {
                    for cell in &sector.tiles {
                        self.stroke_polygon(cx, &cell.polygon, 1.2, cell_edge);
                    }
                }
                for sector in &v_sectors {
                    self.stroke_polygon(cx, &sector.polygon, 2.8, sector_edge);
                }
                if let Some(hp) = &hovered_poly {
                    self.stroke_polygon(cx, hp, 2.0, WHITE);
                }
                // 3. Adaptive labels centered inside each Voronoi cell.
                self.paint.layer(cx);
                for sector in &v_sectors {
                    for cell in &sector.tiles {
                        let r = cell.inner_radius;
                        let c = cell.centroid;
                        let t = &cell.tile;
                        if r >= 34.0 {
                            let title_sz = (r * 0.30).clamp(11.5, 20.0);
                            let pct_sz = (title_sz * 0.78).clamp(9.5, 13.0);
                            let box_w = r * 1.75;
                            let top = c.y - (title_sz + pct_sz + 4.0) * 0.5;
                            self.paint.text(
                                cx,
                                &t.ticker,
                                rect(c.x - box_w * 0.5, top, box_w, title_sz + 3.0),
                                0.5,
                                (title_sz, Weight::Semibold, WHITE),
                            );
                            let pct_s = format_pct(t.change_pct);
                            self.paint.text(
                                cx,
                                &pct_s,
                                rect(c.x - box_w * 0.5, top + title_sz + 2.0, box_w, pct_sz + 3.0),
                                0.5,
                                (pct_sz, Weight::Medium, alpha(WHITE, 0.92)),
                            );
                        } else if r >= 18.0 {
                            let title_sz = (r * 0.45).clamp(9.0, 12.0);
                            let box_w = r * 1.8;
                            self.paint.text(
                                cx,
                                &t.ticker,
                                rect(
                                    c.x - box_w * 0.5,
                                    c.y - title_sz * 0.6,
                                    box_w,
                                    title_sz + 3.0,
                                ),
                                0.5,
                                (title_sz, Weight::Semibold, alpha(WHITE, 0.95)),
                            );
                        }
                    }
                    // Compact sector badge near the top of each Voronoi sector.
                    if let Some(top_pt) = sector
                        .polygon
                        .iter()
                        .min_by(|a, b| a.y.total_cmp(&b.y))
                        .copied()
                    {
                        let badge_y = top_pt.y + 8.0;
                        let badge_x = (sector.centroid.x * 0.65 + top_pt.x * 0.35).clamp(
                            map_bounds.pos.x + 42.0,
                            map_bounds.pos.x + map_bounds.size.x - 42.0,
                        );
                        let lbl = format!("{} {}", sector.name, format_pct(sector.avg_change));
                        let tw = self.paint.measure(cx, &lbl, 9.5, Weight::Semibold).x;
                        let bw = tw + 14.0;
                        let br = rect(badge_x - bw * 0.5, badge_y, bw, 20.0);
                        self.paint.outlined(
                            cx,
                            br,
                            alpha(look.surface, 0.90),
                            5.0,
                            alpha(look.border, 0.9),
                        );
                        self.paint.text(
                            cx,
                            &lbl,
                            rect(br.pos.x, br.pos.y, br.size.x, br.size.y - 2.0),
                            0.5,
                            (9.5, Weight::Semibold, look.foreground),
                        );
                    }
                }
            }
            MapLayout::Treemap => {
                for sector in &self.sectors {
                    self.paint
                        .outlined(cx, sector.rect, sector_bg, 4.0, alpha(look.border, 0.85));
                    if sector.header.size.y >= 12.0 {
                        self.paint.face(cx, sector.header, header_bg, 3.0);
                        let name_r = rect(
                            sector.header.pos.x + 6.0,
                            sector.header.pos.y,
                            (sector.header.size.x - 56.0).max(20.0),
                            sector.header.size.y,
                        );
                        self.paint.text(
                            cx,
                            sector.name,
                            name_r,
                            0.0,
                            (10.0, Weight::Semibold, look.foreground),
                        );
                        if sector.header.size.x >= 96.0 {
                            let avg_txt = format_pct(sector.avg_change);
                            let avg_col = if sector.avg_change > 0.05 {
                                rgb(self.palette.up)
                            } else if sector.avg_change < -0.05 {
                                rgb(self.palette.down)
                            } else {
                                look.muted
                            };
                            let avg_r = rect(
                                sector.header.pos.x + sector.header.size.x - 52.0,
                                sector.header.pos.y,
                                46.0,
                                sector.header.size.y,
                            );
                            self.paint.text(
                                cx,
                                &avg_txt,
                                avg_r,
                                1.0,
                                (9.5, Weight::Semibold, avg_col),
                            );
                        }
                    }

                    for placed in &sector.tiles {
                        let r = placed.rect;
                        let t = &placed.tile;
                        let is_hover = self.hovered_symbol.as_deref() == Some(t.symbol_id.as_str());
                        if is_hover {
                            hovered_card = Some(t.clone());
                        }
                        let fill = tile_colour_with(t.change_pct, self.palette, dark);
                        if is_hover {
                            self.paint.outlined(cx, r, fill, 2.5, WHITE);
                        } else {
                            self.paint.face(cx, r, fill, 2.5);
                        }

                        // Adaptive typography inside each tile.
                        let w = r.size.x;
                        let h = r.size.y;
                        if w >= 88.0 && h >= 58.0 {
                            let title_sz = (w.min(h) * 0.16).clamp(12.0, 22.0);
                            let pct_sz = (title_sz * 0.78).clamp(10.0, 14.0);
                            let sub_sz = (title_sz * 0.62).clamp(9.0, 11.0);
                            let total_h = title_sz + pct_sz + sub_sz + 10.0;
                            let top = r.pos.y + (h - total_h) * 0.5;
                            self.paint.text(
                                cx,
                                &t.ticker,
                                rect(r.pos.x + 4.0, top, w - 8.0, title_sz + 3.0),
                                0.5,
                                (title_sz, Weight::Semibold, WHITE),
                            );
                            let pct_s = format_pct(t.change_pct);
                            self.paint.text(
                                cx,
                                &pct_s,
                                rect(r.pos.x + 4.0, top + title_sz + 3.0, w - 8.0, pct_sz + 3.0),
                                0.5,
                                (pct_sz, Weight::Medium, alpha(WHITE, 0.94)),
                            );
                            let sub_s = format!(
                                "{} · {}",
                                format_price(t.price, self.is_vnd),
                                format_volume(t.weight, self.is_vnd)
                            );
                            self.paint.text(
                                cx,
                                &sub_s,
                                rect(
                                    r.pos.x + 4.0,
                                    top + title_sz + pct_sz + 7.0,
                                    w - 8.0,
                                    sub_sz + 3.0,
                                ),
                                0.5,
                                (sub_sz, Weight::Regular, alpha(WHITE, 0.76)),
                            );
                        } else if w >= 48.0 && h >= 32.0 {
                            let title_sz = (w.min(h) * 0.24).clamp(10.0, 13.0);
                            let pct_sz = (title_sz * 0.85).clamp(9.0, 11.0);
                            let total_h = title_sz + pct_sz + 4.0;
                            let top = r.pos.y + (h - total_h) * 0.5;
                            self.paint.text(
                                cx,
                                &t.ticker,
                                rect(r.pos.x + 2.0, top, w - 4.0, title_sz + 2.0),
                                0.5,
                                (title_sz, Weight::Semibold, WHITE),
                            );
                            let pct_s = format_pct(t.change_pct);
                            self.paint.text(
                                cx,
                                &pct_s,
                                rect(r.pos.x + 2.0, top + title_sz + 2.0, w - 4.0, pct_sz + 2.0),
                                0.5,
                                (pct_sz, Weight::Regular, alpha(WHITE, 0.88)),
                            );
                        } else if w >= 28.0 && h >= 16.0 {
                            self.paint.text(
                                cx,
                                &t.ticker,
                                rect(r.pos.x + 1.0, r.pos.y, w - 2.0, h),
                                0.5,
                                (9.0, Weight::Semibold, alpha(WHITE, 0.92)),
                            );
                        }
                    }
                }
            }
        }

        // Bottom legend strip: colour scale (-5% to +5%) + click hint.
        let leg_y = bounds.pos.y + bounds.size.y - legend_h + 2.0;
        let stops = [-6.0, -3.5, -1.5, 0.0, 1.5, 3.5, 6.0];
        let labels = ["-5%", "-3%", "-1%", "0%", "+1%", "+3%", "+5%"];
        let swatch_w = 34.0;
        let legend_w = stops.len() as f64 * swatch_w;
        let leg_x = (bounds.pos.x + bounds.size.x - legend_w - 4.0).max(bounds.pos.x + 4.0);
        for (i, (&chg, &lbl)) in stops.iter().zip(&labels).enumerate() {
            let sr = rect(leg_x + i as f64 * swatch_w, leg_y, swatch_w - 2.0, 18.0);
            self.paint
                .face(cx, sr, tile_colour_with(chg, self.palette, dark), 3.0);
            self.paint.text(
                cx,
                lbl,
                rect(sr.pos.x, sr.pos.y, sr.size.x, sr.size.y - 1.5),
                0.5,
                (9.0, Weight::Medium, alpha(WHITE, 0.92)),
            );
        }
        let hint = self.locale.text(Message::MarketMapHint);
        let hint_w = (leg_x - bounds.pos.x - 12.0).max(0.0);
        if hint_w >= 80.0 {
            self.paint.text(
                cx,
                hint,
                rect(bounds.pos.x + 4.0, leg_y, hint_w, 16.0),
                0.0,
                (10.0, Weight::Regular, look.muted),
            );
        }

        // Floating detail card near the hovered tile.
        if let (Some(tile), Some(cursor)) = (hovered_card, self.hover_pos) {
            self.paint.layer(cx);
            let card_w = 196.0;
            let card_h = if self.clickable { 92.0 } else { 74.0 };
            let mut cx_pos = cursor.x + 14.0;
            let mut cy_pos = cursor.y + 14.0;
            if cx_pos + card_w > bounds.pos.x + bounds.size.x - 6.0 {
                cx_pos = (cursor.x - card_w - 12.0).max(bounds.pos.x + 6.0);
            }
            if cy_pos + card_h > bounds.pos.y + bounds.size.y - 6.0 {
                cy_pos = (cursor.y - card_h - 12.0).max(bounds.pos.y + 6.0);
            }
            let card = rect(cx_pos, cy_pos, card_w, card_h);
            self.paint
                .outlined(cx, card, alpha(look.surface, 0.97), 7.0, look.border);

            let pad = 10.0;
            let inner_w = card_w - pad * 2.0;
            self.paint.text(
                cx,
                &tile.ticker,
                rect(cx_pos + pad, cy_pos + 8.0, inner_w * 0.55, 16.0),
                0.0,
                (12.5, Weight::Semibold, look.foreground),
            );
            self.paint.text(
                cx,
                tile.sector,
                rect(
                    cx_pos + pad + inner_w * 0.45,
                    cy_pos + 9.0,
                    inner_w * 0.55,
                    14.0,
                ),
                1.0,
                (10.0, Weight::Regular, look.muted),
            );
            let price_s = format_price(tile.price, self.is_vnd);
            let pct_s = format_pct(tile.change_pct);
            let pct_col = if tile.change_pct > 0.05 {
                rgb(self.palette.up)
            } else if tile.change_pct < -0.05 {
                rgb(self.palette.down)
            } else {
                look.muted
            };
            self.paint.text(
                cx,
                &price_s,
                rect(cx_pos + pad, cy_pos + 30.0, inner_w * 0.55, 16.0),
                0.0,
                (12.0, Weight::Medium, look.foreground),
            );
            self.paint.text(
                cx,
                &pct_s,
                rect(
                    cx_pos + pad + inner_w * 0.45,
                    cy_pos + 30.0,
                    inner_w * 0.55,
                    16.0,
                ),
                1.0,
                (12.0, Weight::Semibold, pct_col),
            );
            let vol_lbl = if self.is_mcap {
                if self.locale == Locale::Vi {
                    "Vốn hóa"
                } else {
                    "Mkt Cap"
                }
            } else {
                self.locale.text(Message::MarketMapVol24h)
            };
            let vol_s = format!("{vol_lbl}: {}", format_volume(tile.weight, self.is_vnd));
            self.paint.text(
                cx,
                &vol_s,
                rect(cx_pos + pad, cy_pos + 52.0, inner_w, 14.0),
                0.0,
                (10.0, Weight::Regular, look.muted),
            );
            if self.clickable {
                let open_hint = self.locale.text(Message::MarketMapClickOpen);
                self.paint.text(
                    cx,
                    open_hint,
                    rect(cx_pos + pad, cy_pos + 70.0, inner_w, 14.0),
                    0.0,
                    (9.5, Weight::Medium, look.accent),
                );
            }
        }

        DrawStep::done()
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct MarketMapPage {
    #[deref]
    view: View,
    #[rust]
    transport: Transport,
    #[rust]
    in_flight: Option<CallId>,
    #[rust]
    body_buf: Vec<u8>,
    #[rust]
    poll_timer: Timer,
    #[rust]
    market: MapMarket,
    #[rust]
    allow_vn: bool,
    #[rust]
    allow_us: bool,
    #[rust]
    layout_mode: MapLayout,
    #[rust]
    palette: MapPalette,
    #[rust]
    preset_idx: usize,
    #[rust]
    color_slot: usize,
    #[rust]
    count_idx: usize,
    #[rust]
    narrow: bool,
    #[rust]
    query: String,
    #[rust]
    all_tiles: Vec<MapTile>,
    #[rust]
    loading: bool,
    #[rust]
    error: bool,
    #[rust]
    active: bool,
    #[rust]
    locale: Locale,
    #[rust]
    api_base: String,
    #[rust]
    bearer: Option<String>,
}

impl MarketMapPage {
    fn fetch(&mut self, cx: &mut Cx) {
        if let Some(old) = self.in_flight.take() {
            self.transport.cancel(cx, old);
        }
        self.body_buf.clear();
        let call = self
            .market
            .build_call(&self.api_base, self.bearer.as_deref());
        self.in_flight = Some(self.transport.start(cx, call));
        self.loading = self.all_tiles.is_empty();
        self.error = false;
        if self.loading {
            let loader = self.view.zt_loader(cx, ids!(loader));
            loader.start(cx);
            loader.set_progress(0.6);
        }
        self.push_to_canvas(cx);
    }

    fn available_markets(&self) -> Vec<MapMarket> {
        let mut list = vec![MapMarket::CryptoFutures, MapMarket::CryptoSpot];
        if self.allow_vn {
            list.push(MapMarket::VnStocks);
        }
        if self.allow_us {
            list.push(MapMarket::UsStocks);
        }
        list
    }

    fn market_label(&self, market: MapMarket) -> &'static str {
        self.locale.text(match market {
            MapMarket::CryptoFutures => Message::MarketMapFutures,
            MapMarket::CryptoSpot => Message::MarketMapSpot,
            MapMarket::VnStocks => Message::MarketMapVnStocks,
            MapMarket::UsStocks => Message::MarketMapUsStocks,
        })
    }

    fn apply_responsive(&mut self, cx: &mut Cx, width: f64) {
        let narrow = width > 1.0 && width < NARROW_WIDTH;
        if narrow == self.narrow {
            return;
        }
        self.narrow = narrow;
        self.view
            .widget(cx, ids!(filter_wide))
            .set_visible(cx, !narrow);
        self.view
            .widget(cx, ids!(breadth_wide))
            .set_visible(cx, !narrow);
        self.view
            .widget(cx, ids!(narrow_spacer))
            .set_visible(cx, narrow);
        self.view
            .widget(cx, ids!(row_narrow))
            .set_visible(cx, narrow);
        self.view
            .zt_input(cx, ids!(filter_wide.input))
            .set_text(cx, &self.query);
        self.view
            .zt_input(cx, ids!(filter_narrow.input))
            .set_text(cx, &self.query);
    }

    fn push_to_canvas(&mut self, cx: &mut Cx) {
        let limit = COUNTS[self.count_idx.min(COUNTS.len() - 1)];
        let q = self.query.trim().to_uppercase();
        let filtered: Vec<MapTile> = self
            .all_tiles
            .iter()
            .filter(|t| {
                q.is_empty()
                    || t.ticker.to_uppercase().contains(&q)
                    || t.sector.to_uppercase().contains(&q)
            })
            .take(limit)
            .cloned()
            .collect();

        let up = filtered.iter().filter(|t| t.change_pct > 0.05).count();
        let down = filtered.iter().filter(|t| t.change_pct < -0.05).count();
        let (up_s, sep_s, dn_s) = if filtered.is_empty() {
            (String::new(), "", String::new())
        } else {
            (format!("{up} ▲"), "·", format!("{down} ▼"))
        };
        for (u, s, d) in [
            (ids!(breadth_up), ids!(breadth_sep), ids!(breadth_down)),
            (
                ids!(breadth_up_n),
                ids!(breadth_sep_n),
                ids!(breadth_down_n),
            ),
        ] {
            self.view.zt_label(cx, u).set_text(cx, &up_s);
            self.view.zt_label(cx, s).set_text(cx, sep_s);
            self.view.zt_label(cx, d).set_text(cx, &dn_s);
        }

        let canvas = self.view.market_map_canvas(cx, ids!(canvas));
        if let Some(mut inner) = canvas.borrow_mut() {
            inner.mode = self.layout_mode;
            inner.is_vnd = self.market.is_vnd();
            inner.is_mcap = self.market == MapMarket::UsStocks;
            inner.clickable = match self.market {
                MapMarket::VnStocks => self.allow_vn,
                MapMarket::UsStocks => self.allow_us,
                _ => true,
            };
            inner.palette = self.palette;
            inner.tiles = filtered;
            inner.sectors.clear();
            inner.voronoi_sectors.clear();
            inner.loading = self.loading;
            inner.error = self.error;
            inner.locale = self.locale;
            inner.redraw(cx);
        };
    }

    fn sync_color_picker(&self, cx: &mut Cx) {
        let hex = match self.color_slot {
            1 => self.palette.down,
            2 => self.palette.neutral,
            _ => self.palette.up,
        };
        let content = self.view.popover(cx, ids!(colors_pop)).content();
        content
            .zt_colour_picker(cx, ids!(color_picker))
            .show(cx, hex);
    }

    fn refresh_controls(&mut self, cx: &mut Cx) {
        let text = |m| self.locale.text(m);
        let choice = |label: &str| ZtChoice {
            label: label.to_string(),
            ..ZtChoice::default()
        };

        // 1. Market dropdown
        self.view
            .zt_button(cx, ids!(market_btn))
            .set_text(cx, self.market_label(self.market));
        let market_entries: Vec<MenuEntry> = self
            .available_markets()
            .into_iter()
            .enumerate()
            .map(|(i, m)| {
                let mut item =
                    MenuItem::new(LiveId(i as u64 + 1), Icon::None, self.market_label(m))
                        .trailing(Trailing::Check);
                item.active = m == self.market;
                MenuEntry::Row(item)
            })
            .collect();
        self.view
            .popover(cx, ids!(market_pop))
            .content()
            .zt_menu(cx, ids!(menu))
            .set_entries(cx, market_entries);

        // 2. Layout dropdown
        let layout_label = match self.layout_mode {
            MapLayout::Treemap => "Treemap",
            MapLayout::Voronoi => "Voronoi",
        };
        self.view
            .zt_button(cx, ids!(layout_btn))
            .set_text(cx, layout_label);
        let layout_entries = [
            (1u64, "Treemap", MapLayout::Treemap),
            (2, "Voronoi", MapLayout::Voronoi),
        ]
        .into_iter()
        .map(|(id, name, mode)| {
            let mut item = MenuItem::new(LiveId(id), Icon::None, name).trailing(Trailing::Check);
            item.active = mode == self.layout_mode;
            MenuEntry::Row(item)
        })
        .collect();
        self.view
            .popover(cx, ids!(layout_pop))
            .content()
            .zt_menu(cx, ids!(menu))
            .set_entries(cx, layout_entries);

        // 3. Count dropdown
        let count_labels = ["Top 50", "Top 100", "Top 200"];
        let cur_count = count_labels[self.count_idx.min(count_labels.len() - 1)];
        self.view
            .zt_button(cx, ids!(count_btn))
            .set_text(cx, cur_count);
        let count_entries = count_labels
            .iter()
            .enumerate()
            .map(|(i, &lbl)| {
                let mut item =
                    MenuItem::new(LiveId(i as u64 + 1), Icon::None, lbl).trailing(Trailing::Check);
                item.active = i == self.count_idx;
                MenuEntry::Row(item)
            })
            .collect();
        self.view
            .popover(cx, ids!(count_pop))
            .content()
            .zt_menu(cx, ids!(menu))
            .set_entries(cx, count_entries);

        for input_id in [ids!(filter_wide.input), ids!(filter_narrow.input)] {
            self.view
                .zt_input(cx, input_id)
                .set_placeholder(cx, text(Message::MarketMapSearch));
        }
        self.view
            .zt_button(cx, ids!(colors_btn))
            .set_tooltip(cx, text(Message::MarketMapColors));
        self.view
            .zt_button(cx, ids!(refresh))
            .set_tooltip(cx, text(Message::ReloadApp));

        let content = self.view.popover(cx, ids!(colors_pop)).content();
        content
            .zt_label(cx, ids!(colors_title))
            .set_text(cx, text(Message::MarketMapColors));
        content.zt_strip(cx, ids!(preset_strip)).show(
            cx,
            vec![
                choice(text(Message::MarketMapClassic)),
                choice("Blue / Orange"),
                choice("Cyan / Rose"),
            ],
            self.preset_idx,
        );
        content.zt_strip(cx, ids!(slot_strip)).show(
            cx,
            vec![
                choice(text(Message::MarketMapUp)),
                choice(text(Message::MarketMapDown)),
                choice(text(Message::MarketMapNeutral)),
            ],
            self.color_slot,
        );
        content
            .zt_button(cx, ids!(colors_reset))
            .set_text(cx, text(Message::ResetTab));
        self.sync_color_picker(cx);
    }
}

impl Widget for MarketMapPage {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        if self.active && self.poll_timer.is_event(event).is_some() {
            self.fetch(cx);
        }
        for (id, http_ev) in self.transport.poll(event) {
            if self.in_flight != Some(id) {
                continue;
            }
            match http_ev {
                HttpEvent::Chunk(bytes) => {
                    self.body_buf.extend_from_slice(&bytes);
                }
                HttpEvent::Done { status } => {
                    self.in_flight = None;
                    self.loading = false;
                    self.view.zt_loader(cx, ids!(loader)).set_progress(1.0);
                    let body = std::mem::take(&mut self.body_buf);
                    if status == 200 {
                        let parsed = self.market.parse(&body);
                        if !parsed.is_empty() {
                            self.all_tiles = parsed;
                            self.error = false;
                        } else {
                            self.error = self.all_tiles.is_empty();
                        }
                    } else {
                        self.error = self.all_tiles.is_empty();
                    }
                    self.push_to_canvas(cx);
                }
                HttpEvent::Failed(_) => {
                    self.in_flight = None;
                    self.loading = false;
                    self.view.zt_loader(cx, ids!(loader)).set_progress(1.0);
                    self.body_buf.clear();
                    self.error = self.all_tiles.is_empty();
                    self.push_to_canvas(cx);
                }
            }
        }

        self.view.handle_event(cx, event, scope);

        if let Event::Actions(actions) = event {
            let market_pop = self.view.popover(cx, ids!(market_pop));
            if let Some(id) = market_pop
                .content()
                .zt_menu(cx, ids!(menu))
                .selected(actions)
            {
                market_pop.close(cx);
                let idx = (id.0 as usize).saturating_sub(1);
                let markets = self.available_markets();
                if let Some(&next) = markets.get(idx) {
                    if next != self.market {
                        self.market = next;
                        self.all_tiles.clear();
                        self.refresh_controls(cx);
                        self.fetch(cx);
                    }
                }
            }
            let layout_pop = self.view.popover(cx, ids!(layout_pop));
            if let Some(id) = layout_pop
                .content()
                .zt_menu(cx, ids!(menu))
                .selected(actions)
            {
                layout_pop.close(cx);
                let next = if id.0 == 2 {
                    MapLayout::Voronoi
                } else {
                    MapLayout::Treemap
                };
                if next != self.layout_mode {
                    self.layout_mode = next;
                    self.refresh_controls(cx);
                    self.push_to_canvas(cx);
                }
            }
            let count_pop = self.view.popover(cx, ids!(count_pop));
            if let Some(id) = count_pop
                .content()
                .zt_menu(cx, ids!(menu))
                .selected(actions)
            {
                count_pop.close(cx);
                let idx = (id.0 as usize).saturating_sub(1);
                if idx < COUNTS.len() && idx != self.count_idx {
                    self.count_idx = idx;
                    self.refresh_controls(cx);
                    self.push_to_canvas(cx);
                }
            }
            if self.view.zt_button(cx, ids!(refresh)).clicked(actions) {
                self.fetch(cx);
            }
            let pop_content = self.view.popover(cx, ids!(colors_pop)).content();
            if let Some(idx) = pop_content.zt_strip(cx, ids!(preset_strip)).picked(actions) {
                self.preset_idx = idx;
                self.palette = match idx {
                    1 => MapPalette::BLUE_ORANGE,
                    2 => MapPalette::CYAN_ROSE,
                    _ => MapPalette::CLASSIC,
                };
                self.refresh_controls(cx);
                self.push_to_canvas(cx);
            }
            if let Some(idx) = pop_content.zt_strip(cx, ids!(slot_strip)).picked(actions) {
                if idx <= 2 && idx != self.color_slot {
                    self.color_slot = idx;
                    self.refresh_controls(cx);
                }
            }
            if let Some(hex) = pop_content
                .zt_colour_picker(cx, ids!(color_picker))
                .changed(actions)
            {
                match self.color_slot {
                    1 => self.palette.down = hex,
                    2 => self.palette.neutral = hex,
                    _ => self.palette.up = hex,
                }
                self.push_to_canvas(cx);
            }
            if pop_content
                .zt_button(cx, ids!(colors_reset))
                .clicked(actions)
            {
                self.preset_idx = 0;
                self.palette = MapPalette::CLASSIC;
                self.refresh_controls(cx);
                self.push_to_canvas(cx);
            }
            for input_id in [ids!(filter_wide.input), ids!(filter_narrow.input)] {
                let input_uid = self.view.zt_input(cx, input_id).widget_uid();
                for action in actions.filter_widget_actions_cast::<TextInputAction>(input_uid) {
                    if let TextInputAction::Changed(text) = action {
                        self.query = text;
                        self.push_to_canvas(cx);
                    }
                }
            }
            let canvas_uid = self.view.market_map_canvas(cx, ids!(canvas)).widget_uid();
            for action in actions.filter_widget_actions_cast::<MarketMapAction>(canvas_uid) {
                if let MarketMapAction::OpenSymbol(sym) = action {
                    cx.widget_action(self.widget_uid(), MarketMapAction::OpenSymbol(sym));
                }
            }
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let width = cx.peek_walk_turtle(walk).size.x;
        self.apply_responsive(cx, width);
        self.view.draw_walk(cx, scope, walk)
    }
}

/// Host configuration passed into [`MarketMapPageRef::show`].
pub struct MarketMapHost<'a> {
    /// Base URL of the Core API (empty on same-origin Web).
    pub api_base: &'a str,
    /// Optional Bearer token for authenticated Core `/api/market/map/*` requests.
    pub bearer: Option<&'a str>,
    /// Whether the host offers `vn-stock`.
    pub allow_vn: bool,
    /// Whether the host offers `us-stock`.
    pub allow_us: bool,
}

impl MarketMapPageRef {
    /// Activates or deactivates the Market Map page and refreshes its localized controls.
    pub fn show(&self, cx: &mut Cx, active: bool, locale: Locale, host: MarketMapHost<'_>) {
        if let Some(mut page) = self.borrow_mut() {
            let became_active = active && !page.active;
            page.active = active;
            page.locale = locale;
            page.api_base = host.api_base.trim_end_matches('/').to_string();
            page.bearer = host.bearer.map(str::to_string);
            page.allow_vn = host.allow_vn;
            page.allow_us = host.allow_us;
            let disallowed = (page.market == MapMarket::VnStocks && !host.allow_vn)
                || (page.market == MapMarket::UsStocks && !host.allow_us);
            if disallowed {
                page.market = MapMarket::CryptoFutures;
                page.all_tiles.clear();
            }
            if active {
                page.refresh_controls(cx);
                if became_active || disallowed {
                    if became_active {
                        page.poll_timer = cx.start_interval(REFRESH_SECS);
                    }
                    if page.all_tiles.is_empty() {
                        page.fetch(cx);
                    } else {
                        page.push_to_canvas(cx);
                    }
                } else {
                    page.push_to_canvas(cx);
                }
            } else {
                cx.stop_timer(page.poll_timer);
                page.poll_timer = Timer::empty();
            }
        }
    }

    /// Returns the symbol clicked by the user to jump directly into its chart.
    pub fn opened_symbol(&self, actions: &Actions) -> Option<String> {
        actions
            .filter_widget_actions_cast::<MarketMapAction>(self.widget_uid())
            .find_map(|action| match action {
                MarketMapAction::OpenSymbol(sym) => Some(sym),
                MarketMapAction::None => None,
            })
    }
}
