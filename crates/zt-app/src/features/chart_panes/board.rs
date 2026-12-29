//! The board of 16 by 16 cells where a person draws how the charts lie: dragging makes a chart,
//! pressing one takes it away.
use makepad_widgets::*;
use zt_core::layout::arrangement::{Block, BOARD, MOST_CHARTS};
use zt_ui::{
    components::{rect, Painter, Weight},
    tokens::{alpha, Theme},
};

const CELL_GAP: f64 = 1.0;

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.ChartBoardBase = #(ChartBoard::register_widget(vm))
        mod.widgets.ChartBoard = set_type_default() do mod.widgets.ChartBoardBase{
            width: 256 height: 256
            draw_area +: { color: #0000 }
        }
    }
}
use dsl::script_mod as board_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    board_script_mod(vm);
}

/// A chart on the board and the place it had before, if it was there.
pub type Drawn = (Block, Option<usize>);

#[derive(Clone, Debug, Default)]
pub enum BoardAction {
    Changed,
    #[default]
    None,
}

#[derive(Script, ScriptHook, Widget)]
pub struct ChartBoard {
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
    draw_area: DrawColor,
    #[live]
    paint: Painter,

    #[rust]
    blocks: Vec<Drawn>,
    #[rust]
    pointed: Option<(usize, usize)>,
    /// The cell where the chart being drawn begins.
    #[rust]
    start: Option<(usize, usize)>,
}

impl ChartBoard {
    fn cell_at(&self, cx: &Cx, point: Vec2d) -> (usize, usize) {
        let area = self.draw_area.area().rect(cx);
        let at = point - area.pos;
        let cell = |at: f64, whole: f64| {
            let cell = at / whole.max(1.0) * BOARD as f64;
            cell.clamp(0.0, BOARD as f64 - 1.0) as usize
        };
        (cell(at.x, area.size.x), cell(at.y, area.size.y))
    }

    fn block_at(&self, (x, y): (usize, usize)) -> Option<usize> {
        self.blocks.iter().position(|(one, _)| one.holds(x, y))
    }

    fn has_room(&self, block: &Block) -> bool {
        let stay = self.blocks.iter().filter(|(one, _)| !one.meets(block));
        stay.count() < MOST_CHARTS
    }

    fn finish(&mut self, cx: &mut Cx, start: (usize, usize), end: (usize, usize)) {
        let taken = self.block_at(start).filter(|_| start == end);
        let block = Block::between(start, end);
        if let Some(index) = taken {
            self.blocks.remove(index);
        } else if self.has_room(&block) {
            self.blocks.retain(|(one, _)| !one.meets(&block));
            self.blocks.push((block, None));
        }
        cx.widget_action(self.uid, BoardAction::Changed);
        self.redraw(cx);
    }
}

impl Widget for ChartBoard {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, _scope: &mut Scope) {
        match event.hits(cx, self.draw_area.area()) {
            Hit::FingerHoverIn(hover) | Hit::FingerHoverOver(hover) => {
                cx.set_cursor(MouseCursor::Crosshair);
                let cell = Some(self.cell_at(cx, hover.abs));
                if self.pointed != cell {
                    self.pointed = cell;
                    self.redraw(cx);
                }
            }
            Hit::FingerHoverOut(_) => {
                self.pointed = None;
                self.redraw(cx);
            }
            Hit::FingerDown(press) if press.is_primary_hit() => {
                let cell = self.cell_at(cx, press.abs);
                (self.start, self.pointed) = (Some(cell), Some(cell));
                cx.claim_finger_drag(press.digit_id);
                self.redraw(cx);
            }
            Hit::FingerMove(press) if self.start.is_some() => {
                let cell = Some(self.cell_at(cx, press.abs));
                if self.pointed != cell {
                    self.pointed = cell;
                    self.redraw(cx);
                }
            }
            Hit::FingerUp(press) => {
                let start = self.start.take().filter(|_| !press.cancelled);
                if let Some(start) = start {
                    let end = self.cell_at(cx, press.abs);
                    self.finish(cx, start, end);
                }
                self.pointed = None;
                self.redraw(cx);
            }
            _ => {}
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, _scope: &mut Scope, walk: Walk) -> DrawStep {
        let look = Theme::current(cx).palette();
        cx.begin_turtle(walk, Layout::default());
        let area = cx.turtle().rect();
        self.draw_area.draw_abs(cx, area);
        let one = area.size / BOARD as f64;
        let place = |block: &Block| {
            rect(
                area.pos.x + block.x as f64 * one.x + CELL_GAP * 0.5,
                area.pos.y + block.y as f64 * one.y + CELL_GAP * 0.5,
                block.wide as f64 * one.x - CELL_GAP,
                block.tall as f64 * one.y - CELL_GAP,
            )
        };
        for x in 0..BOARD {
            for y in 0..BOARD {
                let cell = place(&Block::between((x, y), (x, y)));
                let pointed = self.start.is_none() && self.pointed == Some((x, y));
                let strength = if pointed { 0.22 } else { 0.06 };
                self.paint
                    .face(cx, cell, alpha(look.foreground, strength), 2.0);
            }
        }
        self.paint.layer(cx);
        let drawing = self.start.zip(self.pointed);
        let drawing = drawing.map(|(start, end)| Block::between(start, end));
        for (index, (block, _)) in self.blocks.iter().enumerate() {
            let goes = drawing.is_some_and(|drawing| drawing.meets(block));
            let at = place(block);
            let (fill, line) = if goes {
                (look.surface, look.border)
            } else {
                (look.secondary, look.accent)
            };
            self.paint.outlined(cx, at, fill, 2.0, line);
            let size = (at.size.x.min(at.size.y) - 3.0).min(12.0);
            let ink = (size, Weight::Semibold, look.foreground);
            self.paint.text(cx, &(index + 1).to_string(), at, 0.5, ink);
        }
        if let Some(block) = drawing {
            self.paint.layer(cx);
            let line = if self.has_room(&block) {
                look.accent
            } else {
                look.down
            };
            self.paint
                .outlined(cx, place(&block), alpha(line, 0.3), 2.0, line);
        }
        cx.end_turtle();
        DrawStep::done()
    }
}

impl ChartBoardRef {
    pub fn set_blocks(&self, cx: &mut Cx, blocks: Vec<Drawn>) {
        if let Some(mut board) = self.borrow_mut() {
            board.blocks = blocks;
            board.start = None;
            board.redraw(cx);
        }
    }

    /// The middle of a cell on the window, once the board is drawn.
    pub fn cell_spot(&self, cx: &Cx, (x, y): (usize, usize)) -> Option<DVec2> {
        let board = self.borrow()?;
        let area = board.draw_area.area().rect(cx);
        if area.size.x < 1.0 {
            return None;
        }
        let one = area.size / BOARD as f64;
        Some(area.pos + dvec2((x as f64 + 0.5) * one.x, (y as f64 + 0.5) * one.y))
    }

    /// Presses on a cell, as a finger starting to draw a chart would.
    pub fn press(&self, cx: &mut Cx, cell: (usize, usize)) {
        if let Some(mut board) = self.borrow_mut() {
            (board.start, board.pointed) = (Some(cell), Some(cell));
            board.redraw(cx);
        }
    }

    /// Moves a press that is drawing to the cell under `at`.
    pub fn drag_to(&self, cx: &mut Cx, at: DVec2) {
        if let Some(mut board) = self.borrow_mut() {
            if board.start.is_some() {
                let cell = Some(board.cell_at(cx, at));
                if board.pointed != cell {
                    board.pointed = cell;
                    board.redraw(cx);
                }
            }
        }
    }

    /// Lets go on a cell: the chart from the pressed cell to it is drawn.
    pub fn release(&self, cx: &mut Cx, cell: (usize, usize)) {
        if let Some(mut board) = self.borrow_mut() {
            if let Some(start) = board.start.take() {
                board.finish(cx, start, cell);
            }
            board.pointed = None;
        }
    }

    pub fn blocks(&self) -> Vec<Drawn> {
        self.borrow()
            .map(|board| board.blocks.clone())
            .unwrap_or_default()
    }

    pub fn changed(&self, actions: &Actions) -> bool {
        let action = actions.find_widget_action(self.widget_uid());
        action.is_some_and(|action| matches!(action.cast(), BoardAction::Changed))
    }
}
