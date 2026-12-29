//! The small bar over a chart for the chosen drawing: templates, colour, line width/style
//! dropdowns, text colour/size/align/position dropdowns, extend, intervals, lock and more.
use super::templates::{DrawingTemplatesWidgetExt, TemplateAction};
use crate::i18n::{Locale, Message};
use makepad_widgets::{popover::PopoverWidgetExt, text_input::TextInputAction, *};
use serde_json::{json, Value};
use zt_application::chart_settings::colour_text;
use zt_core::drawings::alerts::can_alert;
use zt_core::drawings::Drawing;
use zt_core::drawings::Kind;
use zt_core::market::Timeframe;
use zt_ui::{
    components::{
        Icon, MenuEntry, MenuItem, Trailing, ZtButtonWidgetExt, ZtColourPickerWidgetRefExt,
        ZtInputWidgetExt, ZtInputWidgetRefExt, ZtMenuWidgetRefExt,
    },
    tokens::rgb,
};

const WIDTHS: [(LiveId, f64, &str); 5] = [
    (live_id!(width_half), 0.5, "0.5px"),
    (live_id!(width_1), 1.0, "1px"),
    (live_id!(width_2), 2.0, "2px"),
    (live_id!(width_3), 3.0, "3px"),
    (live_id!(width_4), 4.0, "4px"),
];
const STYLES: [(LiveId, &str, Icon, Message); 4] = [
    (live_id!(solid), "solid", Icon::Stroke, Message::StyleSolid),
    (
        live_id!(dashed),
        "dashed",
        Icon::StrokeDashed,
        Message::StyleDashed,
    ),
    (
        live_id!(dotted),
        "dotted",
        Icon::StrokeDotted,
        Message::StyleDotted,
    ),
    (
        live_id!(dash_dot),
        "dash-dot",
        Icon::StrokeDashDot,
        Message::StyleDashDot,
    ),
];
const FONT_SIZES: [(LiveId, f64); 14] = [
    (live_id!(fs_6), 6.0),
    (live_id!(fs_7), 7.0),
    (live_id!(fs_8), 8.0),
    (live_id!(fs_9), 9.0),
    (live_id!(fs_10), 10.0),
    (live_id!(fs_11), 11.0),
    (live_id!(fs_12), 12.0),
    (live_id!(fs_14), 14.0),
    (live_id!(fs_16), 16.0),
    (live_id!(fs_18), 18.0),
    (live_id!(fs_20), 20.0),
    (live_id!(fs_24), 24.0),
    (live_id!(fs_28), 28.0),
    (live_id!(fs_36), 36.0),
];
const TEXT_ALIGNS: [(LiveId, &str, Icon, Message); 3] = [
    (
        live_id!(align_left),
        "left",
        Icon::AlignLeft,
        Message::AlignLeft,
    ),
    (
        live_id!(align_center),
        "center",
        Icon::AlignCenter,
        Message::AlignCenter,
    ),
    (
        live_id!(align_right),
        "right",
        Icon::AlignRight,
        Message::AlignRight,
    ),
];
const TEXT_POSITIONS: [(LiveId, &str, Icon, Message); 3] = [
    (
        live_id!(pos_above),
        "above",
        Icon::PosAbove,
        Message::PosAbove,
    ),
    (
        live_id!(pos_middle),
        "middle",
        Icon::PosMiddle,
        Message::PosMiddle,
    ),
    (
        live_id!(pos_below),
        "below",
        Icon::PosBelow,
        Message::PosBelow,
    ),
];
/// Below these widths of a chart the bar leaves out the line style/width dropdowns.
const STYLES_ROOM: f64 = 360.0;
const WIDTHS_ROOM: f64 = 300.0;

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        let Small = ZtIconButton{ width: 22 height: 22 icon_size: 13 icon_stroke: 1.7 radius: 4 tone: Tone.Muted touch_margin: Inset{top: 5 bottom: 5} }
        let Gap = ZtPanel{ width: 1 height: 14 margin: Inset{left: 2 right: 2} edges: Inset{left: 1} }

        mod.widgets.DrawingBarBase = #(DrawingBar::register_widget(vm))
        mod.widgets.DrawingBar = set_type_default() do mod.widgets.DrawingBarBase{
            width: Fit height: Fit
            visible: false
            ZtPanel{
                width: Fit height: 28
                flow: Right spacing: 1
                padding: Inset{left: 4 right: 4}
                align: Align{x: 0.0 y: 0.5}
                surface: Surface.Card
                edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                radius: 6
                templates := DrawingTemplates{
                    plain: true
                    popup.button +: { width: 22 height: 22 icon_size: 13 padding_x: 0 }
                }
                gap_colour := Gap{}
                colour := ZtPopover{
                    colour_button := ZtButton{ width: 22 height: 22 radius: 4 padding_x: 3 }
                    content := ZtPanel{
                        width: 236
                        flow: Down spacing: 8 padding: 10
                        surface: Surface.Card
                        edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                        radius: 6
                        picker := ZtColourPicker{}
                        colour_hex := ZtField{ height: 28 radius: 5 surface: Surface.Field spacing: 0 icon.visible: false }
                    }
                }
                pos_colours := View{
                    visible: false
                    width: Fit height: Fit
                    flow: Right spacing: 2
                    align: Align{x: 0.0 y: 0.5}
                    pos_profit := ZtPopover{
                        pos_profit_button := ZtButton{ width: 22 height: 22 radius: 4 padding_x: 3 }
                        content := ZtPanel{
                            width: 236
                            flow: Down spacing: 8 padding: 10
                            surface: Surface.Card
                            edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                            radius: 6
                            pos_profit_picker := ZtColourPicker{}
                            pos_profit_hex := ZtField{ height: 28 radius: 5 surface: Surface.Field spacing: 0 icon.visible: false }
                        }
                    }
                    pos_loss := ZtPopover{
                        pos_loss_button := ZtButton{ width: 22 height: 22 radius: 4 padding_x: 3 }
                        content := ZtPanel{
                            width: 236
                            flow: Down spacing: 8 padding: 10
                            surface: Surface.Card
                            edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                            radius: 6
                            pos_loss_picker := ZtColourPicker{}
                            pos_loss_hex := ZtField{ height: 28 radius: 5 surface: Surface.Field spacing: 0 icon.visible: false }
                        }
                    }
                    pos_entry := ZtPopover{
                        pos_entry_button := ZtButton{ width: 22 height: 22 radius: 4 padding_x: 3 }
                        content := ZtPanel{
                            width: 236
                            flow: Down spacing: 8 padding: 10
                            surface: Surface.Card
                            edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                            radius: 6
                            pos_entry_picker := ZtColourPicker{}
                            pos_entry_hex := ZtField{ height: 28 radius: 5 surface: Surface.Field spacing: 0 icon.visible: false }
                        }
                    }
                }
                width_pop := ZtPopover{
                    width_button := ZtButton{ height: 22 radius: 4 padding_x: 5 size: 10 tone: Tone.Muted }
                    content := ZtPanel{
                        width: 104
                        padding: 4
                        surface: Surface.Card
                        edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                        radius: 6
                        width_menu := ZtMenu{ row_height: 26 padding_x: 8 reserve: 140 }
                    }
                }
                style_pop := ZtPopover{
                    style_button := Small{ icon: IconName.Stroke icon_size: 14 icon_stroke: 2.0 }
                    content := ZtPanel{
                        width: 144
                        padding: 4
                        surface: Surface.Card
                        edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                        radius: 6
                        style_menu := ZtMenu{ row_height: 26 padding_x: 8 reserve: 120 }
                    }
                }
                text_controls := View{
                    width: Fit height: Fit
                    visible: false
                    flow: Right spacing: 1
                    align: Align{x: 0.0 y: 0.5}
                    Gap{}
                    text_colour := ZtPopover{
                        text_colour_button := ZtButton{ width: 22 height: 22 radius: 4 padding_x: 3 }
                        content := ZtPanel{
                            width: 236
                            flow: Down spacing: 8 padding: 10
                            surface: Surface.Card
                            edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                            radius: 6
                            text_picker := ZtColourPicker{}
                            text_colour_hex := ZtField{ height: 28 radius: 5 surface: Surface.Field spacing: 0 icon.visible: false }
                        }
                    }
                    text_size := ZtPopover{
                        text_size_button := ZtButton{ height: 22 radius: 4 padding_x: 5 size: 10 tone: Tone.Muted }
                        content := ZtPanel{
                            width: 96
                            flow: Down spacing: 4 padding: 4
                            surface: Surface.Card
                            edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                            radius: 6
                            text_size_input := ZtField{
                                height: 26
                                radius: 4
                                surface: Surface.Field
                                spacing: 0
                                padding: Inset{left: 6 right: 6}
                                icon.visible: false
                            }
                            text_size_menu := ZtMenu{ row_height: 24 padding_x: 8 reserve: 220 }
                        }
                    }
                    text_align := ZtPopover{
                        text_align_button := Small{ icon: IconName.AlignCenter icon_size: 13 }
                        content := ZtPanel{
                            width: 124
                            padding: 4
                            surface: Surface.Card
                            edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                            radius: 6
                            text_align_menu := ZtMenu{ row_height: 26 padding_x: 8 reserve: 96 }
                        }
                    }
                    text_pos := ZtPopover{
                        text_pos_button := Small{ icon: IconName.PosMiddle icon_size: 13 }
                        content := ZtPanel{
                            width: 132
                            padding: 4
                            surface: Surface.Card
                            edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                            radius: 6
                            text_pos_menu := ZtMenu{ row_height: 26 padding_x: 8 reserve: 96 }
                        }
                    }
                }
                extend := View{
                    width: Fit height: Fit
                    visible: false
                    flow: Right spacing: 2
                    align: Align{x: 0.0 y: 0.5}
                    Gap{}
                    extend_btn := Small{ icon: IconName.ExtendCurrent icon_size: 14 }
                    extend_bars := ZtField{
                        width: 40 height: 22
                        visible: false
                        spacing: 0
                        padding: Inset{left: 4 right: 4}
                        radius: 4
                        icon.visible: false
                        input.text: "15"
                    }
                }
                gap_shown := Gap{}
                shown := ZtPopover{
                    shown_button := ZtButton{ height: 22 radius: 4 padding_x: 5 size: 10 tone: Tone.Muted }
                    content := ZtPanel{
                        width: 190
                        padding: 4
                        surface: Surface.Card
                        edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                        radius: 6
                        shown_menu := ZtMenu{ row_height: 26 padding_x: 8 reserve: 240 }
                    }
                }
                Gap{}
                place_limit := ZtButton{
                    visible: false
                    height: 22 radius: 4 padding_x: 6 size: 10 gap: 4
                    icon: IconName.TrendingUp icon_size: 12 icon_stroke: 1.7
                    tone: Tone.AccentText
                }
                words := Small{ icon: IconName.ToolText }
                lock := Small{ icon: IconName.LockOpen }
                alert := Small{ icon: IconName.Bell }
                copy := Small{ icon: IconName.Copy }
                settings := Small{ icon: IconName.Sliders }
                delete := Small{ icon: IconName.Trash }
            }
        }
    }
}
use dsl::script_mod as bar_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    bar_script_mod(vm);
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum BarAction {
    /// A field of the drawing with its new value.
    Style(&'static str, Value),
    /// Toggle or update "Extend from current bar" and its bar offset.
    ExtendFromCurrent(bool, u32),
    /// Only on these intervals; null for all.
    ShownOn(Value),
    PlaceLimit,
    Words,
    Lock,
    Alert,
    Copy,
    Settings,
    Template(TemplateAction),
    Delete,
    #[default]
    None,
}

#[derive(Script, ScriptHook, Widget)]
pub struct DrawingBar {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    #[rust]
    locale: Locale,
    #[rust]
    extend_enabled: bool,
    #[rust(15)]
    extend_bars: u32,
}

fn up_to(highest: Timeframe) -> Vec<&'static str> {
    let within = Timeframe::all().filter(|one| one.seconds() <= highest.seconds());
    within.map(Timeframe::as_str).collect()
}

/// The interval a list of intervals goes up to, if it is such a list.
fn ceiling(chosen: &[&str]) -> Option<Timeframe> {
    Timeframe::all().find(|one| {
        let all = up_to(*one);
        all.len() == chosen.len() && all.iter().all(|name| chosen.contains(name))
    })
}

fn format_width(width: f64) -> String {
    if (width - width.round()).abs() < 0.05 {
        format!("{}px", width.round() as i32)
    } else {
        format!("{width:.1}px")
    }
}

fn format_font_size(size: f64) -> String {
    if (size - size.round()).abs() < 0.01 {
        format!("{}", size.round() as i32)
    } else {
        let s = format!("{size:.2}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

impl DrawingBar {
    fn show_intervals(&self, cx: &mut Cx, drawing: &Drawing) {
        let text = |message| self.locale.text(message);
        let chosen = drawing.timeframes();
        let highest = chosen.as_deref().and_then(ceiling);
        let button = match (&chosen, highest) {
            (None, _) => text(Message::AllIntervals).to_string(),
            (_, Some(highest)) => format!("≤ {}", highest.as_str()),
            _ => text(Message::SomeIntervals).to_string(),
        };
        let shown = self.view.zt_button(cx, ids!(shown_button));
        shown.set_text(cx, &button);
        shown.set_tooltip(cx, text(Message::ShownOn));
        let row = |id, label: String, active| {
            let item = MenuItem::new(id, Icon::None, label).trailing(Trailing::Check);
            MenuEntry::Row(MenuItem { active, ..item })
        };
        let all = text(Message::AllIntervalsLong).to_string();
        let mut entries = vec![row(live_id!(all), all, chosen.is_none())];
        entries.extend(Timeframe::all().map(|one| {
            let label = format!("{} {}", one.as_str(), text(Message::AndBelow));
            let id = LiveId::from_str(one.as_str());
            row(id, label, highest == Some(one))
        }));
        let popup = self.view.popover(cx, ids!(shown));
        let menu = popup.content().zt_menu(cx, ids!(shown_menu));
        menu.set_entries(cx, entries);
    }

    fn show_width_and_style(&self, cx: &mut Cx, drawing: &Drawing) {
        let text = |message| self.locale.text(message);
        let fallback = 0.5;
        let width = drawing.width(fallback);
        let width_btn = self.view.zt_button(cx, ids!(width_button));
        width_btn.set_text(cx, &format_width(width));
        width_btn.set_tooltip(cx, text(Message::LineWidth));
        let width_entries = WIDTHS
            .iter()
            .map(|&(id, one, label)| {
                let active = (width - one).abs() < 0.05;
                let item =
                    MenuItem::new(id, Icon::Stroke, label.to_string()).trailing(Trailing::Check);
                MenuEntry::Row(MenuItem { active, ..item })
            })
            .collect();
        self.view
            .popover(cx, ids!(width_pop))
            .content()
            .zt_menu(cx, ids!(width_menu))
            .set_entries(cx, width_entries);

        let style = drawing.word("lineStyle").unwrap_or("solid");
        let (_, _, style_icon, style_msg) = STYLES
            .iter()
            .copied()
            .find(|&(_, one, _, _)| one == style)
            .unwrap_or(STYLES[0]);
        let style_btn = self.view.zt_button(cx, ids!(style_button));
        style_btn.update(cx, |button| button.icon = style_icon);
        style_btn.set_tooltip(cx, text(style_msg));
        let style_entries = STYLES
            .iter()
            .map(|&(id, one, icon, msg)| {
                let active = style == one;
                let item = MenuItem::new(id, icon, text(msg).to_string()).trailing(Trailing::Check);
                MenuEntry::Row(MenuItem { active, ..item })
            })
            .collect();
        self.view
            .popover(cx, ids!(style_pop))
            .content()
            .zt_menu(cx, ids!(style_menu))
            .set_entries(cx, style_entries);
    }

    fn show_text_controls(&self, cx: &mut Cx, drawing: &Drawing) {
        let text = |message| self.locale.text(message);
        let ink = drawing.text_colour();
        let button = self.view.zt_button(cx, ids!(text_colour_button));
        button.update(cx, |button| button.swatch = Some(ink));
        button.set_tooltip(cx, text(Message::TextColour));
        let bytes = ink.map(|part| (part * 255.0).round() as u32);
        let colour = bytes[0] << 16 | bytes[1] << 8 | bytes[2];
        let content = self.view.popover(cx, ids!(text_colour)).content();
        content
            .zt_colour_picker(cx, ids!(text_picker))
            .show(cx, colour & 0xff_ffff);
        let hex_input = content.zt_input(cx, ids!(text_colour_hex.input));
        if !hex_input.focused(cx) {
            let hex = colour_text(colour & 0xff_ffff);
            if hex_input.text() != hex {
                hex_input.set_text(cx, &hex);
            }
        }

        let size = drawing.font_size();
        let size_label = format_font_size(size);
        let size_btn = self.view.zt_button(cx, ids!(text_size_button));
        size_btn.set_text(cx, &size_label);
        size_btn.set_tooltip(cx, text(Message::FontSize));
        let size_content = self.view.popover(cx, ids!(text_size)).content();
        let size_input = size_content.zt_input(cx, ids!(text_size_input.input));
        if !size_input.focused(cx) && size_input.text() != size_label {
            size_input.set_text(cx, &size_label);
        }
        size_input.set_placeholder(cx, "6 - 72");
        let size_entries = FONT_SIZES
            .iter()
            .map(|&(id, one)| {
                let item =
                    MenuItem::new(id, Icon::None, format_font_size(one)).trailing(Trailing::Check);
                MenuEntry::Row(MenuItem {
                    active: (size - one).abs() < 0.05,
                    ..item
                })
            })
            .collect();
        size_content
            .zt_menu(cx, ids!(text_size_menu))
            .set_entries(cx, size_entries);

        let is_pattern =
            drawing.word("elliottPattern").is_some() || drawing.word("pathPattern").is_some();
        let show_align = !is_pattern;
        let show_pos = drawing.kind() != Kind::Text;
        self.view
            .widget(cx, ids!(text_align))
            .set_visible(cx, show_align);
        self.view
            .widget(cx, ids!(text_pos))
            .set_visible(cx, show_pos);

        if show_align {
            let cur_align = drawing
                .word("textAlign")
                .or_else(|| drawing.word("toolOptions/textAlign"))
                .or_else(|| drawing.word("noteSettings/textAlign"))
                .unwrap_or("center");
            let (_, _, align_icon, _) = TEXT_ALIGNS
                .iter()
                .copied()
                .find(|&(_, one, _, _)| one == cur_align)
                .unwrap_or(TEXT_ALIGNS[1]);
            let align_btn = self.view.zt_button(cx, ids!(text_align_button));
            align_btn.update(cx, |button| button.icon = align_icon);
            align_btn.set_tooltip(cx, text(Message::TextAlign));
            let align_entries = TEXT_ALIGNS
                .iter()
                .map(|&(id, one, icon, msg)| {
                    let item =
                        MenuItem::new(id, icon, text(msg).to_string()).trailing(Trailing::Check);
                    MenuEntry::Row(MenuItem {
                        active: cur_align == one,
                        ..item
                    })
                })
                .collect();
            self.view
                .popover(cx, ids!(text_align))
                .content()
                .zt_menu(cx, ids!(text_align_menu))
                .set_entries(cx, align_entries);
        }

        if show_pos {
            let default_pos = match drawing.kind() {
                Kind::Trendline | Kind::Arrow | Kind::Horizontal => "middle",
                _ => "above",
            };
            let raw_pos = drawing
                .word("textPosition")
                .or_else(|| drawing.word("toolOptions/textPosition"))
                .unwrap_or(default_pos);
            let cur_pos = match raw_pos {
                "top" => "above",
                "bottom" => "below",
                other => other,
            };
            let (_, _, pos_icon, _) = TEXT_POSITIONS
                .iter()
                .copied()
                .find(|&(_, one, _, _)| one == cur_pos)
                .unwrap_or(TEXT_POSITIONS[1]);
            let pos_btn = self.view.zt_button(cx, ids!(text_pos_button));
            pos_btn.update(cx, |button| button.icon = pos_icon);
            pos_btn.set_tooltip(cx, text(Message::TextPosition));
            let pos_entries = TEXT_POSITIONS
                .iter()
                .map(|&(id, one, icon, msg)| {
                    let item =
                        MenuItem::new(id, icon, text(msg).to_string()).trailing(Trailing::Check);
                    MenuEntry::Row(MenuItem {
                        active: cur_pos == one,
                        ..item
                    })
                })
                .collect();
            self.view
                .popover(cx, ids!(text_pos))
                .content()
                .zt_menu(cx, ids!(text_pos_menu))
                .set_entries(cx, pos_entries);
        }
    }

    /// The chosen drawing on a chart so wide, or nothing.
    pub fn show(&mut self, cx: &mut Cx, drawing: Option<&Drawing>, room: f64, locale: Locale) {
        self.locale = locale;
        self.view.set_visible(cx, drawing.is_some());
        let Some(drawing) = drawing else {
            return;
        };
        let text = |message| locale.text(message);
        let lines = true;
        let drawn = lines && drawing.kind() != Kind::Text;
        let has_text_style = drawing.has_text_style();
        let can_extend = drawing.supports_current_bar_extension();
        let (extend_on, extend_count) = drawing.current_bar_extension();
        (self.extend_enabled, self.extend_bars) = (extend_on, extend_count);
        let wide_room = room >= 520.0;
        let mid_room = room >= 400.0;
        let is_text = drawing.kind() == Kind::Text;
        let is_pos = drawing.kind() == Kind::Position;
        for (id, visible) in [
            (ids!(gap_colour), lines),
            (ids!(colour), lines && !is_text && !is_pos),
            (ids!(pos_colours), is_pos),
            (ids!(width_pop), drawn && mid_room && room >= WIDTHS_ROOM),
            (ids!(style_pop), drawn && wide_room && room >= STYLES_ROOM),
            (
                ids!(text_controls),
                has_text_style && (is_text || wide_room),
            ),
            (ids!(extend), can_extend && wide_room),
            (ids!(extend_bars), can_extend && wide_room && extend_on),
            (ids!(gap_shown), mid_room),
            (ids!(shown), mid_room),
            (ids!(place_limit), is_pos),
            (ids!(words), drawing.has_words() && mid_room),
            (ids!(copy), mid_room),
            (ids!(alert), can_alert(drawing)),
        ] {
            self.view.widget(cx, id).set_visible(cx, visible);
        }
        if is_pos {
            let mut sync_pos = |pop_id: &[LiveId],
                                btn_id: &[LiveId],
                                picker_id: &[LiveId],
                                hex_id: &[LiveId],
                                key: &str,
                                fallback: u32,
                                tip: &str| {
                let raw = drawing.word(key).unwrap_or("");
                let hex_val = zt_application::chart_settings::parse_colour(raw).unwrap_or(fallback)
                    & 0xff_ffff;
                let btn = self.view.zt_button(cx, btn_id);
                btn.update(cx, |b| b.swatch = Some(rgb(hex_val)));
                btn.set_tooltip(cx, tip);
                let pop_content = self.view.popover(cx, pop_id).content();
                pop_content
                    .zt_colour_picker(cx, picker_id)
                    .show(cx, hex_val);
                let hex_in = pop_content.zt_input(cx, hex_id);
                if !hex_in.focused(cx) {
                    let h = colour_text(hex_val);
                    if hex_in.text() != h {
                        hex_in.set_text(cx, &h);
                    }
                }
            };
            let (tp_tip, sl_tip, entry_tip) = match locale {
                Locale::Vi => ("Màu vùng TP", "Màu vùng SL", "Màu đường Entry"),
                Locale::En => ("Profit zone color", "Stop zone color", "Entry line color"),
            };
            sync_pos(
                ids!(pos_profit),
                ids!(pos_profit_button),
                ids!(pos_profit_picker),
                ids!(pos_profit_hex.input),
                "profitColor",
                0x22c55e,
                tp_tip,
            );
            sync_pos(
                ids!(pos_loss),
                ids!(pos_loss_button),
                ids!(pos_loss_picker),
                ids!(pos_loss_hex.input),
                "lossColor",
                0xef4444,
                sl_tip,
            );
            sync_pos(
                ids!(pos_entry),
                ids!(pos_entry_button),
                ids!(pos_entry_picker),
                ids!(pos_entry_hex.input),
                "positionPriceLineColor",
                0x64748b,
                entry_tip,
            );
        }
        let extend_btn = self.view.zt_button(cx, ids!(extend_btn));
        extend_btn.set_active(cx, extend_on);
        extend_btn.set_tooltip(cx, text(Message::ExtendFromCurrent));
        if can_extend && extend_on {
            let input = self.view.zt_input(cx, ids!(extend_bars.input));
            if !input.focused(cx) {
                let want = extend_count.to_string();
                if input.text() != want {
                    input.set_text(cx, &want);
                }
            }
            input.set_placeholder(cx, text(Message::ProjectionBars));
        }
        let ink = drawing.ink();
        let button = self.view.zt_button(cx, ids!(colour_button));
        button.update(cx, |button| button.swatch = Some(ink));
        button.set_tooltip(cx, text(Message::DrawingColour));
        let bytes = ink.map(|part| (part * 255.0).round() as u32);
        let colour = bytes[0] << 16 | bytes[1] << 8 | bytes[2];
        let content = self.view.popover(cx, ids!(colour)).content();
        content
            .zt_colour_picker(cx, ids!(picker))
            .show(cx, colour & 0xff_ffff);
        let hex_input = content.zt_input(cx, ids!(colour_hex.input));
        if !hex_input.focused(cx) {
            let hex = colour_text(colour & 0xff_ffff);
            if hex_input.text() != hex {
                hex_input.set_text(cx, &hex);
            }
        }
        self.show_width_and_style(cx, drawing);
        if has_text_style {
            self.show_text_controls(cx, drawing);
        }
        let templates = self.view.drawing_templates(cx, ids!(templates));
        templates.show(cx, drawing, locale);
        self.show_intervals(cx, drawing);
        let locked = drawing.is_locked();
        let (icon, name) = if locked {
            (Icon::Lock, Message::Unlock)
        } else {
            (Icon::LockOpen, Message::Lock)
        };
        let button = self.view.zt_button(cx, ids!(lock));
        button.update(cx, |button| button.icon = icon);
        button.set_active(cx, locked);
        let alert = drawing.flag("alertEnabled", false);
        self.view.zt_button(cx, ids!(alert)).set_active(cx, alert);
        let alert = if alert {
            Message::RemoveAlert
        } else {
            Message::AddAlert
        };
        let place_btn = self.view.zt_button(cx, ids!(place_limit));
        place_btn.set_text(cx, text(Message::PlaceLimit));
        place_btn.set_tooltip(cx, text(Message::PlaceLimitTip));
        for (id, name) in [
            (ids!(lock), name),
            (ids!(words), Message::EditText),
            (ids!(alert), alert),
            (ids!(copy), Message::Duplicate),
            (ids!(settings), Message::DrawingSettings),
            (ids!(delete), Message::DeleteDrawing),
        ] {
            let button = self.view.zt_button(cx, id);
            button.set_tooltip(cx, text(name));
        }
        self.view.redraw(cx);
    }

    fn tell(&self, cx: &mut Cx, action: BarAction) {
        cx.widget_action(self.widget_uid(), action);
    }
}

impl Widget for DrawingBar {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
        let Event::Actions(actions) = event else {
            return;
        };
        let width_pop = self.view.popover(cx, ids!(width_pop));
        if let Some(picked) = width_pop
            .content()
            .zt_menu(cx, ids!(width_menu))
            .selected(actions)
        {
            width_pop.close(cx);
            if let Some(&(_, width, _)) = WIDTHS.iter().find(|&&(id, _, _)| id == picked) {
                self.tell(cx, BarAction::Style("width", json!(width)));
            }
        }
        let style_pop = self.view.popover(cx, ids!(style_pop));
        if let Some(picked) = style_pop
            .content()
            .zt_menu(cx, ids!(style_menu))
            .selected(actions)
        {
            style_pop.close(cx);
            if let Some(&(_, style, _, _)) = STYLES.iter().find(|&&(id, _, _, _)| id == picked) {
                self.tell(cx, BarAction::Style("lineStyle", style.into()));
            }
        }
        let size_pop = self.view.popover(cx, ids!(text_size));
        let size_content = size_pop.content();
        if let Some(picked) = size_content
            .zt_menu(cx, ids!(text_size_menu))
            .selected(actions)
        {
            size_pop.close(cx);
            if let Some(&(_, size)) = FONT_SIZES.iter().find(|&&(id, _)| id == picked) {
                self.tell(cx, BarAction::Style("fontSize", json!(size)));
            }
        }
        let size_uid = size_content
            .zt_input(cx, ids!(text_size_input.input))
            .widget_uid();
        for action in actions.filter_widget_actions_cast::<TextInputAction>(size_uid) {
            let (raw, close) = match action {
                TextInputAction::Changed(text) => (text, false),
                TextInputAction::Returned(text, ..) => (text, true),
                _ => continue,
            };
            let cleaned = raw.trim().trim_end_matches("px").trim().replace(',', ".");
            if let Ok(parsed) = cleaned.parse::<f64>() {
                if parsed.is_finite() && (6.0..=72.0).contains(&parsed) {
                    let rounded = (parsed * 100.0).round() / 100.0;
                    self.tell(cx, BarAction::Style("fontSize", json!(rounded)));
                    if close {
                        size_pop.close(cx);
                    }
                }
            }
        }
        let align_pop = self.view.popover(cx, ids!(text_align));
        if let Some(picked) = align_pop
            .content()
            .zt_menu(cx, ids!(text_align_menu))
            .selected(actions)
        {
            align_pop.close(cx);
            if let Some(&(_, align, _, _)) = TEXT_ALIGNS.iter().find(|&&(id, _, _, _)| id == picked)
            {
                self.tell(cx, BarAction::Style("textAlign", align.into()));
            }
        }
        let pos_pop = self.view.popover(cx, ids!(text_pos));
        if let Some(picked) = pos_pop
            .content()
            .zt_menu(cx, ids!(text_pos_menu))
            .selected(actions)
        {
            pos_pop.close(cx);
            if let Some(&(_, pos, _, _)) =
                TEXT_POSITIONS.iter().find(|&&(id, _, _, _)| id == picked)
            {
                self.tell(cx, BarAction::Style("textPosition", pos.into()));
            }
        }
        if self.view.zt_button(cx, ids!(extend_btn)).clicked(actions) {
            let next = !self.extend_enabled;
            self.extend_enabled = next;
            self.tell(cx, BarAction::ExtendFromCurrent(next, self.extend_bars));
        }
        let bars_uid = self.view.zt_input(cx, ids!(extend_bars.input)).widget_uid();
        for action in actions.filter_widget_actions_cast::<TextInputAction>(bars_uid) {
            let text = match action {
                TextInputAction::Changed(text) | TextInputAction::Returned(text, ..) => text,
                _ => continue,
            };
            if let Ok(parsed) = text.trim().parse::<u32>() {
                let clamped = parsed.min(5_000);
                if clamped != self.extend_bars {
                    self.extend_bars = clamped;
                    self.tell(cx, BarAction::ExtendFromCurrent(true, clamped));
                }
            }
        }
        for (id, action) in [
            (ids!(place_limit), BarAction::PlaceLimit),
            (ids!(words), BarAction::Words),
            (ids!(lock), BarAction::Lock),
            (ids!(alert), BarAction::Alert),
            (ids!(copy), BarAction::Copy),
            (ids!(settings), BarAction::Settings),
            (ids!(delete), BarAction::Delete),
        ] {
            if self.view.zt_button(cx, id).clicked(actions) {
                self.tell(cx, action);
            }
        }
        let templates = self.view.drawing_templates(cx, ids!(templates));
        for action in templates.actions(actions) {
            self.tell(cx, BarAction::Template(action));
        }
        let content = self.view.popover(cx, ids!(colour)).content();
        let picker = content.zt_colour_picker(cx, ids!(picker));
        if let Some(colour) = picker.changed(actions) {
            let button = self.view.zt_button(cx, ids!(colour_button));
            button.update(cx, |button| button.swatch = Some(rgb(colour)));
            let hex_text = colour_text(colour);
            content
                .zt_input(cx, ids!(colour_hex.input))
                .set_text(cx, &hex_text);
            self.tell(cx, BarAction::Style("color", hex_text.into()));
        }
        let hex_uid = content.zt_input(cx, ids!(colour_hex.input)).widget_uid();
        for action in actions.filter_widget_actions_cast::<TextInputAction>(hex_uid) {
            let text = match action {
                TextInputAction::Changed(text) | TextInputAction::Returned(text, ..) => text,
                _ => continue,
            };
            let raw = text.trim().strip_prefix('#').unwrap_or(text.trim());
            if raw.len() == 6 {
                if let Ok(colour) = u32::from_str_radix(raw, 16) {
                    let button = self.view.zt_button(cx, ids!(colour_button));
                    button.update(cx, |button| button.swatch = Some(rgb(colour)));
                    picker.show(cx, colour);
                    self.tell(cx, BarAction::Style("color", colour_text(colour).into()));
                }
            }
        }
        let text_content = self.view.popover(cx, ids!(text_colour)).content();
        let text_picker = text_content.zt_colour_picker(cx, ids!(text_picker));
        if let Some(colour) = text_picker.changed(actions) {
            let button = self.view.zt_button(cx, ids!(text_colour_button));
            button.update(cx, |button| button.swatch = Some(rgb(colour)));
            let hex_text = colour_text(colour);
            text_content
                .zt_input(cx, ids!(text_colour_hex.input))
                .set_text(cx, &hex_text);
            self.tell(cx, BarAction::Style("textColor", hex_text.into()));
        }
        let text_hex_uid = text_content
            .zt_input(cx, ids!(text_colour_hex.input))
            .widget_uid();
        for action in actions.filter_widget_actions_cast::<TextInputAction>(text_hex_uid) {
            let text = match action {
                TextInputAction::Changed(text) | TextInputAction::Returned(text, ..) => text,
                _ => continue,
            };
            let raw = text.trim().strip_prefix('#').unwrap_or(text.trim());
            if raw.len() == 6 {
                if let Ok(colour) = u32::from_str_radix(raw, 16) {
                    let button = self.view.zt_button(cx, ids!(text_colour_button));
                    button.update(cx, |button| button.swatch = Some(rgb(colour)));
                    text_picker.show(cx, colour);
                    self.tell(
                        cx,
                        BarAction::Style("textColor", colour_text(colour).into()),
                    );
                }
            }
        }
        for (pop_id, btn_id, picker_id, hex_id, key) in [
            (
                ids!(pos_profit),
                ids!(pos_profit_button),
                ids!(pos_profit_picker),
                ids!(pos_profit_hex.input),
                "profitColor",
            ),
            (
                ids!(pos_loss),
                ids!(pos_loss_button),
                ids!(pos_loss_picker),
                ids!(pos_loss_hex.input),
                "lossColor",
            ),
            (
                ids!(pos_entry),
                ids!(pos_entry_button),
                ids!(pos_entry_picker),
                ids!(pos_entry_hex.input),
                "positionPriceLineColor",
            ),
        ] {
            let pop_content = self.view.popover(cx, pop_id).content();
            let pos_picker = pop_content.zt_colour_picker(cx, picker_id);
            if let Some(colour) = pos_picker.changed(actions) {
                let button = self.view.zt_button(cx, btn_id);
                button.update(cx, |button| button.swatch = Some(rgb(colour)));
                let hex_text = colour_text(colour);
                pop_content.zt_input(cx, hex_id).set_text(cx, &hex_text);
                self.tell(cx, BarAction::Style(key, hex_text.into()));
            }
            let pos_hex_uid = pop_content.zt_input(cx, hex_id).widget_uid();
            for action in actions.filter_widget_actions_cast::<TextInputAction>(pos_hex_uid) {
                let text = match action {
                    TextInputAction::Changed(text) | TextInputAction::Returned(text, ..) => text,
                    _ => continue,
                };
                let raw = text.trim().strip_prefix('#').unwrap_or(text.trim());
                if raw.len() == 6 {
                    if let Ok(colour) = u32::from_str_radix(raw, 16) {
                        let button = self.view.zt_button(cx, btn_id);
                        button.update(cx, |button| button.swatch = Some(rgb(colour)));
                        pos_picker.show(cx, colour);
                        self.tell(cx, BarAction::Style(key, colour_text(colour).into()));
                    }
                }
            }
        }
        let popup = self.view.popover(cx, ids!(shown));
        let menu = popup.content().zt_menu(cx, ids!(shown_menu));
        if let Some(picked) = menu.selected(actions) {
            popup.close(cx);
            let highest = Timeframe::all().find(|one| LiveId::from_str(one.as_str()) == picked);
            let chosen = highest.map_or(Value::Null, |one| json!(up_to(one)));
            self.tell(cx, BarAction::ShownOn(chosen));
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        self.view.draw_walk(cx, scope, walk)
    }
}

impl DrawingBarRef {
    pub fn show(&self, cx: &mut Cx, drawing: Option<&Drawing>, room: f64, locale: Locale) {
        if let Some(mut bar) = self.borrow_mut() {
            bar.show(cx, drawing, room, locale);
        }
    }

    pub fn actions(&self, actions: &Actions) -> Vec<BarAction> {
        let found = actions.filter_widget_actions_cast::<BarAction>(self.widget_uid());
        found.into_iter().collect()
    }

    /// Screen rect of a child control on the floating drawing bar (e.g. `extend_btn`, `extend_bars`, `words`, `settings`).
    pub fn spot(&self, cx: &Cx, id: &[LiveId]) -> Option<Rect> {
        let bar = self.borrow()?;
        if !bar.view.visible() {
            return None;
        }
        let w = bar.view.widget(cx, id);
        if !w.visible() {
            return None;
        }
        let r = w.area().rect(cx);
        (r.size.x > 1.0 && r.size.y > 1.0).then_some(r)
    }

    /// Visual helper for Zoni typing into the `extend_bars` input with live visible text.
    pub fn set_extend_input_text(&self, cx: &mut Cx, text: &str, focus: bool) {
        if let Some(mut bar) = self.borrow_mut() {
            bar.view.widget(cx, ids!(extend_bars)).set_visible(cx, true);
            let input = bar.view.zt_input(cx, ids!(extend_bars.input));
            input.set_text(cx, text);
            if focus {
                input.focus_end(cx);
            }
            bar.view.redraw(cx);
        }
    }

    /// Visual helper for Zoni clicking the Extend from current bar button.
    pub fn set_extend_button(&self, cx: &mut Cx, enabled: bool, bars: u32) {
        if let Some(mut bar) = self.borrow_mut() {
            bar.extend_enabled = enabled;
            bar.extend_bars = bars;
            bar.view
                .zt_button(cx, ids!(extend_btn))
                .set_active(cx, enabled);
            bar.view
                .widget(cx, ids!(extend_bars))
                .set_visible(cx, enabled);
            bar.view.redraw(cx);
        }
    }

    /// Closes any open popovers on the floating drawing bar (used on Stop/cancel).
    pub fn close_popovers(&self, cx: &mut Cx) {
        if let Some(bar) = self.borrow() {
            for id in [
                ids!(colour),
                ids!(pos_profit),
                ids!(pos_loss),
                ids!(pos_entry),
                ids!(width_pop),
                ids!(style_pop),
                ids!(text_colour),
                ids!(text_size),
                ids!(text_align),
                ids!(text_pos),
                ids!(shown),
            ] {
                bar.view.popover(cx, id).close(cx);
            }
        }
    }

    /// Opens the main colour popover on the floating drawing bar for Zoni's live colour pick.
    pub fn open_colour_popover(&self, cx: &mut Cx) {
        if let Some(bar) = self.borrow() {
            let pop = bar.view.popover(cx, ids!(colour));
            let btn = bar.view.widget(cx, ids!(colour_button)).area().rect(cx);
            if btn.size.x > 1.0 && btn.size.y > 1.0 {
                pop.open_at(cx, btn);
            }
        }
    }

    /// Screen rect of the colour picker swatch area inside the open `colour` popover.
    pub fn colour_picker_spot(&self, cx: &Cx) -> Option<Rect> {
        let bar = self.borrow()?;
        let content = bar.view.popover(cx, ids!(colour)).content();
        let r = content.widget(cx, ids!(picker)).area().rect(cx);
        (r.size.x > 1.0 && r.size.y > 1.0).then_some(r)
    }

    /// Applies `hex` visually to the swatch/picker and closes the `colour` popover.
    pub fn apply_colour_and_close(&self, cx: &mut Cx, hex: &str) {
        if let Some(bar) = self.borrow() {
            let raw = hex.trim().trim_start_matches('#');
            if let Ok(colour) = u32::from_str_radix(raw, 16) {
                let btn = bar.view.zt_button(cx, ids!(colour_button));
                btn.update(cx, |b| b.swatch = Some(rgb(colour)));
                let content = bar.view.popover(cx, ids!(colour)).content();
                content.zt_colour_picker(cx, ids!(picker)).show(cx, colour);
                content
                    .zt_input(cx, ids!(colour_hex.input))
                    .set_text(cx, &colour_text(colour));
            }
            bar.view.popover(cx, ids!(colour)).close(cx);
        }
    }

    /// Opens any quick-setting popover (`style_pop`, `width_pop`, `text_colour`, `text_size`,
    /// `text_align`, `text_pos`, `shown`) anchored to its button for Zoni's live animation.
    pub fn open_popover(&self, cx: &mut Cx, pop_id: &[LiveId], btn_id: &[LiveId]) {
        if let Some(bar) = self.borrow() {
            let pop = bar.view.popover(cx, pop_id);
            let btn = bar.view.widget(cx, btn_id).area().rect(cx);
            if btn.size.x > 1.0 && btn.size.y > 1.0 {
                pop.open_at(cx, btn);
            }
        }
    }

    /// Screen rect of a child widget inside an open `DrawingBar` popover.
    pub fn popover_content_spot(
        &self,
        cx: &Cx,
        pop_id: &[LiveId],
        child_id: &[LiveId],
    ) -> Option<Rect> {
        let bar = self.borrow()?;
        let content = bar.view.popover(cx, pop_id).content();
        let r = content.widget(cx, child_id).area().rect(cx);
        (r.size.x > 1.0 && r.size.y > 1.0).then_some(r)
    }

    /// Closes a specific popover on the floating drawing bar.
    pub fn close_popover(&self, cx: &mut Cx, pop_id: &[LiveId]) {
        if let Some(bar) = self.borrow() {
            bar.view.popover(cx, pop_id).close(cx);
        }
    }

    /// Applies `hex` visually to the `text_colour` swatch/picker and closes its popover.
    pub fn apply_text_colour_and_close(&self, cx: &mut Cx, hex: &str) {
        if let Some(bar) = self.borrow() {
            let raw = hex.trim().trim_start_matches('#');
            if let Ok(colour) = u32::from_str_radix(raw, 16) {
                let btn = bar.view.zt_button(cx, ids!(text_colour_button));
                btn.update(cx, |b| b.swatch = Some(rgb(colour)));
                let content = bar.view.popover(cx, ids!(text_colour)).content();
                content
                    .zt_colour_picker(cx, ids!(text_picker))
                    .show(cx, colour);
                content
                    .zt_input(cx, ids!(text_colour_hex.input))
                    .set_text(cx, &colour_text(colour));
            }
            bar.view.popover(cx, ids!(text_colour)).close(cx);
        }
    }

    /// Shows `text` inside the `text_size_input` field for Zoni's live font-size animation.
    pub fn set_text_size_input(&self, cx: &mut Cx, text: &str, focus: bool) {
        if let Some(bar) = self.borrow() {
            let content = bar.view.popover(cx, ids!(text_size)).content();
            let input = content.zt_input(cx, ids!(text_size_input.input));
            input.set_text(cx, text);
            if focus {
                input.focus_end(cx);
            }
        }
    }
}
