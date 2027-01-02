//! Zoni AI in the app: the panel, what its commands do, and Zoni's pointer flying to each
//! change. Only the looks and workspaces of the app change, the same way the person's own
//! clicks change them; nothing trades and nothing reads the market for advice.
use super::*;
use crate::features::assistant::{
    cursor::{CursorLook, ZoniCursorWidgetRefExt},
    mcp::{url_of, McpCall, McpEvent, SEND_MESSAGE},
    panel::{AssistantAction, AssistantPanelWidgetRefExt, PanelState},
    words::{text, Word},
    Call, PendingRead,
};
use crate::features::chart_panes::board::ChartBoardWidgetRefExt;
use crate::features::chart_settings::{Level, Section};
use crate::features::indicators::IndicatorMenuWidgetRefExt;
use crate::features::navbar::tabs::WorkspaceTabsWidgetRefExt;
use std::collections::VecDeque;
use zt_assistant::analysis::{
    can_zoni_modify, encode_candles_bundle, filter_replay_candles, is_zoni_drawing,
    market_structure, market_structure_with_live, update_zoni_drawing, CandleFrameInput, FocusArea,
    CANDLES_BUDGET_BYTES,
};
use zt_assistant::{
    tools::{self, grid_blocks, Guide, SettingLayer},
    Command, DeleteTarget, Layout as AiLayout,
};
use zt_core::layout::arrangement::Arrangement;
use zt_ui::components::ZtMenuWidgetRefExt;

/// How long Zoni's pointer takes for each part of a beat (normal vs queued fast mode).
const FLY: f64 = 0.42;
const TAP: f64 = 0.18;
const REST: f64 = 0.22;
const FAST_FLY: f64 = 0.14;
const FAST_TAP: f64 = 0.08;
const FAST_REST: f64 = 0.08;
/// The code menu of the Pine editor, which Zoni opens with a right click.
const CODE_MENU: &[LiveId] = ids!(pine_editor.code_menu);
/// The time one letter takes when Zoni types.
const LETTER: f64 = 0.05;
const FAST_LETTER: f64 = 0.015;
const FADE: f64 = 0.25;
/// Hard ceiling per command so a stalled popup/beat can never wedge the MCP queue.
const STEP_TIMEOUT_SECS: f64 = 12.0;
/// How long Zoni waits for a further step (the next call of an MCP chat, say) before
/// tidying up: what can be done in one open dialog is done in one.
const LINGER: f64 = 1.6;
/// How long after an MCP `send_message` with no new steps before the folded panel reopens.
const MCP_REPLY_UNFOLD_SECS: f64 = 8.0;

/// Explicit reason why the folded AI panel is allowed to reopen.
#[derive(Clone, Copy, Debug)]
enum UnfoldReason {
    /// (a) MCP session ended (`end_session` or disconnected).
    SessionEnded,
    /// (b) AI sent `send_message` and no further steps arrived within 8 seconds.
    QuietAfterReply,
    /// Non-MCP (API key) run finished all steps.
    DirectRunFinished,
    /// User clicked Stop.
    StoppedByUser,
}

const NAV_SETTINGS: &[LiveId] = ids!(navbar.settings);
const NAV_SETTINGS_BUTTON: &[LiveId] = ids!(navbar.settings_button);
const THEME_POP: &[LiveId] = ids!(navbar.theme_select);
const THEME_BUTTON: &[LiveId] = ids!(navbar.theme_select.trigger_button);
const LANGUAGE_POP: &[LiveId] = ids!(navbar.language_select);
const LANGUAGE_BUTTON: &[LiveId] = ids!(navbar.language_select.trigger_button);
const ACCENT_POP: &[LiveId] = ids!(navbar.accent_select);
const ACCENT_BUTTON: &[LiveId] = ids!(navbar.accent_select.trigger_button);
const LAYOUT_POP: &[LiveId] = ids!(arrangement.popup);
const SETTINGS_CLOSE: &[LiveId] = ids!(chart_settings.close);
const THING_CLOSE: &[LiveId] = ids!(thing_settings.close);
const THING_CARD: &[LiveId] = ids!(thing_settings.content);
const INTERVAL_POP: &[LiveId] = ids!(interval_pick.popup);
const KIND_POP: &[LiveId] = ids!(kind_pick.popup);
const LAYOUT_CHOICES: [&[LiveId]; 10] = [
    ids!(choice_0),
    ids!(choice_1),
    ids!(choice_2),
    ids!(choice_3),
    ids!(choice_4),
    ids!(choice_5),
    ids!(choice_6),
    ids!(choice_7),
    ids!(choice_8),
    ids!(choice_9),
];

/// Where one beat of Zoni's pointer goes.
#[derive(Clone, Copy, Debug)]
enum Aim {
    Widget(&'static [LiveId]),
    /// A row of the menu in a popover.
    Row(&'static [LiveId], LiveId),
    /// Something in a popover.
    Inside(&'static [LiveId], &'static [LiveId]),
    /// The first rows of a list.
    Top(&'static [LiveId]),
    /// The chart the step is about.
    Chart,
    /// The workspace "+" (true) or the open workspace's tab.
    Tab(bool),
    /// One workspace's tab, or its close x (true).
    Workspace(zt_application::workspaces::WorkspaceId, bool),
    /// A cell of the layout board.
    Cell(usize, usize),
    /// A widget in the pane of the step's chart.
    Pane(&'static [LiveId]),
    /// A row of the menu a right click on the chart opens.
    PaneMenu(LiveId),
    /// A row of one of the pickers of the step's chart, such as its timeframe.
    PaneRow(&'static [LiveId], LiveId),
    /// Chart settings: a layer on its strip, a section tab, the row of a key, the time zone
    /// row, a timeframe button.
    SettingsLevel(Level),
    SettingsTab(Section),
    SettingsKey(SettingKey),
    SettingsPicker,
    SettingsZone,
    SettingsBar(Timeframe),
    /// The Indicators menu: its search (`find`), a row to add (`all`) or one on the chart
    /// (`mine`).
    Indicators(LiveId, Option<LiveId>),
    /// The button of the Indicators menu of the step's chart.
    StudyButton,
}

/// What the pointer's tap does, the way the person's own press would.
#[derive(Clone, Debug)]
enum Deed {
    Open(&'static [LiveId]),
    Close(&'static [LiveId]),
    /// Makes the step's chart the active one.
    Focus,
    Search(String),
    Do,
    DoClose(&'static [LiveId]),
    DoCloseSearch,
    /// Adds a workspace; `true` when that is the whole step.
    AddTab(bool),
    /// Types a workspace name into the open tab, one letter at a time.
    TypeName(String),
    /// Ends the typing and renames the open workspace.
    DoName(String),
    /// Presses on a board cell to start drawing a chart.
    BoardPress(usize, usize),
    /// Lets go on a board cell: one chart is drawn.
    BoardRelease(usize, usize),
    /// Opens the Pine editor empty, for the chart of the step.
    PineOpen,
    /// A right click on the code: its menu opens under the pointer.
    CodeMenu,
    /// A row of the code menu; a paste brings the script.
    CodePick(LiveId, Option<String>),
    /// Presses the editor's Check; the step's outcome is what the engine says.
    PineCheck(String),
    /// A right click on the chart: its menu opens under the pointer.
    ChartMenu,
    /// Opens Chart settings for the step's chart.
    OpenSettings,
    SettingsGo(Level, Section),
    /// The colour picker of a key opens under its swatch.
    PickStart(SettingKey),
    PickStop,
    CloseSettings,
    /// One timeframe on or off the toolbar.
    ToggleBar(Timeframe),
    IndicatorsOpen,
    /// Types in the Indicators search, one letter at a time.
    IndicatorSearch(String),
    /// Does the step and closes the Indicators menu.
    DoCloseIndicators,
    /// Opens the settings window of an indicator on the chart.
    IndicatorSettings(String),
    CloseThing,
    /// The layer of Chart settings only, from its strip.
    SettingsLevel(Level),
    /// Folds the chat to the round Zoni.
    FoldPanel,
    /// Presses the Pine editor's Apply once the script compiled.
    PineApply,
    /// Closes the Pine editor before interacting with the chart beneath it.
    PineClose,
    /// Scrolls and zooms the target chart to a time/price window.
    FocusViewport(FocusArea),
    /// Opens a picker of the step's chart.
    PaneOpen(&'static [LiveId]),
    /// Does the step and closes that picker.
    PaneDoClose(&'static [LiveId]),
}

/// Where Zoni types.
#[derive(Clone, Copy)]
enum Typed {
    Search,
    Tab,
    Indicator,
}

#[derive(Clone, Debug)]
struct Beat {
    aim: Aim,
    deed: Deed,
}

fn beat(aim: Aim, deed: Deed) -> Beat {
    Beat { aim, deed }
}

/// Snapshot of the target chart when a draw/focus step starts, to reject stale proposals.
#[derive(Clone, Debug, PartialEq, Eq)]
struct TargetStamp {
    workspace_id: zt_application::workspaces::WorkspaceId,
    place: usize,
    symbol: String,
    timeframe: Timeframe,
    kind: ChartKind,
}

/// The steps under way and where the pointer is.
pub struct AiRun {
    steps: VecDeque<(String, Command)>,
    /// Resolved display label for the current step (captured before execution, e.g. before removing an indicator).
    step_label: Option<String>,
    /// Target chart stamp for stale-proposal detection on draw/edit/focus commands.
    target_stamp: Option<TargetStamp>,
    /// Active multi-cursor live drawing state machine for `Command::Draw`.
    draw_motion: Option<draw_motion::DrawMotion>,
    /// Monotonic timestamp when the current step began (enforces `STEP_TIMEOUT_SECS`).
    step_started: Option<f64>,
    /// The beats of the step in hand.
    beats: VecDeque<Beat>,
    outcome: Option<Result<String, String>>,
    from: DVec2,
    to: DVec2,
    started: Option<f64>,
    /// The beat in hand was done (at the tap).
    done: bool,
    /// All steps are done: the pointer fades.
    ending: bool,
    /// Since when no step has been waiting; more may come before Zoni tidies up.
    idle: Option<f64>,
    /// The last beats close what the steps left open.
    tidying: bool,
    /// The chat folds to the round Zoni before the first step, and opens after the last.
    fold: bool,
    unfold: bool,
    /// Last monotonic timestamp an animation frame ticked (detects hidden/throttled browser tab).
    last_frame_at: f64,
    /// Timer fallback so mutating MCP steps still complete promptly if `NextFrame` is paused.
    bg_kick: Timer,
}

fn ease(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        2.0 * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(2) / 2.0
    }
}

/// The board places of a grid or a drawn layout.
fn layout_blocks(layout: &AiLayout) -> Vec<zt_core::layout::arrangement::Block> {
    match layout {
        AiLayout::Grid { columns, rows } => grid_blocks(*columns, *rows, 0)
            .into_iter()
            .map(|(block, _)| block)
            .collect(),
        AiLayout::Blocks(blocks) => blocks.clone(),
        AiLayout::Preset(_) => Vec::new(),
    }
}

mod beats;
mod calls;
mod chart_settings;
mod cursor;
pub(super) mod desk;
mod draw_motion;
mod execute;
mod panel;
mod pine;
mod reads;
mod run;
