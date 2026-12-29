//! The chart settings, opened by the button in the corner of the axes. Side by side: every chart,
//! the open symbol and the open timeframe; below each other: their sections. A change shows on
//! the chart behind the dialog at once.
use super::{
    rows::{Level, Row, Section},
    SaveState,
};
use crate::features::{
    chart::theme_colour,
    chart_controls::{picked_zone, zone_entries, zone_label},
};
use crate::i18n::{Locale, Message};
use makepad_widgets::makepad_draw::event::TouchState;
use makepad_widgets::{
    modal::ModalWidgetExt, popover::PopoverWidgetExt, text_input::TextInputAction, *,
};
use zt_application::chart_settings::colour_text;
use zt_application::chart_settings::parse_colour;
use zt_application::chart_settings::Change;
use zt_application::chart_settings::ChartSettings;
use zt_application::chart_settings::Key;
use zt_application::chart_settings::Kind;
use zt_application::chart_settings::Scope as Layer;
use zt_application::chart_settings::Value;
use zt_core::market::symbols::short_name;
use zt_core::market::BarTimeframes;
use zt_core::market::Timeframe;
use zt_ui::{
    components::{
        GuideAction, GuideStep, GuideWords, Icon, MenuEntry, MenuItem, Mood, Tone, Trailing,
        ZtButtonWidgetExt, ZtChoice, ZtColourPickerWidgetExt, ZtDialogWidgetExt, ZtGuideWidgetExt,
        ZtInputWidgetExt, ZtLabelWidgetExt, ZtMenuWidgetRefExt, ZtPanel, ZtStripWidgetExt,
        ZtSwitchWidgetExt, PICKER_HEIGHT,
    },
    tokens::{rgb, Rgba, Theme},
};

/// The picker with its padding and the row under it.
const PICKER_CARD: f64 = PICKER_HEIGHT + 58.0;
/// The time zone of a device nobody changed.
const UTC: &str = "UTC";
/// In a narrower window the tabs show only their icons.
const NARROW: f64 = 640.0;

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        let Reach = Inset{top: 8 bottom: 8 left: 4 right: 4}
        let Tab = ZtButton{ width: Fill height: 28 radius: 4 padding_x: 8 gap: 7 justify: 0.0 icon_stroke: 1.7 weight: Weight.Regular tone: Tone.Muted touch_margin: Inset{top: 2 bottom: 2} }
        let Mark = View{
            width: Fill height: Fill
            align: Align{x: 1.0 y: 0.5}
            padding: Inset{right: 2}
            ZtPanel{ width: 2 height: 14 surface: Surface.Accent radius: 1 }
        }
        let Heading = ZtPanel{
            width: Fill height: 24
            margin: Inset{top: 12}
            edges: Inset{bottom: 1}
            name := ZtLabel{ width: Fill weight: Weight.Semibold }
        }
        let Interval = ZtButton{ margin: Inset{bottom: 4} width: 52 height: 28 radius: 4 padding_x: 0 variant: ButtonVariant.Outline tone: Tone.Muted weight: Weight.Regular touch_margin: Inset{top: 2 bottom: 2} }
        let Intervals = View{ width: Fill height: Fit flow: Flow.Right{wrap: true} spacing: 4 margin: Inset{top: 7} }
        let Colour = ZtButton{ width: 34 height: 24 radius: 4 variant: ButtonVariant.Outline touch_margin: Reach }
        let Pick = ZtButton{ visible: false width: 88 height: 24 radius: 4 padding_x: 8 variant: ButtonVariant.Outline weight: Weight.Regular icon_end: IconName.ChevronDown justify: 0.0 touch_margin: Reach }
        let Field = ZtField{ visible: false width: 64 height: 24 radius: 4 surface: Surface.Field spacing: 0 icon.visible: false }
        let Item = View{
            width: Fill height: Fit
            flow: Down
            heading := Heading{}
            line := ZtPanel{
                width: Fill height: 36
                flow: Right spacing: 5
                align: Align{x: 0.0 y: 0.5}
                edges: Inset{bottom: 0.5}
                View{
                    width: Fill height: Fit
                    flow: Down spacing: 1
                    label := ZtLabel{ width: Fill }
                    note := ZtLabel{ width: Fill size: 10 tone: Tone.Muted }
                }
                reset := ZtIconButton{ visible: false width: 24 height: 24 icon: IconName.Undo icon_size: 12 tone: Tone.Muted touch_margin: Reach }
                on := ZtSwitch{}
                pick_a := Pick{}
                pick_b := Pick{ width: 58 }
                number := Field{}
                words := Field{ width: 120 }
                a := Colour{}
                b := Colour{}
            }
        }
        let Entry = View{
            width: Fill height: 28
            flow: Overlay
            button := Tab{}
            mark := Mark{}
        }

        mod.widgets.ChartSettingsDialogBase = #(ChartSettingsDialog::register_widget(vm))
        mod.widgets.ChartSettingsDialog = set_type_default() do mod.widgets.ChartSettingsDialogBase{
            width: Fit height: Fit
            modal := ZtModal{
                // Light, so the chart still shows what a change does.
                bg_view.draw_bg.color: #00000066
                content := ZtDialog{
                    wide: 680 tall: 540 lowest: 540
                    flow: Overlay
                    View{
                        width: Fill height: Fill
                        flow: Down
                        ZtPanel{
                            width: Fill height: 38
                            flow: Right spacing: 7
                            padding: Inset{left: 10 right: 8}
                            align: Align{x: 0.0 y: 0.5}
                            edges: Inset{bottom: 1}
                            ZtIcon{ icon: IconName.Sliders tone: Tone.Muted stroke: 1.7 }
                            title := ZtLabel{ width: Fill size: 13 weight: Weight.Semibold }
                            guide_btn := ZtIconButton{ width: 24 height: 24 icon: IconName.Help icon_stroke: 1.7 radius: 4 tone: Tone.Muted touch_margin: Inset{top: 8 bottom: 8 left: 6 right: 6} }
                            close := ZtIconButton{ width: 24 height: 24 icon: IconName.Close icon_stroke: 1.7 radius: 4 tone: Tone.Muted touch_margin: Inset{top: 8 bottom: 8 left: 8 right: 8} }
                        }
                        ZtPanel{
                            width: Fill height: 38
                            flow: Right
                            padding: Inset{left: 6 right: 6}
                            align: Align{x: 0.0 y: 0.5}
                            edges: Inset{bottom: 1}
                            levels := ZtStrip{ height: 28 size: 11 }
                        }
                        View{
                            width: Fill height: Fill
                            flow: Right
                            sidebar := ZtPanel{
                                width: 144 height: Fill
                                flow: Down spacing: 1
                                padding: 5
                                edges: Inset{right: 1}
                                tab_0 := Entry{}
                                tab_1 := Entry{}
                                tab_2 := Entry{}
                                tab_3 := Entry{}
                                tab_4 := Entry{}
                                tab_5 := Entry{}
                                tab_6 := Entry{}
                                tab_7 := Entry{}
                                tab_8 := Entry{}
                                tab_9 := Entry{}
                                tab_10 := Entry{}
                                tab_11 := Entry{}
                                tab_12 := Entry{}
                            }
                            list := ScrollYView{
                                width: Fill height: Fill
                                flow: Down
                                fitted := View{
                                    width: Fill height: Fit
                                    flow: Down
                                    padding: Inset{left: 14 right: 14 top: 12 bottom: 12}
                                    View{
                                        width: Fill height: Fit
                                        flow: Right spacing: 6
                                        align: Align{x: 0.0 y: 0.5}
                                        section := ZtLabel{ width: Fill size: 13 weight: Weight.Semibold }
                                        section_guide := ZtIconButton{ width: 22 height: 22 icon: IconName.Help icon_size: 13 icon_stroke: 1.7 radius: 4 tone: Tone.Muted }
                                    }
                                    explain := ZtLabel{ width: Fill size: 10 tone: Tone.Muted wrap: true margin: Inset{top: 3} }
                                    row_0 := Item{}
                                    row_1 := Item{}
                                    row_2 := Item{}
                                    row_3 := Item{}
                                    row_4 := Item{}
                                    row_5 := Item{}
                                    row_6 := Item{}
                                    row_7 := Item{}
                                    row_8 := Item{}
                                    row_9 := Item{}
                                    row_10 := Item{}
                                    row_11 := Item{}
                                    row_12 := Item{}
                                    row_13 := Item{}
                                    row_14 := Item{}
                                    row_15 := Item{}
                                    row_16 := Item{}
                                    row_17 := Item{}
                                row_18 := Item{}
                                    bar := View{
                                        visible: false
                                        width: Fill height: Fit
                                        flow: Down
                                        bar_seconds := Heading{}
                                        Intervals{ tf_0 := Interval{} tf_1 := Interval{} tf_2 := Interval{} tf_3 := Interval{} }
                                        bar_minutes := Heading{}
                                        Intervals{ tf_4 := Interval{} tf_5 := Interval{} tf_6 := Interval{} tf_7 := Interval{} tf_8 := Interval{} tf_9 := Interval{} tf_10 := Interval{} tf_11 := Interval{} tf_12 := Interval{} tf_13 := Interval{} tf_14 := Interval{} }
                                        bar_hours := Heading{}
                                        Intervals{ tf_15 := Interval{} tf_16 := Interval{} tf_17 := Interval{} tf_18 := Interval{} tf_19 := Interval{} tf_20 := Interval{} tf_21 := Interval{} }
                                        bar_days := Heading{}
                                        Intervals{ tf_22 := Interval{} tf_23 := Interval{} }
                                    }
                                }
                            }
                        }
                        ZtPanel{
                            width: Fill height: 43
                            flow: Right spacing: 8
                            padding: Inset{bottom: 0.4 left: 10 right: 10}
                            align: Align{x: 0.0 y: 0.5}
                            edges: Inset{top: 1}
                            clear := ZtButton{ height: 28 radius: 4 padding_x: 6 gap: 5 icon: IconName.Undo icon_size: 13 icon_stroke: 1.7 tone: Tone.Muted touch_margin: Reach }
                            saved := ZtLabel{ width: Fill size: 10 tone: Tone.Warning justify: 1.0 }
                            done := ZtButton{ width: 60 height: 28 radius: 4 variant: ButtonVariant.Primary touch_margin: Reach }
                        }
                    }
                    choices := ZtPopover{
                        trigger: Manual
                        offset: 4
                        content := ZtPanel{
                            width: 200
                            padding: 4
                            surface: Surface.Card
                            edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                            radius: 6
                            menu := ZtMenu{ row_height: 28 padding_x: 8 reserve: 240 }
                        }
                    }
                    picker_place := View{
                        visible: false
                        width: Fill height: Fill
                        align: Align{x: 1.0 y: 0.0}
                        picker_card := ZtPanel{
                            width: 236 height: Fit
                            flow: Down spacing: 10 padding: 10
                            cursor: MouseCursor.Default
                            surface: Surface.Card
                            edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                            radius: 8
                            picker := ZtColourPicker{}
                            View{
                                width: Fill height: 28
                                flow: Right spacing: 6
                                hex := ZtField{ height: 28 radius: 5 surface: Surface.Field spacing: 0 icon.visible: false }
                                from_theme := ZtButton{ height: 28 variant: ButtonVariant.Outline padding_x: 9 }
                            }
                        }
                    }
                }
            }
            journal := ZtGuide{}
        }
    }
}
use dsl::script_mod as dialog_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    dialog_script_mod(vm);
}

/// The rows again, as paths for Zoni to point at.
const ROW_PATHS: [&[LiveId]; 18] = [
    &[ROWS[0]],
    &[ROWS[1]],
    &[ROWS[2]],
    &[ROWS[3]],
    &[ROWS[4]],
    &[ROWS[5]],
    &[ROWS[6]],
    &[ROWS[7]],
    &[ROWS[8]],
    &[ROWS[9]],
    &[ROWS[10]],
    &[ROWS[11]],
    &[ROWS[12]],
    &[ROWS[13]],
    &[ROWS[14]],
    &[ROWS[15]],
    &[ROWS[16]],
    &[ROWS[17]],
];

const ROWS: [LiveId; 19] = [
    live_id!(row_0),
    live_id!(row_1),
    live_id!(row_2),
    live_id!(row_3),
    live_id!(row_4),
    live_id!(row_5),
    live_id!(row_6),
    live_id!(row_7),
    live_id!(row_8),
    live_id!(row_9),
    live_id!(row_10),
    live_id!(row_11),
    live_id!(row_12),
    live_id!(row_13),
    live_id!(row_14),
    live_id!(row_15),
    live_id!(row_16),
    live_id!(row_17),
    live_id!(row_18),
];
const TABS: [LiveId; 13] = [
    live_id!(tab_0),
    live_id!(tab_1),
    live_id!(tab_2),
    live_id!(tab_3),
    live_id!(tab_4),
    live_id!(tab_5),
    live_id!(tab_6),
    live_id!(tab_7),
    live_id!(tab_8),
    live_id!(tab_9),
    live_id!(tab_10),
    live_id!(tab_11),
    live_id!(tab_12),
];
const COLOUR_IDS: [LiveId; 2] = [live_id!(a), live_id!(b)];
const PICK_IDS: [LiveId; 2] = [live_id!(pick_a), live_id!(pick_b)];
const PICK_WIDTH: f64 = 88.0;
const ZONE_PICK_WIDTH: f64 = 170.0;

/// What the open list chooses.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Choosing {
    Value(Key),
    Zone,
}

const BAR_HEADINGS: [(LiveId, Message); 4] = [
    (live_id!(bar_seconds), Message::GroupSeconds),
    (live_id!(bar_minutes), Message::GroupMinutes),
    (live_id!(bar_hours), Message::GroupHours),
    (live_id!(bar_days), Message::GroupDays),
];
const BAR_BUTTONS: [&[LiveId]; 24] = [
    ids!(tf_0),
    ids!(tf_1),
    ids!(tf_2),
    ids!(tf_3),
    ids!(tf_4),
    ids!(tf_5),
    ids!(tf_6),
    ids!(tf_7),
    ids!(tf_8),
    ids!(tf_9),
    ids!(tf_10),
    ids!(tf_11),
    ids!(tf_12),
    ids!(tf_13),
    ids!(tf_14),
    ids!(tf_15),
    ids!(tf_16),
    ids!(tf_17),
    ids!(tf_18),
    ids!(tf_19),
    ids!(tf_20),
    ids!(tf_21),
    ids!(tf_22),
    ids!(tf_23),
];

/// What the dialog edits: the settings of the chart that is open.
pub struct DialogState<'a> {
    pub settings: &'a ChartSettings,
    pub saved: SaveState,
    pub symbol: &'a str,
    /// Whose symbol it is: the broker, or the exchange.
    pub source: String,
    pub timeframe: Timeframe,
    /// The intervals on the bar.
    pub bar: BarTimeframes,
    pub zone: &'a str,
    pub locale: Locale,
    pub theme: Theme,
}

#[derive(Clone, Debug, Default)]
pub enum SettingsAction {
    Changed(Vec<Change>),
    Bar(BarTimeframes),
    Zone(String),
    #[default]
    None,
}

#[derive(Script, ScriptHook, Widget)]
pub struct ChartSettingsDialog {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    #[rust]
    settings: ChartSettings,
    #[rust]
    saved: SaveState,
    #[rust]
    symbol: String,
    #[rust]
    broker: String,
    #[rust]
    timeframe: Option<Timeframe>,
    #[rust]
    locale: Locale,
    #[rust]
    theme: Theme,
    #[rust]
    bar: BarTimeframes,
    #[rust]
    zone: String,
    #[rust]
    level: Level,
    #[rust]
    section: Section,
    /// The rows last shown; the fields of others are written anew.
    #[rust]
    shown: Option<(Layer, Section)>,
    #[rust]
    guide_targets: Vec<&'static [LiveId]>,
    #[rust]
    choosing: Option<Choosing>,
    /// A narrow window shows the tabs as icons.
    #[rust]
    narrow: bool,
    /// On a phone's screen: the drawing toolbar is off there until chosen.
    #[rust]
    phone: bool,
    /// The colour that is being picked.
    #[rust]
    picking: Option<Key>,
}

impl ChartSettingsDialog {
    fn layer(&self) -> Layer {
        match self.level {
            Level::General => Layer::General,
            Level::Symbol => Layer::symbol(&self.symbol),
            Level::Timeframe => Layer::pair(&self.symbol, self.timeframe_name()),
        }
    }

    fn timeframe_name(&self) -> &'static str {
        self.timeframe.map_or("", Timeframe::as_str)
    }

    /// The open symbol at the open interval.
    fn pair_name(&self) -> String {
        format!("{} · {}", short_name(&self.symbol), self.timeframe_name())
    }

    fn level_name(&self, level: Level) -> String {
        match level {
            Level::General => self.locale.text(Message::GeneralSettings).to_string(),
            Level::Symbol => short_name(&self.symbol).to_string(),
            Level::Timeframe => self.pair_name(),
        }
    }

    /// The settings the open section shows.
    fn section_keys(&self) -> Vec<Key> {
        let rows = self.section.rows().iter();
        rows.flat_map(Row::keys).collect()
    }

    /// The layers of the open chart, strongest first, and the place of the edited one.
    fn chain(&self) -> Option<(Vec<Layer>, usize)> {
        let chain = Layer::chain_for(&self.symbol, self.timeframe?);
        let at = chain.iter().position(|layer| *layer == self.layer())?;
        Some((chain, at))
    }

    fn fill(&self, message: Message, with: &str) -> String {
        self.locale.text(message).replace("{}", with)
    }

    fn layer_name(&self, layer: Option<&Layer>) -> String {
        match layer {
            None => self.locale.text(Message::LayerDefault).to_string(),
            Some(Layer::General) => self.locale.text(Message::LayerGeneral).to_string(),
            Some(Layer::Symbol(symbol)) => short_name(symbol).to_string(),
            Some(Layer::Pair(symbol, timeframe)) => format!("{} · {timeframe}", short_name(symbol)),
        }
    }

    /// The value the edited layer gives, its own or inherited.
    fn value(&self, key: Key) -> Value {
        match self.chain() {
            Some((chain, at)) => self.settings.resolve(&chain[at..], key).0,
            None => key.default_value(),
        }
    }

    fn colour(&self, key: Key) -> Rgba {
        let own = |key| self.value(key).as_str().and_then(parse_colour).map(rgb);
        own(key).unwrap_or_else(|| theme_colour(key, &self.theme.palette(), own(Key::Background)))
    }

    fn legacy_layer(&self) -> Option<Layer> {
        let canonical = self.layer();
        let raw = match self.level {
            Level::General => return None,
            Level::Symbol => Layer::Symbol(self.symbol.clone()),
            Level::Timeframe => Layer::Pair(self.symbol.clone(), self.timeframe_name()),
        };
        (raw != canonical).then_some(raw)
    }

    fn change(&mut self, cx: &mut Cx, changes: Vec<(Key, Option<Value>)>) {
        let layer = self.layer();
        let legacy = self.legacy_layer();
        let mut applied = Vec::new();
        for (key, value) in changes {
            let clearing = value.is_none();
            if let Some(one) = self.settings.set(&layer, key, value) {
                applied.push(one);
            }
            if clearing {
                if let Some(legacy_layer) = legacy.as_ref() {
                    if self.settings.own(legacy_layer, key).is_some() {
                        if let Some(one) = self.settings.set(legacy_layer, key, None) {
                            applied.push(one);
                        }
                    }
                }
            }
        }
        if !applied.is_empty() {
            cx.widget_action(self.widget_uid(), SettingsAction::Changed(applied));
            self.refresh(cx);
        }
    }

    fn refresh(&mut self, cx: &mut Cx) {
        let Some((chain, at)) = self.chain() else {
            return;
        };
        let locale = self.locale;
        let text = |message| locale.text(message);
        let name = text(self.section.name());
        let explain = match (self.level, self.section) {
            (Level::Symbol, _) => self.fill(Message::ExplainSymbol, short_name(&self.symbol)),
            (Level::Timeframe, _) => self.fill(Message::ExplainTimeframe, &self.pair_name()),
            (_, Section::Bar) => text(Message::ExplainBar).to_string(),
            (_, Section::Crosshair) => text(Message::ExplainCrosshair).to_string(),
            (_, Section::Zone) => text(Message::ExplainZone).to_string(),
            _ => text(Message::ExplainGeneral).to_string(),
        };
        let section = match self.level {
            Level::General => name.to_string(),
            Level::Symbol => {
                format!("{name} · {} · {}", short_name(&self.symbol), self.broker)
            }
            Level::Timeframe => format!("{name} · {} · {}", self.pair_name(), self.broker),
        };
        // Only said when something needs attention.
        let saved = match self.saved {
            SaveState::Waiting => text(Message::SaveWaiting),
            SaveState::Unsupported => text(Message::SaveUnsupported),
            SaveState::OnDevice | SaveState::Saved | SaveState::Saving => "",
        };
        for (id, value) in [
            (ids!(title), text(Message::ChartSettings)),
            (ids!(section), section.as_str()),
            (ids!(explain), explain.as_str()),
            (ids!(saved), saved),
            (ids!(clear), text(Message::ResetTab)),
            (ids!(done), text(Message::GuideDone)),
            (ids!(from_theme), text(Message::FromTheme)),
        ] {
            self.view.widget(cx, id).set_text(cx, value);
        }
        let levels = Level::ALL.map(|level| ZtChoice {
            label: self.level_name(level),
            ..ZtChoice::default()
        });
        let level = Level::ALL.iter().position(|level| *level == self.level);
        let strip = self.view.zt_strip(cx, ids!(levels));
        strip.show(cx, levels.to_vec(), level.unwrap_or_default());
        let sections = self.level.sections();
        for (index, id) in TABS.into_iter().enumerate() {
            let section = sections.get(index).copied();
            let tab = self.view.widget(cx, &[id]);
            tab.set_visible(cx, section.is_some());
            let open = section == Some(self.section);
            let mark = self.view.widget(cx, &[id, live_id!(mark)]);
            mark.set_visible(cx, open);
            if let Some(section) = section {
                let name = text(section.name());
                let button = self.view.zt_button(cx, &[id, live_id!(button)]);
                button.set_text(cx, if self.narrow { "" } else { name });
                button.update(cx, |button| button.icon = section.icon());
                button.set_tooltip(cx, name);
                button.set_active(cx, open);
            }
        }
        self.view
            .zt_button(cx, ids!(close))
            .set_tooltip(cx, text(Message::CloseDialog));
        let holds = |key: &Key| self.settings.own(&chain[at], *key).is_some();
        let own = self.section_keys().iter().any(holds)
            || (self.section == Section::Bar && self.bar != BarTimeframes::default())
            || (self.section == Section::Zone && self.zone != UTC);
        self.view
            .zt_button(cx, ids!(clear))
            .update(cx, |button| button.enabled = own);
        let shown = Some((self.layer(), self.section));
        let fresh = self.shown != shown;
        self.shown = shown;
        let rows = self.section.rows();
        for (index, id) in ROWS.into_iter().enumerate() {
            let row = rows.get(index);
            self.view.widget(cx, &[id]).set_visible(cx, row.is_some());
            if let Some(row) = row {
                self.refresh_row(cx, id, row, (&chain, at), fresh);
            }
        }
        self.refresh_bar(cx);
        self.refresh_picker(cx);
        self.view.redraw(cx);
    }

    fn refresh_bar(&mut self, cx: &mut Cx) {
        let open = self.section == Section::Bar;
        self.view.widget(cx, ids!(bar)).set_visible(cx, open);
        if !open {
            return;
        }
        for (id, message) in BAR_HEADINGS {
            let text = self.locale.text(message);
            let label = [id, live_id!(name)];
            self.view.widget(cx, &label).set_text(cx, text);
        }
        for (id, timeframe) in BAR_BUTTONS.into_iter().zip(Timeframe::all()) {
            let button = self.view.zt_button(cx, id);
            button.set_text(cx, timeframe.as_str());
            button.set_active(cx, self.bar.has(timeframe));
        }
    }

    fn set_bar(&mut self, cx: &mut Cx, bar: BarTimeframes) {
        self.bar = bar;
        cx.widget_action(self.widget_uid(), SettingsAction::Bar(bar));
        self.refresh(cx);
    }

    fn refresh_row(
        &mut self,
        cx: &mut Cx,
        id: LiveId,
        row: &Row,
        (chain, at): (&[Layer], usize),
        fresh: bool,
    ) {
        let holds = |layer: &Layer| {
            let mut keys = row.keys();
            keys.any(|key| self.settings.own(layer, key).is_some())
        };
        let own = holds(&chain[at]) || (row.zone && self.zone != UTC);
        let stronger = chain[..at].iter().find(|layer| holds(layer));
        let below = chain[at + 1..].iter().find(|layer| holds(layer));
        let below = self.layer_name(below);
        let (note, tone) = match (stronger, row.note) {
            (Some(_), _) => {
                let name = self.layer_name(stronger);
                (self.fill(Message::NoteOverridden, &name), Tone::Warning)
            }
            (None, Some(note)) => (self.locale.text(note).to_string(), Tone::Muted),
            (None, None) => (String::new(), Tone::Muted),
        };
        let part = |part| [id, part];
        let heading = self.view.widget(cx, &part(live_id!(heading)));
        heading.set_visible(cx, row.heading.is_some());
        if let Some(message) = row.heading {
            let name = self.view.widget(cx, &part(live_id!(name)));
            name.set_text(cx, self.locale.text(message));
        }
        let label = self.locale.text(row.label);
        let name = self.view.widget(cx, &part(live_id!(label)));
        name.set_text(cx, label);
        let line = self.view.zt_label(cx, &part(live_id!(note)));
        line.set_tone(cx, tone);
        line.set_text(cx, &note);
        line.set_visible(cx, !note.is_empty());
        let reset = self.view.zt_button(cx, &part(live_id!(reset)));
        reset.set_visible(cx, own);
        reset.set_tooltip(cx, &self.fill(Message::ResetRow, &below));

        let switch = self.view.zt_switch(cx, &part(live_id!(on)));
        switch.set_visible(cx, row.switch.is_some());
        if let Some(key) = row.switch {
            let unset = key == Key::ToolbarShown && !self.phone;
            let on = self.value(key).as_bool().unwrap_or(unset);
            switch.show(cx, on, label);
        }
        for (index, id) in COLOUR_IDS.into_iter().enumerate() {
            let key = row.colours.get(index).copied();
            let button = self.view.zt_button(cx, &part(id));
            button.set_visible(cx, key.is_some());
            let Some(key) = key else {
                continue;
            };
            let colour = self.colour(key);
            let picking = self.picking == Some(key);
            let name = format!("{label}: {}", self.locale.text(colour_name(key)));
            button.update(cx, |button| {
                button.swatch = Some(colour);
                button.active = picking;
                button.tooltip = name;
            });
        }
        for (index, id) in PICK_IDS.into_iter().enumerate() {
            let key = row.picks.get(index).copied();
            let zone = row.zone && index == 0;
            let button = self.view.zt_button(cx, &part(id));
            button.set_visible(cx, key.is_some() || zone);
            if index == 0 {
                let wide = if zone { ZONE_PICK_WIDTH } else { PICK_WIDTH };
                button.update(cx, |button| button.set_width(wide));
            }
            if let Some(key) = key {
                button.set_text(cx, &self.word(key, &self.value(key)));
            } else if zone {
                button.set_text(cx, &zone_label(&self.zone));
            }
        }
        for (id, key) in [(live_id!(number), row.number), (live_id!(words), row.words)] {
            self.view
                .widget(cx, &part(id))
                .set_visible(cx, key.is_some());
            let Some(key) = key else {
                continue;
            };
            let input = self.view.zt_input(cx, &[part(id)[0], id, live_id!(input)]);
            // Never changes a text under the user's fingers.
            if input.focused(cx) && !fresh {
                continue;
            }
            let value = self.value(key);
            let text = match value.as_str() {
                Some(text) => text.to_string(),
                None => value.as_f64().map_or(String::new(), |one| one.to_string()),
            };
            input.set_placeholder(cx, self.locale.text(Message::Automatic));
            input.set_text(cx, &text);
        }
    }

    /// A value as a list shows it.
    fn word(&self, key: Key, value: &Value) -> String {
        if let Some(word) = value.as_str() {
            return self.locale.text(word_name(word)).to_string();
        }
        match value.as_f64() {
            Some(count) if key == Key::Decimals => count.to_string(),
            Some(count) => format!("{count} px"),
            None => self.locale.text(Message::Automatic).to_string(),
        }
    }

    /// Opens the list under the button that asked for it.
    fn choose(&mut self, cx: &mut Cx, choosing: Choosing, button: Rect) {
        let entries = match choosing {
            Choosing::Zone => zone_entries(&self.zone, self.locale),
            Choosing::Value(key) => {
                let now = self.value(key);
                let row = |value: Value| {
                    let label = self.word(key, &value);
                    let mut item = MenuItem::new(value_id(&value), Icon::None, label);
                    item.active = value == now
                        || matches!((value.as_f64(), now.as_f64()), (Some(a), Some(b)) if a == b);
                    MenuEntry::Row(item.trailing(Trailing::Check))
                };
                choices(key).into_iter().map(row).collect()
            }
        };
        self.choosing = Some(choosing);
        let popup = self.view.popover(cx, ids!(choices));
        let menu = popup.content().zt_menu(cx, ids!(menu));
        menu.set_entries(cx, entries);
        popup.open_at(cx, button);
    }

    fn handle_choices(&mut self, cx: &mut Cx, actions: &Actions) {
        let popup = self.view.popover(cx, ids!(choices));
        let menu = popup.content().zt_menu(cx, ids!(menu));
        let Some(picked) = menu.selected(actions) else {
            return;
        };
        popup.close(cx);
        match self.choosing.take() {
            Some(Choosing::Zone) => {
                if let Some(zone) = picked_zone(picked) {
                    self.set_zone(cx, zone);
                }
            }
            Some(Choosing::Value(key)) => {
                let mut all = choices(key).into_iter();
                if let Some(value) = all.find(|value| value_id(value) == picked) {
                    // Automatic is not a value but the lack of one.
                    let value = Some(value).filter(|value| !value.is_null());
                    self.change(cx, vec![(key, value)]);
                }
            }
            None => {}
        }
    }

    fn set_zone(&mut self, cx: &mut Cx, zone: String) {
        self.zone = zone.clone();
        cx.widget_action(self.widget_uid(), SettingsAction::Zone(zone));
        self.refresh(cx);
    }

    fn open_section(&mut self, cx: &mut Cx, level: Level, section: Section) {
        let sections = level.sections();
        self.level = level;
        self.section = if sections.contains(&section) {
            section
        } else {
            sections[0]
        };
        self.picking = None;
        // A hidden field must not keep the keyboard.
        cx.set_key_focus(Area::Empty);
        self.refresh(cx);
    }

    fn refresh_picker(&mut self, cx: &mut Cx) {
        self.view
            .widget(cx, ids!(picker_place))
            .set_visible(cx, self.picking.is_some());
        let Some(key) = self.picking else {
            return;
        };
        let shown = self
            .colour(key)
            .iter()
            .take(3)
            .fold(0, |sum, part| sum << 8 | (part * 255.0).round() as u32);
        self.view.zt_colour_picker(cx, ids!(picker)).show(cx, shown);
        if !self.view.zt_input(cx, ids!(hex.input)).focused(cx) {
            self.view
                .widget(cx, ids!(hex.input))
                .set_text(cx, &colour_text(shown));
        }
    }

    /// Puts the picker under the button that opened it, inside the dialog.
    fn place_picker(&mut self, cx: &mut Cx, button: Rect) {
        let panel = self.view.widget(cx, ids!(content)).area().rect(cx);
        let above = button.pos.y - panel.pos.y;
        let below = above + button.size.y + 4.0;
        let room = (panel.size.y - PICKER_CARD - 8.0).max(8.0);
        let top = if below <= room {
            below
        } else {
            (above - PICKER_CARD - 4.0).clamp(8.0, room)
        };
        if let Some(mut place) = self.view.view(cx, ids!(picker_place)).borrow_mut() {
            place.layout.padding.top = top;
            place.layout.padding.right = 12.0;
        };
    }

    fn stop_picking(&mut self, cx: &mut Cx) {
        if self.picking.take().is_some() {
            // The hidden field must not keep the keyboard.
            cx.set_key_focus(Area::Empty);
            self.refresh(cx);
        }
    }

    /// The last text typed into a field, and whether the keyboard left it.
    fn typed(&self, cx: &mut Cx, id: &[LiveId], actions: &Actions) -> (Option<String>, bool) {
        let input = self.view.zt_input(cx, id).widget_uid();
        let (mut typed, mut left) = (None, false);
        for action in actions.filter_widget_actions_cast::<TextInputAction>(input) {
            match action {
                TextInputAction::Changed(text) => typed = Some(text),
                TextInputAction::KeyFocusLost => left = true,
                _ => {}
            }
        }
        (typed, left)
    }

    fn handle_rows(&mut self, cx: &mut Cx, actions: &Actions) {
        for (id, row) in ROWS.into_iter().zip(self.section.rows()) {
            let reset = self.view.zt_button(cx, &[id, live_id!(reset)]);
            if reset.clicked(actions) {
                cx.set_key_focus(Area::Empty);
                self.shown = None;
                if row.zone {
                    self.set_zone(cx, UTC.to_string());
                }
                self.change(cx, row.keys().map(|key| (key, None)).collect());
            }
            if let Some(key) = row.switch {
                let switch = self.view.zt_switch(cx, &[id, live_id!(on)]);
                if let Some(on) = switch.changed(actions) {
                    self.change(cx, vec![(key, Some(on.into()))]);
                }
            }
            for (key, part) in row.colours.iter().zip(COLOUR_IDS) {
                let button = self.view.zt_button(cx, &[id, part]);
                if button.clicked(actions) {
                    let at = button.area().rect(cx);
                    self.place_picker(cx, at);
                    self.picking = Some(*key);
                    self.refresh(cx);
                }
            }
            let zone = row.zone.then_some(Choosing::Zone);
            let picks = row.picks.iter().map(|key| Choosing::Value(*key));
            for (choosing, part) in zone.into_iter().chain(picks).zip(PICK_IDS) {
                let button = self.view.zt_button(cx, &[id, part]);
                if button.clicked(actions) {
                    let at = button.area().rect(cx);
                    self.choose(cx, choosing, at);
                }
            }
            for (part, key) in [(live_id!(number), row.number), (live_id!(words), row.words)] {
                let Some(key) = key else {
                    continue;
                };
                let field = [id, part, live_id!(input)];
                let (typed, left) = self.typed(cx, &field, actions);
                if let Some(value) = typed.and_then(|text| read_value(key, &text)) {
                    self.change(cx, vec![(key, value)]);
                }
                if left {
                    // What could not be used goes back to what is.
                    self.refresh(cx);
                }
            }
        }
    }

    fn handle_picker(&mut self, cx: &mut Cx, actions: &Actions) {
        let Some(key) = self.picking else {
            return;
        };
        let picker = self.view.zt_colour_picker(cx, ids!(picker));
        let picked = picker.changed(actions).or_else(|| {
            let text = self.typed(cx, ids!(hex.input), actions).0?;
            parse_colour(&format!("#{}", text.trim().trim_start_matches('#')))
        });
        if let Some(colour) = picked {
            self.change(cx, vec![(key, Some(colour_text(colour).into()))]);
        }
        if self.view.zt_button(cx, ids!(from_theme)).clicked(actions) {
            self.change(cx, vec![(key, Some("".into()))]);
            self.stop_picking(cx);
        }
    }
}

/// Tells the two colours of a row apart.
fn colour_name(key: Key) -> Message {
    match key {
        Key::UpBody | Key::UpBorder | Key::UpWick => Message::ColourUp,
        Key::DownBody | Key::DownBorder | Key::DownWick => Message::ColourDown,
        Key::PriceLabelGround | Key::BidGround | Key::AskGround | Key::TimeLabelGround => {
            Message::ColourGround
        }
        Key::PriceLabelText | Key::BidText | Key::AskText | Key::TimeLabelText => {
            Message::ColourText
        }
        _ => Message::Colour,
    }
}

fn word_name(word: &str) -> Message {
    match word {
        "dashed" => Message::StyleDashed,
        "dotted" => Message::StyleDotted,
        "dash-dot" => Message::StyleDashDot,
        "left" => Message::SideLeft,
        "right" => Message::SideRight,
        "top" => Message::SideTop,
        "bottom" => Message::SideBottom,
        "horizontal" => Message::Horizontal,
        "vertical" => Message::Vertical,
        "bookmap" => Message::PaletteBookmap,
        "thermal" => Message::PaletteThermal,
        "ice" => Message::PaletteIce,
        _ => Message::StyleSolid,
    }
}

/// Everything a list offers for a setting.
fn choices(key: Key) -> Vec<Value> {
    let automatic = key.default_value().is_null().then_some(Value::Null);
    match key.kind() {
        Kind::Choice(words) => words.iter().map(|word| (*word).into()).collect(),
        Kind::Integer(low, high) => {
            let numbers = (low..=high).map(Value::from);
            automatic.into_iter().chain(numbers).collect()
        }
        // Decimal ranges (the crosshair width) step by halves: 0.5, 1, 1.5 …
        Kind::Number(low, high) if high - low <= 20.0 => {
            let steps = ((high - low) / 0.5).round() as i64;
            let numbers = (0..=steps).map(|step| {
                let number = low + step as f64 * 0.5;
                if number.fract() == 0.0 {
                    Value::from(number as i64)
                } else {
                    Value::from(number)
                }
            });
            automatic.into_iter().chain(numbers).collect()
        }
        _ => Vec::new(),
    }
}

fn value_id(value: &Value) -> LiveId {
    LiveId::from_str(&value.to_string())
}

/// A typed text as a setting: nothing when it is not one yet, `None` inside to inherit again.
fn read_value(key: Key, text: &str) -> Option<Option<Value>> {
    let number = text.trim().replace(',', ".");
    let value: Value = match key.kind() {
        Kind::Text(_) => text.into(),
        _ if number.is_empty() => return Some(None),
        Kind::Integer(..) => number.parse::<i64>().ok()?.into(),
        _ => number.parse::<f64>().ok()?.into(),
    };
    key.accepts(&value).then_some(Some(value))
}

impl ChartSettingsDialog {
    fn guide_words(&self) -> GuideWords {
        let say = |m| self.locale.text(m).to_string();
        GuideWords {
            count: say(Message::GuideCount),
            skip: say(Message::GuideSkip),
            back: say(Message::GuideBack),
            next: say(Message::GuideNext),
            done: say(Message::GuideDone),
            act: say(Message::GuideAct),
        }
    }

    /// Zoni's tour of the dialog: layers, sections, rows, reset and the help of a section.
    fn open_overview_guide(&mut self, cx: &mut Cx) {
        let say = |message| self.locale.text(message).to_string();
        let step = |title, text, mood| GuideStep {
            title: say(title),
            text: say(text),
            mood,
            action: false,
        };
        let steps = vec![
            step(
                Message::CsGuideHelloTitle,
                Message::CsGuideHelloText,
                Mood::Wave,
            ),
            step(
                Message::CsGuideSectionsTitle,
                Message::CsGuideSectionsText,
                Mood::Point,
            ),
            step(
                Message::CsGuideRowsTitle,
                Message::CsGuideRowsText,
                Mood::Point,
            ),
            step(
                Message::CsGuideResetTitle,
                Message::CsGuideResetText,
                Mood::Point,
            ),
            step(
                Message::CsGuideHelpTitle,
                Message::CsGuideHelpText,
                Mood::Wave,
            ),
        ];
        self.guide_targets = vec![
            ids!(levels),
            ids!(sidebar),
            ids!(list),
            ids!(clear),
            ids!(section_guide),
        ];
        let words = self.guide_words();
        self.view.zt_guide(cx, ids!(journal)).open(cx, steps, words);
    }

    /// The open section: what its rows change, then the layers it exists in.
    fn open_section_guide(&mut self, cx: &mut Cx) {
        let say = |message| self.locale.text(message).to_string();
        let body = match self.section {
            Section::Chart => Message::CsGuideChart,
            Section::Bubble | Section::Footprint | Section::Heatmap => Message::CsGuideChart,
            Section::Symbol => Message::CsGuideSymbol,
            Section::Bar => Message::CsGuideBar,
            Section::Canvas => Message::CsGuideCanvas,
            Section::Price => Message::CsGuidePrice,
            Section::Quotes => Message::CsGuideQuotes,
            Section::Crosshair => Message::CsGuideCrosshair,
            Section::Sessions => Message::CsGuideSessions,
            Section::News => Message::CsGuideNews,
            Section::Zone => Message::CsGuideZone,
            Section::Drawings => Message::CsGuideDrawings,
        };
        let layers: Vec<String> = Level::ALL
            .iter()
            .filter(|level| level.sections().contains(&self.section))
            .map(|level| {
                say(match level {
                    Level::General => Message::CsGuideLayerGeneral,
                    Level::Symbol => Message::CsGuideLayerSymbol,
                    Level::Timeframe => Message::CsGuideLayerPair,
                })
            })
            .collect();
        let mut steps = vec![GuideStep {
            title: say(self.section.name()),
            text: say(body),
            mood: Mood::Point,
            action: false,
        }];
        let mut targets: Vec<&'static [LiveId]> = vec![ids!(list)];
        // Then every row of the section, one by one.
        for (row, target) in self.section.rows().iter().zip(ROW_PATHS) {
            let name = format!("{:?}", row.label);
            let mut text = self.locale.setting_help(&name).to_string();
            if text.is_empty() {
                text = row.note.map(say).unwrap_or_default();
            }
            if text.is_empty() {
                continue;
            }
            steps.push(GuideStep {
                title: say(row.label),
                text,
                mood: Mood::Point,
                action: false,
            });
            targets.push(target);
        }
        steps.push(GuideStep {
            title: say(Message::CsGuideLayersTitle),
            text: say(Message::CsGuideLayersIn).replace("{layers}", &layers.join(" · ")),
            mood: Mood::Wave,
            action: false,
        });
        targets.push(ids!(levels));
        self.guide_targets = targets;
        let words = self.guide_words();
        self.view.zt_guide(cx, ids!(journal)).open(cx, steps, words);
    }
}

impl Widget for ChartSettingsDialog {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        // A press beside the open picker closes it.
        let press = match event {
            Event::MouseDown(press) => Some(press.abs),
            Event::TouchUpdate(touch) => touch
                .touches
                .iter()
                .find(|touch| touch.state == TouchState::Start)
                .map(|touch| touch.abs),
            _ => None,
        };
        if let Some(at) = press.filter(|_| self.picking.is_some()) {
            let card = self.view.widget(cx, ids!(picker_card)).area().rect(cx);
            if !card.contains(at) {
                self.stop_picking(cx);
            }
        }
        self.view.handle_event(cx, event, scope);
        let Event::Actions(actions) = event else {
            return;
        };
        if self.view.modal(cx, ids!(modal)).dismissed(actions) {
            self.picking = None;
            return;
        }
        for id in [ids!(close), ids!(done)] {
            if self.view.zt_button(cx, id).clicked(actions) {
                self.picking = None;
                self.view.modal(cx, ids!(modal)).close(cx);
            }
        }
        if self.view.zt_button(cx, ids!(guide_btn)).clicked(actions) {
            self.open_overview_guide(cx);
        }
        if self
            .view
            .zt_button(cx, ids!(section_guide))
            .clicked(actions)
        {
            self.open_section_guide(cx);
        }
        for action in self.view.zt_guide(cx, ids!(journal)).actions(actions) {
            match action {
                GuideAction::Look(step) => {
                    let place = self.guide_targets.get(step).and_then(|target| {
                        let area = self.view.widget(cx, target).area();
                        let mut rect = area.rect(cx);
                        // A row below or above the visible part of the list is scrolled to.
                        if ROW_PATHS.contains(target) && rect.size.y > 0.0 {
                            let list = self.view.view(cx, ids!(list));
                            let room = list.area().rect(cx);
                            if rect.pos.y < room.pos.y
                                || rect.pos.y + rect.size.y > room.pos.y + room.size.y
                            {
                                let scroll = list.scroll_extent().map_or(0.0, |one| one.pos.y);
                                let wanted = (scroll + rect.pos.y - room.pos.y - 40.0).max(0.0);
                                list.set_scroll_pos(cx, dvec2(0.0, wanted));
                                rect.pos.y -= wanted - scroll;
                            }
                        }
                        (area.is_valid(cx) && rect.size.y > 0.0).then_some(rect)
                    });
                    self.view.zt_guide(cx, ids!(journal)).point(cx, place);
                }
                GuideAction::Entered(_)
                | GuideAction::Act(_)
                | GuideAction::Closed
                | GuideAction::None => {}
            }
        }
        let strip = self.view.zt_strip(cx, ids!(levels));
        if let Some(level) = strip.picked(actions) {
            return self.open_section(cx, Level::ALL[level], self.section);
        }
        for (id, section) in TABS.into_iter().zip(self.level.sections()) {
            let button = self.view.zt_button(cx, &[id, live_id!(button)]);
            if button.clicked(actions) {
                return self.open_section(cx, self.level, *section);
            }
        }
        if self.view.zt_button(cx, ids!(clear)).clicked(actions) {
            cx.set_key_focus(Area::Empty);
            self.shown = None;
            match self.section {
                Section::Bar => self.set_bar(cx, BarTimeframes::default()),
                Section::Zone => self.set_zone(cx, UTC.to_string()),
                _ => {}
            }
            let keys = self.section_keys().into_iter();
            self.change(cx, keys.map(|key| (key, None)).collect());
        }
        for (id, timeframe) in BAR_BUTTONS.into_iter().zip(Timeframe::all()) {
            if self.view.zt_button(cx, id).clicked(actions) {
                let mut bar = self.bar;
                bar.toggle(timeframe);
                self.set_bar(cx, bar);
            }
        }
        self.handle_choices(cx, actions);
        self.handle_rows(cx, actions);
        self.handle_picker(cx, actions);
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let narrow = cx.current_pass_size().x < NARROW;
        let size = cx.current_pass_size();
        let phone =
            cfg!(any(target_os = "android", target_os = "ios")) && size.x.min(size.y) < 520.0;
        if phone != self.phone {
            self.phone = phone;
            self.refresh(cx);
        }
        if narrow != self.narrow {
            self.narrow = narrow;
            let sidebar = self.view.widget(cx, ids!(sidebar));
            if let Some(mut sidebar) = sidebar.borrow_mut::<ZtPanel>() {
                sidebar.set_width(if narrow { 42.0 } else { 144.0 });
            }
            self.refresh(cx);
        }
        self.view.draw_walk_all(cx, scope, walk);
        DrawStep::done()
    }
}

impl ChartSettingsDialog {
    /// A widget of the dialog, when it is drawn.
    fn spot_of(&self, cx: &Cx, path: &[LiveId]) -> Option<Rect> {
        let area = self.view.widget(cx, path).area();
        let rect = area.rect(cx);
        (area.is_valid(cx) && rect.size.x > 1.0 && rect.size.y > 1.0).then_some(rect)
    }

    /// A row of the list, scrolled into sight first.
    fn row_spot(&mut self, cx: &mut Cx, index: usize) -> Option<Rect> {
        let path = *ROW_PATHS.get(index)?;
        let mut rect = self.spot_of(cx, path)?;
        let list = self.view.view(cx, ids!(list));
        let room = list.area().rect(cx);
        if rect.pos.y < room.pos.y || rect.pos.y + rect.size.y > room.pos.y + room.size.y {
            let scroll = list.scroll_extent().map_or(0.0, |one| one.pos.y);
            let wanted = (scroll + rect.pos.y - room.pos.y - 40.0).max(0.0);
            list.set_scroll_pos(cx, dvec2(0.0, wanted));
            rect.pos.y -= wanted - scroll;
        }
        Some(rect)
    }
}

impl ChartSettingsDialogRef {
    pub fn is_open(&self, cx: &Cx) -> bool {
        self.borrow()
            .is_some_and(|dialog| dialog.view.modal(cx, ids!(modal)).is_open())
    }

    pub fn close(&self, cx: &mut Cx) {
        if let Some(mut dialog) = self.borrow_mut() {
            dialog.picking = None;
            dialog.view.modal(cx, ids!(modal)).close(cx);
        }
    }

    /// The layer and the section shown.
    pub fn shown(&self) -> (Level, Section) {
        self.borrow()
            .map_or((Level::General, Section::Chart), |dialog| {
                (dialog.level, dialog.section)
            })
    }

    /// Shows one layer and one of its sections, as the strip and the tabs would.
    pub fn go_to(&self, cx: &mut Cx, level: Level, section: Section) {
        if let Some(mut dialog) = self.borrow_mut() {
            dialog.open_section(cx, level, section);
        }
    }

    /// Where a layer is on the strip.
    pub fn level_spot(&self, cx: &mut Cx, level: Level) -> Option<Rect> {
        let dialog = self.borrow()?;
        let index = Level::ALL.iter().position(|one| *one == level)?;
        dialog.view.zt_strip(cx, ids!(levels)).spot(cx, index)
    }

    /// Where the tab of a section of the open layer is.
    pub fn section_spot(&self, cx: &mut Cx, section: Section) -> Option<Rect> {
        let dialog = self.borrow()?;
        let index = dialog
            .level
            .sections()
            .iter()
            .position(|one| *one == section)?;
        dialog.spot_of(cx, &[TABS[index], live_id!(button)])
    }

    /// Where the control of a key is in its row (its switch, colour, list or field), with the
    /// row scrolled into sight; the row itself when the key has no control of its own.
    pub fn control_spot(&self, cx: &mut Cx, key: Key) -> Option<Rect> {
        let mut dialog = self.borrow_mut()?;
        let rows = dialog.section.rows();
        let index = rows
            .iter()
            .position(|row| row.keys().any(|one| one == key))?;
        let row = &rows[index];
        let id = ROWS[index];
        let part = if row.switch == Some(key) {
            Some(live_id!(on))
        } else if let Some(at) = row.colours.iter().position(|one| *one == key) {
            Some(COLOUR_IDS[at])
        } else if let Some(at) = row.picks.iter().position(|one| *one == key) {
            Some(PICK_IDS[at])
        } else if row.number == Some(key) {
            Some(live_id!(number))
        } else if row.words == Some(key) {
            Some(live_id!(words))
        } else {
            None
        };
        let before = dialog.spot_of(cx, ROW_PATHS[index]);
        let control = part.and_then(|part| dialog.spot_of(cx, &[id, part]));
        let after = dialog.row_spot(cx, index)?;
        match (control, before) {
            // The list may just have scrolled: the control moved with its row.
            (Some(mut control), Some(before)) => {
                control.pos.y += after.pos.y - before.pos.y;
                Some(control)
            }
            _ => Some(after),
        }
    }

    /// Opens the colour picker of a key under its swatch, as a press on it would.
    pub fn start_pick(&self, cx: &mut Cx, key: Key, at: Rect) {
        if let Some(mut dialog) = self.borrow_mut() {
            dialog.place_picker(cx, at);
            dialog.picking = Some(key);
            dialog.refresh(cx);
        }
    }

    pub fn stop_pick(&self, cx: &mut Cx) {
        if let Some(mut dialog) = self.borrow_mut() {
            dialog.stop_picking(cx);
        }
    }

    /// Where the open colour picker is.
    pub fn picker_spot(&self, cx: &mut Cx) -> Option<Rect> {
        let dialog = self.borrow()?;
        dialog.picking?;
        dialog.spot_of(cx, ids!(picker_card))
    }

    /// Where the time zone row of the open section is.
    pub fn zone_spot(&self, cx: &mut Cx) -> Option<Rect> {
        let mut dialog = self.borrow_mut()?;
        let index = dialog.section.rows().iter().position(|row| row.zone)?;
        dialog.row_spot(cx, index)
    }

    /// Where the button of a timeframe is on the Timeframes section.
    pub fn bar_spot(&self, cx: &mut Cx, timeframe: Timeframe) -> Option<Rect> {
        let dialog = self.borrow()?;
        let index = Timeframe::all().position(|one| one == timeframe)?;
        dialog.spot_of(cx, BAR_BUTTONS[index])
    }

    pub fn open_guide(&self, cx: &mut Cx) {
        if let Some(mut dialog) = self.borrow_mut() {
            dialog.open_overview_guide(cx);
        }
    }

    pub fn open(&self, cx: &mut Cx) {
        if let Some(mut dialog) = self.borrow_mut() {
            dialog.shown = None;
            dialog.picking = None;
            dialog.refresh(cx);
            dialog.view.zt_dialog(cx, ids!(content)).reset();
            dialog.view.modal(cx, ids!(modal)).open(cx);
        }
    }

    pub fn show(&self, cx: &mut Cx, state: DialogState) {
        if let Some(mut dialog) = self.borrow_mut() {
            dialog.settings = state.settings.clone();
            dialog.saved = state.saved;
            dialog.symbol = state.symbol.to_string();
            dialog.broker = state.source;
            dialog.timeframe = Some(state.timeframe);
            dialog.bar = state.bar;
            dialog.zone = state.zone.to_string();
            dialog.locale = state.locale;
            dialog.theme = state.theme;
            dialog.refresh(cx);
        }
    }

    pub fn changes(&self, actions: &Actions) -> Vec<Change> {
        actions
            .filter_widget_actions_cast::<SettingsAction>(self.widget_uid())
            .flat_map(|action| match action {
                SettingsAction::Changed(changes) => changes,
                _ => Vec::new(),
            })
            .collect()
    }

    pub fn bar(&self, actions: &Actions) -> Option<BarTimeframes> {
        actions
            .filter_widget_actions_cast::<SettingsAction>(self.widget_uid())
            .find_map(|action| match action {
                SettingsAction::Bar(bar) => Some(bar),
                _ => None,
            })
    }

    pub fn zone(&self, actions: &Actions) -> Option<String> {
        actions
            .filter_widget_actions_cast::<SettingsAction>(self.widget_uid())
            .find_map(|action| match action {
                SettingsAction::Zone(zone) => Some(zone),
                _ => None,
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{choices, read_value, Key, Level, ROWS, TABS};
    use serde_json::json;

    #[test]
    fn every_row_has_a_place() {
        for level in Level::ALL {
            assert!(level.sections().len() <= TABS.len());
            let rows = level.sections().iter().map(|one| one.rows().len());
            assert!(rows.max().unwrap() <= ROWS.len());
        }
    }

    #[test]
    fn typed_values() {
        assert_eq!(read_value(Key::PriceLabelWidth, "1"), None);
        assert_eq!(
            read_value(Key::PriceLabelWidth, "100"),
            Some(Some(json!(100)))
        );
        assert_eq!(
            read_value(Key::PriceOffset, "-1,5"),
            Some(Some(json!(-1.5)))
        );
        assert_eq!(read_value(Key::PriceTextSize, " "), Some(None));
        assert_eq!(read_value(Key::BidTitle, ""), Some(Some(json!(""))));
        assert_eq!(choices(Key::Decimals).len(), 10);
        assert_eq!(choices(Key::PriceLineWidth).len(), 4);
    }
}
