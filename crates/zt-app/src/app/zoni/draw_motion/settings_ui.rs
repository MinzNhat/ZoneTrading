//! Animated quick-setting menus, text colour picker, and Drawing Settings dialog tasks
//! for `DrawMotion` (shared by both `Command::Draw` and `Command::UpdateDrawing`).

use super::*;
use crate::features::settings_dialog::SettingsDialogWidgetRefExt;
use serde_json::{Map, Value};
use zt_assistant::analysis::apply_drawing_fields;
use zt_core::drawings::settings::Page as DrawingPage;

/// Which quick-setting dropdown menu on `DrawingBar` Zoni clicks through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum QuickMenuKind {
    LineStyle,
    LineWidth,
    TextAlign,
    TextPos,
    TextSize,
    VisibleTimeframes,
}

impl QuickMenuKind {
    fn widgets(self) -> (&'static [LiveId], &'static [LiveId], &'static [LiveId]) {
        match self {
            Self::LineStyle => (ids!(style_pop), ids!(style_button), ids!(style_menu)),
            Self::LineWidth => (ids!(width_pop), ids!(width_button), ids!(width_menu)),
            Self::TextAlign => (
                ids!(text_align),
                ids!(text_align_button),
                ids!(text_align_menu),
            ),
            Self::TextPos => (ids!(text_pos), ids!(text_pos_button), ids!(text_pos_menu)),
            Self::TextSize => (
                ids!(text_size),
                ids!(text_size_button),
                ids!(text_size_menu),
            ),
            Self::VisibleTimeframes => (ids!(shown), ids!(shown_button), ids!(shown_menu)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MenuSub {
    FlyToBtn,
    TapBtn,
    FlyToItem,
    TapItem,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DialogSub {
    FlyToBtn,
    TapBtn,
    ApplyPause,
    Done,
}

const DIALOG_PAUSE_SECS: f64 = 0.34;

/// Applies a JSON field patch to drawing `id` on `board` via `apply_drawing_fields`.
pub(super) fn apply_patch(
    board: &mut zt_core::drawings::Board,
    id: &str,
    patch: &Map<String, Value>,
) {
    let Some(before) = board.get(id).cloned() else {
        return;
    };
    let mut after = before.clone();
    apply_drawing_fields(&mut after, patch);
    if after != before {
        board.apply_mutations(vec![zt_core::drawings::Mutation {
            id: id.to_string(),
            before: Some(before),
            after: Some(after),
        }]);
    }
}

/// Builds the ordered list of animated `PostTask`s for every quick-setting / style / text /
/// visibility / dialog field present in `fields`.
pub(super) fn queue_settings_tasks(
    drawing_id: &str,
    fields: &Map<String, Value>,
    now: f64,
    include_text: bool,
    include_colour: bool,
    include_extend: bool,
) -> Vec<PostTask> {
    let mut tasks = Vec::new();

    if include_text {
        if let Some(text) = fields.get("text").and_then(Value::as_str) {
            tasks.push(PostTask::TypeLabel {
                drawing_id: drawing_id.to_string(),
                text: text.to_string(),
                chars_typed: 0,
                last_char_at: now,
                opened: false,
            });
        }
    }

    if include_colour {
        if let Some(col) = fields
            .get("color")
            .or_else(|| fields.get("fillColor"))
            .and_then(Value::as_str)
        {
            let mut look = Map::new();
            for key in ["color", "fillColor"] {
                if let Some(v) = fields.get(key) {
                    look.insert(key.to_string(), v.clone());
                }
            }
            tasks.push(PostTask::ConfigureColour {
                drawing_id: drawing_id.to_string(),
                colour: col.to_string(),
                look,
                sub: ColourSub::FlyToBtn,
                began: now,
            });
        }
    }

    if let Some(v) = fields.get("width") {
        let mut patch = Map::new();
        patch.insert("width".into(), v.clone());
        tasks.push(PostTask::ConfigureQuickMenu {
            drawing_id: drawing_id.to_string(),
            kind: QuickMenuKind::LineWidth,
            patch,
            sub: MenuSub::FlyToBtn,
            began: now,
        });
    }

    if let Some(v) = fields.get("lineStyle") {
        let mut patch = Map::new();
        patch.insert("lineStyle".into(), v.clone());
        tasks.push(PostTask::ConfigureQuickMenu {
            drawing_id: drawing_id.to_string(),
            kind: QuickMenuKind::LineStyle,
            patch,
            sub: MenuSub::FlyToBtn,
            began: now,
        });
    }

    if let Some(col) = fields.get("textColor").and_then(Value::as_str) {
        let mut patch = Map::new();
        patch.insert("textColor".into(), Value::String(col.to_string()));
        tasks.push(PostTask::ConfigureTextColour {
            drawing_id: drawing_id.to_string(),
            colour: col.to_string(),
            patch,
            sub: ColourSub::FlyToBtn,
            began: now,
        });
    }

    if let Some(v) = fields.get("fontSize") {
        let mut patch = Map::new();
        patch.insert("fontSize".into(), v.clone());
        tasks.push(PostTask::ConfigureQuickMenu {
            drawing_id: drawing_id.to_string(),
            kind: QuickMenuKind::TextSize,
            patch,
            sub: MenuSub::FlyToBtn,
            began: now,
        });
    }

    if let Some(v) = fields.get("textAlign") {
        let mut patch = Map::new();
        patch.insert("textAlign".into(), v.clone());
        tasks.push(PostTask::ConfigureQuickMenu {
            drawing_id: drawing_id.to_string(),
            kind: QuickMenuKind::TextAlign,
            patch,
            sub: MenuSub::FlyToBtn,
            began: now,
        });
    }

    if let Some(v) = fields.get("textPosition") {
        let mut patch = Map::new();
        patch.insert("textPosition".into(), v.clone());
        tasks.push(PostTask::ConfigureQuickMenu {
            drawing_id: drawing_id.to_string(),
            kind: QuickMenuKind::TextPos,
            patch,
            sub: MenuSub::FlyToBtn,
            began: now,
        });
    }

    if include_extend
        && (fields.contains_key("extendFromCurrent") || fields.contains_key("extendBars"))
    {
        let enabled = fields
            .get("extendFromCurrent")
            .and_then(Value::as_bool)
            .unwrap_or_else(|| {
                fields
                    .get("extendBars")
                    .and_then(Value::as_u64)
                    .is_some_and(|n| n > 0)
            });
        let bars = fields
            .get("extendBars")
            .and_then(Value::as_u64)
            .unwrap_or(15) as u32;
        tasks.push(PostTask::ConfigureExtend {
            drawing_id: drawing_id.to_string(),
            enabled,
            bars,
            sub: ExtendSub::FlyToBtn,
            began: now,
        });
    }

    if let Some(v) = fields.get("visibleTimeframes") {
        let mut patch = Map::new();
        patch.insert("visibleTimeframes".into(), v.clone());
        tasks.push(PostTask::ConfigureQuickMenu {
            drawing_id: drawing_id.to_string(),
            kind: QuickMenuKind::VisibleTimeframes,
            patch,
            sub: MenuSub::FlyToBtn,
            began: now,
        });
    }

    // Detailed settings handled through the Drawing Settings dialog (`settings` button).
    let mut dialog_patch = Map::new();
    for key in [
        "fillOpacity",
        "extendRight",
        "extendLeft",
        "showLabel",
        "fibLevels",
        "fibSettings",
        "toolOptions",
        "rectangleSettings",
        "positionSettings",
    ] {
        if let Some(v) = fields.get(key) {
            dialog_patch.insert(key.to_string(), v.clone());
        }
    }
    if !dialog_patch.is_empty() {
        tasks.push(PostTask::ConfigureSettingsDialog {
            drawing_id: drawing_id.to_string(),
            patch: dialog_patch,
            sub: DialogSub::FlyToBtn,
            began: now,
        });
    }

    tasks
}

/// Ensures `id` is selected on the pane's board and refreshes `DrawingBar`.
fn ensure_selected(app: &mut App, cx: &mut Cx, place: usize, id: &str) {
    app.with_pane(cx, place, |cx, pane| {
        pane.with_chart(cx, |cx, chart| {
            if !chart.board().chosen().iter().any(|d| d.id() == id) {
                chart.edit_board(cx, |board, _, _| {
                    board.choose(id);
                });
            }
        });
        pane.refresh_drawing_bar(cx);
    });
}

impl DrawMotion {
    /// Drives a `DrawingBar` dropdown popover menu task (lineStyle, width, textAlign,
    /// textPosition, fontSize, visibleTimeframes).
    pub(super) fn step_configure_quick_menu(
        task: &mut PostTask,
        ctx: &mut post::PostUiCtx<'_>,
    ) -> bool {
        let PostTask::ConfigureQuickMenu {
            drawing_id,
            kind,
            patch,
            sub,
            began,
        } = task
        else {
            return false;
        };
        let id = drawing_id.clone();
        let (pop_id, btn_id, menu_id) = kind.widgets();
        ensure_selected(ctx.app, ctx.cx, ctx.place, &id);
        let mut btn_rect = None;
        let mut menu_rect = None;
        ctx.app.with_pane(ctx.cx, ctx.place, |cx, pane| {
            btn_rect = pane.drawing_bar_spot(cx, btn_id);
            menu_rect = pane.drawing_bar_popover_spot(cx, pop_id, menu_id);
        });
        match *sub {
            MenuSub::FlyToBtn => {
                let Some(r) = btn_rect else {
                    ctx.app.with_pane(ctx.cx, ctx.place, |cx, pane| {
                        pane.with_chart(cx, |cx, chart| {
                            chart.edit_board(cx, |board, _, _| apply_patch(board, &id, patch));
                        });
                        pane.refresh_drawing_bar(cx);
                    });
                    *sub = MenuSub::Done;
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
                    *sub = MenuSub::TapBtn;
                    *began = ctx.now;
                }
            }
            MenuSub::TapBtn => {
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
                        pane.drawing_bar_open_popover(cx, pop_id, btn_id);
                        if *kind == QuickMenuKind::TextSize {
                            if let Some(sz) = patch.get("fontSize").and_then(Value::as_f64) {
                                pane.drawing_bar_set_text_size_input(
                                    cx,
                                    &format!("{}", sz.round() as i32),
                                    false,
                                );
                            }
                        }
                    });
                    *ctx.cursor_from = *ctx.lead_pos;
                    *sub = MenuSub::FlyToItem;
                    *began = ctx.now;
                }
            }
            MenuSub::FlyToItem => {
                let target = menu_rect
                    .map(|r| r.pos + dvec2(r.size.x * 0.5, (r.size.y * 0.35).min(42.0)))
                    .unwrap_or(*ctx.lead_pos + dvec2(0.0, 44.0));
                let t = ((ctx.now - *began) / FLY_DURATION_SECS).clamp(0.0, 1.0);
                *ctx.lead_pos = lerp_pt(*ctx.cursor_from, target, ease_in_out_cubic(t));
                ctx.cursors.push(CursorLook {
                    at: *ctx.lead_pos,
                    label: cursor_name(0),
                    shown: 1.0,
                    ..CursorLook::default()
                });
                if t >= 1.0 {
                    *sub = MenuSub::TapItem;
                    *began = ctx.now;
                }
            }
            MenuSub::TapItem => {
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
                            chart.edit_board(cx, |board, _, _| apply_patch(board, &id, patch));
                        });
                        pane.drawing_bar_close_popover(cx, pop_id);
                        pane.refresh_drawing_bar(cx);
                    });
                    *sub = MenuSub::Done;
                    return true;
                }
            }
            MenuSub::Done => return true,
        }
        false
    }

    /// Drives the `DrawingBar` text-colour picker popover task.
    pub(super) fn step_configure_text_colour(
        task: &mut PostTask,
        ctx: &mut post::PostUiCtx<'_>,
    ) -> bool {
        let PostTask::ConfigureTextColour {
            drawing_id,
            colour,
            patch,
            sub,
            began,
        } = task
        else {
            return false;
        };
        let id = drawing_id.clone();
        let hex = colour.clone();
        ensure_selected(ctx.app, ctx.cx, ctx.place, &id);
        let mut btn_rect = None;
        let mut swatch_rect = None;
        ctx.app.with_pane(ctx.cx, ctx.place, |cx, pane| {
            btn_rect = pane.drawing_bar_spot(cx, ids!(text_colour_button));
            swatch_rect = pane.drawing_bar_popover_spot(cx, ids!(text_colour), ids!(text_picker));
        });
        match *sub {
            ColourSub::FlyToBtn => {
                let Some(r) = btn_rect else {
                    ctx.app.with_pane(ctx.cx, ctx.place, |cx, pane| {
                        pane.with_chart(cx, |cx, chart| {
                            chart.edit_board(cx, |board, _, _| apply_patch(board, &id, patch));
                        });
                        pane.refresh_drawing_bar(cx);
                    });
                    *sub = ColourSub::Done;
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
                        pane.drawing_bar_open_popover(
                            cx,
                            ids!(text_colour),
                            ids!(text_colour_button),
                        );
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
                            chart.edit_board(cx, |board, _, _| apply_patch(board, &id, patch));
                        });
                        pane.drawing_bar_apply_text_colour_and_close(cx, &hex);
                        pane.refresh_drawing_bar(cx);
                    });
                    *sub = ColourSub::Done;
                    return true;
                }
            }
            ColourSub::Done => return true,
        }
        false
    }

    /// Drives opening the Drawing Settings dialog (`settings` button on `DrawingBar`),
    /// applying detailed settings (e.g. `fibLevels`, `fibSettings`, `toolOptions`), and closing it.
    pub(super) fn step_configure_settings_dialog(
        task: &mut PostTask,
        ctx: &mut post::PostUiCtx<'_>,
    ) -> bool {
        let PostTask::ConfigureSettingsDialog {
            drawing_id,
            patch,
            sub,
            began,
        } = task
        else {
            return false;
        };
        let id = drawing_id.clone();
        ensure_selected(ctx.app, ctx.cx, ctx.place, &id);
        let mut btn_rect = None;
        ctx.app.with_pane(ctx.cx, ctx.place, |cx, pane| {
            btn_rect = pane.drawing_bar_spot(cx, ids!(settings));
        });
        match *sub {
            DialogSub::FlyToBtn => {
                let Some(r) = btn_rect else {
                    ctx.app.with_pane(ctx.cx, ctx.place, |cx, pane| {
                        pane.with_chart(cx, |cx, chart| {
                            chart.edit_board(cx, |board, _, _| apply_patch(board, &id, patch));
                        });
                        pane.refresh_drawing_bar(cx);
                    });
                    *sub = DialogSub::Done;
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
                    *sub = DialogSub::TapBtn;
                    *began = ctx.now;
                }
            }
            DialogSub::TapBtn => {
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
                            chart.edit_board(cx, |board, _, _| apply_patch(board, &id, patch));
                        });
                    });
                    ctx.app
                        .open_drawing(ctx.cx, ctx.place, id.clone(), DrawingPage::Style);
                    *sub = DialogSub::ApplyPause;
                    *began = ctx.now;
                }
            }
            DialogSub::ApplyPause => {
                let t = ((ctx.now - *began) / DIALOG_PAUSE_SECS).clamp(0.0, 1.0);
                ctx.cursors.push(CursorLook {
                    at: *ctx.lead_pos,
                    label: cursor_name(0),
                    shown: 1.0,
                    ..CursorLook::default()
                });
                if t >= 1.0 {
                    ctx.app
                        .ui
                        .settings_dialog(ctx.cx, ids!(thing_settings))
                        .close(ctx.cx);
                    ctx.app.with_pane(ctx.cx, ctx.place, |cx, pane| {
                        pane.refresh_drawing_bar(cx);
                    });
                    *sub = DialogSub::Done;
                    return true;
                }
            }
            DialogSub::Done => return true,
        }
        false
    }
}
