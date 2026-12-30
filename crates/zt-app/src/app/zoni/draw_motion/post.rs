//! Sequential post-draw UI tasks (labels, extend, colour) of `DrawMotion`.

use super::*;

/// Shared state passed to per-task post-UI steppers without re-borrowing `DrawMotion::phase`.
pub(super) struct PostUiCtx<'a> {
    pub app: &'a mut App,
    pub cx: &'a mut Cx,
    pub now: f64,
    pub place: usize,
    pub lead_pos: &'a mut DVec2,
    pub cursor_from: &'a mut DVec2,
    pub cursors: &'a mut Vec<CursorLook>,
}

impl DrawMotion {
    /// Runs sequential post-draw UI tasks (typing labels, extend-bars, and colour picker).
    pub(super) fn tick_post_ui(
        &mut self,
        app: &mut App,
        cx: &mut Cx,
        now: f64,
        mut cursors: Vec<CursorLook>,
        place: usize,
    ) -> (Vec<CursorLook>, Option<DrawOutcome>) {
        let MotionPhase::PostUi {
            wave_idx,
            sub_idx,
            chunk_offset,
            queue,
            cursor_from,
        } = &mut self.phase
        else {
            return (cursors, None);
        };
        let (w_idx, s_idx, offset) = (*wave_idx, *sub_idx, *chunk_offset);
        let mut pop_front = false;
        if let Some(task) = queue.first_mut() {
            let mut ctx = PostUiCtx {
                app,
                cx,
                now,
                place,
                lead_pos: &mut self.lead_pos,
                cursor_from,
                cursors: &mut cursors,
            };
            pop_front = match task {
                PostTask::TypeLabel { .. } => Self::step_type_label(task, &mut ctx),
                PostTask::ConfigureExtend { .. } => Self::step_configure_extend(task, &mut ctx),
                PostTask::ConfigureColour { .. } => Self::step_configure_colour(task, &mut ctx),
                PostTask::ConfigureQuickMenu { .. } => {
                    Self::step_configure_quick_menu(task, &mut ctx)
                }
                PostTask::ConfigureTextColour { .. } => {
                    Self::step_configure_text_colour(task, &mut ctx)
                }
                PostTask::ConfigureSettingsDialog { .. } => {
                    Self::step_configure_settings_dialog(task, &mut ctx)
                }
            };
        }
        if pop_front {
            queue.remove(0);
            *cursor_from = self.lead_pos;
            self.last_progress_at = now;
        }
        if queue.is_empty() {
            if self.wave_subs.is_empty() {
                app.with_pane(cx, place, |cx, pane| {
                    pane.with_chart(cx, |cx, chart| {
                        chart.edit_board(cx, |board, _, _| {
                            board.escape();
                        });
                    });
                    pane.refresh_drawing_bar(cx);
                });
                self.phase = MotionPhase::Finished;
                return (cursors, Some(self.take_outcome(None)));
            }
            self.advance_after_chunk(app, cx, w_idx, s_idx, offset, now);
        }
        (cursors, None)
    }

    /// Drives the inline character-by-character label typing task and returns `true` when finished.
    fn step_type_label(task: &mut PostTask, ctx: &mut PostUiCtx<'_>) -> bool {
        let PostTask::TypeLabel {
            drawing_id,
            text,
            chars_typed,
            last_char_at,
            opened,
        } = task
        else {
            return false;
        };
        let total_chars = text.chars().count();
        let pace = if total_chars > TYPE_FAST_THRESHOLD {
            TYPE_FAST_CHAR_SECS
        } else {
            TYPE_CHAR_SECS
        };
        if !*opened {
            *opened = true;
            *last_char_at = ctx.now;
            let id = drawing_id.clone();
            ctx.app.with_pane(ctx.cx, ctx.place, |cx, pane| {
                pane.with_chart(cx, |cx, chart| {
                    chart.edit_board(cx, |board, _, _| {
                        board.choose(&id);
                    });
                });
                pane.open_inline_words(cx, id, "");
            });
        }
        if ctx.now - *last_char_at >= pace {
            let step_chars = ((ctx.now - *last_char_at) / pace).floor() as usize;
            *chars_typed = (*chars_typed + step_chars.max(1)).min(total_chars);
            *last_char_at = ctx.now;
            let partial: String = text.chars().take(*chars_typed).collect();
            let id = drawing_id.clone();
            ctx.app.with_pane(ctx.cx, ctx.place, |cx, pane| {
                pane.update_inline_words(cx, &id, &partial);
            });
        }
        ctx.cursors.push(CursorLook {
            at: *ctx.lead_pos,
            label: cursor_name(0),
            shown: 1.0,
            ..CursorLook::default()
        });
        if *chars_typed >= total_chars {
            let id = drawing_id.clone();
            let final_text = text.clone();
            ctx.app.with_pane(ctx.cx, ctx.place, |cx, pane| {
                pane.with_chart(cx, |cx, chart| {
                    chart.edit_board(cx, |board, _, _| {
                        board.set_text(&id, &final_text);
                    });
                });
                pane.update_inline_words(cx, &id, &final_text);
                pane.close_inline_words_silent(cx);
                pane.refresh_drawing_bar(cx);
            });
            return true;
        }
        false
    }

    /// Drives the `DrawingBar` extend-bars button and digit typing task and returns `true` when finished.
    fn step_configure_extend(task: &mut PostTask, ctx: &mut PostUiCtx<'_>) -> bool {
        let PostTask::ConfigureExtend {
            drawing_id,
            enabled,
            bars,
            sub,
            began,
        } = task
        else {
            return false;
        };
        let id = drawing_id.clone();
        let enabled = *enabled;
        let bars = *bars;
        let bars_str = bars.to_string();
        // Ensure drawing is selected so DrawingBar is visible.
        let mut btn_rect = None;
        let mut input_rect = None;
        ctx.app.with_pane(ctx.cx, ctx.place, |cx, pane| {
            pane.with_chart(cx, |cx, chart| {
                if !chart.board().chosen().iter().any(|d| d.id() == id) {
                    chart.edit_board(cx, |board, _, _| {
                        board.choose(&id);
                    });
                }
            });
            pane.refresh_drawing_bar(cx);
            btn_rect = pane.drawing_bar_spot(cx, ids!(extend_btn));
            input_rect = pane.drawing_bar_spot(cx, ids!(extend_bars));
        });
        match *sub {
            ExtendSub::FlyToBtn => {
                let Some(r) = btn_rect else {
                    // DrawingBar not visible (e.g. tiny viewport): set it directly.
                    ctx.app.with_pane(ctx.cx, ctx.place, |cx, pane| {
                        pane.with_chart(cx, |cx, chart| {
                            chart.edit_board(cx, |board, _, _| {
                                if let Some(before) = board.get(&id).cloned() {
                                    let mut after = before.clone();
                                    after.set_current_bar_extension(enabled, bars);
                                    board.apply_mutations(vec![zt_core::drawings::Mutation {
                                        id: id.clone(),
                                        before: Some(before),
                                        after: Some(after),
                                    }]);
                                }
                            });
                        });
                    });
                    *sub = ExtendSub::Done;
                    ctx.cursors.push(CursorLook {
                        at: *ctx.lead_pos,
                        label: cursor_name(0),
                        shown: 1.0,
                        ..CursorLook::default()
                    });
                    return true;
                };
                let target = r.pos + r.size * 0.5;
                let t = ((ctx.now - *began) / FLY_DURATION_SECS).clamp(0.0, 1.0);
                *ctx.lead_pos = lerp_pt(*ctx.cursor_from, target, ease_in_out_cubic(t));
                ctx.cursors.push(CursorLook {
                    at: *ctx.lead_pos,
                    label: cursor_name(0),
                    shown: 1.0,
                    ..CursorLook::default()
                });
                if t >= 1.0 {
                    *sub = ExtendSub::TapBtn;
                    *began = ctx.now;
                }
            }
            ExtendSub::TapBtn => {
                let t = ((ctx.now - *began) / TAP_DURATION_SECS).clamp(0.0, 1.0);
                ctx.cursors.push(CursorLook {
                    at: *ctx.lead_pos,
                    label: cursor_name(0),
                    press: t,
                    shown: 1.0,
                    ..CursorLook::default()
                });
                if t >= 1.0 {
                    if !enabled {
                        ctx.app.with_pane(ctx.cx, ctx.place, |cx, pane| {
                            pane.with_chart(cx, |cx, chart| {
                                chart.edit_board(cx, |board, _, _| {
                                    board.set_current_bar_extension(false, bars);
                                });
                            });
                            pane.drawing_bar_set_extend(cx, false, bars);
                            pane.refresh_drawing_bar(cx);
                        });
                        *sub = ExtendSub::Done;
                        return true;
                    }
                    ctx.app.with_pane(ctx.cx, ctx.place, |cx, pane| {
                        pane.drawing_bar_set_extend(cx, true, bars);
                        pane.drawing_bar_set_extend_input(cx, "", false);
                    });
                    *ctx.cursor_from = *ctx.lead_pos;
                    *sub = ExtendSub::FlyToInput;
                    *began = ctx.now;
                }
            }
            ExtendSub::FlyToInput => {
                let target = input_rect
                    .map(|r| r.pos + r.size * 0.5)
                    .unwrap_or(*ctx.lead_pos + dvec2(26.0, 0.0));
                let t = ((ctx.now - *began) / 0.10).clamp(0.0, 1.0);
                *ctx.lead_pos = lerp_pt(*ctx.cursor_from, target, ease_in_out_cubic(t));
                ctx.cursors.push(CursorLook {
                    at: *ctx.lead_pos,
                    label: cursor_name(0),
                    shown: 1.0,
                    ..CursorLook::default()
                });
                if t >= 1.0 {
                    *sub = ExtendSub::TypeDigits { digits_done: 0 };
                    *began = ctx.now;
                }
            }
            ExtendSub::TypeDigits { digits_done } => {
                let total = bars_str.len();
                let next_done =
                    (((ctx.now - *began) / EXTEND_DIGIT_SECS).floor() as usize + 1).min(total);
                if next_done != digits_done {
                    let partial = &bars_str[..next_done];
                    ctx.app.with_pane(ctx.cx, ctx.place, |cx, pane| {
                        pane.drawing_bar_set_extend_input(cx, partial, false);
                    });
                    *sub = ExtendSub::TypeDigits {
                        digits_done: next_done,
                    };
                }
                ctx.cursors.push(CursorLook {
                    at: *ctx.lead_pos,
                    label: cursor_name(0),
                    shown: 1.0,
                    ..CursorLook::default()
                });
                if next_done >= total && ctx.now - *began >= EXTEND_DIGIT_SECS * total as f64 {
                    ctx.app.with_pane(ctx.cx, ctx.place, |cx, pane| {
                        pane.with_chart(cx, |cx, chart| {
                            chart.edit_board(cx, |board, _, _| {
                                board.set_current_bar_extension(true, bars);
                            });
                        });
                        pane.drawing_bar_set_extend(cx, true, bars);
                        pane.drawing_bar_set_extend_input(cx, &bars_str, false);
                    });
                    *sub = ExtendSub::Done;
                    return true;
                }
            }
            ExtendSub::Done => {
                return true;
            }
        }
        false
    }

    /// Drives the `DrawingBar` colour picker interaction task and returns `true` when finished.
    fn step_configure_colour(task: &mut PostTask, ctx: &mut PostUiCtx<'_>) -> bool {
        let PostTask::ConfigureColour {
            drawing_id,
            colour,
            look,
            sub,
            began,
        } = task
        else {
            return false;
        };
        let id = drawing_id.clone();
        let hex = colour.clone();
        let mut btn_rect = None;
        let mut swatch_rect = None;
        ctx.app.with_pane(ctx.cx, ctx.place, |cx, pane| {
            pane.with_chart(cx, |cx, chart| {
                if !chart.board().chosen().iter().any(|d| d.id() == id) {
                    chart.edit_board(cx, |board, _, _| {
                        board.choose(&id);
                    });
                }
            });
            pane.refresh_drawing_bar(cx);
            btn_rect = pane.drawing_bar_spot(cx, ids!(colour_button));
            swatch_rect = pane.drawing_bar_colour_picker_spot(cx);
        });
        match *sub {
            ColourSub::FlyToBtn => {
                let Some(r) = btn_rect else {
                    // Bar hidden / no colour button (e.g. Position): apply colour directly.
                    ctx.app.with_pane(ctx.cx, ctx.place, |cx, pane| {
                        pane.with_chart(cx, |cx, chart| {
                            chart.edit_board(cx, |board, _, _| recolour(board, &id, look));
                        });
                    });
                    *sub = ColourSub::Done;
                    ctx.cursors.push(CursorLook {
                        at: *ctx.lead_pos,
                        label: cursor_name(0),
                        shown: 1.0,
                        ..CursorLook::default()
                    });
                    return true;
                };
                let target = r.pos + r.size * 0.5;
                let t = ((ctx.now - *began) / FLY_DURATION_SECS).clamp(0.0, 1.0);
                *ctx.lead_pos = lerp_pt(*ctx.cursor_from, target, ease_in_out_cubic(t));
                ctx.cursors.push(CursorLook {
                    at: *ctx.lead_pos,
                    label: cursor_name(0),
                    shown: 1.0,
                    ..CursorLook::default()
                });
                if t >= 1.0 {
                    *sub = ColourSub::TapBtn;
                    *began = ctx.now;
                }
            }
            ColourSub::TapBtn => {
                let t = ((ctx.now - *began) / TAP_DURATION_SECS).clamp(0.0, 1.0);
                ctx.cursors.push(CursorLook {
                    at: *ctx.lead_pos,
                    label: cursor_name(0),
                    press: t,
                    shown: 1.0,
                    ..CursorLook::default()
                });
                if t >= 1.0 {
                    ctx.app.with_pane(ctx.cx, ctx.place, |cx, pane| {
                        pane.drawing_bar_open_colour(cx);
                    });
                    *ctx.cursor_from = *ctx.lead_pos;
                    *sub = ColourSub::FlyToSwatch;
                    *began = ctx.now;
                }
            }
            ColourSub::FlyToSwatch => {
                let target = swatch_rect
                    .map(|r| r.pos + r.size * 0.5)
                    .unwrap_or(*ctx.lead_pos + dvec2(0.0, 56.0));
                let t = ((ctx.now - *began) / FLY_DURATION_SECS).clamp(0.0, 1.0);
                *ctx.lead_pos = lerp_pt(*ctx.cursor_from, target, ease_in_out_cubic(t));
                ctx.cursors.push(CursorLook {
                    at: *ctx.lead_pos,
                    label: cursor_name(0),
                    shown: 1.0,
                    ..CursorLook::default()
                });
                if t >= 1.0 {
                    *sub = ColourSub::TapSwatch;
                    *began = ctx.now;
                }
            }
            ColourSub::TapSwatch => {
                let t = ((ctx.now - *began) / TAP_DURATION_SECS).clamp(0.0, 1.0);
                ctx.cursors.push(CursorLook {
                    at: *ctx.lead_pos,
                    label: cursor_name(0),
                    press: t,
                    shown: 1.0,
                    ..CursorLook::default()
                });
                if t >= 1.0 {
                    ctx.app.with_pane(ctx.cx, ctx.place, |cx, pane| {
                        pane.with_chart(cx, |cx, chart| {
                            chart.edit_board(cx, |board, _, _| recolour(board, &id, look));
                        });
                        pane.drawing_bar_apply_colour_and_close(cx, &hex);
                    });
                    *sub = ColourSub::Done;
                    return true;
                }
            }
            ColourSub::Done => {
                return true;
            }
        }
        false
    }
}
