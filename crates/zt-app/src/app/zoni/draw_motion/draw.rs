//! Parallel multi-cursor shape drawing phase of `DrawMotion`.

use super::*;

/// Shared state passed to per-stage stroke steppers without re-borrowing `DrawMotion::phase`.
struct StrokeStepCtx<'a> {
    app: &'a mut App,
    cx: &'a mut Cx,
    now: f64,
    place: usize,
    active_tool: Option<Tool>,
    lead_pos: &'a mut DVec2,
    cursors: &'a mut Vec<CursorLook>,
    secondary_previews: &'a mut Vec<Drawing>,
}

impl DrawMotion {
    /// Drives up to three parallel cursors drawing the current chunk's shapes on the chart.
    pub(super) fn tick_draw_chunk(
        &mut self,
        app: &mut App,
        cx: &mut Cx,
        now: f64,
        mut cursors: Vec<CursorLook>,
        place: usize,
    ) -> (Vec<CursorLook>, Option<DrawOutcome>) {
        let MotionPhase::DrawChunk {
            wave_idx,
            sub_idx,
            chunk_offset,
            strokes,
        } = &mut self.phase
        else {
            return (cursors, None);
        };
        let (w_idx, s_idx, offset) = (*wave_idx, *sub_idx, *chunk_offset);
        let mut secondary_previews: Vec<Drawing> = Vec::new();
        let mut all_done = true;

        {
            let mut ctx = StrokeStepCtx {
                app,
                cx,
                now,
                place,
                active_tool: self.active_tool,
                lead_pos: &mut self.lead_pos,
                cursors: &mut cursors,
                secondary_previews: &mut secondary_previews,
            };
            for stroke in strokes.iter_mut() {
                let prep = &self.items[stroke.item_idx];
                all_done &= Self::step_stroke(stroke, prep, &mut ctx);
            }
        }

        app.with_pane(cx, place, |cx, pane| {
            pane.set_zoni_previews(cx, secondary_previews);
        });

        if all_done {
            let finished: Vec<(usize, Option<String>)> = strokes
                .iter()
                .map(|s| (s.item_idx, s.created_id.clone()))
                .collect();
            let post_queue = self.commit_finished_chunk(app, cx, now, place, finished);
            self.last_progress_at = now;
            if post_queue.is_empty() {
                self.advance_after_chunk(app, cx, w_idx, s_idx, offset, now);
            } else {
                self.phase = MotionPhase::PostUi {
                    wave_idx: w_idx,
                    sub_idx: s_idx,
                    chunk_offset: offset,
                    queue: post_queue,
                    cursor_from: self.lead_pos,
                };
            }
        }
        (cursors, None)
    }

    /// Advances one active stroke by one frame and returns `true` once it reaches `StrokeStage::Done`.
    fn step_stroke(
        stroke: &mut ActiveStroke,
        prep: &PreparedItem,
        ctx: &mut StrokeStepCtx<'_>,
    ) -> bool {
        match stroke.stage {
            StrokeStage::FlyToTool | StrokeStage::TapTool | StrokeStage::FlyToStart => {
                Self::step_stroke_approach(stroke, ctx);
                false
            }
            StrokeStage::DragBody => {
                Self::step_stroke_drag_body(stroke, prep, ctx);
                false
            }
            StrokeStage::FlyClick | StrokeStage::TapClick => {
                Self::step_stroke_clicks(stroke, prep, ctx);
                false
            }
            StrokeStage::DragSl | StrokeStage::DragLevels => {
                Self::step_stroke_handles(stroke, prep, ctx);
                false
            }
            StrokeStage::Done => {
                // A finished shape stays on the chart while the others finish.
                if stroke.stand_in.is_some() {
                    ctx.secondary_previews.push(Self::levelled(
                        stroke,
                        prep,
                        prep.position_extra_levels.len(),
                        None,
                    ));
                } else if !(stroke.slot == 0 && drawn_on_board(prep)) {
                    ctx.secondary_previews.push(if stroke.tp_px.is_some() {
                        interpolated_position_preview(
                            prep,
                            1.0,
                            1.0,
                            prep.position_extra_levels.len(),
                            None,
                        )
                    } else {
                        interpolated_preview(prep, 1.0)
                    });
                }
                ctx.cursors.push(CursorLook {
                    at: stroke.rest_px.unwrap_or(stroke.end_px),
                    label: cursor_name(stroke.slot),
                    shown: 1.0,
                    ..CursorLook::default()
                });
                true
            }
        }
    }

    /// Drives the `FlyToTool`, `TapTool`, and `FlyToStart` approach stages of a stroke.
    fn step_stroke_approach(stroke: &mut ActiveStroke, ctx: &mut StrokeStepCtx<'_>) {
        match stroke.stage {
            StrokeStage::FlyToTool => {
                let to = stroke.tool_px.unwrap_or(stroke.start_px);
                let t = ((ctx.now - stroke.stage_began) / FLY_DURATION_SECS).clamp(0.0, 1.0);
                ctx.cursors.push(CursorLook {
                    at: lerp_pt(stroke.from_px, to, ease_in_out_cubic(t)),
                    label: cursor_name(stroke.slot),
                    shown: (t * 4.0).min(1.0),
                    ..CursorLook::default()
                });
                if t >= 1.0 {
                    stroke.stage = StrokeStage::TapTool;
                    stroke.stage_began = ctx.now;
                }
            }
            StrokeStage::TapTool => {
                let at = stroke.tool_px.unwrap_or(stroke.start_px);
                let t = ((ctx.now - stroke.stage_began) / TAP_DURATION_SECS).clamp(0.0, 1.0);
                ctx.cursors.push(CursorLook {
                    at,
                    label: cursor_name(stroke.slot),
                    press: t,
                    shown: 1.0,
                    ..CursorLook::default()
                });
                if t >= 1.0 {
                    stroke.from_px = at;
                    stroke.stage = StrokeStage::FlyToStart;
                    stroke.stage_began = ctx.now;
                }
            }
            StrokeStage::FlyToStart => {
                let t = ((ctx.now - stroke.stage_began) / FLY_DURATION_SECS).clamp(0.0, 1.0);
                let pos = lerp_pt(stroke.from_px, stroke.start_px, ease_in_out_cubic(t));
                if stroke.slot == 0 {
                    *ctx.lead_pos = pos;
                }
                ctx.cursors.push(CursorLook {
                    at: pos,
                    label: cursor_name(stroke.slot),
                    shown: 1.0,
                    ..CursorLook::default()
                });
                if t >= 1.0 {
                    stroke.stage = StrokeStage::DragBody;
                    stroke.stage_began = ctx.now;
                    stroke.down_sent = false;
                }
            }
            _ => {}
        }
    }

    /// Drives the main `DragBody` drawing stage on the board or as a secondary preview.
    fn step_stroke_drag_body(
        stroke: &mut ActiveStroke,
        prep: &PreparedItem,
        ctx: &mut StrokeStepCtx<'_>,
    ) {
        let is_click_only =
            (stroke.end_px - stroke.start_px).length() < 2.0 && stroke.tp_px.is_none();
        let dur = if is_click_only {
            TAP_DURATION_SECS
        } else {
            DRAG_DURATION_SECS
        };
        let t = ((ctx.now - stroke.stage_began) / dur).clamp(0.0, 1.0);
        let eased = ease_out_cubic(t);
        let pos = if prep.tool.points == Points::Freehand && stroke.points_px.len() > 1 {
            along(&stroke.points_px, eased)
        } else {
            lerp_pt(stroke.start_px, stroke.end_px, eased)
        };
        let on_board = stroke.slot == 0 && drawn_on_board(prep);
        if stroke.slot == 0 {
            *ctx.lead_pos = pos;
        }
        if on_board {
            if !stroke.down_sent {
                stroke.down_sent = true;
                // Ensure the chart's board has the active tool selected.
                let active = ctx.active_tool;
                ctx.app.with_pane(ctx.cx, ctx.place, |cx, pane| {
                    pane.with_chart(cx, |cx, chart| {
                        chart.edit_board(cx, |board, _, _| {
                            if board.tool() != active {
                                board.set_tool(active);
                            }
                        });
                    });
                    pane.synthetic_draw_down(cx, stroke.start_px);
                });
            } else {
                ctx.app.with_pane(ctx.cx, ctx.place, |cx, pane| {
                    pane.synthetic_draw_move(cx, pos);
                });
            }
        } else {
            // Secondary cursor renders a live growing preview with exact style.
            ctx.secondary_previews
                .push(interpolated_preview(prep, eased));
        }
        ctx.cursors.push(CursorLook {
            at: pos,
            label: cursor_name(stroke.slot),
            press: if is_click_only { t } else { 0.25 },
            shown: 1.0,
            ..CursorLook::default()
        });
        if t >= 1.0 && on_board && !stroke.points_px.is_empty() {
            // A `tool` item: let go, then press the points it still needs.
            let mut placed = 0;
            ctx.app.with_pane(ctx.cx, ctx.place, |cx, pane| {
                pane.with_chart(cx, |cx, chart| {
                    chart.synthetic_release(cx, stroke.end_px);
                    placed = chart.synthetic_placed();
                });
            });
            stroke.clicks = if placed == 0 {
                Vec::new()
            } else {
                stroke.points_px.iter().skip(placed).copied().collect()
            };
            stroke.click_at = 0;
            stroke.from_px = stroke.end_px;
            stroke.stage_began = ctx.now;
            if stroke.clicks.is_empty() {
                stroke.created_id = finish_tool_strokes(ctx.app, ctx.cx, ctx.place, prep);
                stroke.stage = StrokeStage::Done;
            } else {
                stroke.stage = StrokeStage::FlyClick;
            }
        } else if t >= 1.0 {
            if on_board {
                let mut created = None;
                ctx.app.with_pane(ctx.cx, ctx.place, |cx, pane| {
                    created = pane.synthetic_draw_up(cx, stroke.end_px);
                });
                stroke.created_id = created;
            }
            if stroke.tp_px.is_some() {
                // The pull already put the target in place: the stop is next, from where the
                // tool left it.
                if let Some(id) = stroke.created_id.clone() {
                    Self::take_stand_in(stroke, prep, ctx, &id);
                }
                stroke.from_px = pos;
                stroke.stage = StrokeStage::DragSl;
                stroke.stage_began = ctx.now;
            } else {
                stroke.stage = StrokeStage::Done;
            }
        }
    }

    /// Drives the multi-point `FlyClick` and `TapClick` stages for tools needing extra clicks.
    fn step_stroke_clicks(
        stroke: &mut ActiveStroke,
        prep: &PreparedItem,
        ctx: &mut StrokeStepCtx<'_>,
    ) {
        match stroke.stage {
            StrokeStage::FlyClick => {
                let to = stroke
                    .clicks
                    .get(stroke.click_at)
                    .copied()
                    .unwrap_or(stroke.from_px);
                let t = ((ctx.now - stroke.stage_began) / CLICK_FLY_SECS).clamp(0.0, 1.0);
                let pos = lerp_pt(stroke.from_px, to, ease_in_out_cubic(t));
                if stroke.slot == 0 {
                    *ctx.lead_pos = pos;
                }
                // The tool's own rubber band follows the pointer to the next point.
                ctx.app.with_pane(ctx.cx, ctx.place, |cx, pane| {
                    pane.with_chart(cx, |cx, chart| chart.synthetic_hover(cx, pos));
                });
                ctx.cursors.push(CursorLook {
                    at: pos,
                    label: cursor_name(stroke.slot),
                    shown: 1.0,
                    ..CursorLook::default()
                });
                if t >= 1.0 {
                    stroke.stage = StrokeStage::TapClick;
                    stroke.stage_began = ctx.now;
                }
            }
            StrokeStage::TapClick => {
                let at = stroke
                    .clicks
                    .get(stroke.click_at)
                    .copied()
                    .unwrap_or(stroke.from_px);
                let t = ((ctx.now - stroke.stage_began) / TAP_DURATION_SECS).clamp(0.0, 1.0);
                ctx.cursors.push(CursorLook {
                    at,
                    label: cursor_name(stroke.slot),
                    press: t,
                    shown: 1.0,
                    ..CursorLook::default()
                });
                if t >= 1.0 {
                    ctx.app.with_pane(ctx.cx, ctx.place, |cx, pane| {
                        pane.with_chart(cx, |cx, chart| chart.synthetic_click(cx, at));
                    });
                    stroke.click_at += 1;
                    stroke.from_px = at;
                    stroke.stage_began = ctx.now;
                    if stroke.click_at < stroke.clicks.len() {
                        stroke.stage = StrokeStage::FlyClick;
                    } else {
                        stroke.created_id = finish_tool_strokes(ctx.app, ctx.cx, ctx.place, prep);
                        stroke.stage = StrokeStage::Done;
                    }
                }
            }
            _ => {}
        }
    }

    /// Keeps the Position the tool made as the shape Zoni pulls, and finds its stop knob: in
    /// the middle of the box it really got, on the stop it really got.
    fn take_stand_in(
        stroke: &mut ActiveStroke,
        prep: &PreparedItem,
        ctx: &mut StrokeStepCtx<'_>,
        id: &str,
    ) {
        let mut made = None;
        ctx.app.with_pane(ctx.cx, ctx.place, |cx, pane| {
            pane.with_chart(cx, |cx, chart| {
                chart.edit_board(cx, |board, _, _| made = board.get(id).cloned());
            });
        });
        let Some(made) = made else {
            return;
        };
        let (Some(from), Some(to), Some(stop)) = (
            made.number("time"),
            made.number("time2"),
            made.number("stopPrice"),
        ) else {
            return;
        };
        let mid = (from + to) * 0.5;
        let sl = prep.position_legs.map(|legs| legs.2).unwrap_or(stop);
        let (mut grab, mut target) = (None, None);
        ctx.app.with_pane(ctx.cx, ctx.place, |cx, pane| {
            grab = pane.screen_point_in_plot(cx, mid, stop, PLOT_EDGE_MARGIN_PX);
            target = pane.screen_point_in_plot(cx, mid, sl, PLOT_EDGE_MARGIN_PX);
        });
        stroke.stop_grab_px = grab.or(stroke.stop_grab_px);
        stroke.sl_px = target.or(stroke.sl_px);
        stroke.stop_from = Some(stop);
        stroke.stand_in = Some(made);
    }

    /// The Position with its stop `share` of the way from where the tool left it to Zoni's.
    fn pulled_stop(stroke: &ActiveStroke, prep: &PreparedItem, share: f64) -> Drawing {
        let Some((entry, tp, sl, _, _)) = prep.position_legs else {
            return interpolated_preview(prep, 1.0);
        };
        let from = stroke.stop_from.unwrap_or(entry - (tp - entry));
        let stop = from + (sl - from) * share;
        let mut shape = match &stroke.stand_in {
            Some(made) => made.clone(),
            None => interpolated_position_preview(prep, 1.0, 1.0, 0, None),
        };
        shape.set("stopPrice", stop);
        shape
    }

    /// The Position with its stop in place and its extra levels shown up to `revealed`.
    fn levelled(
        stroke: &ActiveStroke,
        prep: &PreparedItem,
        revealed: usize,
        active: Option<f64>,
    ) -> Drawing {
        let levels = interpolated_position_preview(prep, 1.0, 1.0, revealed, active);
        if stroke.stand_in.is_none() {
            return levels;
        }
        let mut shape = Self::pulled_stop(stroke, prep, 1.0);
        if let Some(settings) = levels.value().get("positionSettings").cloned() {
            shape.set("positionSettings", settings);
        }
        shape
    }

    /// Drives the `DragSl` and `DragLevels` handle-drag stages for Position drawings.
    fn step_stroke_handles(
        stroke: &mut ActiveStroke,
        prep: &PreparedItem,
        ctx: &mut StrokeStepCtx<'_>,
    ) {
        match stroke.stage {
            StrokeStage::DragSl => {
                // The target is let go first; the cursor moves to the stop knob where the
                // tool left it, presses it and pulls it straight to the stop.
                let sl = stroke.sl_px.unwrap_or(stroke.start_px);
                let from = stroke.from_px;
                let grab = stroke.stop_grab_px.unwrap_or(DVec2 {
                    x: sl.x,
                    y: stroke.start_px.y,
                });
                let total = HANDLE_DRAG_SECS * (1.0 + SL_MOVE_SHARE);
                let t = ((ctx.now - stroke.stage_began) / total).clamp(0.0, 1.0);
                let split = SL_MOVE_SHARE / (1.0 + SL_MOVE_SHARE);
                let (pos, eased, press) = if t < split {
                    let move_t = ease_out_cubic(t / split);
                    (lerp_pt(from, grab, move_t), 0.0, 0.0)
                } else {
                    let drag_t = ease_out_cubic((t - split) / (1.0 - split));
                    (lerp_pt(grab, sl, drag_t), drag_t, 0.25)
                };
                if stroke.slot == 0 {
                    *ctx.lead_pos = pos;
                }
                ctx.secondary_previews
                    .push(Self::pulled_stop(stroke, prep, eased));
                ctx.cursors.push(CursorLook {
                    at: pos,
                    label: cursor_name(stroke.slot),
                    press,
                    shown: 1.0,
                    ..CursorLook::default()
                });
                if t >= 1.0 {
                    stroke.rest_px = Some(sl);
                    if stroke.level_pxs.is_empty() {
                        stroke.stage = StrokeStage::Done;
                    } else {
                        stroke.from_px = sl;
                        stroke.level_idx = 0;
                        stroke.stage = StrokeStage::DragLevels;
                        stroke.stage_began = ctx.now;
                    }
                }
            }
            StrokeStage::DragLevels => {
                let idx = stroke.level_idx;
                let Some(&target_px) = stroke.level_pxs.get(idx) else {
                    stroke.stage = StrokeStage::Done;
                    return;
                };
                let t =
                    ((ctx.now - stroke.stage_began) / (HANDLE_DRAG_SECS * 0.85)).clamp(0.0, 1.0);
                let eased = ease_out_cubic(t);
                let pos = lerp_pt(stroke.from_px, target_px, eased);
                if stroke.slot == 0 {
                    *ctx.lead_pos = pos;
                }
                ctx.secondary_previews
                    .push(Self::levelled(stroke, prep, idx, Some(eased)));
                ctx.cursors.push(CursorLook {
                    at: pos,
                    label: cursor_name(stroke.slot),
                    press: 0.25,
                    shown: 1.0,
                    ..CursorLook::default()
                });
                if t >= 1.0 {
                    stroke.from_px = target_px;
                    stroke.rest_px = Some(target_px);
                    stroke.level_idx += 1;
                    stroke.stage_began = ctx.now;
                    if stroke.level_idx >= stroke.level_pxs.len() {
                        stroke.stage = StrokeStage::Done;
                    }
                }
            }
            _ => {}
        }
    }

    /// Stamps exact MCP coordinates/options onto finished chunk strokes and returns queued post-UI tasks.
    fn commit_finished_chunk(
        &mut self,
        app: &mut App,
        cx: &mut Cx,
        now: f64,
        place: usize,
        finished: Vec<(usize, Option<String>)>,
    ) -> Vec<PostTask> {
        // Stamp exact MCP coordinates/options onto all strokes in this chunk and
        // queue serial post-UI tasks (label typing & extend=15 bar interaction).
        let mut post_queue = Vec::new();
        for (item_idx, created_id) in finished {
            let prep = &self.items[item_idx];
            let mut final_id = prep.target.id().to_string();
            let mut to_commit = prep.target.clone();
            // If we will type the label live, start with empty text so the user
            // watches it appear character-by-character.
            if prep.label.is_some() {
                to_commit.set("text", "");
            }
            // Extended only once Zoni presses extend and types the bars.
            let animates_extend =
                prep.extend_bars.is_some() && !self.extended_tools.contains(prep.tool.id);
            if animates_extend {
                if let Some(bars) = prep.extend_bars {
                    to_commit.set_current_bar_extension(false, bars);
                }
            }
            // Custom colour starts at tool default and changes only when Zoni
            // opens the colour picker on `DrawingBar` (first item per tool+colour).
            let animates_colour = prep.custom_color.as_ref().is_some_and(|c| {
                !self
                    .coloured_tools
                    .contains(&(prep.tool.id, c.to_ascii_lowercase()))
            });
            if animates_colour {
                let default_col = "#2962ff";
                to_commit.set("color", default_col);
                if to_commit.value().get("fillColor").is_some() {
                    to_commit.set("fillColor", default_col);
                }
            }
            app.with_pane(cx, place, |cx, pane| {
                pane.with_chart(cx, |cx, chart| {
                    chart.edit_board(cx, |board, _, _| {
                        if let Some(cid) = &created_id {
                            if let Some(existing) = board.get(cid).cloned() {
                                let stamped = stamp_exact_zoni_drawing(&existing, &to_commit);
                                final_id = stamped.id().to_string();
                                use zt_core::drawings::Mutation;
                                // A new id is a new drawing: the one the tool made
                                // goes, or it stays behind as the person's copy.
                                let changes = if final_id == *cid {
                                    vec![Mutation {
                                        id: final_id.clone(),
                                        before: Some(existing),
                                        after: Some(stamped),
                                    }]
                                } else {
                                    vec![
                                        Mutation {
                                            id: cid.clone(),
                                            before: Some(existing),
                                            after: None,
                                        },
                                        Mutation {
                                            id: final_id.clone(),
                                            before: None,
                                            after: Some(stamped),
                                        },
                                    ]
                                };
                                board.apply_mutations(changes);
                                return;
                            }
                        }
                        board.add_batch(vec![to_commit.clone()]);
                    });
                });
                pane.refresh_drawing_bar(cx);
            });
            self.drawn_ids.push(final_id.clone());
            self.committed.insert(item_idx);
            if let Some(label) = &prep.label {
                post_queue.push(PostTask::TypeLabel {
                    drawing_id: final_id.clone(),
                    text: label.clone(),
                    chars_typed: 0,
                    last_char_at: now,
                    opened: false,
                });
            }
            if let Some(bars) = prep.extend_bars {
                if self.extended_tools.insert(prep.tool.id) {
                    post_queue.push(PostTask::ConfigureExtend {
                        drawing_id: final_id.clone(),
                        enabled: true,
                        bars,
                        sub: ExtendSub::FlyToBtn,
                        began: now,
                    });
                }
            }
            if let Some(colour) = &prep.custom_color {
                if self
                    .coloured_tools
                    .insert((prep.tool.id, colour.to_ascii_lowercase()))
                {
                    post_queue.push(PostTask::ConfigureColour {
                        drawing_id: final_id.clone(),
                        colour: colour.clone(),
                        look: colour_look(&prep.target),
                        sub: ColourSub::FlyToBtn,
                        began: now,
                    });
                }
            }
            // Animate every additional quick-setting / text style / timeframe visibility /
            // fib or tool settings requested on this item.
            let extra_tasks = settings_ui::queue_settings_tasks(
                &final_id,
                prep.item.extras(),
                now,
                false,
                false,
                false,
            );
            post_queue.extend(extra_tasks);
        }
        post_queue
    }
}
