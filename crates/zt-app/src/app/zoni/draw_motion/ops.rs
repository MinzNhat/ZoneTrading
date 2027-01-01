//! Animated re-settings (`Command::UpdateDrawing`) and Ctrl+marquee deletion
//! (`Command::DeleteDrawings`) phases of `DrawMotion`.

use super::*;
use serde_json::{json, Map, Value};
use zt_core::drawings::Mutation;

const MARQUEE_DRAG_SECS: f64 = 0.28;
const MARQUEE_PAD_PX: f64 = 14.0;
/// Ctrl stays held between boxes: a quicker hop than a full flight.
const MARQUEE_HOP_SECS: f64 = 0.2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SelectSub {
    FlyToShape,
    TapShape,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DeleteSub {
    FlyToCorner,
    DragMarquee,
    FlyToTrash,
    TapTrash,
}

/// One Ctrl+marquee selection wave for `Command::DeleteDrawings`.
#[derive(Clone, Debug)]
pub(super) struct DeleteWavePlan {
    pub ids: Vec<String>,
    pub from_px: DVec2,
    pub to_px: DVec2,
}

/// Extracts all `(time, price)` anchor points from a `Drawing`'s JSON payload.
pub(in crate::app::zoni) fn drawing_time_price_points(drawing: &Drawing) -> Vec<(f64, f64)> {
    let val = drawing.value();
    let mut pts = Vec::new();
    let t1 = val.get("time").and_then(Value::as_f64);
    let p1 = val.get("price").and_then(Value::as_f64);
    let t2 = val.get("time2").and_then(Value::as_f64);
    let p2 = val.get("price2").and_then(Value::as_f64);
    if let (Some(t), Some(p)) = (t1, p1) {
        pts.push((t, p));
    }
    if let (Some(t), Some(p)) = (t2.or(t1), p2.or(p1)) {
        if pts.first().copied() != Some((t, p)) {
            pts.push((t, p));
        }
    }
    if let (Some(t), Some(sp)) = (t2.or(t1), val.get("stopPrice").and_then(Value::as_f64)) {
        pts.push((t, sp));
    }
    if let (Some(t), Some(tp)) = (t2.or(t1), val.get("targetPrice").and_then(Value::as_f64)) {
        pts.push((t, tp));
    }
    if let Some(arr) = val.get("pathPoints").and_then(Value::as_array) {
        for one in arr {
            if let (Some(t), Some(p)) = (
                one.get("time").and_then(Value::as_f64),
                one.get("price").and_then(Value::as_f64),
            ) {
                pts.push((t, p));
            }
        }
    }
    pts
}

/// Groups target drawing screen bounding boxes into one or more Ctrl+marquee waves so
/// spread-out drawings are selected in multiple clean marquee passes rather than one huge box.
fn plan_delete_waves(boxes: Vec<(String, DVec2, DVec2)>, plot: Rect) -> Vec<DeleteWavePlan> {
    if boxes.is_empty() {
        return Vec::new();
    }
    // One box takes every drawing it can reach; only far-apart groups need another.
    let max_w = (plot.size.x * 0.9).max(160.0);
    let max_h = (plot.size.y * 0.9).max(120.0);
    let mut sorted = boxes;
    sorted.sort_by(|a, b| a.1.x.total_cmp(&b.1.x).then(a.1.y.total_cmp(&b.1.y)));

    let mut waves: Vec<DeleteWavePlan> = Vec::new();
    for (id, min_pt, max_pt) in sorted {
        if let Some(last) = waves.last_mut() {
            let cand_min = dvec2(last.from_px.x.min(min_pt.x), last.from_px.y.min(min_pt.y));
            let cand_max = dvec2(last.to_px.x.max(max_pt.x), last.to_px.y.max(max_pt.y));
            if (cand_max.x - cand_min.x) <= max_w && (cand_max.y - cand_min.y) <= max_h {
                last.ids.push(id);
                last.from_px = cand_min;
                last.to_px = cand_max;
                continue;
            }
        }
        waves.push(DeleteWavePlan {
            ids: vec![id],
            from_px: min_pt,
            to_px: max_pt,
        });
    }

    // Add visual padding clamped inside the plot area.
    let min_x = plot.pos.x + 6.0;
    let min_y = plot.pos.y + 6.0;
    let max_x = (plot.pos.x + plot.size.x - 6.0).max(min_x + 20.0);
    let max_y = (plot.pos.y + plot.size.y - 6.0).max(min_y + 20.0);
    for w in &mut waves {
        let pad_x = MARQUEE_PAD_PX.max((28.0 - (w.to_px.x - w.from_px.x)) * 0.5);
        let pad_y = MARQUEE_PAD_PX.max((24.0 - (w.to_px.y - w.from_px.y)) * 0.5);
        w.from_px = dvec2(
            (w.from_px.x - pad_x).clamp(min_x, max_x),
            (w.from_px.y - pad_y).clamp(min_y, max_y),
        );
        w.to_px = dvec2(
            (w.to_px.x + pad_x).clamp(min_x, max_x),
            (w.to_px.y + pad_y).clamp(min_y, max_y),
        );
    }
    waves
}

impl DrawMotion {
    /// Builds an animated `DrawMotion` for `Command::UpdateDrawing` so re-settings visibly
    /// select the drawing and interact with `DrawingBar` / Drawing Settings instead of silently
    /// mutating the chart.
    pub fn new_update(
        place: usize,
        step_id: String,
        drawing_id: String,
        target_px: DVec2,
        fields: &Map<String, Value>,
        fallback_mutation: Mutation,
        start_pos: DVec2,
    ) -> Self {
        let now = Cx::monotonic_now();
        let mut coords_patch = Map::new();
        for key in [
            "price",
            "price2",
            "time",
            "time2",
            "stopPrice",
            "targetPrice",
            // No setting on screen shows an alert: it is set with the selection.
            "alert",
            "alertEnabled",
            "alertMessage",
        ] {
            if let Some(v) = fields.get(key) {
                coords_patch.insert(key.to_string(), v.clone());
            }
        }
        let tasks = settings_ui::queue_settings_tasks(&drawing_id, fields, now, true, true, true);
        let msg = format!("Updated Zoni drawing `{drawing_id}`.");
        Self {
            place,
            step_id,
            merged_steps: Vec::new(),
            items: Vec::new(),
            waves: Vec::new(),
            wave_subs: Vec::new(),
            skipped: Vec::new(),
            drawn_ids: Vec::new(),
            committed: HashSet::new(),
            extended_tools: HashSet::new(),
            coloured_tools: HashSet::new(),
            active_tool: None,
            restored_rail_hidden: None,
            lead_pos: start_pos,
            phase: MotionPhase::UpdateSelect {
                drawing_id,
                target_px,
                coords_patch,
                tasks,
                sub: SelectSub::FlyToShape,
                began: now,
                from: start_pos,
            },
            last_progress_at: now,
            custom_outcome: Some(Ok(msg)),
            instant_mutations: vec![fallback_mutation],
        }
    }

    /// Builds an animated `DrawMotion` for `Command::DeleteDrawings` using Ctrl+marquee
    /// selection wave(s) followed by clicking the `delete` trash icon on `DrawingBar`.
    pub fn new_delete(
        place: usize,
        step_id: String,
        boxes: Vec<(String, DVec2, DVec2)>,
        plot: Rect,
        refused: Vec<String>,
        fallback_mutations: Vec<Mutation>,
        start_pos: DVec2,
    ) -> Self {
        let now = Cx::monotonic_now();
        let waves = plan_delete_waves(boxes, plot);
        let deleted_all: Vec<String> = waves.iter().flat_map(|w| w.ids.iter().cloned()).collect();
        let payload = json!({
            "deleted": deleted_all,
            "refused": refused,
        })
        .to_string();
        Self {
            place,
            step_id,
            merged_steps: Vec::new(),
            items: Vec::new(),
            waves: Vec::new(),
            wave_subs: Vec::new(),
            skipped: Vec::new(),
            drawn_ids: Vec::new(),
            committed: HashSet::new(),
            extended_tools: HashSet::new(),
            coloured_tools: HashSet::new(),
            active_tool: None,
            restored_rail_hidden: None,
            lead_pos: start_pos,
            phase: MotionPhase::DeleteWave {
                waves,
                wave_idx: 0,
                sub: DeleteSub::FlyToCorner,
                began: now,
                from: start_pos,
            },
            last_progress_at: now,
            custom_outcome: Some(Ok(payload)),
            instant_mutations: fallback_mutations,
        }
    }

    /// Drives the initial click-to-select phase for `Command::UpdateDrawing`, then hands off
    /// to `MotionPhase::PostUi` for animated toolbar/settings changes.
    pub(super) fn tick_update_select(
        &mut self,
        app: &mut App,
        cx: &mut Cx,
        now: f64,
        mut cursors: Vec<CursorLook>,
        place: usize,
    ) -> (Vec<CursorLook>, Option<DrawOutcome>) {
        let MotionPhase::UpdateSelect {
            drawing_id,
            target_px,
            coords_patch,
            tasks,
            sub,
            began,
            from,
        } = &mut self.phase
        else {
            return (cursors, None);
        };
        match *sub {
            SelectSub::FlyToShape => {
                let t = ((now - *began) / FLY_DURATION_SECS).clamp(0.0, 1.0);
                self.lead_pos = lerp_pt(*from, *target_px, ease_in_out_cubic(t));
                cursors.push(CursorLook {
                    at: self.lead_pos,
                    label: cursor_name(0),
                    shown: 1.0,
                    ..CursorLook::default()
                });
                if t >= 1.0 {
                    *sub = SelectSub::TapShape;
                    *began = now;
                }
            }
            SelectSub::TapShape => {
                let t = ((now - *began) / TAP_DURATION_SECS).clamp(0.0, 1.0);
                cursors.push(CursorLook {
                    at: self.lead_pos,
                    label: cursor_name(0),
                    press: t,
                    shown: 1.0,
                    ..CursorLook::default()
                });
                if t >= 1.0 {
                    let id = drawing_id.clone();
                    let patch = std::mem::take(coords_patch);
                    let queued = std::mem::take(tasks);
                    app.with_pane(cx, place, |cx, pane| {
                        pane.with_chart(cx, |cx, chart| {
                            chart.edit_board(cx, |board, _, _| {
                                board.choose(&id);
                                if !patch.is_empty() {
                                    settings_ui::apply_patch(board, &id, &patch);
                                }
                            });
                        });
                        pane.refresh_drawing_bar(cx);
                    });
                    self.last_progress_at = now;
                    if queued.is_empty() {
                        self.phase = MotionPhase::Finished;
                        return (cursors, Some(self.take_outcome(None)));
                    }
                    self.phase = MotionPhase::PostUi {
                        wave_idx: 0,
                        sub_idx: 0,
                        chunk_offset: 0,
                        queue: queued,
                        cursor_from: self.lead_pos,
                    };
                }
            }
        }
        (cursors, None)
    }

    /// Drives the Ctrl+marquee selection and `DrawingBar` trash click for `Command::DeleteDrawings`.
    pub(super) fn tick_delete_wave(
        &mut self,
        app: &mut App,
        cx: &mut Cx,
        now: f64,
        mut cursors: Vec<CursorLook>,
        place: usize,
    ) -> (Vec<CursorLook>, Option<DrawOutcome>) {
        let MotionPhase::DeleteWave {
            waves,
            wave_idx,
            sub,
            began,
            from,
        } = &mut self.phase
        else {
            return (cursors, None);
        };
        if *wave_idx >= waves.len() {
            app.with_pane(cx, place, |cx, pane| {
                pane.set_synthetic_marquee(cx, None);
                pane.refresh_drawing_bar(cx);
            });
            self.phase = MotionPhase::Finished;
            return (cursors, Some(self.take_outcome(None)));
        }
        let wave = waves[*wave_idx].clone();
        match *sub {
            DeleteSub::FlyToCorner => {
                let flight = if *wave_idx == 0 {
                    FLY_DURATION_SECS
                } else {
                    MARQUEE_HOP_SECS
                };
                let t = ((now - *began) / flight).clamp(0.0, 1.0);
                self.lead_pos = lerp_pt(*from, wave.from_px, ease_in_out_cubic(t));
                cursors.push(CursorLook {
                    at: self.lead_pos,
                    label: "Zoni · Ctrl".to_string(),
                    shown: 1.0,
                    ..CursorLook::default()
                });
                if t >= 1.0 {
                    *sub = DeleteSub::DragMarquee;
                    *began = now;
                }
            }
            DeleteSub::DragMarquee => {
                let t = ((now - *began) / MARQUEE_DRAG_SECS).clamp(0.0, 1.0);
                let cur = lerp_pt(wave.from_px, wave.to_px, ease_out_cubic(t));
                self.lead_pos = cur;
                app.with_pane(cx, place, |cx, pane| {
                    pane.set_synthetic_marquee(cx, Some((wave.from_px, cur)));
                });
                cursors.push(CursorLook {
                    at: cur,
                    label: "Zoni · Ctrl".to_string(),
                    press: 0.35,
                    shown: 1.0,
                    ..CursorLook::default()
                });
                if t >= 1.0 {
                    // Ctrl adds each box to what is chosen; the bin is pressed once at the end.
                    let picked = picked_through(waves, *wave_idx);
                    app.with_pane(cx, place, |cx, pane| {
                        pane.set_synthetic_marquee(cx, None);
                        pane.with_chart(cx, |cx, chart| {
                            chart.edit_board(cx, |board, _, _| {
                                board.choose_many(&picked);
                            });
                        });
                        pane.refresh_drawing_bar(cx);
                    });
                    *from = cur;
                    *began = now;
                    self.last_progress_at = now;
                    if *wave_idx + 1 < waves.len() {
                        *wave_idx += 1;
                        *sub = DeleteSub::FlyToCorner;
                    } else {
                        *sub = DeleteSub::FlyToTrash;
                    }
                }
            }
            DeleteSub::FlyToTrash => {
                let mut trash_rect = None;
                app.with_pane(cx, place, |cx, pane| {
                    trash_rect = pane.drawing_bar_spot(cx, ids!(delete));
                });
                let Some(r) = trash_rect else {
                    // DrawingBar hidden: delete what is chosen directly.
                    remove_wave(app, cx, place, &picked_through(waves, *wave_idx));
                    *wave_idx = waves.len();
                    self.last_progress_at = now;
                    return (cursors, None);
                };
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
                    *sub = DeleteSub::TapTrash;
                    *began = now;
                }
            }
            DeleteSub::TapTrash => {
                let t = ((now - *began) / TAP_DURATION_SECS).clamp(0.0, 1.0);
                cursors.push(CursorLook {
                    at: self.lead_pos,
                    label: cursor_name(0),
                    press: t,
                    shown: 1.0,
                    ..CursorLook::default()
                });
                if t >= 1.0 {
                    remove_wave(app, cx, place, &picked_through(waves, *wave_idx));
                    *wave_idx = waves.len();
                    self.last_progress_at = now;
                }
            }
        }
        (cursors, None)
    }
}

/// Every drawing the boxes up to and including `last` take.
fn picked_through(waves: &[DeleteWavePlan], last: usize) -> Vec<String> {
    waves
        .iter()
        .take(last + 1)
        .flat_map(|wave| wave.ids.iter().cloned())
        .collect()
}

fn remove_wave(app: &mut App, cx: &mut Cx, place: usize, ids: &[String]) {
    app.with_pane(cx, place, |cx, pane| {
        pane.with_chart(cx, |cx, chart| {
            chart.edit_board(cx, |board, _, _| {
                let mut mutations = Vec::new();
                for id in ids {
                    if let Some(before) = board.get(id).cloned() {
                        mutations.push(Mutation {
                            id: id.clone(),
                            before: Some(before),
                            after: None,
                        });
                    }
                }
                if !mutations.is_empty() {
                    board.apply_mutations(mutations);
                }
                board.escape();
            });
        });
        pane.refresh_drawing_bar(cx);
    });
}
