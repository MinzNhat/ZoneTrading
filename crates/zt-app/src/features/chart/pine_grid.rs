//! The body of a Pine `table` panel: the script's cells with their own colours, sizes,
//! alignment and merges, and the tooltip of the cell under the pointer.
use super::CandleChart;
use makepad_widgets::*;
use zt_studies::market::Grid;
use zt_ui::components::{rect, Weight};

/// Space each side of a cell's words, and a line of words.
const PAD: f64 = 7.0;
const LINE: f64 = 1.45;

/// Columns' widths and rows' heights as the cells ask for them.
pub(super) struct Layout {
    pub widths: Vec<f64>,
    pub heights: Vec<f64>,
}

impl Layout {
    pub fn width(&self) -> f64 {
        self.widths.iter().sum()
    }

    pub fn height(&self) -> f64 {
        self.heights.iter().sum()
    }
}

/// For each cell: the merge it starts (last column, last row), or `None` when another
/// merge covers it.
fn starts(grid: &Grid) -> Vec<Option<(usize, usize)>> {
    let mut found: Vec<Option<(usize, usize)>> = (0..grid.rows * grid.columns)
        .map(|at| Some((at % grid.columns.max(1), at / grid.columns.max(1))))
        .collect();
    for &(sc, sr, ec, er) in &grid.spans {
        for r in sr..=er.min(grid.rows.saturating_sub(1)) {
            for c in sc..=ec.min(grid.columns.saturating_sub(1)) {
                if let Some(slot) = found.get_mut(r * grid.columns + c) {
                    *slot = ((r, c) == (sr, sc)).then_some((ec, er));
                }
            }
        }
    }
    found
}

impl CandleChart {
    pub(super) fn grid_layout(&mut self, cx: &mut Cx2d, grid: &Grid) -> Layout {
        let mut widths = vec![0.0f64; grid.columns];
        let mut heights = vec![0.0f64; grid.rows];
        let ends = starts(grid);
        let mut wide_cells = Vec::new();
        for r in 0..grid.rows {
            for c in 0..grid.columns {
                let Some(cell) = grid.cells.get(r * grid.columns + c) else {
                    continue;
                };
                let Some((ec, er)) = ends[r * grid.columns + c] else {
                    continue;
                };
                let lines: Vec<&str> = cell.text.split('\n').collect();
                let wide = lines
                    .iter()
                    .map(|line| self.paint.measure(cx, line, cell.size, Weight::Regular).x)
                    .fold(0.0, f64::max)
                    + PAD * 2.0;
                let tall = cell.size * LINE * lines.len() as f64 + 6.0;
                if ec == c {
                    widths[c] = widths[c].max(wide);
                } else {
                    wide_cells.push((c, ec, wide));
                }
                if er == r {
                    heights[r] = heights[r].max(tall);
                }
            }
        }
        // A merge wider than its columns widens the last of them.
        for (from, to, wide) in wide_cells {
            let have: f64 = widths[from..=to].iter().sum();
            if have < wide {
                widths[to] += wide - have;
            }
        }
        for one in &mut widths {
            *one = one.max(14.0);
        }
        for one in &mut heights {
            *one = one.max(18.0);
        }
        Layout { widths, heights }
    }

    /// Paints the cells into `at`, stretched from their own sizes when the panel was resized.
    pub(super) fn paint_pine_cells(
        &mut self,
        cx: &mut Cx2d,
        grid: &Grid,
        layout: &Layout,
        at: Rect,
    ) {
        let palette = self.palette;
        let sx = at.size.x / layout.width().max(1.0);
        let sy = at.size.y / layout.height().max(1.0);
        let font = sx.min(sy).clamp(0.8, 1.3);
        if let Some(back) = grid.back {
            self.paint.face(cx, at, back, 0.0);
        }
        let mut lefts = Vec::with_capacity(grid.columns + 1);
        let mut x = at.pos.x;
        for one in &layout.widths {
            lefts.push(x);
            x += one * sx;
        }
        lefts.push(x);
        let mut tops = Vec::with_capacity(grid.rows + 1);
        let mut y = at.pos.y;
        for one in &layout.heights {
            tops.push(y);
            y += one * sy;
        }
        tops.push(y);
        let ends = starts(grid);
        for r in 0..grid.rows {
            for c in 0..grid.columns {
                let Some(cell) = grid.cells.get(r * grid.columns + c) else {
                    continue;
                };
                let Some((ec, er)) = ends[r * grid.columns + c] else {
                    continue;
                };
                let place = rect(
                    lefts[c],
                    tops[r],
                    lefts[ec + 1] - lefts[c],
                    tops[er + 1] - tops[r],
                );
                if place.pos.y >= at.pos.y + at.size.y {
                    continue;
                }
                if let Some(back) = cell.back {
                    self.paint.face(cx, place, back, 0.0);
                }
                if let Some(border) = grid.border {
                    self.paint.face(
                        cx,
                        rect(
                            place.pos.x,
                            place.pos.y + place.size.y - 0.5,
                            place.size.x,
                            0.5,
                        ),
                        border,
                        0.0,
                    );
                    self.paint.face(
                        cx,
                        rect(
                            place.pos.x + place.size.x - 0.5,
                            place.pos.y,
                            0.5,
                            place.size.y,
                        ),
                        border,
                        0.0,
                    );
                }
                let ink = cell.ink.unwrap_or(palette.foreground);
                let size = (cell.size * font).clamp(6.0, 22.0);
                let lines: Vec<&str> = cell.text.split('\n').collect();
                let line_h = size * LINE;
                let mut top = place.pos.y + (place.size.y - line_h * lines.len() as f64) * 0.5;
                for line in lines {
                    let words = rect(
                        place.pos.x + PAD,
                        top,
                        (place.size.x - PAD * 2.0).max(4.0),
                        line_h,
                    );
                    self.paint
                        .text(cx, line, words, cell.align, (size, Weight::Regular, ink));
                    top += line_h;
                }
                if !cell.tooltip.is_empty() {
                    self.studies.grid_tips.push((place, cell.tooltip.clone()));
                }
            }
        }
        if let Some(frame) = grid.frame {
            self.paint
                .outlined(cx, at, [0.0, 0.0, 0.0, 0.0], 0.0, frame);
        }
    }

    /// An arrow key over a floating table moves it by `step` pixels.
    pub(super) fn nudge_table(&mut self, cx: &mut Cx, key: KeyCode, step: f64) -> bool {
        let by = match key {
            KeyCode::ArrowLeft => dvec2(-step, 0.0),
            KeyCode::ArrowRight => dvec2(step, 0.0),
            KeyCode::ArrowUp => dvec2(0.0, -step),
            KeyCode::ArrowDown => dvec2(0.0, step),
            _ => return false,
        };
        let Some(at) = self.crosshair else {
            return false;
        };
        let Some(&(idx, _, _, _, card)) = self
            .studies
            .table_hits
            .iter()
            .rev()
            .find(|one| one.4.contains(at))
        else {
            return false;
        };
        let area = self
            .studies
            .table_areas
            .get(&idx)
            .copied()
            .unwrap_or(self.plot);
        let now = card.pos - area.pos;
        self.studies.table_positions.insert(idx, now + by);
        self.redraw(cx);
        true
    }

    /// The tooltip of the table cell under the pointer, above everything.
    pub(super) fn paint_pine_tip(&mut self, cx: &mut Cx2d) {
        let Some(at) = self.crosshair else {
            return;
        };
        let Some((_, tip)) = self
            .studies
            .grid_tips
            .iter()
            .rev()
            .find(|(place, _)| place.contains(at))
            .cloned()
        else {
            return;
        };
        let palette = self.palette;
        let lines: Vec<&str> = tip.split('\n').collect();
        let wide = lines
            .iter()
            .map(|line| self.paint.measure(cx, line, 10.5, Weight::Regular).x)
            .fold(0.0, f64::max)
            + 16.0;
        let tall = lines.len() as f64 * 15.0 + 10.0;
        let bounds = self.plot;
        let x = (at.x + 12.0).min(bounds.pos.x + bounds.size.x - wide - 4.0);
        let y = (at.y + 16.0).min(bounds.pos.y + bounds.size.y - tall - 4.0);
        let card = rect(x, y, wide, tall);
        self.paint
            .outlined(cx, card, palette.surface, 4.0, palette.border);
        let mut top = y + 5.0;
        for line in lines {
            self.paint.text(
                cx,
                line,
                rect(x + 8.0, top, wide - 16.0, 15.0),
                0.0,
                (10.5, Weight::Regular, palette.foreground),
            );
            top += 15.0;
        }
    }
}
