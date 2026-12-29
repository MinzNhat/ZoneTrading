//! A small button that opens a list: the intervals and the kinds of chart.
use super::{kind_entries, kind_icon, kind_name, picked_kind};
use crate::i18n::{Locale, Message};
use makepad_widgets::{popover::PopoverWidgetExt, *};
use zt_core::market::{BarTimeframes, ChartKind, Timeframe};
use zt_ui::components::{
    Icon, MenuEntry, MenuItem, Trailing, ZtButtonWidgetExt, ZtMenuWidgetRefExt,
};

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.MenuPickerBase = #(MenuPicker::register_widget(vm))
        mod.widgets.MenuPicker = set_type_default() do mod.widgets.MenuPickerBase{
            width: Fit height: Fit
            popup := ZtPopover{
                button := ZtIconButton{ width: 28 height: 24 icon_size: 15 icon_stroke: 1.7 radius: 5 tone: Tone.Muted touch_margin: Inset{top: 8 bottom: 8 left: 6 right: 6} }
                content := ZtPanel{
                    width: 156
                    padding: 4
                    surface: Surface.Card
                    edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                    radius: 6
                    menu := ZtMenu{ row_height: 28 row_gap: 2 padding_x: 7 gap: 7 icon_size: 13 radius: 4 }
                }
            }
        }
    }
}
use dsl::script_mod as picker_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    picker_script_mod(vm);
}

#[derive(Script, ScriptHook, Widget)]
pub struct MenuPicker {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
}

impl Widget for MenuPicker {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
        if let Event::Actions(actions) = event {
            let popup = self.view.popover(cx, ids!(popup));
            let button = self.view.zt_button(cx, ids!(button));
            if popup.opened(actions) {
                button.set_open(cx, true);
            }
            if popup.closed(actions) || popup.dismissed(actions) {
                button.set_open(cx, false);
            }
            let menu = popup.content().zt_menu(cx, ids!(menu));
            if menu.selected(actions).is_some() {
                popup.close(cx);
            }
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        self.view.draw_walk(cx, scope, walk)
    }
}

impl MenuPickerRef {
    fn set_entries(&self, cx: &mut Cx, entries: Vec<MenuEntry>) {
        if let Some(picker) = self.borrow() {
            let popup = picker.view.popover(cx, ids!(popup));
            let menu = popup.content().zt_menu(cx, ids!(menu));
            menu.set_entries(cx, entries);
        }
    }

    fn picked(&self, cx: &mut Cx, actions: &Actions) -> Option<LiveId> {
        let picker = self.borrow()?;
        let popup = picker.view.popover(cx, ids!(popup));
        let menu = popup.content().zt_menu(cx, ids!(menu));
        menu.selected(actions)
    }

    /// `footprint`: whether the chart's source offers it (see `offers_footprint`).
    pub fn show_kind(&self, cx: &mut Cx, kind: ChartKind, footprint: bool, locale: Locale) {
        if let Some(picker) = self.borrow() {
            let button = picker.view.zt_button(cx, ids!(button));
            button.update(cx, |button| button.icon = kind_icon(kind));
            let label = locale.text(Message::ChartType);
            let name = locale.text(kind_name(kind));
            button.set_tooltip(cx, &format!("{label}: {name}"));
        }
        self.set_entries(cx, kind_entries(kind, footprint, locale));
    }

    pub fn picked_kind(&self, cx: &mut Cx, actions: &Actions) -> Option<ChartKind> {
        self.picked(cx, actions).and_then(picked_kind)
    }

    /// The intervals of the bar, with the open one as the text of the button.
    pub fn show_timeframe(&self, cx: &mut Cx, open: Timeframe, bar: BarTimeframes, locale: Locale) {
        if let Some(picker) = self.borrow() {
            let button = picker.view.zt_button(cx, ids!(button));
            button.set_text(cx, open.as_str());
            let label = locale.text(Message::TabTimeframes);
            button.set_tooltip(cx, &format!("{label}: {}", open.as_str()));
        }
        let row = |one: Timeframe| {
            let id = LiveId::from_str(one.as_str());
            let mut item = MenuItem::new(id, Icon::None, one.as_str()).trailing(Trailing::Check);
            item.active = one == open;
            MenuEntry::Row(item)
        };
        let shown = Timeframe::all().filter(|one| *one == open || bar.has(*one));
        self.set_entries(cx, shown.map(row).collect());
    }

    pub fn picked_timeframe(&self, cx: &mut Cx, actions: &Actions) -> Option<Timeframe> {
        let id = self.picked(cx, actions)?;
        Timeframe::all().find(|one| LiveId::from_str(one.as_str()) == id)
    }
}
