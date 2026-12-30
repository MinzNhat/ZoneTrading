//! Pointer return and batch completion phase of `DrawMotion`.

use super::*;

impl DrawMotion {
    /// Returns Zoni's cursor to the pointer tool and concludes the draw batch.
    pub(super) fn tick_return_pointer(
        &mut self,
        app: &mut App,
        cx: &mut Cx,
        now: f64,
        mut cursors: Vec<CursorLook>,
        place: usize,
    ) -> (Vec<CursorLook>, Option<DrawOutcome>) {
        let MotionPhase::ReturnPointer {
            target,
            began,
            from,
            tapped,
        } = &mut self.phase
        else {
            return (cursors, None);
        };
        let rail = app.ui.drawing_rail(cx, ids!(drawing_rail));
        if let Some(rect) = *target {
            let pt = rect.pos + rect.size * 0.5;
            if !*tapped {
                let t = ((now - *began) / FLY_DURATION_SECS).clamp(0.0, 1.0);
                self.lead_pos = lerp_pt(*from, pt, ease_in_out_cubic(t));
                cursors.push(CursorLook {
                    at: self.lead_pos,
                    label: cursor_name(0),
                    shown: 1.0,
                    ..CursorLook::default()
                });
                if t >= 1.0 {
                    *tapped = true;
                    *began = now;
                }
                return (cursors, None);
            }
            let t = ((now - *began) / TAP_DURATION_SECS).clamp(0.0, 1.0);
            cursors.push(CursorLook {
                at: pt,
                label: cursor_name(0),
                press: t,
                shown: 1.0,
                ..CursorLook::default()
            });
            if t < 1.0 {
                return (cursors, None);
            }
        }
        rail.close(cx);
        rail.pick_pointer(cx);
        if let Some(was_hidden) = self.restored_rail_hidden.take() {
            rail.set_hidden(cx, was_hidden);
        }
        app.with_pane(cx, place, |cx, pane| {
            pane.drawing_bar_close_popovers(cx);
            pane.close_inline_words_silent(cx);
            pane.set_zoni_previews(cx, Vec::new());
            pane.with_chart(cx, |cx, chart| {
                chart.edit_board(cx, |board, _, _| {
                    board.set_tool(None);
                    board.escape();
                });
            });
            pane.refresh_drawing_bar(cx);
        });
        app.chart.hand.tool = None;
        app.refresh_tools(cx);
        self.phase = MotionPhase::Finished;
        (cursors, Some(self.take_outcome(None)))
    }
}
