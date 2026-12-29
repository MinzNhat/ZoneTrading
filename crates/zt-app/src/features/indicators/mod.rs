//! The button with the indicators of a chart: every one that can be added, and those it has.
use crate::i18n::{Locale, Message};
use makepad_widgets::{popover::PopoverWidgetExt, text_input::TextInputAction, *};
use zt_studies::{offered, Change, Definition, Indicator, ALL, MOST};
use zt_ui::components::{
    Icon, MenuEntry, MenuItem, ZtButtonWidgetExt, ZtButtonWidgetRefExt, ZtInputWidgetRefExt,
    ZtMenuWidgetRefExt,
};

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        let Heading = View{
            width: Fill height: 22
            flow: Right
            padding: Inset{left: 5 right: 5}
            align: Align{x: 0.0 y: 0.5}
        }
        let List = ZtMenu{ row_height: 26 row_gap: 2 padding_x: 6 gap: 7 icon_size: 13 radius: 4 }

        mod.widgets.IndicatorMenuBase = #(IndicatorMenu::register_widget(vm))
        mod.widgets.IndicatorMenu = set_type_default() do mod.widgets.IndicatorMenuBase{
            width: Fit height: Fit
            popup := ZtPopover{
                button := ZtButton{ height: 24 radius: 5 padding_x: 7 gap: 5 icon: IconName.Indicators icon_stroke: 1.7 weight: Weight.Regular tone: Tone.Muted touch_margin: Inset{top: 8 bottom: 8 left: 4 right: 4} }
                content := ZtPanel{
                    width: 320
                    flow: Down spacing: 5
                    padding: 7
                    surface: Surface.Card
                    edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                    radius: 7
                    View{
                        width: Fill height: Fit
                        flow: Right spacing: 4
                        align: Align{x: 0.0 y: 0.5}
                        title := ZtLabel{ width: Fill size: 12 weight: Weight.Medium margin: Inset{left: 4 top: 2} }
                        // A new Pine script on this chart, as in the old list.
                        pine := ZtButton{ height: 22 radius: 4 padding_x: 6 gap: 4 size: 10.5 icon: IconName.Code icon_size: 12 icon_stroke: 1.7 variant: ButtonVariant.Outline weight: Weight.Regular tone: Tone.Muted }
                    }
                    find := ZtField{ height: 28 radius: 4 surface: Surface.Field }
                    Heading{
                        all_title := ZtLabel{ width: Fill size: 10 tone: Tone.Muted }
                        all_count := ZtLabel{ size: 10 tone: Tone.Muted }
                    }
                    all := List{ tallest: 224 }
                    none := ZtLabel{ visible: false width: Fill height: 56 justify: 0.5 tone: Tone.Muted margin: Inset{top: 20} }
                    chosen := View{
                        visible: false
                        width: Fill height: Fit
                        flow: Down spacing: 5
                        ZtPanel{ width: Fill height: 1 margin: Inset{top: 2 bottom: 2 left: 3 right: 3} edges: Inset{top: 1} }
                        Heading{
                            mine_title := ZtLabel{ width: Fill size: 10 tone: Tone.Muted }
                            mine_count := ZtLabel{ size: 10 tone: Tone.Muted }
                        }
                        mine := List{ row_height: 28 detail_height: 40 tallest: 180 }
                    }
                }
            }
        }
    }
}
use dsl::script_mod as menu_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    menu_script_mod(vm);
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum IndicatorAction {
    Change(Change),
    /// The settings of the one with this id.
    Settings(String),
    /// The source of the Pine script with this id.
    Code(String),
    /// A new Pine script for this chart.
    NewPine,
    /// A ready-made Pine script, added as it is.
    AddPine(String),
    #[default]
    None,
}

#[derive(Script, ScriptHook, Widget)]
pub struct IndicatorMenu {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    /// Only the icon, as in the corner of one of several charts.
    #[live]
    compact: bool,
    #[rust]
    mine: Vec<Indicator>,
    #[rust]
    filter: String,
    #[rust]
    locale: Locale,
}

impl IndicatorMenu {
    fn content(&self, cx: &Cx) -> WidgetRef {
        self.view.popover(cx, ids!(popup)).content()
    }

    fn tell(&self, cx: &mut Cx, action: IndicatorAction) {
        cx.widget_action(self.widget_uid(), action);
    }

    fn found(&self) -> Vec<&'static Definition> {
        let wanted = self.filter.trim().to_lowercase();
        let name = |one: &&Definition| self.locale.indicator(one.id).to_lowercase();
        let all = ALL.iter().filter(|one| offered(one));
        all.filter(|one| name(one).contains(&wanted)).collect()
    }

    /// A row with a switch, or with what is wrong about it.
    fn row(&self, one: &Indicator) -> MenuItem {
        let locale = self.locale;
        let known = one.definition().is_some();
        let mut item = MenuItem {
            id: LiveId::from_str(one.id()),
            label: one.label(locale.indicator(one.definition_id())),
            switch: Some(one.is_enabled()),
            faint: !one.is_enabled() || !known,
            tools: vec![(live_id!(remove), Icon::Trash)],
            ..MenuItem::default()
        };
        if known {
            item.tools.insert(0, (live_id!(settings), Icon::Sliders));
            if one.definition_id() == zt_pine::DEFINITION_ID {
                item.tools.insert(0, (live_id!(code), Icon::Code));
            }
        } else {
            item.detail = locale.text(Message::IndicatorUnavailable).into();
        }
        item
    }

    fn fill(&mut self, cx: &mut Cx) {
        let locale = self.locale;
        let found = self.found();
        let full = self.mine.len() >= MOST;
        let add = |one: &&Definition| {
            let mut item = MenuItem::new(
                LiveId::from_str(one.id),
                Icon::Plus,
                locale.indicator(one.id),
            );
            let mine = self.mine.iter();
            let count = mine.filter(|mine| mine.definition_id() == one.id).count();
            if count > 0 {
                item.hint = count.to_string();
            }
            item.faint = full;
            MenuEntry::Row(item)
        };
        let content = self.content(cx);
        for (id, text) in [
            (ids!(title), locale.text(Message::Indicators)),
            (ids!(all_title), locale.text(Message::FindIndicator)),
            (ids!(mine_title), locale.text(Message::OnThisChart)),
            (ids!(none), locale.text(Message::NothingFound)),
            (ids!(all_count), &found.len().to_string()),
            (ids!(mine_count), &self.mine.len().to_string()),
        ] {
            content.widget(cx, id).set_text(cx, text);
        }
        content.zt_button(cx, ids!(pine)).set_text(cx, "Pine");
        let field = content.zt_input(cx, ids!(find.input));
        field.set_placeholder(cx, locale.text(Message::FindIndicator));
        for (id, visible) in [
            (ids!(none), found.is_empty()),
            (ids!(chosen), !self.mine.is_empty()),
        ] {
            content.widget(cx, id).set_visible(cx, visible);
        }
        let mut entries: Vec<MenuEntry> = found.iter().map(add).collect();
        // Ready-made Pine scripts.
        use zt_pine::editor::examples::EXAMPLES;
        for (title, _) in EXAMPLES {
            if title
                .to_lowercase()
                .contains(self.filter.trim().to_lowercase().as_str())
            {
                let id = LiveId::from_str(title);
                entries.push(MenuEntry::Row(MenuItem::new(id, Icon::Code, title)));
            }
        }
        content.zt_menu(cx, ids!(all)).set_entries(cx, entries);
        let mine = self.mine.iter().map(|one| MenuEntry::Row(self.row(one)));
        content
            .zt_menu(cx, ids!(mine))
            .set_entries(cx, mine.collect());
        content.redraw(cx);
    }

    fn id_of(&self, picked: LiveId) -> Option<&Indicator> {
        let mut mine = self.mine.iter();
        mine.find(|one| LiveId::from_str(one.id()) == picked)
    }

    fn handle_lists(&mut self, cx: &mut Cx, actions: &Actions) {
        let content = self.content(cx);
        let find = content.zt_input(cx, ids!(find.input)).widget_uid();
        for action in actions.filter_widget_actions_cast::<TextInputAction>(find) {
            if let TextInputAction::Changed(text) = action {
                self.filter = text;
                self.fill(cx);
            }
        }
        if content.zt_button(cx, ids!(pine)).clicked(actions) {
            self.view.popover(cx, ids!(popup)).close(cx);
            self.tell(cx, IndicatorAction::NewPine);
        }
        if let Some(picked) = content.zt_menu(cx, ids!(all)).selected(actions) {
            use zt_pine::editor::examples::EXAMPLES;
            let example = EXAMPLES
                .iter()
                .find(|(title, _)| LiveId::from_str(title) == picked);
            if let Some((_, source)) = example {
                self.view.popover(cx, ids!(popup)).close(cx);
                self.tell(cx, IndicatorAction::AddPine(source.to_string()));
                return;
            }
            let mut all = ALL.iter();
            if let Some(one) = all.find(|one| LiveId::from_str(one.id) == picked) {
                self.tell(cx, IndicatorAction::Change(Change::Add(one)));
            }
        }
        let list = content.zt_menu(cx, ids!(mine));
        if let Some(one) = list.selected(actions).and_then(|id| self.id_of(id)) {
            let change = Change::Enable(one.id().into(), !one.is_enabled());
            self.tell(cx, IndicatorAction::Change(change));
        }
        let Some((row, tool)) = list.tool(actions) else {
            return;
        };
        let Some(id) = self.id_of(row).map(|one| one.id().to_string()) else {
            return;
        };
        if tool == live_id!(remove) {
            self.tell(cx, IndicatorAction::Change(Change::Remove(id)));
        } else if tool == live_id!(code) {
            self.view.popover(cx, ids!(popup)).close(cx);
            self.tell(cx, IndicatorAction::Code(id));
        } else {
            self.view.popover(cx, ids!(popup)).close(cx);
            self.tell(cx, IndicatorAction::Settings(id));
        }
    }
}

impl Widget for IndicatorMenu {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
        let Event::Actions(actions) = event else {
            return;
        };
        let popup = self.view.popover(cx, ids!(popup));
        let button = self.view.zt_button(cx, ids!(button));
        if popup.opened(actions) {
            button.set_open(cx, true);
        }
        if popup.closed(actions) || popup.dismissed(actions) {
            button.set_open(cx, false);
            // Lit while any of them is on.
            let on = self.mine.iter().any(Indicator::is_enabled);
            button.set_active(cx, on);
        }
        if button.clicked(actions) {
            self.filter.clear();
            let field = self.content(cx).zt_input(cx, ids!(find.input));
            field.set_text(cx, "");
            self.fill(cx);
        }
        self.handle_lists(cx, actions);
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        self.view.draw_walk(cx, scope, walk)
    }
}

impl IndicatorMenuRef {
    /// The indicators of the chart it belongs to.
    pub fn set_compact(&self, cx: &mut Cx, compact: bool) {
        if let Some(mut menu) = self.borrow_mut() {
            menu.compact = compact;
            let button = menu.view.zt_button(cx, ids!(popup.button));
            button.set_text(
                cx,
                if compact {
                    ""
                } else {
                    menu.locale.text(Message::Indicators)
                },
            );
            // On a phone the same square as the other buttons of the bar.
            button.update(cx, |b| {
                b.padding_x = if compact { 0.0 } else { 7.0 };
                b.icon_size = 15.0;
                b.gap = if compact { 0.0 } else { 5.0 };
                if compact {
                    b.hint.clear();
                    b.set_width(28.0);
                } else {
                    b.set_fit(true);
                }
            });
        }
    }
    pub fn show(&self, cx: &mut Cx, mine: &[Indicator], locale: Locale) {
        let Some(mut menu) = self.borrow_mut() else {
            return;
        };
        (menu.mine, menu.locale) = (mine.to_vec(), locale);
        let count = mine.iter().filter(|one| one.is_enabled()).count();
        let name = locale.text(Message::Indicators);
        let button = menu.view.zt_button(cx, ids!(button));
        if menu.compact {
            button.set_tooltip(cx, name);
        } else {
            button.set_text(cx, name);
            let hint = if count > 0 {
                count.to_string()
            } else {
                String::new()
            };
            button.update(cx, |button| button.hint = hint);
        }
        button.set_active(cx, count > 0);
        menu.fill(cx);
    }

    /// The menu's own button, when it is drawn.
    pub fn button_spot(&self, cx: &Cx) -> Option<Rect> {
        let menu = self.borrow()?;
        let button = menu.view.widget(cx, ids!(button));
        let rect = button.area().rect(cx);
        (menu.view.visible && rect.size.x > 1.0 && rect.size.y > 1.0).then_some(rect)
    }

    pub fn open(&self, cx: &mut Cx) {
        if let Some(menu) = self.borrow() {
            let popup = menu.view.popover(cx, ids!(popup));
            if !popup.is_open() {
                popup.open(cx);
            }
        }
    }

    pub fn close(&self, cx: &mut Cx) {
        if let Some(menu) = self.borrow() {
            menu.view.popover(cx, ids!(popup)).close(cx);
        }
    }

    /// Puts `typed` in the search, as if typed there.
    pub fn type_filter(&self, cx: &mut Cx, typed: &str) {
        if let Some(mut menu) = self.borrow_mut() {
            if menu.filter == typed {
                return;
            }
            menu.filter = typed.to_string();
            menu.content(cx)
                .widget(cx, ids!(find.input))
                .set_text(cx, typed);
            menu.fill(cx);
        }
    }

    /// The search field, the row of a built-in indicator that can be added (`found`), or
    /// the row of one on the chart, on the window.
    pub fn spot(&self, cx: &mut Cx, list: LiveId, row: Option<LiveId>) -> Option<Rect> {
        let menu = self.borrow()?;
        let content = menu.content(cx);
        let usable = |rect: Rect| (rect.size.x > 1.0 && rect.size.y > 1.0).then_some(rect);
        match row {
            None => usable(content.widget(cx, &[list]).area().rect(cx)),
            Some(row) => {
                let found = content.zt_menu(cx, &[list]);
                found.place_of(cx, row).and_then(usable)
            }
        }
    }

    /// Lights up a row, as under the pointer.
    pub fn point(&self, cx: &mut Cx, list: LiveId, row: Option<LiveId>) {
        if let Some(menu) = self.borrow() {
            menu.content(cx).zt_menu(cx, &[list]).point(cx, row);
        }
    }

    pub fn actions(&self, actions: &Actions) -> Vec<IndicatorAction> {
        actions
            .filter_widget_actions_cast::<IndicatorAction>(self.widget_uid())
            .collect()
    }
}
