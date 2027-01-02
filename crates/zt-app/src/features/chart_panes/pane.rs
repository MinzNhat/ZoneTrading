//! One chart with everything that belongs to it alone: its two upper corners while several are
//! shown, the corner of the axes, the menu of the right mouse button, and what is wrong.
use crate::features::{
    chart::{BenchReport, CandleChart, ChartAction, PRICE_AXIS, TIME_AXIS, ZONE_WIDTH},
    chart_controls::{chart_entries, picked_zone, zone_entries, MenuPickerWidgetExt},
    drawings::{
        drawing_entries, BarAction, DrawingBarWidgetExt, DrawingTreeWidgetExt, TemplateAction,
        TreeAction, TreeState, WordsAction, WordsEditorWidgetExt,
    },
    indicators::{IndicatorAction, IndicatorMenuWidgetExt},
};
use crate::i18n::{Locale, Message};
use makepad_widgets::{popover::PopoverWidgetExt, *};
use zt_application::chart_settings::Look;
use zt_core::drawings::settings::Page;
use zt_core::drawings::templates::Change as LookChange;
use zt_core::drawings::Kind;
use zt_core::drawings::Mutation;
use zt_core::drawings::Tool;
use zt_core::market::symbols::display_name;
use zt_core::market::BarTimeframes;
use zt_core::market::ChartKind;
use zt_core::market::Timeframe;
use zt_core::time::session::Market;
use zt_core::time::time_zone;
use zt_studies::market::ict::engine::SideCandles;
use zt_studies::Change;
use zt_studies::Indicator;
use zt_ui::{
    components::{
        Icon, MenuEntry, MenuItem, ZtButtonWidgetExt, ZtButtonWidgetRefExt, ZtDateTimeAction,
        ZtDateTimeWidgetRefExt, ZtLoaderWidgetExt, ZtMenuWidgetRefExt, ZtNotch, NOTCH_HEIGHT,
    },
    tokens::Palette,
};

/// How much lower a corner's buttons are than the notch itself.
const AROUND_BUTTON: f64 = 9.0;

/// Candles that come sooner than this show without the logo in between.
const LOADER_SECONDS: f64 = 0.15;

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.ChartPaneBase = #(ChartPane::register_widget(vm))
        mod.widgets.ChartPane = set_type_default() do mod.widgets.ChartPaneBase{
            width: Fill height: Fill
            flow: Down
            View{
                width: Fill height: Fill
                flow: Overlay
                chart := CandleChart{ width: Fill height: Fill margin: Inset{top: 1} }
                chart_popup := ZtPopover{
                    trigger: Manual
                    offset: 0
                    content := ZtPanel{
                        width: 230
                        padding: 4
                        surface: Surface.Card
                        edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                        radius: 6
                        chart_menu := ZtMenu{ row_height: 28 padding_x: 8 }
                    }
                }
                View{
                    width: Fill height: Fill
                    flow: Down
                    // Below the prices of the candle and the corners of a small chart.
                    padding: Inset{top: 42 right: #(PRICE_AXIS)}
                    align: Align{x: 0.5 y: 0.0}
                    drawing_bar := DrawingBar{}
                }
                go_to := ZtPopover{
                    trigger: Manual
                    offset: 0
                    content := ZtPanel{
                        width: 276
                        padding: 10
                        surface: Surface.Card
                        edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                        radius: 8
                        go_to_picker := ZtDateTime{}
                    }
                }
                words_editor := WordsEditor{}
                tree := DrawingTree{}
                // Over the place where the two axes meet, as wide as the prices.
                axes := View{
                    width: Fill height: Fill
                    align: Align{x: 1.0 y: 1.0}
                    View{
                        width: Fit height: #(TIME_AXIS)
                        flow: Right
                        align: Align{x: 0.0 y: 0.5}
                        ZtPanel{ width: 1 height: 14 edges: Inset{left: 1} }
                        zone := ZtPopover{
                            placement: TopEnd
                            zone_button := ZtButton{ width: #(ZONE_WIDTH) height: 24 size: 10 padding_x: 0 weight: Weight.Regular tone: Tone.Muted }
                            content := ZtPanel{
                                width: 230
                                padding: 4
                                surface: Surface.Card
                                edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                                radius: 6
                                zone_menu := ZtMenu{ row_height: 28 padding_x: 8 reserve: 240 }
                            }
                        }
                        View{
                            width: #(PRICE_AXIS) height: Fill
                            align: Align{x: 0.5 y: 0.5}
                            settings_button := ZtIconButton{ width: 24 height: 24 icon: IconName.Bolt icon_stroke: 1.5 radius: 4 tone: Tone.Muted touch_margin: Inset{top: 10 bottom: 10 left: 10 right: 10} }
                        }
                    }
                }
                // The chart's own error, as the old app's alert card: it leaves once the chart loads.
                problem := View{
                    visible: false
                    width: Fill height: Fill
                    padding: 12
                    align: Align{x: 0.5 y: 0.45}
                    ZtPanel{
                        width: 336 height: Fit
                        flow: Right spacing: 9
                        padding: 10
                        surface: Surface.Card
                        edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                        radius: 6
                        ZtPanel{
                            width: 26 height: 26
                            radius: 5
                            surface: Surface.Error
                            align: Align{x: 0.5 y: 0.5}
                            ZtIcon{ icon: IconName.CircleAlert width: 15 height: 15 tone: Tone.Error }
                        }
                        View{
                            width: Fill height: Fit
                            flow: Down spacing: 3
                            problem_title := ZtLabel{ width: Fill size: 11 weight: Weight.Semibold }
                            problem_text := ZtLabel{ width: Fill size: 11 tone: Tone.Muted wrap: true }
                            View{
                                width: Fill height: Fit
                                flow: Right spacing: 6
                                margin: Inset{top: 5}
                                problem_retry := ZtButton{ height: 24 radius: 4 padding_x: 8 size: 10.5 variant: ButtonVariant.Outline icon: IconName.RotateCcw icon_size: 12 }
                                problem_pick := ZtButton{ height: 24 radius: 4 padding_x: 8 size: 10.5 variant: ButtonVariant.Ghost }
                            }
                        }
                    }
                }
                loader := ZtLoader{}
                // Left: which chart it is. Always shown on a chart of several.
                left_corner := ZtNotch{
                    visible: false
                    grip := View{
                        width: 16 height: 24
                        align: Align{x: 0.5 y: 0.5}
                        ZtIcon{ icon: IconName.Grip tone: Tone.Muted }
                    }
                    timeframe := MenuPicker{
                        popup.button.radius: 4
                        popup.button.tone: Tone.Foreground
                        popup.content.width: 116
                    }
                    ZtPanel{ width: 1 height: 14 margin: Inset{left: 3 right: 3} edges: Inset{left: 1} }
                    symbol_button := ZtButton{ weight: Weight.Semibold touch_margin: Inset{top: 6 bottom: 6} }
                }
                // Right: what is drawn on the chart. Small charts drop this corner first.
                View{
                    width: Fill height: Fit
                    align: Align{x: 1.0 y: 0.0}
                    right_corner := ZtNotch{
                        visible: false
                        mirrored: true
                        kind := MenuPicker{
                            popup.button.icon_size: 13
                            popup.button.radius: 4
                        }
                        indicators := IndicatorMenu{
                            compact: true
                            popup.button.width: 26
                            popup.button.padding_x: 0
                            popup.button.icon_size: 13
                            popup.button.radius: 4
                        }
                        tree_button := ZtIconButton{ width: 26 height: 24 icon: IconName.ListTree icon_size: 13 icon_stroke: 1.7 radius: 4 tone: Tone.Muted }
                        replay_join := ZtIconButton{ width: 26 height: 24 icon: IconName.History icon_size: 13 icon_stroke: 1.7 radius: 4 tone: Tone.Muted }
                        expand_button := ZtIconButton{ width: 26 height: 24 icon: IconName.Expand icon_size: 13 icon_stroke: 1.7 radius: 4 tone: Tone.Muted }
                    }
                }
            }
        }
    }
}
use dsl::script_mod as pane_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    pane_script_mod(vm);
}

/// What the person wants of one chart.
#[derive(Clone, Debug, Default)]
pub enum PaneAction {
    Search,
    /// Its Pine scripts ask for other candles.
    PineWants,
    Timeframe(Timeframe),
    Kind(ChartKind),
    Settings,
    /// A time zone, for all charts.
    Zone(String),
    Retry,
    CopyPrice(String),
    NeedHistory,
    BenchDone(BenchReport),
    Drawn(Vec<Mutation>),
    /// The tool in hand changed on this chart.
    Tool(Option<Tool>),
    /// The settings of this drawing, at this page.
    DrawingSettings(String, Page),
    /// A line that tells was drawn at this price.
    AlertSet(String),
    /// The price crossed this line, and is this now.
    Crossed(String, String),
    /// A pending order at this broker price for the order ticket: buy or sell, stop or limit.
    QuickOrder(bool, bool, String),
    /// A bracket Limit/Stop order created from a Long/Short Position drawing:
    /// `(buy, entry, sl, tp, partial_tps [(price_text, vol_pct)], be_price)`.
    PositionLimit(
        bool,
        String,
        String,
        String,
        Vec<(String, f64)>,
        Option<String>,
    ),
    /// A toast notification from a study (e.g. Volume Watch bubble alert).
    Notice(String, String),
    Problem(String, String),
    /// A Pine script that runs on but warned once.
    Warning(String, zt_pine::Problem),
    /// A position's or order's level was moved or removed on the chart.
    TradeLevel(crate::features::chart::LevelMove),
    /// Manage the orders of one chart cluster together (BE, SL / TP by price).
    ClusterSheet(Vec<crate::features::chart::TradeLevel>),
    Indicators(IndicatorAction),
    /// A template of drawings came or goes.
    Look(LookChange),
    /// A candle was chosen for the replay: when it closed.
    ReplayPicked(i64),
    ReplayJoin,
    /// Fill the room of all the charts, or give it back.
    Expand,
    /// Its time axis moved: the time at the right edge, and seconds per pixel.
    TimeView(f64, f64),
    /// A place of the quick ring was picked.
    Ring(usize),
    #[default]
    None,
}

pub struct PaneState<'a> {
    pub symbol: &'a str,
    pub timeframe: Timeframe,
    pub kind: ChartKind,
    pub look: Look,
    pub digits: Option<usize>,
    pub market: Market,
    pub loading: bool,
    pub problem: Option<Message>,
    pub server: &'a str,
    /// One of several charts: its corners hold its symbol and interval.
    pub several: bool,
    pub replay_joined: bool,
    /// It fills the room of all the charts for now.
    pub solo: bool,
    pub replay_lead: bool,
    /// A replay is running on some chart.
    pub replay_on: bool,
    pub bar: BarTimeframes,
    pub palette: Palette,
    pub locale: Locale,
    pub zone: &'a str,
}

/// How much a chart says about itself in its corners.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Room {
    #[default]
    Normal,
    Small,
    /// Only the symbol.
    Tiny,
}

impl Room {
    fn of(size: Vec2d) -> Self {
        if size.x < 160.0 || size.y < 90.0 {
            Self::Tiny
        } else if size.x < 250.0 || size.y < 140.0 {
            Self::Small
        } else {
            Self::Normal
        }
    }
}

/// What the corners were made for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Corners {
    room: Room,
    several: bool,
}

#[derive(Script, ScriptHook, Widget)]
pub struct ChartPane {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    #[rust]
    locale: Locale,
    /// The time zone and language the list was made for.
    #[rust]
    zone: (String, Option<Locale>),
    #[rust]
    corners: Option<Corners>,
    /// How wide the corners were when they were last drawn.
    #[rust]
    wide: [f64; 2],
    #[rust]
    several: bool,
    #[rust]
    loading: bool,
    #[rust]
    loader_timer: Timer,
    /// The price the menu offers to copy.
    #[rust]
    menu_price: String,
    /// Where the menu was opened, for what it opens next.
    #[rust]
    menu_at: Vec2d,
    #[rust]
    level_choices: Vec<crate::features::chart::TradeLevel>,
    #[rust]
    size: Vec2d,
    #[rust]
    timeframe: Option<Timeframe>,
    /// Whether the list of the drawings is open.
    #[rust]
    tree: bool,
}

impl ChartPane {
    fn tell(&self, cx: &mut Cx, action: PaneAction) {
        cx.widget_action(self.widget_uid(), action);
    }

    pub fn with_chart(&self, cx: &mut Cx, run: impl FnOnce(&mut Cx, &mut CandleChart)) {
        let widget = self.view.widget(cx, ids!(chart));
        if let Some(mut chart) = widget.borrow_mut::<CandleChart>() {
            run(cx, &mut chart);
        };
    }

    /// What another pane like this one is made from.
    pub fn like(&self) -> ScriptObjectRef {
        self.source.clone()
    }

    /// Where the pane can be taken to move it.
    pub fn grip(&self, cx: &Cx) -> Area {
        self.view.widget(cx, ids!(grip)).area()
    }

    pub fn show(&mut self, cx: &mut Cx, state: PaneState) {
        let locale = state.locale;
        (self.locale, self.timeframe) = (locale, Some(state.timeframe));
        let name = display_name(state.symbol);
        let problem = state
            .problem
            .map(|one| locale.connection_problem(one, state.server))
            .unwrap_or_default();
        for (id, text) in [
            (ids!(symbol_button), name),
            (ids!(problem_retry), locale.text(Message::Retry)),
            (ids!(problem_pick), locale.text(Message::PickSymbol)),
            (ids!(problem_text), problem.as_str()),
            (ids!(problem_title), locale.text(Message::ChartProblemTitle)),
        ] {
            self.view.widget(cx, id).set_text(cx, text);
        }
        for (id, visible) in [
            (ids!(left_corner), state.several),
            (ids!(problem), state.problem.is_some()),
        ] {
            self.view.widget(cx, id).set_visible(cx, visible);
        }
        self.several = state.several;
        let replay = self.view.zt_button(cx, ids!(replay_join));
        replay.set_active(cx, state.replay_joined);
        let tip = if !state.replay_on {
            Message::ReplayStartTip
        } else if state.replay_lead {
            Message::ReplayLeadTip
        } else if state.replay_joined {
            Message::ReplayLeaveTip
        } else {
            Message::ReplaySyncTip
        };
        replay.set_tooltip(cx, locale.text(tip));
        let expand = self.view.zt_button(cx, ids!(expand_button));
        let (icon, tip) = if state.solo {
            (Icon::Shrink, Message::ChartShrinkTip)
        } else {
            (Icon::Expand, Message::ChartExpandTip)
        };
        expand.update(cx, |button| {
            button.icon = icon;
            button.active = state.solo;
        });
        expand.set_tooltip(cx, locale.text(tip));
        let button = self.view.zt_button(cx, ids!(settings_button));
        button.set_tooltip(cx, locale.text(Message::ChartSettings));
        if state.several {
            let picker = self.view.menu_picker(cx, ids!(timeframe));
            picker.show_timeframe(cx, state.timeframe, state.bar, locale);
            let picker = self.view.menu_picker(cx, ids!(kind));
            let footprint = zt_studies::market::footprint::offers_footprint(state.symbol);
            picker.show_kind(cx, state.kind, footprint, locale);
        }
        self.show_loading(cx, state.loading, state.problem.is_some());
        self.with_chart(cx, |cx, chart| {
            chart.set_palette(cx, state.palette);
            chart.set_look(cx, state.look);
            chart.set_kind(cx, state.kind);
            chart.set_digits(cx, state.digits);
            chart.set_symbol_id(state.symbol);
            chart.set_symbol(cx, name, state.market, !state.several);
        });
        self.set_zone(cx, state.zone, locale);
        self.show_drawing(cx);
    }

    /// Whether the keyboard writes on the chart.
    pub fn is_typing(&self, cx: &Cx) -> bool {
        self.view.words_editor(cx, ids!(words_editor)).is_open()
    }

    /// The bar of the chosen drawing, as long as no tool is in hand.
    pub fn show_drawing(&mut self, cx: &mut Cx) {
        let mut chosen = None;
        self.with_chart(cx, |_, chart| {
            let board = chart.board();
            if board.tool().is_none() {
                chosen = board.chosen().first().map(|one| (*one).clone());
            }
        });
        let bar = self.view.drawing_bar(cx, ids!(drawing_bar));
        bar.show(cx, chosen.as_ref(), self.size.x, self.locale);
        self.show_tree(cx);
    }

    pub fn toggle_tree(&mut self, cx: &mut Cx) {
        self.tree = !self.tree;
        self.show_tree(cx);
    }

    pub fn is_tree_open(&self) -> bool {
        self.tree
    }

    fn show_tree(&mut self, cx: &mut Cx) {
        let btn = self.view.zt_button(cx, ids!(tree_button));
        btn.set_active(cx, self.tree);
        btn.set_tooltip(cx, self.locale.text(Message::ObjectTree));
        let tree = self.view.drawing_tree(cx, ids!(tree));
        if !self.tree {
            return tree.show(cx, None);
        }
        let (timeframe, locale) = (self.timeframe, self.locale);
        self.with_chart(cx, |cx, chart| {
            let (decimals, offset) = chart.decimals_shown();
            let board = chart.board();
            let state = TreeState {
                drawings: board.drawings(),
                chosen: board.chosen().iter().map(|one| one.id()).collect(),
                timeframe: timeframe.map_or("", Timeframe::as_str),
                decimals,
                offset,
                locale,
            };
            tree.show(cx, Some(state));
        });
    }

    /// Every drawing of this symbol goes; taking back brings them again.
    fn remove_all_drawings(&mut self, cx: &mut Cx) {
        self.with_chart(cx, |cx, chart| {
            chart.edit_board(cx, |board, _, _| board.clear());
        });
        self.show_tree(cx);
        self.show_drawing(cx);
    }

    fn handle_tree(&mut self, cx: &mut Cx, actions: &Actions) {
        let tree = self.view.drawing_tree(cx, ids!(tree));
        for action in tree.actions(actions) {
            if action == TreeAction::RemoveAll {
                self.remove_all_drawings(cx);
                continue;
            }
            if action == TreeAction::RemoveZoni {
                self.with_chart(cx, |cx, chart| {
                    chart.edit_board(cx, |board, _, _| {
                        let ids: Vec<String> = board
                            .drawings()
                            .iter()
                            .filter(|one| zt_assistant::analysis::is_zoni_drawing(one))
                            .map(|one| one.id().to_string())
                            .collect();
                        board.remove_ids(&ids);
                    });
                });
                self.show_tree(cx);
                self.show_drawing(cx);
                continue;
            }
            if action == TreeAction::Close {
                self.tree = false;
                self.show_tree(cx);
                continue;
            }
            let chosen_id = match &action {
                TreeAction::Choose(id) => Some(id.clone()),
                _ => None,
            };
            self.with_chart(cx, |cx, chart| {
                chart.edit_board(cx, |board, _, _| {
                    let mut flip = |id: &str, key| {
                        let on = board.get(id).is_some_and(|one| one.flag(key, false));
                        board.change(id, key, (!on).into());
                    };
                    match &action {
                        TreeAction::Choose(id) | TreeAction::Menu(id, _) => board.choose(id),
                        TreeAction::Hide(id) => flip(id, "hidden"),
                        TreeAction::Lock(id) => flip(id, "locked"),
                        TreeAction::Close
                        | TreeAction::RemoveAll
                        | TreeAction::RemoveZoni
                        | TreeAction::None => {}
                    }
                });
                if let Some(id) = chosen_id.as_deref() {
                    chart.scroll_to_drawing(cx, id);
                }
            });
            if let TreeAction::Menu(_, at) = action {
                self.open_drawing_menu(cx, at);
            }
            self.show_drawing(cx);
        }
    }

    fn type_words(&mut self, cx: &mut Cx, id: String) {
        let mut words = None;
        self.with_chart(cx, |cx, chart| {
            if let Some(drawing) = chart.board().get(&id) {
                let text = drawing.text_words().to_string();
                chart.set_live_text(cx, &id, &text);
                chart.set_live_selection(cx, (text.len(), text.len()));
                words = Some(text);
            }
        });
        if let Some(words) = words {
            let editor = self.view.words_editor(cx, ids!(words_editor));
            editor.open(cx, id, &words);
            self.show_drawing(cx);
        }
    }

    fn handle_drawings(&mut self, cx: &mut Cx, actions: &Actions) {
        let bar = self.view.drawing_bar(cx, ids!(drawing_bar));
        for action in bar.actions(actions) {
            match action {
                BarAction::Settings => {
                    self.open_settings(cx, Page::Style);
                    continue;
                }
                BarAction::PlaceLimit => {
                    let mut plan = None;
                    self.with_chart(cx, |_, chart| {
                        if let Some(drawing) = chart.board().chosen().first() {
                            if drawing.kind() == Kind::Position {
                                let (digits, _) = chart.decimals_shown();
                                let fmt_val = |v: f64| format!("{v:.digits$}");
                                let fmt =
                                    |k: &str| drawing.number(k).map(fmt_val).unwrap_or_default();
                                let buy = drawing.word("side") != Some("short");
                                let partial_tps: Vec<(String, f64)> =
                                    zt_core::drawings::position_levels::targets(drawing)
                                        .into_iter()
                                        .filter(|t| t.enabled)
                                        .map(|t| (fmt_val(t.price), t.percent.unwrap_or(30.0)))
                                        .collect();
                                let be_price =
                                    zt_core::drawings::position_levels::be_target(drawing)
                                        .filter(|b| b.enabled)
                                        .map(|b| fmt_val(b.price));
                                plan = Some((
                                    buy,
                                    fmt("price"),
                                    fmt("stopPrice"),
                                    fmt("targetPrice"),
                                    partial_tps,
                                    be_price,
                                ));
                            }
                        }
                    });
                    if let Some((buy, entry, stop, target, partial_tps, be_price)) = plan {
                        self.tell(
                            cx,
                            PaneAction::PositionLimit(
                                buy,
                                entry,
                                stop,
                                target,
                                partial_tps,
                                be_price,
                            ),
                        );
                    }
                    continue;
                }
                BarAction::Template(TemplateAction::Keep(change)) => {
                    self.tell(cx, PaneAction::Look(change));
                    continue;
                }
                _ => {}
            }
            let mut remembered: Option<(String, serde_json::Map<String, serde_json::Value>)> = None;
            let persist_style = matches!(
                action,
                BarAction::Style(_, _) | BarAction::ExtendFromCurrent(_, _)
            );
            self.with_chart(cx, |cx, chart| {
                chart.edit_board(cx, |board, ids, plane| match action {
                    BarAction::Style(key, value) => board.style(key, value),
                    BarAction::ExtendFromCurrent(enabled, bars) => {
                        board.set_current_bar_extension(enabled, bars);
                    }
                    BarAction::ShownOn(all) => board.set_chosen("visibleTimeframes", all),
                    BarAction::Words => {
                        let id = board.chosen().first().map(|one| one.id().to_string());
                        board.edit_text(&id.unwrap_or_default());
                    }
                    BarAction::Lock => {
                        let locked = board.chosen().iter().all(|one| one.is_locked());
                        board.set_locked(!locked);
                    }
                    BarAction::Alert => board.toggle_alert(),
                    BarAction::Copy => {
                        board.duplicate(plane, ids);
                    }
                    BarAction::Delete => {
                        board.delete();
                    }
                    BarAction::Template(TemplateAction::Dress(style)) => {
                        let id = board.chosen().first().map(|one| one.id().to_string());
                        board.dress(&id.unwrap_or_default(), style.as_ref(), plane);
                    }
                    BarAction::Template(_)
                    | BarAction::Settings
                    | BarAction::PlaceLimit
                    | BarAction::None => {}
                });
                if persist_style {
                    if let Some(one) = chart.board().chosen().first() {
                        if let Some(tool) = Tool::made(one) {
                            remembered = Some((
                                tool.id.to_string(),
                                zt_core::drawings::templates::look(one),
                            ));
                        }
                    }
                }
            });
            if let Some((tool_id, style)) = remembered {
                self.tell(
                    cx,
                    PaneAction::Look(LookChange::Default(
                        tool_id,
                        serde_json::Value::Object(style),
                    )),
                );
            }
        }
        let editor = self.view.words_editor(cx, ids!(words_editor));
        for action in editor.actions(actions) {
            match action {
                WordsAction::Live(id, words, selection) => {
                    self.with_chart(cx, |cx, chart| {
                        chart.set_live_text(cx, &id, &words);
                        chart.set_live_selection(cx, selection);
                    });
                }
                WordsAction::Done(id, words) => {
                    self.with_chart(cx, |cx, chart| {
                        chart.edit_board(cx, |board, _, _| board.set_text(&id, &words));
                    });
                    self.show_drawing(cx);
                }
                WordsAction::Cancel(_) => {
                    self.with_chart(cx, |cx, chart| chart.clear_live_text(cx));
                    self.show_drawing(cx);
                }
                WordsAction::None => {}
            }
        }
    }

    /// The kind and the name of the chosen drawing.
    fn chosen(&mut self, cx: &mut Cx) -> Option<(Kind, String)> {
        let mut found = None;
        self.with_chart(cx, |_, chart| {
            let chosen = chart.board().chosen();
            found = chosen.first().map(|one| (one.kind(), one.id().to_string()));
        });
        found
    }

    fn open_settings(&mut self, cx: &mut Cx, page: Page) {
        if let Some((_, id)) = self.chosen(cx) {
            self.tell(cx, PaneAction::DrawingSettings(id, page));
        }
    }

    fn pick_for_drawing(&mut self, cx: &mut Cx, picked: LiveId) {
        self.with_chart(cx, |cx, chart| {
            chart.edit_board(cx, |board, ids, plane| match picked {
                live_id!(duplicate) => {
                    board.duplicate(plane, ids);
                }
                live_id!(alert) => board.toggle_alert(),
                live_id!(front) => board.raise(true),
                live_id!(back) => board.raise(false),
                live_id!(lock) => {
                    let locked = board.chosen().iter().all(|one| one.is_locked());
                    board.set_locked(!locked);
                }
                live_id!(delete) => {
                    board.delete();
                }
                _ => {}
            });
        });
    }

    /// Small charts hide secondary corner buttons, while keeping every pane's header the same height.
    fn fit_corners(&mut self, cx: &mut Cx, size: Vec2d) {
        let corners = Corners {
            room: Room::of(size),
            several: self.several,
        };
        self.tell_corners(cx, corners);
        if self.corners == Some(corners) {
            return;
        }
        self.corners = Some(corners);
        let small = corners.room != Room::Normal;
        let tall = NOTCH_HEIGHT;
        let says = corners.several && corners.room != Room::Tiny;
        for (id, visible) in [
            (ids!(right_corner), says),
            (ids!(kind), !small),
            (ids!(indicators), !small),
        ] {
            self.view.widget(cx, id).set_visible(cx, visible);
        }
        let around = if small { 4.0 } else { 5.0 };
        for id in [ids!(left_corner), ids!(right_corner)] {
            let corner = self.view.widget(cx, id);
            if let Some(mut corner) = corner.borrow_mut::<ZtNotch>() {
                corner.set_shape(tall, around, 2.0);
            };
        }
        let button = self.view.zt_button(cx, ids!(symbol_button));
        button.update(cx, |button| {
            button.set_height(tall - AROUND_BUTTON);
            button.padding_x = if small { 4.0 } else { 6.0 };
            button.size = 11.0;
        });
        for (id, wide) in [
            (ids!(timeframe), 32.0),
            (ids!(kind), 26.0),
            (ids!(indicators), 26.0),
        ] {
            let button = self.view.widget(cx, id).zt_button(cx, ids!(popup.button));
            button.update(cx, |button| {
                button.set_width(if small { wide - 2.0 } else { wide });
                button.set_height(tall - AROUND_BUTTON);
                button.size = 11.0;
            });
        }
    }

    /// `all` in the list of this chart, and `shown` on it.
    pub fn show_indicators(
        &mut self,
        cx: &mut Cx,
        all: &[Indicator],
        shown: Vec<Indicator>,
        locale: Locale,
    ) {
        self.with_chart(cx, |cx, chart| {
            chart.set_locale(cx, locale);
            chart.set_indicators(cx, shown);
        });
        let menu = self.view.indicator_menu(cx, ids!(indicators));
        menu.show(cx, all, locale);
    }

    /// Candles the studies of this chart read besides its own.
    /// Candles its Pine scripts ask for: see [`CandleChart::pine_wants`].
    pub fn pine_wants(&self, cx: &mut Cx) -> Vec<(String, i64)> {
        let mut found = Vec::new();
        self.with_chart(cx, |_, chart| found = chart.pine_wants());
        found
    }

    pub fn set_side(&mut self, cx: &mut Cx, side: SideCandles) {
        self.with_chart(cx, |cx, chart| chart.set_side(cx, side));
    }

    pub fn focus_area_animated(
        &mut self,
        cx: &mut Cx,
        from_time: f64,
        to_time: f64,
        low: Option<f64>,
        high: Option<f64>,
        duration: f64,
    ) {
        self.with_chart(cx, |cx, chart| {
            chart.focus_area_animated(cx, from_time, to_time, low, high, duration);
        });
    }

    pub fn is_viewport_animating(&self, cx: &mut Cx) -> bool {
        let mut busy = false;
        self.with_chart(cx, |_, chart| busy = chart.is_viewport_animating());
        busy
    }

    pub fn is_user_interacting(&self, cx: &mut Cx) -> bool {
        let mut busy = false;
        self.with_chart(cx, |_, chart| busy = chart.is_user_interacting());
        busy
    }

    pub fn dpi(&self, cx: &mut Cx) -> f64 {
        let mut dpi = 1.0;
        self.with_chart(cx, |_, chart| dpi = chart.dpi());
        dpi
    }

    pub fn plot_rect(&self, cx: &mut Cx) -> Rect {
        let mut r = Rect::default();
        self.with_chart(cx, |_, chart| r = chart.plot_rect());
        r
    }

    pub fn points_in_view(&self, cx: &mut Cx, points: &[(f64, f64)], margin_frac: f64) -> bool {
        let mut inside = false;
        self.with_chart(cx, |_, chart| {
            inside = chart.points_in_view(points, margin_frac);
        });
        inside
    }

    pub fn screen_point_in_plot(
        &self,
        cx: &mut Cx,
        time: f64,
        price: f64,
        margin: f64,
    ) -> Option<DVec2> {
        let mut found = None;
        self.with_chart(cx, |_, chart| {
            found = chart.screen_point_in_plot(time, price, margin);
        });
        found
    }

    pub fn set_zoni_previews(&mut self, cx: &mut Cx, previews: Vec<zt_core::drawings::Drawing>) {
        self.with_chart(cx, |cx, chart| chart.set_zoni_previews(cx, previews));
    }

    pub fn synthetic_draw_down(&mut self, cx: &mut Cx, abs: DVec2) -> bool {
        let mut taken = false;
        self.with_chart(cx, |cx, chart| taken = chart.synthetic_draw_down(cx, abs));
        taken
    }

    pub fn synthetic_draw_move(&mut self, cx: &mut Cx, abs: DVec2) {
        self.with_chart(cx, |cx, chart| chart.synthetic_draw_move(cx, abs));
    }

    pub fn synthetic_draw_up(&mut self, cx: &mut Cx, abs: DVec2) -> Option<String> {
        let mut id = None;
        self.with_chart(cx, |cx, chart| id = chart.synthetic_draw_up(cx, abs));
        self.show_drawing(cx);
        id
    }

    pub fn cancel_synthetic_draw(&mut self, cx: &mut Cx) {
        self.with_chart(cx, |cx, chart| chart.cancel_synthetic_draw(cx));
        self.view
            .drawing_bar(cx, ids!(drawing_bar))
            .close_popovers(cx);
        self.show_drawing(cx);
    }

    pub fn drawing_bar_spot(&self, cx: &Cx, id: &[LiveId]) -> Option<Rect> {
        self.view.drawing_bar(cx, ids!(drawing_bar)).spot(cx, id)
    }

    pub fn drawing_bar_set_extend(&self, cx: &mut Cx, enabled: bool, bars: u32) {
        self.view
            .drawing_bar(cx, ids!(drawing_bar))
            .set_extend_button(cx, enabled, bars);
    }

    pub fn drawing_bar_set_extend_input(&self, cx: &mut Cx, text: &str, focus: bool) {
        self.view
            .drawing_bar(cx, ids!(drawing_bar))
            .set_extend_input_text(cx, text, focus);
    }

    pub fn refresh_drawing_bar(&mut self, cx: &mut Cx) {
        self.show_drawing(cx);
    }

    pub fn drawing_bar_open_colour(&self, cx: &mut Cx) {
        self.view
            .drawing_bar(cx, ids!(drawing_bar))
            .open_colour_popover(cx);
    }

    pub fn drawing_bar_colour_picker_spot(&self, cx: &Cx) -> Option<Rect> {
        self.view
            .drawing_bar(cx, ids!(drawing_bar))
            .colour_picker_spot(cx)
    }

    pub fn drawing_bar_apply_colour_and_close(&self, cx: &mut Cx, hex: &str) {
        self.view
            .drawing_bar(cx, ids!(drawing_bar))
            .apply_colour_and_close(cx, hex);
    }

    pub fn drawing_bar_open_popover(&self, cx: &mut Cx, pop_id: &[LiveId], btn_id: &[LiveId]) {
        self.view
            .drawing_bar(cx, ids!(drawing_bar))
            .open_popover(cx, pop_id, btn_id);
    }

    pub fn drawing_bar_popover_spot(
        &self,
        cx: &Cx,
        pop_id: &[LiveId],
        child_id: &[LiveId],
    ) -> Option<Rect> {
        self.view
            .drawing_bar(cx, ids!(drawing_bar))
            .popover_content_spot(cx, pop_id, child_id)
    }

    pub fn drawing_bar_close_popover(&self, cx: &mut Cx, pop_id: &[LiveId]) {
        self.view
            .drawing_bar(cx, ids!(drawing_bar))
            .close_popover(cx, pop_id);
    }

    pub fn drawing_bar_close_popovers(&self, cx: &mut Cx) {
        self.view
            .drawing_bar(cx, ids!(drawing_bar))
            .close_popovers(cx);
    }

    pub fn drawing_bar_apply_text_colour_and_close(&self, cx: &mut Cx, hex: &str) {
        self.view
            .drawing_bar(cx, ids!(drawing_bar))
            .apply_text_colour_and_close(cx, hex);
    }

    pub fn drawing_bar_set_text_size_input(&self, cx: &mut Cx, text: &str, focus: bool) {
        self.view
            .drawing_bar(cx, ids!(drawing_bar))
            .set_text_size_input(cx, text, focus);
    }

    pub fn set_synthetic_marquee(&mut self, cx: &mut Cx, rect: Option<(DVec2, DVec2)>) {
        self.with_chart(cx, |cx, chart| chart.synthetic_marquee(cx, rect));
    }

    pub fn close_inline_words_silent(&mut self, cx: &mut Cx) {
        self.view
            .words_editor(cx, ids!(words_editor))
            .close_silent(cx);
    }

    pub fn open_inline_words(&mut self, cx: &mut Cx, id: String, initial: &str) {
        self.with_chart(cx, |cx, chart| chart.set_live_text(cx, &id, initial));
        self.view
            .words_editor(cx, ids!(words_editor))
            .open_silent(cx, id, initial);
    }

    pub fn update_inline_words(&mut self, cx: &mut Cx, id: &str, text: &str) {
        self.with_chart(cx, |cx, chart| chart.set_live_text(cx, id, text));
        self.view
            .words_editor(cx, ids!(words_editor))
            .type_in(cx, text);
    }

    /// Ends the inline editing Zoni typed into, keeping its words on the drawing.
    pub fn commit_inline_words(&mut self, cx: &mut Cx) {
        self.view.words_editor(cx, ids!(words_editor)).commit(cx);
    }

    pub fn visible_bounds(&self, cx: &mut Cx) -> Option<(i64, i64, f64, f64)> {
        let mut found = None;
        self.with_chart(cx, |_, chart| found = chart.visible_bounds());
        found
    }

    pub fn indicator_tails(&self, cx: &mut Cx) -> Vec<serde_json::Value> {
        let mut found = Vec::new();
        self.with_chart(cx, |_, chart| found = chart.indicator_tails());
        found
    }

    pub fn visible_candles(&self, cx: &mut Cx) -> Vec<zt_core::market::Candle> {
        let mut found = Vec::new();
        self.with_chart(cx, |_, chart| found = chart.visible_candles());
        found
    }

    pub fn footprint_summary(&self, cx: &mut Cx, most: usize) -> Vec<(i64, f64, f64, Option<f64>)> {
        let mut found = Vec::new();
        self.with_chart(cx, |_, chart| found = chart.footprint_summary(most));
        found
    }

    pub fn board_drawings(&self, cx: &mut Cx) -> Vec<zt_core::drawings::Drawing> {
        let mut found = Vec::new();
        self.with_chart(cx, |_, chart| found = chart.board().drawings().to_vec());
        found
    }

    pub fn replay_cursor(&self, cx: &mut Cx) -> Option<i64> {
        let mut found = None;
        self.with_chart(cx, |_, chart| found = chart.replay_until());
        found
    }

    /// What the corners cover of the chart.
    fn tell_corners(&mut self, cx: &mut Cx, corners: Corners) {
        let tall = if corners.several { NOTCH_HEIGHT } else { 0.0 };
        // A tiny chart keeps only its left corner (the symbol and interval).
        let (heights, wide) = match corners.room {
            Room::Tiny => ([tall, 0.0], [self.wide[0], 0.0]),
            _ => ([tall, tall], self.wide),
        };
        self.with_chart(cx, |_, chart| chart.set_corners(heights, wide));
    }

    /// The corners are drawn after the chart, so it learns of a new width one frame later.
    fn check_corners(&mut self, cx: &mut Cx2d) {
        let wide = [ids!(left_corner), ids!(right_corner)]
            .map(|id| self.view.widget(cx, id).area().rect(cx).size.x);
        if self.several && wide != self.wide {
            self.wide = wide;
            self.with_chart(cx, |cx, chart| chart.redraw(cx));
        }
    }

    /// The logo covers the chart only while its candles are late, and fills when they come.
    fn show_loading(&mut self, cx: &mut Cx, loading: bool, failed: bool) {
        let loader = self.view.zt_loader(cx, ids!(loader));
        if loading && !self.loading {
            self.loader_timer = cx.start_timeout(LOADER_SECONDS);
        } else if !loading && self.loading {
            cx.stop_timer(self.loader_timer);
            if failed {
                loader.stop(cx);
            } else {
                loader.set_progress(1.0);
            }
        }
        self.loading = loading;
    }

    pub fn dock_rect(&self, cx: &Cx) -> Rect {
        self.view.area().rect(cx)
    }
    pub fn set_quick_dock(&mut self, cx: &mut Cx, top: bool, bottom: bool) {
        let (top, bottom) = (
            if top { 36.0 } else { 0.0 },
            if bottom { 36.0 } else { 0.0 },
        );
        if self.view.layout.padding.top != top || self.view.layout.padding.bottom != bottom {
            self.view.layout.padding.top = top;
            self.view.layout.padding.bottom = bottom;
            self.view.redraw(cx);
        }
    }

    /// The button shows the offset of now; the list also names the cities.
    fn set_zone(&mut self, cx: &mut Cx, zone: &str, locale: Locale) {
        if self.zone == (zone.to_string(), Some(locale)) {
            return;
        }
        self.zone = (zone.to_string(), Some(locale));
        let now = Cx::time_now() as i64;
        let offset = time_zone::offset(zone, now).unwrap_or_default();
        let button = self.view.zt_button(cx, ids!(zone_button));
        button.set_text(cx, &time_zone::offset_label(offset));
        button.set_tooltip(cx, locale.text(Message::TimeZone));
        let content = self.view.popover(cx, ids!(zone)).content();
        content
            .zt_menu(cx, ids!(zone_menu))
            .set_entries(cx, zone_entries(zone, locale));
        self.with_chart(cx, |cx, chart| chart.set_zone(cx, zone));
    }

    /// A widget of the pane, when it is drawn.
    pub fn spot(&self, cx: &Cx, path: &[LiveId]) -> Option<Rect> {
        let widget = self.view.widget(cx, path);
        let rect = widget.area().rect(cx);
        (widget.visible() && rect.size.x > 1.0 && rect.size.y > 1.0).then_some(rect)
    }

    /// Opens one of the pane's pickers, such as its timeframe, the way a press on it would.
    pub fn open_picker(&self, cx: &mut Cx, path: &[LiveId]) {
        let popup = self.view.menu_picker(cx, path).popover(cx, ids!(popup));
        if !popup.is_open() {
            popup.open(cx);
        }
    }

    pub fn close_picker(&self, cx: &mut Cx, path: &[LiveId]) {
        self.view
            .menu_picker(cx, path)
            .popover(cx, ids!(popup))
            .close(cx);
    }

    /// Where a row of one of the pane's open pickers is.
    pub fn picker_row(&self, cx: &mut Cx, path: &[LiveId], row: LiveId) -> Option<Rect> {
        let popup = self.view.menu_picker(cx, path).popover(cx, ids!(popup));
        popup.content().zt_menu(cx, ids!(menu)).place_of(cx, row)
    }

    /// The pane's own Indicators menu.
    pub fn indicator_menu(&self, cx: &Cx) -> crate::features::indicators::IndicatorMenuRef {
        self.view.indicator_menu(cx, ids!(indicators))
    }

    /// The chart's own menu at `at`, as a right click there opens it.
    pub fn open_chart_menu(&mut self, cx: &mut Cx, at: Vec2d) {
        self.open_menu(cx, at, None, false);
    }

    pub fn close_chart_menu(&mut self, cx: &mut Cx) {
        self.view.popover(cx, ids!(chart_popup)).close(cx);
    }

    /// Where a row of the chart's menu is, and it lit up as under the pointer.
    pub fn chart_menu_spot(&self, cx: &mut Cx, row: LiveId, lit: bool) -> Option<Rect> {
        let popup = self.view.popover(cx, ids!(chart_popup));
        if !popup.is_open() {
            return None;
        }
        let menu = popup.content().zt_menu(cx, ids!(chart_menu));
        if lit {
            menu.point(cx, Some(row));
        }
        menu.place_of(cx, row)
    }

    fn open_menu(&mut self, cx: &mut Cx, at: Vec2d, price: Option<String>, compact: bool) {
        let wanted = price.as_deref().and_then(|one| one.parse::<f64>().ok());
        let (mut above, mut drawings, mut prices_set) = (None, 0, false);
        self.with_chart(cx, |_, chart| {
            drawings = chart.board().drawings().len();
            prices_set = chart.prices_set();
            let ((quote, _), offset) = (chart.quote(), chart.decimals_shown().1);
            above = wanted
                .zip(quote)
                .map(|(at, (bid, ask))| at - offset > (bid + ask) / 2.0);
        });
        let entries = chart_entries(
            price.as_deref(),
            above,
            compact,
            drawings,
            prices_set,
            self.locale,
        );
        self.menu_price = price.unwrap_or_default();
        self.menu_at = at;
        self.open_entries(cx, at, entries);
    }

    /// A calendar where the menu was opened: the chart then shows that moment.
    fn open_go_to(&mut self, cx: &mut Cx) {
        let (days, buttons) = match self.locale {
            Locale::Vi => (
                ["T2", "T3", "T4", "T5", "T6", "T7", "CN"],
                ["Bây giờ", "Xoá", "Đi tới"],
            ),
            Locale::En => (
                ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"],
                ["Now", "Clear", "Go to"],
            ),
        };
        let popup = self.view.popover(cx, ids!(go_to));
        let picker = popup.content().zt_date_time(cx, ids!(go_to_picker));
        picker.set_words(days.map(String::from), buttons.map(String::from));
        let now = Cx::time_now() as i64;
        let local = now + time_zone::offset(&self.zone.0, now).unwrap_or(0) * 60;
        picker.show(cx, None, local.div_euclid(86_400));
        let place = Rect {
            pos: self.menu_at,
            size: dvec2(1.0, 1.0),
        };
        popup.open_at(cx, place);
    }

    fn handle_go_to(&mut self, cx: &mut Cx, actions: &Actions) {
        let popup = self.view.popover(cx, ids!(go_to));
        let picker = popup.content().zt_date_time(cx, ids!(go_to_picker));
        let Some(picked) = picker.picked(actions) else {
            return;
        };
        popup.close(cx);
        if let ZtDateTimeAction::Picked(local) = picked {
            // The calendar reads the chart's own clock.
            let offset = time_zone::offset(&self.zone.0, local).unwrap_or(0) * 60;
            let at = local - offset;
            self.with_chart(cx, |cx, chart| chart.go_to(cx, at));
        }
    }

    fn open_drawing_menu(&mut self, cx: &mut Cx, at: Vec2d) {
        let (mut entries, locale) = (Vec::new(), self.locale);
        self.with_chart(cx, |_, chart| {
            entries = drawing_entries(&chart.board().chosen(), locale);
        });
        self.open_entries(cx, at, entries);
    }

    fn open_entries(&mut self, cx: &mut Cx, at: Vec2d, entries: Vec<MenuEntry>) {
        let popup = self.view.popover(cx, ids!(chart_popup));
        let menu = popup.content().zt_menu(cx, ids!(chart_menu));
        menu.set_entries(cx, entries);
        let place = Rect {
            pos: at,
            size: dvec2(1.0, 1.0),
        };
        popup.open_at(cx, place);
    }

    fn pick_from_menu(&mut self, cx: &mut Cx, picked: LiveId) {
        if let Some(level) = self
            .level_choices
            .iter()
            .enumerate()
            .find(|(i, _)| LiveId::from_str(&format!("trade-level-{i}")) == picked)
            .map(|(_, l)| l.clone())
        {
            self.tell(
                cx,
                PaneAction::TradeLevel(crate::features::chart::LevelMove {
                    ticket: level.ticket,
                    order: level.order,
                    field: crate::features::chart::LevelField::Edit,
                    partial_id: level.partial_id,
                    price: Some(level.price),
                    draft: level.draft,
                    focus: Some(level.field),
                    remove: false,
                }),
            );
            return;
        }
        if picked == live_id!(cluster_manage) {
            let levels = self.level_choices.clone();
            self.tell(cx, PaneAction::ClusterSheet(levels));
            return;
        }
        match picked {
            live_id!(reset) => self.with_chart(cx, |cx, chart| chart.reset_view(cx)),
            live_id!(fit_prices) => self.with_chart(cx, |cx, chart| chart.fit_prices(cx)),
            live_id!(go_to_date) => self.open_go_to(cx),
            live_id!(copy) => {
                let price = self.menu_price.clone();
                self.tell(cx, PaneAction::CopyPrice(price));
            }
            live_id!(settings) => self.tell(cx, PaneAction::Settings),
            live_id!(remove_all) => self.remove_all_drawings(cx),
            live_id!(tree) => {
                self.tree = !self.tree;
                self.show_tree(cx);
            }
            live_id!(alert_here) => {
                let price = self.menu_price.parse::<f64>().ok();
                self.with_chart(cx, |cx, chart| {
                    let (_, offset) = chart.decimals_shown();
                    chart.edit_board(cx, |board, ids, plane| {
                        if let Some(price) = price {
                            board.add_alert(price - offset, plane, ids);
                        }
                    });
                });
                let price = self.menu_price.clone();
                self.tell(cx, PaneAction::AlertSet(price));
            }
            live_id!(buy_limit)
            | live_id!(sell_limit)
            | live_id!(buy_stop)
            | live_id!(sell_stop) => {
                let buy = matches!(picked, live_id!(buy_limit) | live_id!(buy_stop));
                let stop = matches!(picked, live_id!(buy_stop) | live_id!(sell_stop));
                let mut price = self.menu_price.clone();
                self.with_chart(cx, |_, chart| {
                    let (digits, offset) = chart.decimals_shown();
                    if let Ok(shown) = price.parse::<f64>() {
                        price = format!("{:.*}", digits, shown - offset);
                    }
                });
                self.tell(cx, PaneAction::QuickOrder(buy, stop, price));
            }
            live_id!(drawing_settings) => self.open_settings(cx, Page::Style),
            _ => self.pick_for_drawing(cx, picked),
        }
    }

    fn handle_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        for (id, action) in [
            (ids!(symbol_button), PaneAction::Search),
            (ids!(problem_pick), PaneAction::Search),
            (ids!(problem_retry), PaneAction::Retry),
            (ids!(settings_button), PaneAction::Settings),
            (ids!(replay_join), PaneAction::ReplayJoin),
            (ids!(expand_button), PaneAction::Expand),
        ] {
            if self.view.zt_button(cx, id).clicked(actions) {
                self.tell(cx, action);
            }
        }
        if self.view.zt_button(cx, ids!(tree_button)).clicked(actions) {
            self.toggle_tree(cx);
        }
        let picker = self.view.menu_picker(cx, ids!(timeframe));
        if let Some(timeframe) = picker.picked_timeframe(cx, actions) {
            self.tell(cx, PaneAction::Timeframe(timeframe));
        }
        let picker = self.view.menu_picker(cx, ids!(kind));
        if let Some(kind) = picker.picked_kind(cx, actions) {
            self.tell(cx, PaneAction::Kind(kind));
        }
        let popup = self.view.popover(cx, ids!(zone));
        let menu = popup.content().zt_menu(cx, ids!(zone_menu));
        if let Some(picked) = menu.selected(actions) {
            popup.close(cx);
            if let Some(zone) = picked_zone(picked) {
                self.tell(cx, PaneAction::Zone(zone));
            }
        }
        self.handle_go_to(cx, actions);
        let popup = self.view.popover(cx, ids!(chart_popup));
        let menu = popup.content().zt_menu(cx, ids!(chart_menu));
        if let Some(picked) = menu.selected(actions) {
            popup.close(cx);
            self.pick_from_menu(cx, picked);
        }
        let menu = self.view.indicator_menu(cx, ids!(indicators));
        for action in menu.actions(actions) {
            self.tell(cx, PaneAction::Indicators(action));
        }
        self.handle_drawings(cx, actions);
        self.handle_tree(cx, actions);
        let chart = self.view.widget(cx, ids!(chart)).widget_uid();
        for action in actions.filter_widget_actions_cast::<ChartAction>(chart) {
            match action {
                ChartAction::NeedHistory => self.tell(cx, PaneAction::NeedHistory),
                ChartAction::TimeView(right, seconds) => {
                    self.tell(cx, PaneAction::TimeView(right, seconds));
                }
                ChartAction::Menu(at, price) => self.open_menu(cx, at, price, false),
                ChartAction::PriceMenu(at, price) => self.open_menu(cx, at, Some(price), true),
                ChartAction::LevelCluster(at, levels) => {
                    let mut tickets: Vec<(i64, bool)> =
                        levels.iter().map(|l| (l.ticket, l.order)).collect();
                    tickets.sort_unstable();
                    tickets.dedup();
                    let manage = match self.locale {
                        Locale::Vi => format!("Quản lý cụm ({} lệnh)", tickets.len()),
                        Locale::En => format!("Manage cluster ({} orders)", tickets.len()),
                    };
                    let mut entries = vec![
                        MenuEntry::Row(MenuItem::new(
                            live_id!(cluster_manage),
                            Icon::Layers,
                            manage,
                        )),
                        MenuEntry::Separator,
                    ];
                    entries.extend(levels.iter().enumerate().map(|(i, l)| {
                        MenuEntry::Row(MenuItem::new(
                            LiveId::from_str(&format!("trade-level-{i}")),
                            Icon::None,
                            l.title.clone(),
                        ))
                    }));
                    self.level_choices = levels;
                    self.open_entries(cx, at, entries);
                }
                ChartAction::TradeLevel(moved) => self.tell(cx, PaneAction::TradeLevel(moved)),
                ChartAction::Ring(at) => self.tell(cx, PaneAction::Ring(at)),
                ChartAction::BenchDone(report) => self.tell(cx, PaneAction::BenchDone(report)),
                ChartAction::Drawn(changes) => {
                    self.tell(cx, PaneAction::Drawn(changes));
                    self.show_drawing(cx);
                }
                ChartAction::Tool(tool) => {
                    self.tell(cx, PaneAction::Tool(tool));
                    self.show_drawing(cx);
                }
                ChartAction::DrawingMenu(at) => self.open_drawing_menu(cx, at),
                ChartAction::Chosen => self.show_drawing(cx),
                ChartAction::Words(id) => self.type_words(cx, id),
                ChartAction::Crossed(id, price) => {
                    self.tell(cx, PaneAction::Crossed(id, price));
                }
                ChartAction::DrawingSettings(id) => {
                    self.tell(cx, PaneAction::DrawingSettings(id, Page::Style));
                }
                ChartAction::Picked(close) => self.tell(cx, PaneAction::ReplayPicked(close)),
                ChartAction::Notice(title, body) => self.tell(cx, PaneAction::Notice(title, body)),
                ChartAction::PineWants => self.tell(cx, PaneAction::PineWants),
                ChartAction::RemoveIndicator(id) => self.tell(
                    cx,
                    PaneAction::Indicators(IndicatorAction::Change(Change::Remove(id))),
                ),
                ChartAction::Problem(title, body) => {
                    self.tell(cx, PaneAction::Problem(title, body))
                }
                ChartAction::Warning(title, warning) => {
                    self.tell(cx, PaneAction::Warning(title, warning))
                }
                ChartAction::None => {}
            }
        }
    }
}

impl Widget for ChartPane {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        if self.loader_timer.is_event(event).is_some() && self.loading {
            let loader = self.view.zt_loader(cx, ids!(loader));
            loader.start(cx);
            loader.set_progress(0.6);
        }
        self.view.handle_event(cx, event, scope);
        if let Event::Actions(actions) = event {
            self.handle_actions(cx, actions);
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let size = cx.peek_walk_turtle(walk).size;
        self.size = size;
        self.fit_corners(cx, size);
        let step = self.view.draw_walk(cx, scope, walk);
        self.check_corners(cx);
        step
    }
}
