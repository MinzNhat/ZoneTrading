//! Draggable floating study table rendering (Volume Watch, Pine `table`, ICT MTF).

use super::*;

impl CandleChart {
    /// A sleek draggable floating study table (Volume Watch, Pine `table`, ICT MTF).
    pub(super) fn paint_table(&mut self, cx: &mut Cx2d, idx: usize, table: &Table) {
        let palette = self.palette;
        let locale = self.locale;
        let word = |text: &str| -> String {
            locale
                .study(text)
                .map_or_else(|| text.to_string(), str::to_string)
        };
        let title = table
            .title
            .iter()
            .map(|one| word(one))
            .collect::<Vec<_>>()
            .join(" · ");
        let is_watch = title.to_lowercase().contains("volume watch")
            || table.title.iter().any(|s| {
                let lower = s.to_lowercase();
                lower.contains("watch")
            });

        if is_watch && self.replay.is_none() {
            self.check_watch_notices(table, &word);
        }

        let size = 10.0;
        let header_h = 26.0;
        let head_h = 20.0;
        let row_h = 22.0;
        let pad = 10.0;
        let head: Vec<(String, i32)> = table.head.iter().map(|one| (word(one), 0)).collect();
        let mut all: Vec<Vec<(String, i32)>> = vec![head];
        for one in &table.rows {
            all.push(one.iter().map(|(text, way)| (word(text), *way)).collect());
        }
        let columns = all.iter().map(Vec::len).max().unwrap_or(0);
        let mut widths = vec![0.0f64; columns];
        for line in &all {
            if line.len() < columns && line.len() == 2 {
                continue;
            }
            for (at, (text, _)) in line.iter().enumerate() {
                let wide = self.paint.measure(cx, text, size, Weight::Medium).x + pad * 2.0;
                widths[at] = widths[at].max(wide);
            }
        }
        let extra_header = if is_watch { 28.0 } else { 8.0 };
        let title_wide =
            self.paint.measure(cx, &title, 10.5, Weight::Semibold).x + pad * 2.0 + extra_header;
        let layout = table.grid.as_ref().map(|grid| self.grid_layout(cx, grid));
        let natural_w = match &layout {
            Some(layout) => layout.width().max(title_wide).max(90.0) + 2.0,
            None => widths.iter().sum::<f64>().max(title_wide).max(150.0),
        };
        let has_head = !table.head.is_empty();
        let body_rows = table.rows.len();
        let natural_h = match &layout {
            Some(layout) => header_h + layout.height() + 2.0,
            None => header_h + if has_head { head_h } else { 0.0 } + row_h * body_rows as f64 + 4.0,
        };
        let (wide, tall) = if let Some(&custom) = self.studies.table_sizes.get(&idx) {
            (custom.x.max(150.0), custom.y.max(80.0))
        } else {
            (natural_w, natural_h)
        };
        let col_scale = if natural_w > 0.0 {
            wide / natural_w
        } else {
            1.0
        };
        let avail_body_h = (tall - header_h - if has_head { head_h } else { 0.0 } - 4.0).max(16.0);
        let eff_row_h = if body_rows > 0 {
            (avail_body_h / body_rows as f64).clamp(14.0, 36.0)
        } else {
            row_h
        };
        // Folded: only the header shows.
        let folded = self.studies.table_folded.contains(&idx);
        let tall = if folded { header_h } else { tall };
        let font_scale = (eff_row_h / row_h).clamp(0.82, 1.15);
        let row_font = (size * font_scale).clamp(8.5, 12.0);

        let plot = self.table_area(idx);
        let (x, y) = if let Some(&offset) = self.studies.table_positions.get(&idx) {
            let max_x = (plot.size.x - wide - 4.0).max(4.0);
            let max_y = (plot.size.y - tall - 4.0).max(4.0);
            (
                plot.pos.x + offset.x.clamp(4.0, max_x),
                plot.pos.y + offset.y.clamp(4.0, max_y),
            )
        } else {
            let corner = table.corner.to_lowercase();
            let cx_pos = if corner.contains("left") {
                plot.pos.x + 10.0
            } else {
                plot.pos.x + plot.size.x - wide - 10.0
            };
            // Under the name of an indicator pane, or the corners of the candles.
            let below = if plot == self.plot { 46.0 } else { 24.0 };
            let cy_pos = if corner.contains("top") {
                plot.pos.y + below
            } else {
                plot.pos.y + plot.size.y - tall - 10.0
            };
            (cx_pos, cy_pos)
        };

        let ctx = TablePaintCtx {
            idx,
            is_watch,
            folded,
            has_head,
            wide,
            tall,
            x,
            y,
            header_h,
            head_h,
            eff_row_h,
            row_font,
            col_scale,
            pad,
        };

        let card = rect(x, y, wide, tall);
        let mut solid_bg = palette.surface;
        solid_bg[3] = 1.0;
        self.paint.outlined(cx, card, solid_bg, 6.0, palette.border);

        let (header_rect, bell_rect) = self.paint_table_header(cx, &ctx, &title);
        if folded {
            self.studies.table_hits.push((
                idx,
                header_rect,
                bell_rect,
                rect(0.0, 0.0, 0.0, 0.0),
                card,
            ));
            return;
        }
        self.paint.face(
            cx,
            rect(x + 1.0, y + header_h, wide - 2.0, 1.0),
            palette.border,
            0.0,
        );

        // A Pine table: the script's own cells.
        if let (Some(grid), Some(layout)) = (&table.grid, &layout) {
            let body = rect(
                x + 1.0,
                y + header_h + 1.0,
                wide - 2.0,
                tall - header_h - 2.0,
            );
            self.paint_pine_cells(cx, grid, layout, body);
        }
        self.paint_table_rows(cx, &ctx, table, &all, &widths);
        let resize_rect = self.paint_table_resize_handle(cx, &ctx);
        self.studies
            .table_hits
            .push((idx, header_rect, bell_rect, resize_rect, card));
    }

    /// Seeds and emits notifications for newly arrived Volume Watch rows outside replay.
    fn check_watch_notices(&mut self, table: &Table, word: &dyn Fn(&str) -> String) {
        let seeding = self.studies.watch_seen.is_empty();
        for (row_i, row) in table.rows.iter().enumerate() {
            let tf = row.first().map(|(s, _)| s.clone()).unwrap_or_default();
            if tf.is_empty() {
                continue;
            }
            let sig = row
                .iter()
                .map(|(s, w)| format!("{s}:{w}"))
                .collect::<Vec<_>>()
                .join("|");
            let fresh = table.fresh.get(row_i).copied().unwrap_or(false);
            let prev = self.studies.watch_seen.insert(tf.clone(), sig.clone());
            if !seeding && self.studies.watch_notify && fresh && prev.as_deref() != Some(&sig) {
                let detail = row
                    .iter()
                    .skip(1)
                    .map(|(s, _)| word(s))
                    .collect::<Vec<_>>()
                    .join(" · ");
                let title = format!("{} · {}", self.name, word(&tf));
                self.studies.pending_notices.push((title, detail));
            }
        }
    }

    /// Paints the floating study table header, optional watch bell, and fold chevron.
    fn paint_table_header(
        &mut self,
        cx: &mut Cx2d,
        ctx: &TablePaintCtx,
        title: &str,
    ) -> (Rect, Option<Rect>) {
        let palette = self.palette;
        // Clean header bar (no grip icon): hover anywhere on header to drag, double-click to reset.
        let header_rect = rect(ctx.x, ctx.y, ctx.wide, ctx.header_h);
        let header_title = if title.is_empty() {
            if self.locale == crate::i18n::Locale::Vi {
                "Bảng"
            } else {
                "Table"
            }
            .to_string()
        } else {
            title.to_string()
        };
        // The fold button sits at the right end of the header, the bell before it; the title
        // stops before both.
        let fold_rect = rect(ctx.x + ctx.wide - 24.0, ctx.y + 3.0, 20.0, 20.0);
        let buttons = 26.0 + if ctx.is_watch { 24.0 } else { 0.0 };
        let title_w = (ctx.wide - ctx.pad - buttons).max(20.0);
        self.paint.text(
            cx,
            &header_title,
            rect(ctx.x + ctx.pad, ctx.y + 1.0, title_w, ctx.header_h - 1.0),
            0.0,
            (10.5, Weight::Semibold, palette.foreground),
        );
        let bell_rect = if ctx.is_watch {
            let br = rect(ctx.x + ctx.wide - 48.0, ctx.y + 3.0, 20.0, 20.0);
            let on = self.studies.watch_notify;
            if on {
                self.paint.face(cx, br, palette.accent_tint, 4.0);
            }
            self.paint.icon(
                cx,
                Icon::Bell,
                rect(br.pos.x + 3.5, br.pos.y + 3.5, 13.0, 13.0),
                1.7,
                if on { palette.accent } else { palette.muted },
            );
            Some(br)
        } else {
            None
        };
        let fold_lit = self.crosshair.is_some_and(|one| fold_rect.contains(one));
        if fold_lit {
            self.paint.face(cx, fold_rect, palette.secondary_hover, 4.0);
        }
        self.paint.icon(
            cx,
            if ctx.folded {
                Icon::ChevronDown
            } else {
                Icon::ChevronUp
            },
            rect(fold_rect.pos.x + 3.5, fold_rect.pos.y + 3.5, 13.0, 13.0),
            1.7,
            if fold_lit {
                palette.foreground
            } else {
                palette.muted
            },
        );
        self.studies.table_folds.push((ctx.idx, fold_rect));
        (header_rect, bell_rect)
    }

    /// Paints the tabular header and body rows of a study table.
    fn paint_table_rows(
        &mut self,
        cx: &mut Cx2d,
        ctx: &TablePaintCtx,
        table: &Table,
        all: &[Vec<(String, i32)>],
        widths: &[f64],
    ) {
        let palette = self.palette;
        let mut top = ctx.y + ctx.header_h + 1.0;
        for (at, line) in all.iter().enumerate() {
            if at == 0 && !ctx.has_head {
                continue;
            }
            let h = if at == 0 { ctx.head_h } else { ctx.eff_row_h };
            if top + h > ctx.y + ctx.tall - 1.0 {
                break;
            }
            let fresh = at > 0 && table.fresh.get(at - 1).copied().unwrap_or(false);
            if fresh {
                self.paint.face(
                    cx,
                    rect(ctx.x + 1.0, top, ctx.wide - 2.0, h),
                    alpha(palette.accent, 0.11),
                    0.0,
                );
            }
            if at == 0 {
                self.paint.face(
                    cx,
                    rect(ctx.x + 1.0, top + h - 1.0, ctx.wide - 2.0, 1.0),
                    alpha(palette.border, 0.7),
                    0.0,
                );
            } else if at > 1 {
                self.paint.face(
                    cx,
                    rect(ctx.x + 6.0, top, ctx.wide - 12.0, 1.0),
                    alpha(palette.border, 0.35),
                    0.0,
                );
            }
            let weight = if at == 0 {
                Weight::Medium
            } else if fresh {
                Weight::Semibold
            } else {
                Weight::Regular
            };
            let text_size = if at == 0 { 9.5 } else { ctx.row_font };
            let mut left = ctx.x;
            for (column, (text, way)) in line.iter().enumerate() {
                let ink = match (at, way) {
                    (0, _) => palette.muted,
                    (_, 1) => palette.up,
                    (_, -1) => palette.down,
                    _ => palette.foreground,
                };
                let cell_w = widths
                    .get(column)
                    .map(|w| w * ctx.col_scale)
                    .unwrap_or(ctx.wide - (left - ctx.x));
                let place = rect(left + ctx.pad, top, (cell_w - ctx.pad * 1.5).max(8.0), h);
                self.paint
                    .text(cx, text, place, 0.0, (text_size, weight, ink));
                left += cell_w;
            }
            top += h;
        }
    }

    /// Paints the subtle bottom-right resize corner handle and returns its hit rectangle.
    fn paint_table_resize_handle(&mut self, cx: &mut Cx2d, ctx: &TablePaintCtx) -> Rect {
        let palette = self.palette;
        // Subtle bottom-right resize corner handle.
        let resize_rect = rect(ctx.x + ctx.wide - 14.0, ctx.y + ctx.tall - 14.0, 14.0, 14.0);
        for step in [4.0, 7.5] {
            self.paint.face(
                cx,
                rect(
                    ctx.x + ctx.wide - step - 2.0,
                    ctx.y + ctx.tall - 4.0,
                    1.5,
                    1.5,
                ),
                alpha(palette.muted, 0.55),
                0.5,
            );
            self.paint.face(
                cx,
                rect(
                    ctx.x + ctx.wide - 4.0,
                    ctx.y + ctx.tall - step - 2.0,
                    1.5,
                    1.5,
                ),
                alpha(palette.muted, 0.55),
                0.5,
            );
        }
        resize_rect
    }
}

struct TablePaintCtx {
    idx: usize,
    is_watch: bool,
    folded: bool,
    has_head: bool,
    wide: f64,
    tall: f64,
    x: f64,
    y: f64,
    header_h: f64,
    head_h: f64,
    eff_row_h: f64,
    row_font: f64,
    col_scale: f64,
    pad: f64,
}
