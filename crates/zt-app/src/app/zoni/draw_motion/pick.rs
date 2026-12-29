//! Drawing rail tool-picking phase of `DrawMotion`.

use super::*;

impl DrawMotion {
    /// Animates Zoni's cursor picking the current chunk's drawing tool from the rail.
    pub(super) fn tick_pick_tool(
        &mut self,
        app: &mut App,
        cx: &mut Cx,
        now: f64,
        mut cursors: Vec<CursorLook>,
    ) -> (Vec<CursorLook>, Option<DrawOutcome>) {
        let MotionPhase::PickTool {
            wave_idx,
            sub_idx,
            chunk_offset,
            tool,
            step,
            began,
            from,
        } = &mut self.phase
        else {
            return (cursors, None);
        };
        let (w_idx, s_idx, offset, tool) = (*wave_idx, *sub_idx, *chunk_offset, *tool);
        let rail = app.ui.drawing_rail(cx, ids!(drawing_rail));
        match *step {
            ToolPickStep::FlyToButton(rect) => {
                let target = rect.pos + rect.size * 0.5;
                let t = ((now - *began) / FLY_DURATION_SECS).clamp(0.0, 1.0);
                self.lead_pos = lerp_pt(*from, target, ease_in_out_cubic(t));
                cursors.push(CursorLook {
                    at: self.lead_pos,
                    label: cursor_name(0),
                    shown: 1.0,
                    ..CursorLook::default()
                });
                if t >= 1.0 {
                    let spot = rail.tool_spot(tool).unwrap_or(ToolSpot::Direct(rect));
                    *step = ToolPickStep::TapButton(rect, spot);
                    *began = now;
                }
            }
            ToolPickStep::TapButton(rect, spot) => {
                let target = rect.pos + rect.size * 0.5;
                let t = ((now - *began) / TAP_DURATION_SECS).clamp(0.0, 1.0);
                self.lead_pos = target;
                cursors.push(CursorLook {
                    at: target,
                    label: cursor_name(0),
                    press: t,
                    shown: 1.0,
                    ..CursorLook::default()
                });
                if t >= 1.0 {
                    match spot {
                        ToolSpot::Direct(_) => {
                            rail.pick_tool(cx, tool);
                            self.active_tool = Some(tool);
                            self.last_progress_at = now;
                            self.start_draw_chunk(app, cx, w_idx, s_idx, offset, now);
                        }
                        ToolSpot::InGroup { group, button } => {
                            rail.open_group(cx, group, button);
                            *from = target;
                            *step = ToolPickStep::FlyToMenuItem(tool);
                            *began = now;
                        }
                        ToolSpot::InAll { button } => {
                            rail.open_all(cx, button);
                            *from = target;
                            *step = ToolPickStep::FlyToMenuItem(tool);
                            *began = now;
                        }
                    }
                }
            }
            ToolPickStep::FlyToMenuItem(tool) => {
                let menu_rect = rail.popup_item_spot(cx, tool);
                if let Some(r) = menu_rect {
                    let target = r.pos + r.size * 0.5;
                    let t = ((now - *began) / FLY_DURATION_SECS).clamp(0.0, 1.0);
                    self.lead_pos = lerp_pt(*from, target, ease_in_out_cubic(t));
                    cursors.push(CursorLook {
                        at: self.lead_pos,
                        label: cursor_name(0),
                        shown: 1.0,
                        ..CursorLook::default()
                    });
                    if t >= 1.0 {
                        *step = ToolPickStep::TapMenuItem(tool, r);
                        *began = now;
                    }
                } else if now - *began > 0.25 {
                    // Menu item rect unavailable (e.g. scrolled out): pick tool directly.
                    rail.pick_tool(cx, tool);
                    self.active_tool = Some(tool);
                    self.last_progress_at = now;
                    self.start_draw_chunk(app, cx, w_idx, s_idx, offset, now);
                } else {
                    cursors.push(CursorLook {
                        at: self.lead_pos,
                        label: cursor_name(0),
                        shown: 1.0,
                        ..CursorLook::default()
                    });
                }
            }
            ToolPickStep::TapMenuItem(tool, rect) => {
                let target = rect.pos + rect.size * 0.5;
                let t = ((now - *began) / TAP_DURATION_SECS).clamp(0.0, 1.0);
                self.lead_pos = target;
                cursors.push(CursorLook {
                    at: target,
                    label: cursor_name(0),
                    press: t,
                    shown: 1.0,
                    ..CursorLook::default()
                });
                if t >= 1.0 {
                    rail.pick_tool(cx, tool);
                    self.active_tool = Some(tool);
                    self.last_progress_at = now;
                    self.start_draw_chunk(app, cx, w_idx, s_idx, offset, now);
                }
            }
        }
        (cursors, None)
    }
}
