//! The "Accounts & MT5" dialog. Shared sources and the user's own MT5 are separate parts, so it
//! is clear whose terminal is meant.
use super::links::{Link, MapLinksWidgetExt};
use super::{journal, CAN_ADD, OFFERS_APPS};
use crate::i18n::{Locale, Message};
use makepad_widgets::{modal::ModalWidgetExt, popover::PopoverWidgetExt, *};
use zt_core::market::connections::{
    AccountMode, Apps, Connection, Connections, Health, Role, Source,
};
use zt_core::market::symbol_match::likeness;
use zt_ui::components::{
    GuideAction, GuideStep, GuideWords, Icon, MenuEntry, MenuItem, Tone, Trailing,
    ZtButtonWidgetExt, ZtDialogWidgetExt, ZtGuideWidgetExt, ZtInputWidgetExt, ZtLabelWidgetExt,
    ZtMenuWidgetExt,
};

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        let Reach = Inset{top: 8 bottom: 8 left: 4 right: 4}
        let Edge = Inset{top: 1 right: 1 bottom: 1 left: 1}
        let Heading = ZtLabel{ width: Fill margin: Inset{top: 18 bottom: 8} size: 13 weight: Weight.Semibold }
        let Text = ZtLabel{ width: Fill size: 11 tone: Tone.Muted wrap: true }
        let Chip = ZtPanel{
            width: Fit height: 26
            flow: Right spacing: 5
            padding: Inset{left: 9 right: 10}
            align: Align{x: 0.0 y: 0.5}
            surface: Surface.Card
            edges: Edge
            radius: 6
            ZtIcon{ icon: IconName.Check width: 11 height: 11 tone: Tone.Positive }
            label := ZtLabel{ size: 10 weight: Weight.Medium }
        }
        let Source = ZtPanel{
            visible: false
            width: Fit height: 28
            flow: Right spacing: 7
            padding: Inset{left: 10 right: 10}
            align: Align{x: 0.0 y: 0.5}
            surface: Surface.Field
            edges: Edge
            radius: 6
            label := ZtLabel{ weight: Weight.Medium }
            state := ZtLabel{ size: 10 }
        }
        let Own = ZtPanel{
            visible: false
            width: Fill height: 50
            flow: Right spacing: 10
            padding: Inset{left: 12 right: 8}
            align: Align{x: 0.0 y: 0.5}
            surface: Surface.Field
            edges: Edge
            radius: 8
            ZtIcon{ icon: IconName.Activity width: 15 height: 15 tone: Tone.AccentText }
            View{
                width: Fill height: Fit
                flow: Down spacing: 2
                label := ZtLabel{ width: Fill weight: Weight.Semibold }
                state := ZtLabel{ width: Fill size: 10 }
            }
            match_btn := ZtButton{ visible: false height: 26 variant: ButtonVariant.Outline padding_x: 8 size: 10 touch_margin: Reach }
            remove := ZtButton{ padding_x: 8 tone: Tone.Muted touch_margin: Reach }
        }
        let Number = ZtPanel{
            width: 24 height: 24
            align: Align{x: 0.5 y: 0.5}
            surface: Surface.Chosen
            edges: Edge
            active: true
            radius: 12
            number := ZtLabel{ size: 11 tone: Tone.AccentText weight: Weight.Semibold }
        }
        let Step = View{
            width: Fill height: Fit
            flow: Right spacing: 12
            align: Align{x: 0.0 y: 0.5}
            mark := Number{}
            View{
                width: Fill height: Fit
                flow: Down spacing: 2
                title := ZtLabel{ width: Fill weight: Weight.Semibold wrap: true }
                text := Text{ size: 10 }
            }
            go := ZtButton{ height: 28 variant: ButtonVariant.Outline padding_x: 12 touch_margin: Reach }
        }
        let AppTile = ZtPanel{
            width: Fill height: 54
            flow: Right spacing: 10
            padding: Inset{left: 12 right: 10}
            align: Align{x: 0.0 y: 0.5}
            surface: Surface.Field
            edges: Edge
            radius: 8
            icon := ZtIcon{ width: 18 height: 18 tone: Tone.AccentText }
            label := ZtLabel{ width: Fill weight: Weight.Semibold }
            go := ZtButton{ height: 28 variant: ButtonVariant.Primary padding_x: 12 touch_margin: Reach }
        }

        let MapRow = ZtButton{
            visible: false
            width: Fill height: 30
            radius: 5 padding_x: 8 size: 11
            justify: 0.0
            variant: ButtonVariant.Outline
        }

        mod.widgets.ConnectionsDialogBase = #(ConnectionsDialog::register_widget(vm))
        mod.widgets.ConnectionsDialog = set_type_default() do mod.widgets.ConnectionsDialogBase{
            width: Fit height: Fit
            modal := ZtModal{
                bg_view.draw_bg.color: #000000a6
                content := ZtDialog{
                    wide: 540 tall: 720
                    flow: Down
                    ZtPanel{
                        width: Fill height: 46
                        flow: Right
                        padding: Inset{left: 18 right: 10}
                        align: Align{x: 0.0 y: 0.5}
                        edges: Inset{bottom: 1}
                        title := ZtLabel{ width: Fill size: 13 weight: Weight.Semibold }
                        guide := ZtIconButton{ width: 26 height: 26 margin: Inset{right: 4} icon: IconName.Help icon_size: 16 radius: 5 tone: Tone.Muted touch_margin: Inset{top: 8 bottom: 8 left: 8 right: 2} }
                        close := ZtIconButton{ width: 26 height: 26 icon: IconName.Close radius: 5 tone: Tone.Muted touch_margin: Inset{top: 8 bottom: 8 left: 8 right: 8} }
                    }
                    list := ScrollYView{
                        width: Fill height: Fill
                        flow: Down
                        fitted := View{
                            width: Fill height: Fit
                            flow: Down
                            padding: Inset{top: 16 left: 18 right: 18 bottom: 18}
                            hero := ZtPanel{
                                width: Fill height: Fit
                                flow: Down spacing: 7
                                padding: 18
                                surface: Surface.Chosen
                                edges: Edge
                                active: true
                                radius: 12
                                promo_title := ZtLabel{ width: Fill size: 20 weight: Weight.Semibold wrap: true }
                                promo_text := ZtLabel{ width: Fill size: 11 wrap: true }
                                chips := View{
                                    width: Fill height: Fit
                                    margin: Inset{top: 5}
                                    flow: Right{wrap: true} spacing: 6 wrap_spacing: 6
                                    many := Chip{}
                                    roles := Chip{}
                                    safe := Chip{}
                                }
                                sign_in := ZtButton{ width: Fill height: 34 margin: Inset{top: 7} variant: ButtonVariant.Primary }
                                manage := ZtButton{ width: Fill height: 34 margin: Inset{top: 7} variant: ButtonVariant.Primary }
                            }
                            own_part := View{
                                width: Fill height: Fit
                                flow: Down spacing: 6
                                own_heading := Heading{ margin: Inset{top: 18 bottom: 2} }
                                own_0 := Own{}
                                own_1 := Own{}
                                own_2 := Own{}
                                own_3 := Own{}
                                own_4 := Own{}
                                own_5 := Own{}
                                own_6 := Own{}
                                own_7 := Own{}
                                own_8 := Own{}
                                own_9 := Own{}
                            }
                            steps := ZtPanel{
                                width: Fill height: Fit
                                margin: Inset{top: 14}
                                padding: 16
                                flow: Down spacing: 14
                                surface: Surface.Field
                                edges: Edge
                                radius: 10
                                step_get := Step{ mark.number.text: "1" }
                                step_add := Step{ mark.number.text: "2" go.visible: false }
                                step_link := Step{ mark.number.text: "3" }
                                code_box := ZtPanel{
                                    visible: false
                                    width: Fill height: Fit
                                    padding: 10
                                    flow: Down spacing: 5
                                    surface: Surface.Card
                                    edges: Edge
                                    radius: 6
                                    View{
                                        width: Fill height: 26
                                        flow: Right spacing: 8
                                        align: Align{x: 0.0 y: 0.5}
                                        code := ZtLabel{ width: Fill size: 12 weight: Weight.Semibold }
                                        copy := ZtButton{ variant: ButtonVariant.Primary padding_x: 10 touch_margin: Reach }
                                    }
                                    code_note := Text{ size: 10 }
                                }
                            }
                            shared_part := View{
                                width: Fill height: Fit
                                flow: Down
                                shared_heading := Heading{}
                                shared_text := Text{}
                                View{
                                    width: Fill height: Fit
                                    margin: Inset{top: 8}
                                    flow: Right{wrap: true} spacing: 6 wrap_spacing: 6
                                    shared_0 := Source{}
                                    shared_1 := Source{}
                                    shared_2 := Source{}
                                    shared_3 := Source{}
                                    shared_4 := Source{}
                                    shared_5 := Source{}
                                    shared_6 := Source{}
                                    shared_7 := Source{}
                                }
                            }
                            apps := View{
                                width: Fill height: Fit
                                flow: Down
                                apps_heading := Heading{}
                                View{
                                    width: Fill height: Fit
                                    flow: Right spacing: 8
                                    windows := AppTile{ icon.icon: IconName.Maximize }
                                    android := AppTile{ icon.icon: IconName.Phone }
                                }
                            }
                            problem := ZtLabel{ visible: false width: Fill margin: Inset{top: 12} size: 10 tone: Tone.Error wrap: true }
                        }
                    }
                    map_panel := View{
                        visible: false
                        width: Fill height: Fill
                        flow: Down spacing: 8
                        padding: Inset{top: 12 left: 16 right: 16 bottom: 14}
                        View{
                            width: Fill height: 30
                            flow: Right spacing: 8
                            align: Align{x: 0.0 y: 0.5}
                            map_back := ZtButton{ height: 28 radius: 5 padding_x: 10 size: 11 variant: ButtonVariant.Outline icon: IconName.ChevronLeft icon_size: 13 }
                            map_title := ZtLabel{ width: Fill size: 12 weight: Weight.Semibold }
                        }
                        map_hint := ZtLabel{ width: Fill size: 10 tone: Tone.Muted wrap: true }
                        View{
                            width: Fill height: 30
                            flow: Right spacing: 6
                            map_source_pick := ZtSelect{
                                width: 155 height: 30
                                trigger_button +: { width: Fill height: 30 radius: 5 padding_x: 8 size: 11 }
                                content +: { width: 190 }
                            }
                        }
                        map_columns := View{
                            width: Fill height: Fill
                            flow: Right spacing: 0
                            map_left := ZtPanel{
                                width: Fill height: Fill
                                flow: Down spacing: 4
                                padding: 8
                                surface: Surface.Field
                                edges: Edge
                                radius: 8
                                map_left_hdr := ZtLabel{ width: Fill size: 10 weight: Weight.Semibold tone: Tone.Muted }
                                map_search := ZtField{ width: Fill height: 28 radius: 5 surface: Surface.Field margin: Inset{bottom: 6} }
                                ScrollYView{
                                    width: Fill height: Fill
                                    flow: Down spacing: 4
                                    ml_0 := MapRow{} ml_1 := MapRow{} ml_2 := MapRow{} ml_3 := MapRow{}
                                    ml_4 := MapRow{} ml_5 := MapRow{} ml_6 := MapRow{} ml_7 := MapRow{}
                                    ml_8 := MapRow{} ml_9 := MapRow{} ml_10 := MapRow{} ml_11 := MapRow{}
                                }
                            }
                            map_links := MapLinks{}
                            map_right := ZtPanel{
                                width: Fill height: Fill
                                flow: Down spacing: 4
                                padding: 8
                                surface: Surface.Field
                                edges: Edge
                                radius: 8
                                map_right_hdr := ZtLabel{ width: Fill size: 10 weight: Weight.Semibold tone: Tone.Muted }
                                map_search_right := ZtField{ width: Fill height: 28 radius: 5 surface: Surface.Field margin: Inset{bottom: 6} }
                                ScrollYView{
                                    width: Fill height: Fill
                                    flow: Down spacing: 4
                                    mr_0 := MapRow{} mr_1 := MapRow{} mr_2 := MapRow{} mr_3 := MapRow{}
                                    mr_4 := MapRow{} mr_5 := MapRow{} mr_6 := MapRow{} mr_7 := MapRow{}
                                    mr_8 := MapRow{} mr_9 := MapRow{} mr_10 := MapRow{} mr_11 := MapRow{}
                                }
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
    super::links::script_mod(vm);
    dialog_script_mod(vm);
}

const SHARED: [LiveId; 8] = [
    live_id!(shared_0),
    live_id!(shared_1),
    live_id!(shared_2),
    live_id!(shared_3),
    live_id!(shared_4),
    live_id!(shared_5),
    live_id!(shared_6),
    live_id!(shared_7),
];
/// As many as Core allows for one account.
const OWN: [LiveId; 10] = [
    live_id!(own_0),
    live_id!(own_1),
    live_id!(own_2),
    live_id!(own_3),
    live_id!(own_4),
    live_id!(own_5),
    live_id!(own_6),
    live_id!(own_7),
    live_id!(own_8),
    live_id!(own_9),
];

const MAP_LEFT: [LiveId; 12] = [
    live_id!(ml_0),
    live_id!(ml_1),
    live_id!(ml_2),
    live_id!(ml_3),
    live_id!(ml_4),
    live_id!(ml_5),
    live_id!(ml_6),
    live_id!(ml_7),
    live_id!(ml_8),
    live_id!(ml_9),
    live_id!(ml_10),
    live_id!(ml_11),
];
const MAP_RIGHT: [LiveId; 12] = [
    live_id!(mr_0),
    live_id!(mr_1),
    live_id!(mr_2),
    live_id!(mr_3),
    live_id!(mr_4),
    live_id!(mr_5),
    live_id!(mr_6),
    live_id!(mr_7),
    live_id!(mr_8),
    live_id!(mr_9),
    live_id!(mr_10),
    live_id!(mr_11),
];

pub struct MapState {
    pub connector_id: String,
    pub account_label: String,
    /// Available data source names (`MetaTrader 5`, `Binance Futures`, ...).
    pub source_names: Vec<String>,
    /// `(data_symbol_id, short_label, source_name, matched_mt5_symbol)`
    pub sources: Vec<(String, String, String, Option<String>)>,
    /// Available MT5 symbols on the connected terminal.
    pub targets: Vec<String>,
}

pub struct DialogState<'a> {
    pub sources: Option<&'a [Source]>,
    pub own: Option<&'a Connections>,
    pub code: Option<&'a str>,
    pub apps: Apps,
    /// The connector program lies beside this app.
    pub program_here: bool,
    pub failed: bool,
    /// The host does not link connectors: step 3 says so and offers no code.
    pub unsupported: bool,
    pub signed_in: bool,
    pub locale: Locale,
    pub mapping: Option<MapState>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum ConnectionsAction {
    Closed,
    SignIn,
    Download,
    DownloadApp(&'static str),
    AskCode,
    ConnectHere,
    OpenHere,
    MatchSymbols(String),
    PairSymbol {
        connector_id: String,
        data_symbol: String,
        trade_symbol: String,
    },
    CloseMapping,
    Remove(String),
    #[default]
    None,
}

#[derive(Script, ScriptHook, Widget)]
pub struct ConnectionsDialog {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    #[rust]
    ids: Vec<String>,
    /// Asked to remove this one; the next press on it does so.
    #[rust]
    removing: Option<String>,
    #[rust]
    code: String,
    #[rust]
    copied: bool,
    #[rust]
    program_here: bool,
    #[rust]
    signed_in: bool,
    #[rust]
    locale: Locale,
    #[rust]
    map_state: Option<MapState>,
    #[rust]
    map_selected: usize,
    #[rust]
    map_source_idx: usize,
    #[rust]
    map_dragging: Option<usize>,
    #[rust]
    map_query: String,
    /// The right column's own search: the two names of a pair may share no letters.
    #[rust]
    map_query_right: String,
}

impl ConnectionsDialog {
    fn set(&self, cx: &mut Cx, id: &[LiveId], message: Message) {
        let text = self.locale.text(message);
        self.view.widget(cx, id).set_text(cx, text);
    }

    fn show(&mut self, cx: &mut Cx, state: DialogState) {
        self.locale = state.locale;
        let texts: [(&[LiveId], Message); 25] = [
            (ids!(title), Message::Accounts),
            (ids!(promo_title), Message::PromoTitle),
            (ids!(promo_text), Message::PromoText),
            (ids!(many.label), Message::PromoMany),
            (ids!(roles.label), Message::PromoRoles),
            (ids!(safe.label), Message::PromoSafe),
            (ids!(sign_in), Message::SignIn),
            (ids!(manage), Message::ManageTerminals),
            (ids!(own_heading), Message::OwnTerminal),
            (ids!(step_get.title), Message::StepGetTitle),
            (ids!(step_get.text), Message::StepGetText),
            (ids!(step_add.title), Message::StepAddTitle),
            (ids!(step_add.text), Message::StepAddText),
            (ids!(step_link.title), Message::StepLinkTitle),
            (ids!(step_link.text), Message::StepLinkText),
            (ids!(step_link.go), Message::GetCode),
            (ids!(step_get.go), Message::Download),
            (ids!(code_note), Message::CodeNote),
            (ids!(shared_heading), Message::SharedSources),
            (ids!(apps_heading), Message::GetApps),
            (ids!(windows.label), Message::AppWindows),
            (ids!(windows.go), Message::Download),
            (ids!(android.label), Message::AppAndroid),
            (ids!(android.go), Message::Download),
            (ids!(problem), Message::ConnectionsFailed),
        ];
        for (id, message) in texts {
            self.set(cx, id, message);
        }
        let text = match state.sources {
            None => Message::Loading,
            Some([]) => Message::NoSources,
            Some(_) => Message::SharedSourcesText,
        };
        self.set(cx, ids!(shared_text), text);
        let close = self.locale.text(Message::CloseDialog);
        self.view.zt_button(cx, ids!(close)).set_tooltip(cx, close);
        let guide = self.locale.text(Message::Guide);
        self.view.zt_button(cx, ids!(guide)).set_tooltip(cx, guide);
        let own = state.own.map_or(&[][..], |own| own.connectors.as_slice());
        let mt5_ready = own.iter().any(|c| {
            let is_data = c
                .account
                .as_ref()
                .is_some_and(|a| a.login == 0 && a.server.trim().is_empty());
            !is_data && c.health() == Health::Ready
        });
        self.show_sources(cx, state.sources.unwrap_or_default(), mt5_ready);

        if !CAN_ADD {
            self.set(cx, ids!(promo_text), Message::OwnTerminalPhone);
        } else if !state.signed_in {
            self.set(cx, ids!(promo_text), Message::OwnTerminalSignIn);
        }
        if state.unsupported {
            self.set(cx, ids!(step_link.text), Message::ConnectorUnsupported);
        }
        let offered = state.own.is_some_and(|own| own.program_available);
        if state.own.is_some() && !offered {
            self.set(cx, ids!(step_get.text), Message::StepProgramMissing);
        }
        let apps = state.apps;
        let parts: [(&[LiveId], bool); 11] = [
            (ids!(own_part), state.signed_in && !own.is_empty()),
            // With the manager inside this app nothing has to be installed or linked by hand.
            (ids!(steps), CAN_ADD && !state.program_here),
            (ids!(manage), state.signed_in && state.program_here),
            (ids!(step_get.go), state.signed_in && offered),
            (ids!(step_link.go), state.signed_in && !state.unsupported),
            (ids!(apps), OFFERS_APPS && (apps.windows || apps.android)),
            (ids!(windows), apps.windows),
            (ids!(android), apps.android),
            (ids!(sign_in), !state.signed_in),
            (ids!(code_box), state.code.is_some()),
            (ids!(problem), state.failed),
        ];
        for (id, visible) in parts {
            self.view.widget(cx, id).set_visible(cx, visible);
        }
        self.program_here = state.program_here;
        self.signed_in = state.signed_in;
        self.show_own(cx, own);
        let code = state.code.unwrap_or_default();
        if code != self.code {
            self.code = code.to_string();
            self.copied = false;
        }
        self.view.widget(cx, ids!(code)).set_text(cx, code);
        let copy = if self.copied {
            Message::Copied
        } else {
            Message::CopyCode
        };
        self.set(cx, ids!(copy), copy);
        let in_map = state.mapping.is_some();
        self.view.widget(cx, ids!(list)).set_visible(cx, !in_map);
        self.view
            .widget(cx, ids!(map_panel))
            .set_visible(cx, in_map);
        self.map_state = state.mapping;
        if in_map {
            self.render_map(cx);
        }
        self.view.redraw(cx);
    }

    fn render_map(&mut self, cx: &mut Cx) {
        let Some(map) = self.map_state.as_ref() else {
            return;
        };
        let vi = self.locale == Locale::Vi;
        self.view
            .zt_button(cx, ids!(map_back))
            .set_text(cx, if vi { "Quay lại" } else { "Back" });
        self.view.widget(cx, ids!(map_title)).set_text(
            cx,
            &format!(
                "{} · {}",
                if vi {
                    "Khớp mã giao dịch"
                } else {
                    "Symbol matching"
                },
                map.account_label
            ),
        );
        self.view.widget(cx, ids!(map_hint)).set_text(
            cx,
            if vi {
                "Chọn mã nguồn bên trái (hoặc kéo thả sang cột phải) để ghép cặp với mã trên MT5."
            } else {
                "Pick a source symbol on the left (or drag it onto the right column) to link with MT5."
            },
        );
        let mut src_entries = Vec::with_capacity(map.source_names.len() + 1);
        let all_lbl = if vi {
            "Tất cả nguồn"
        } else {
            "All sources"
        };
        let chosen_src = self.map_source_idx.min(map.source_names.len());
        src_entries.push(MenuEntry::Row(MenuItem {
            active: chosen_src == 0,
            ..MenuItem::new(LiveId(7000), Icon::None, all_lbl).trailing(Trailing::Check)
        }));
        for (i, name) in map.source_names.iter().enumerate() {
            src_entries.push(MenuEntry::Row(MenuItem {
                active: chosen_src == i + 1,
                ..MenuItem::new(LiveId(7001 + i as u64), Icon::None, name).trailing(Trailing::Check)
            }));
        }
        self.view
            .zt_menu(cx, ids!(map_source_pick.menu))
            .set_entries(cx, src_entries);
        let src_btn_lbl = if chosen_src == 0 {
            all_lbl
        } else {
            map.source_names
                .get(chosen_src - 1)
                .map_or(all_lbl, String::as_str)
        };
        self.view
            .zt_button(cx, ids!(map_source_pick.trigger_button))
            .set_text(cx, src_btn_lbl);

        self.view.widget(cx, ids!(map_left_hdr)).set_text(
            cx,
            &format!(
                "{} ({})",
                if vi {
                    "NGUỒN DỮ LIỆU"
                } else {
                    "DATA SOURCE"
                },
                map.sources.len()
            ),
        );
        self.view.widget(cx, ids!(map_right_hdr)).set_text(
            cx,
            &format!(
                "{} ({})",
                if vi { "MÃ MT5" } else { "MT5 SYMBOLS" },
                map.targets.len()
            ),
        );
        self.view
            .zt_input(cx, ids!(map_search.input))
            .set_placeholder(
                cx,
                if vi {
                    "Tìm mã..."
                } else {
                    "Filter symbols..."
                },
            );

        self.view
            .zt_input(cx, ids!(map_search_right.input))
            .set_placeholder(
                cx,
                if vi {
                    "Tìm mã MT5..."
                } else {
                    "Filter MT5..."
                },
            );
        let left = self.left_rows();
        if self.map_selected >= left.len() {
            self.map_selected = 0;
        }
        let right = self.right_rows(&left);
        let Some(map) = self.map_state.as_ref() else {
            return;
        };
        let chosen_match = left
            .get(self.map_selected)
            .and_then(|at| map.sources[*at].3.as_deref());
        for (idx, id) in MAP_LEFT.into_iter().enumerate() {
            let btn = self.view.zt_button(cx, &[id]);
            match left.get(idx).map(|at| &map.sources[*at]) {
                Some((_, short, src, matched)) => {
                    btn.set_visible(cx, true);
                    let label = match matched {
                        Some(m) => format!("{short} [{src}] → {m}"),
                        None => format!("{short} [{src}]"),
                    };
                    btn.set_text(cx, &label);
                    btn.set_active(cx, idx == self.map_selected);
                }
                None => btn.set_visible(cx, false),
            }
        }
        for (idx, id) in MAP_RIGHT.into_iter().enumerate() {
            let btn = self.view.zt_button(cx, &[id]);
            match right.get(idx).map(|at| &map.targets[*at]) {
                Some(target) => {
                    btn.set_visible(cx, true);
                    let linked = Some(target.as_str()) == chosen_match;
                    let label = match linked {
                        true => format!("✓  {target}"),
                        false => target.clone(),
                    };
                    btn.set_text(cx, &label);
                    btn.set_active(cx, linked);
                }
                None => btn.set_visible(cx, false),
            }
        }
        self.view.redraw(cx);
    }

    /// The source rows on screen, as places in the list of sources: those of the chosen
    /// source that the left search finds, the paired ones first.
    fn left_rows(&self) -> Vec<usize> {
        let Some(map) = self.map_state.as_ref() else {
            return Vec::new();
        };
        let q = self.map_query.trim().to_ascii_lowercase();
        let chosen_src = self.map_source_idx.min(map.source_names.len());
        let src_filter = map
            .source_names
            .get(chosen_src.wrapping_sub(1))
            .filter(|_| chosen_src > 0);
        let mut rows: Vec<usize> = (0..map.sources.len())
            .filter(|at| {
                let (_, short, src, _) = &map.sources[*at];
                src_filter.is_none_or(|f| src == f)
                    && (q.is_empty()
                        || short.to_ascii_lowercase().contains(&q)
                        || src.to_ascii_lowercase().contains(&q))
            })
            .collect();
        rows.sort_by_key(|at| map.sources[*at].3.is_none());
        rows.truncate(MAP_LEFT.len());
        rows
    }

    /// The MT5 rows on screen, as places in the list of targets: those the right search
    /// finds; the chosen source's pair first, then the pairs of the other rows, then the
    /// names most like the chosen source's (USTEC for NAS100).
    fn right_rows(&self, left: &[usize]) -> Vec<usize> {
        let Some(map) = self.map_state.as_ref() else {
            return Vec::new();
        };
        let q = self.map_query_right.trim().to_ascii_lowercase();
        let chosen = left.get(self.map_selected).map(|at| &map.sources[*at]);
        let chosen_match = chosen.and_then(|one| one.3.as_deref());
        let chosen_name = chosen.map_or("", |one| one.1.as_str());
        let paired: Vec<&str> = left
            .iter()
            .filter_map(|at| map.sources[*at].3.as_deref())
            .collect();
        let mut rows: Vec<usize> = (0..map.targets.len())
            .filter(|at| q.is_empty() || map.targets[*at].to_ascii_lowercase().contains(&q))
            .collect();
        rows.sort_by_key(|at| {
            let target = map.targets[*at].as_str();
            let rank = if Some(target) == chosen_match {
                0
            } else if paired.contains(&target) {
                1
            } else {
                2 + likeness(chosen_name, target)
            };
            (rank, target.len())
        });
        rows.truncate(MAP_RIGHT.len());
        rows
    }

    /// The lines between the paired rows on screen, from where the rows were last drawn.
    fn show_links(&mut self, cx: &mut Cx) {
        let Some(map) = self.map_state.as_ref() else {
            return;
        };
        let left = self.left_rows();
        let right = self.right_rows(&left);
        let inside = |panel: &[LiveId], row: Rect| {
            let panel = self.view.widget(cx, panel).area().rect(cx);
            let middle = row.pos.y + row.size.y / 2.0;
            row.size.y > 0.0 && middle > panel.pos.y + 20.0 && middle < panel.pos.y + panel.size.y
        };
        // A dialog draws in its own place, so rows are measured from the top of their column,
        // which the gap between the columns shares.
        let top = self.view.widget(cx, ids!(map_left)).area().rect(cx).pos.y;
        let mut links = Vec::new();
        for (row, at) in left.iter().enumerate() {
            let Some(target) = map.sources[*at].3.as_deref() else {
                continue;
            };
            let Some(place) = right.iter().position(|one| map.targets[*one] == target) else {
                continue;
            };
            let from = self.view.widget(cx, &[MAP_LEFT[row]]).area().rect(cx);
            let to = self.view.widget(cx, &[MAP_RIGHT[place]]).area().rect(cx);
            if inside(ids!(map_left), from) && inside(ids!(map_right), to) {
                links.push(Link {
                    left: from.pos.y + from.size.y / 2.0 - top,
                    right: to.pos.y + to.size.y / 2.0 - top,
                    chosen: row == self.map_selected,
                });
            }
        }
        if self.view.map_links(cx, ids!(map_links)).set(links) {
            self.view.redraw(cx);
        }
    }

    fn show_sources(&self, cx: &mut Cx, sources: &[Source], mt5_ready: bool) {
        for (index, id) in SHARED.into_iter().enumerate() {
            let source = sources.get(index);
            self.view
                .widget(cx, &[id])
                .set_visible(cx, source.is_some());
            let Some(source) = source else {
                continue;
            };
            let ready = source.available() || (source.id == "mt5" && mt5_ready);
            let (message, tone) = if ready {
                (Message::SourceReady, Tone::Positive)
            } else {
                (Message::SourceOff, Tone::Muted)
            };
            self.view
                .widget(cx, &[id, live_id!(label)])
                .set_text(cx, &source.label);
            let state = self.view.zt_label(cx, &[id, live_id!(state)]);
            state.set_tone(cx, tone);
            state.set_text(cx, self.locale.text(message));
        }
    }

    fn show_own(&mut self, cx: &mut Cx, connections: &[Connection]) {
        self.ids = connections.iter().map(|one| one.id.clone()).collect();
        self.removing.take_if(|id| !self.ids.contains(id));
        for (index, id) in OWN.into_iter().enumerate() {
            let connection = connections.get(index);
            self.view
                .widget(cx, &[id])
                .set_visible(cx, connection.is_some());
            let Some(connection) = connection else {
                continue;
            };
            let (message, mut tone) = match connection.health() {
                Health::Offline => (Message::TerminalOffline, Tone::Muted),
                Health::NoTerminal => (Message::TerminalMissing, Tone::Warning),
                Health::ReadOnly => (Message::TerminalReadOnly, Tone::Warning),
                Health::Ready => (Message::TerminalReady, Tone::Positive),
            };
            let is_data_source = connection
                .account
                .as_ref()
                .is_some_and(|account| account.login == 0 && account.server.trim().is_empty());
            let label = match &connection.account {
                None => connection.name.clone(),
                Some(_) if is_data_source => connection.name.clone(),
                Some(account) => {
                    let mode = match account.mode {
                        Some(AccountMode::Real) => self.locale.text(Message::AccountReal),
                        Some(AccountMode::Contest) => self.locale.text(Message::AccountContest),
                        Some(AccountMode::Demo) => self.locale.text(Message::AccountDemo),
                        None => "MT5",
                    };
                    format!("{} · {} · {mode}", account.login, account.server)
                }
            };
            let state = self.locale.text(message);
            let note = match connection.account {
                Some(_) if is_data_source => {
                    let role = self.locale.text(Message::RoleData);
                    format!("{role} · {state}")
                }
                Some(_) => {
                    let role = self.locale.text(match connection.role {
                        Role::Data => Message::RoleData,
                        Role::Trade => Message::RoleTrade,
                        Role::Both => Message::RoleBoth,
                    });
                    if connection.role == Role::Data && connection.health() == Health::Ready {
                        tone = Tone::Warning;
                        let hint = match self.locale {
                            Locale::Vi => "đổi sang Đặt lệnh / Cả hai trong Connector để vào lệnh",
                            Locale::En => "set Role to Trade or Both in Connector to place orders",
                        };
                        format!("{} · {role} · {state} ({hint})", connection.name)
                    } else {
                        format!("{} · {role} · {state}", connection.name)
                    }
                }
                // The name is already the first line.
                None => state.to_string(),
            };
            self.view
                .widget(cx, &[id, live_id!(label)])
                .set_text(cx, &label);
            let state = self.view.zt_label(cx, &[id, live_id!(state)]);
            state.set_tone(cx, tone);
            state.set_text(cx, &note);
            let can_match = connection.online
                && matches!(connection.role, Role::Trade | Role::Both)
                && connection.account.is_some();
            let match_btn = self.view.zt_button(cx, &[id, live_id!(match_btn)]);
            match_btn.set_visible(cx, can_match);
            match_btn.set_text(
                cx,
                match self.locale {
                    Locale::Vi => "Khớp mã",
                    Locale::En => "Match",
                },
            );
            let sure = self.removing.as_ref() == Some(&connection.id);
            let text = self.locale.text(if sure {
                Message::RemoveSure
            } else {
                Message::Remove
            });
            let button = self.view.zt_button(cx, &[id, live_id!(remove)]);
            button.set_text(cx, text);
            button.update(cx, |button| {
                button.tone = if sure { Tone::Error } else { Tone::Muted };
            });
        }
    }

    fn lines(&self) -> Vec<journal::Line> {
        journal::lines(self.program_here, self.signed_in)
    }

    fn open_journal(&mut self, cx: &mut Cx) {
        let say = |message| self.locale.text(message).to_string();
        let steps = self.lines().into_iter().map(|line| GuideStep {
            title: say(line.title),
            text: say(line.text),
            mood: line.mood,
            action: line.action,
        });
        let words = GuideWords {
            count: say(Message::GuideCount),
            skip: say(Message::GuideSkip),
            back: say(Message::GuideBack),
            next: say(Message::GuideNext),
            done: say(Message::GuideDone),
            act: say(Message::GuideAct),
        };
        let steps = steps.collect();
        self.view.zt_guide(cx, ids!(journal)).open(cx, steps, words);
    }

    fn handle_journal(&mut self, cx: &mut Cx, action: GuideAction) {
        let place = |cx: &mut Cx, step: usize| {
            let line = *self.lines().get(step)?;
            let area = self.view.widget(cx, line.target).area();
            let shown = !line.target.is_empty() && area.is_valid(cx);
            let place = area.rect(cx);
            (shown && place.size.y > 0.0).then_some(place)
        };
        match action {
            GuideAction::Entered(step) => {
                let list = self.view.widget(cx, ids!(list));
                let place = place(cx, step);
                let view = list.borrow_mut::<View>();
                if let (Some(place), Some(mut view)) = (place, view) {
                    if view.area().rect(cx).size.y > place.size.y {
                        view.scroll_into_view_abs(cx, place);
                    }
                };
            }
            GuideAction::Look(step) => {
                let place = place(cx, step);
                self.view.zt_guide(cx, ids!(journal)).point(cx, place);
            }
            GuideAction::Act(step) => {
                let target = self.lines().get(step).map_or(&[][..], |line| line.target);
                self.view.zt_button(cx, target).press(cx);
            }
            GuideAction::Closed | GuideAction::None => {}
        }
    }

    fn pair_at_right(&self, cx: &mut Cx, right_idx: usize) {
        let left = self.left_rows();
        let right = self.right_rows(&left);
        let Some(map) = self.map_state.as_ref() else {
            return;
        };
        let source = left.get(self.map_selected).map(|at| &map.sources[*at]);
        let target = right.get(right_idx).map(|at| &map.targets[*at]);
        if let (Some((data_sym, _, _, _)), Some(trade_sym)) = (source, target) {
            self.report(
                cx,
                ConnectionsAction::PairSymbol {
                    connector_id: map.connector_id.clone(),
                    data_symbol: data_sym.clone(),
                    trade_symbol: trade_sym.clone(),
                },
            );
        }
    }

    fn report(&self, cx: &mut Cx, action: ConnectionsAction) {
        cx.widget_action(self.widget_uid(), action);
    }
}

impl Widget for ConnectionsDialog {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        if self.map_state.is_some() {
            match event {
                Event::MouseDown(md) => {
                    for (idx, id) in MAP_LEFT.into_iter().enumerate() {
                        let rect = self.view.widget(cx, &[id]).area().rect(cx);
                        if rect.size.y > 0.0 && rect.contains(md.abs) {
                            self.map_dragging = Some(idx);
                            self.map_selected = idx;
                            self.render_map(cx);
                            break;
                        }
                    }
                }
                Event::MouseUp(mu) => {
                    if let Some(drag_idx) = self.map_dragging.take() {
                        self.map_selected = drag_idx;
                        for (r_idx, id) in MAP_RIGHT.into_iter().enumerate() {
                            let rect = self.view.widget(cx, &[id]).area().rect(cx);
                            if rect.size.y > 0.0 && rect.contains(mu.abs) {
                                self.pair_at_right(cx, r_idx);
                                break;
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        self.view.handle_event(cx, event, scope);
        let Event::Actions(actions) = event else {
            return;
        };
        if self.view.modal(cx, ids!(modal)).dismissed(actions) {
            self.view.zt_guide(cx, ids!(journal)).close(cx);
            self.report(cx, ConnectionsAction::Closed);
        }
        if self.view.zt_button(cx, ids!(close)).clicked(actions) {
            self.view.modal(cx, ids!(modal)).close(cx);
            self.report(cx, ConnectionsAction::Closed);
        }
        // A computer that is linked already only has to open its manager.
        let manage = if self.ids.is_empty() {
            ConnectionsAction::ConnectHere
        } else {
            ConnectionsAction::OpenHere
        };
        let buttons: [(&[LiveId], ConnectionsAction); 6] = [
            (ids!(sign_in), ConnectionsAction::SignIn),
            (ids!(manage), manage),
            (ids!(step_get.go), ConnectionsAction::Download),
            (ids!(step_link.go), ConnectionsAction::AskCode),
            (ids!(windows.go), ConnectionsAction::DownloadApp("windows")),
            (ids!(android.go), ConnectionsAction::DownloadApp("android")),
        ];
        for (id, action) in buttons {
            if self.view.zt_button(cx, id).clicked(actions) {
                self.report(cx, action);
            }
        }
        if self.view.zt_button(cx, ids!(guide)).clicked(actions) {
            self.open_journal(cx);
        }
        for action in self.view.zt_guide(cx, ids!(journal)).actions(actions) {
            self.handle_journal(cx, action);
        }
        if self.view.zt_button(cx, ids!(copy)).clicked(actions) {
            cx.copy_to_clipboard(&self.code);
            self.copied = true;
            self.set(cx, ids!(copy), Message::Copied);
        }
        if self.view.zt_button(cx, ids!(map_back)).clicked(actions) {
            self.map_state = None;
            self.map_query.clear();
            self.map_query_right.clear();
            self.report(cx, ConnectionsAction::CloseMapping);
        }
        let map_search_uid = self.view.zt_input(cx, ids!(map_search.input)).widget_uid();
        for action in actions
            .filter_widget_actions_cast::<makepad_widgets::text_input::TextInputAction>(
                map_search_uid,
            )
        {
            if let makepad_widgets::text_input::TextInputAction::Changed(text) = action {
                self.map_query = text;
                self.map_selected = 0;
                self.render_map(cx);
            }
        }
        let right_uid = self
            .view
            .zt_input(cx, ids!(map_search_right.input))
            .widget_uid();
        for action in actions
            .filter_widget_actions_cast::<makepad_widgets::text_input::TextInputAction>(right_uid)
        {
            if let makepad_widgets::text_input::TextInputAction::Changed(text) = action {
                self.map_query_right = text;
                self.render_map(cx);
            }
        }
        if self.map_state.is_some() {
            if let Some(id) = self
                .view
                .zt_menu(cx, ids!(map_source_pick.menu))
                .selected(actions)
            {
                self.view.popover(cx, ids!(map_source_pick)).close(cx);
                if id.0 >= 7000 {
                    self.map_source_idx = (id.0 - 7000) as usize;
                    self.map_selected = 0;
                    self.render_map(cx);
                }
            }
            for (idx, id) in MAP_LEFT.into_iter().enumerate() {
                if self.view.zt_button(cx, &[id]).clicked(actions) {
                    self.map_selected = idx;
                    self.render_map(cx);
                }
            }
            for (idx, id) in MAP_RIGHT.into_iter().enumerate() {
                if self.view.zt_button(cx, &[id]).clicked(actions) {
                    self.pair_at_right(cx, idx);
                }
            }
        }
        for (index, id) in OWN.into_iter().enumerate() {
            if self
                .view
                .zt_button(cx, &[id, live_id!(match_btn)])
                .clicked(actions)
            {
                if let Some(chosen) = self.ids.get(index).cloned() {
                    self.report(cx, ConnectionsAction::MatchSymbols(chosen));
                }
                continue;
            }
            let button = self.view.zt_button(cx, &[id, live_id!(remove)]);
            if !button.clicked(actions) {
                continue;
            }
            let Some(chosen) = self.ids.get(index).cloned() else {
                continue;
            };
            if self.removing.as_ref() == Some(&chosen) {
                self.removing = None;
                self.report(cx, ConnectionsAction::Remove(chosen));
            } else {
                self.removing = Some(chosen);
                button.set_text(cx, self.locale.text(Message::RemoveSure));
                button.update(cx, |button| button.tone = Tone::Error);
            }
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        // The two lists stay side by side on a phone too, so the lines can join their rows.
        self.view.draw_walk_all(cx, scope, walk);
        // From where the rows were drawn now; the lines move with them on the next frame.
        self.show_links(cx);
        DrawStep::done()
    }
}

impl ConnectionsDialogRef {
    pub fn open(&self, cx: &mut Cx) {
        if let Some(mut dialog) = self.borrow_mut() {
            dialog.removing = None;
            dialog.view.zt_dialog(cx, ids!(content)).reset();
            dialog.view.modal(cx, ids!(modal)).open(cx);
        }
    }

    pub fn close(&self, cx: &mut Cx) {
        if let Some(dialog) = self.borrow_mut() {
            dialog.view.zt_guide(cx, ids!(journal)).close(cx);
            dialog.view.modal(cx, ids!(modal)).close(cx);
        }
    }

    pub fn show(&self, cx: &mut Cx, state: DialogState) {
        if let Some(mut dialog) = self.borrow_mut() {
            dialog.show(cx, state);
        }
    }

    pub fn actions(&self, actions: &Actions) -> Vec<ConnectionsAction> {
        actions
            .filter_widget_actions_cast::<ConnectionsAction>(self.widget_uid())
            .collect()
    }
}
