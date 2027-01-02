//! The drawing tools: one button with all of them in a list, on the bar of the page when the
//! tools are docked, and with the favourites on a bar of their own when they float.
use crate::i18n::{Locale, Message};
use makepad_widgets::{popover::PopoverWidgetExt, *};
use zt_core::drawings::{Magnet, Tool, GROUPS};
use zt_ui::components::{
    Icon, MenuEntry, MenuItem, Side, Trailing, ZtButtonWidgetExt, ZtButtonWidgetRefExt,
    ZtMenuWidgetRefExt,
};

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.DrawingToolsBase = #(DrawingTools::register_widget(vm))
        mod.widgets.DrawingTools = set_type_default() do mod.widgets.DrawingToolsBase{
            width: Fit height: Fit
            flow: Right
            popup := ZtPopover{
                button := ZtIconButton{ width: 28 height: 24 icon: IconName.PenTool icon_size: 15 icon_stroke: 1.7 radius: 5 tone: Tone.Muted touch_margin: Inset{top: 8 bottom: 8 left: 6 right: 6} }
                content := ZtPanel{
                    width: 252
                    padding: 4
                    surface: Surface.Card
                    edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                    radius: 6
                    menu := ZtMenu{ row_height: 28 row_gap: 1 padding_x: 7 gap: 8 icon_size: 17 radius: 4 }
                }
            }
        }
    }
}
use dsl::script_mod as tools_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    tools_script_mod(vm);
}

/// What the hand that draws holds, the same over every chart.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hand {
    pub tool: Option<Tool>,
    pub stay: bool,
    pub magnet: Magnet,
    /// In the order of the menu; shown on the floating drawing toolbar only.
    pub favourites: Vec<Tool>,
    /// Whether the chosen chart has a step to undo, or to redo: the buttons are faint when not.
    /// Not saved with the hand.
    pub can_undo: bool,
    pub can_redo: bool,
    /// The picture the next sticker is. Kept with the looks, not with the hand.
    pub sticker: String,
}

impl Hand {
    pub fn favour(&mut self, tool: Tool) {
        let favoured = self.favourites.contains(&tool);
        let wanted = |one: &Tool| (*one == tool) != self.favourites.contains(one);
        self.favourites = if favoured {
            let own = self.favourites.iter().copied();
            own.filter(|one| *one != tool).collect()
        } else {
            Tool::all().filter(wanted).collect()
        };
    }

    /// For the few words this device keeps.
    pub fn text(&self) -> String {
        let names: Vec<&str> = self.favourites.iter().map(|one| one.id).collect();
        let stay = if self.stay { "stay" } else { "once" };
        format!("{},{stay},{}", self.magnet.as_str(), names.join(","))
    }

    pub fn parse(text: &str) -> Self {
        let mut words = text.split(',');
        let magnet = Magnet::of(words.next().unwrap_or_default());
        let stay = words.next() == Some("stay");
        let names: Vec<&str> = words.collect();
        Self {
            tool: None,
            stay,
            magnet,
            favourites: Tool::all().filter(|one| names.contains(&one.id)).collect(),
            ..Self::default()
        }
    }
}

#[derive(Clone, Debug, Default)]
pub enum ToolsAction {
    /// The same tool again puts it away.
    Pick(Tool),
    Magnet,
    Stay,
    Favour(Tool),
    /// A picture chosen for the next sticker: it takes the sticker tool.
    Sticker(&'static str),
    /// Puts the tool away: the plain pointer.
    Pointer,
    Clear,
    Undo,
    Redo,
    #[default]
    None,
}

#[derive(Script, ScriptHook, Widget)]
pub struct DrawingTools {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    /// One button each, made when there are first so many favourites.
    #[rust]
    buttons: Vec<WidgetRef>,
    #[rust]
    favourites: Vec<Tool>,
    /// The favourites come before the list, as on the floating bar.
    #[live]
    favourites_first: bool,
}

fn tool_of(id: LiveId) -> Option<Tool> {
    Tool::all().find(|one| LiveId::from_str(one.id) == id)
}

impl DrawingTools {
    fn entries(hand: &Hand, any: bool, locale: Locale) -> Vec<MenuEntry> {
        let mut entries = Vec::new();
        for group in GROUPS {
            let heading = locale.drawing_group(group.id).to_string();
            entries.push(MenuEntry::Heading(heading));
            for tool in group.tools {
                let id = LiveId::from_str(tool.id);
                let name = locale.drawing_tool(tool.id);
                let mut item = MenuItem::new(id, Icon::of_tool(tool.id), name);
                item.active = hand.tool == Some(*tool);
                item.side = Side::Star(hand.favourites.contains(tool));
                item.hint = match tool.id {
                    "trendline" => "Alt+T",
                    "horizontal" => "Alt+H",
                    "fibonacci" => "Alt+F",
                    "rectangle" => "Alt+R",
                    "measure" => "Shift",
                    _ => "",
                }
                .into();
                entries.push(MenuEntry::Row(item));
            }
            entries.push(MenuEntry::Separator);
        }
        let on = |on: bool| match on {
            true => Trailing::State(locale.text(Message::On)),
            false => Trailing::None,
        };
        let magnet = match hand.magnet {
            Magnet::Off => Message::MagnetOff,
            Magnet::Weak => Message::MagnetWeak,
            Magnet::Strong => Message::MagnetStrong,
        };
        let row = |id, icon, message| MenuItem::new(id, icon, locale.text(message));
        let mut item = row(live_id!(undo), Icon::Undo, Message::UndoDrawing);
        item.hint = "Ctrl+Z".into();
        item.faint = !hand.can_undo;
        entries.push(MenuEntry::Row(item));
        let mut item = row(live_id!(redo), Icon::Redo, Message::RedoDrawing);
        item.hint = "Ctrl+Y".into();
        item.faint = !hand.can_redo;
        entries.push(MenuEntry::Row(item));
        entries.push(MenuEntry::Separator);
        let item = row(live_id!(magnet), Icon::Magnet, magnet);
        let item = item.trailing(on(hand.magnet != Magnet::Off));
        entries.push(MenuEntry::Row(item));
        let item = row(live_id!(stay), Icon::PencilRuler, Message::StayDrawing);
        entries.push(MenuEntry::Row(item.trailing(on(hand.stay))));
        if any {
            entries.push(MenuEntry::Separator);
            let item = row(live_id!(clear), Icon::Trash, Message::ClearDrawings);
            entries.push(MenuEntry::Row(item));
        }
        entries
    }

    fn make_buttons(&mut self, cx: &mut Cx, count: usize) {
        let first = self.view.zt_button(cx, ids!(popup.button));
        let Some(like) = first.borrow().map(|button| button.like()) else {
            return;
        };
        for place in self.buttons.len()..count {
            let value: ScriptValue = like.as_object().into();
            let button = cx.with_vm(|vm| WidgetRef::script_from_value(vm, value));
            let id = LiveId::from_str("favourite").bytes_append(&[place as u8]);
            cx.widget_tree_insert_child_deep(self.widget_uid(), id, button.clone());
            self.buttons.push(button);
        }
    }

    fn pick(&self, cx: &mut Cx, picked: LiveId) {
        let action = match picked {
            live_id!(magnet) => ToolsAction::Magnet,
            live_id!(stay) => ToolsAction::Stay,
            live_id!(clear) => ToolsAction::Clear,
            live_id!(undo) => ToolsAction::Undo,
            live_id!(redo) => ToolsAction::Redo,
            _ => tool_of(picked).map_or(ToolsAction::None, ToolsAction::Pick),
        };
        // The two settings can be changed one after the other.
        if !matches!(
            action,
            ToolsAction::Magnet | ToolsAction::Stay | ToolsAction::Undo | ToolsAction::Redo
        ) {
            self.view.popover(cx, ids!(popup)).close(cx);
        }
        cx.widget_action(self.widget_uid(), action);
    }
}

impl Widget for DrawingTools {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
        for button in self.buttons.iter().take(self.favourites.len()) {
            button.handle_event(cx, event, scope);
        }
        let Event::Actions(actions) = event else {
            return;
        };
        let popup = self.view.popover(cx, ids!(popup));
        let button = self.view.zt_button(cx, ids!(popup.button));
        if popup.opened(actions) {
            button.set_open(cx, true);
        }
        if popup.closed(actions) || popup.dismissed(actions) {
            button.set_open(cx, false);
        }
        let menu = popup.content().zt_menu(cx, ids!(menu));
        if let Some(picked) = menu.selected(actions) {
            self.pick(cx, picked);
        }
        if let Some(tool) = menu.side(actions).and_then(tool_of) {
            cx.widget_action(self.widget_uid(), ToolsAction::Favour(tool));
        }
        for (button, tool) in self.buttons.iter().zip(&self.favourites) {
            if button.as_zt_button().clicked(actions) {
                cx.widget_action(self.widget_uid(), ToolsAction::Pick(*tool));
            }
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let layout = Layout {
            spacing: 2.0,
            ..Layout::flow_right()
        };
        cx.begin_turtle(walk, layout);
        if !self.favourites_first {
            self.view.draw_walk_all(cx, scope, Walk::fit());
        }
        for button in self.buttons.iter().take(self.favourites.len()) {
            button.draw_all(cx, scope);
        }
        if self.favourites_first {
            self.view.draw_walk_all(cx, scope, Walk::fit());
        }
        cx.end_turtle();
        DrawStep::done()
    }
}

impl DrawingToolsRef {
    /// `any`: there is something to clear.
    pub fn show(&self, cx: &mut Cx, hand: &Hand, any: bool, locale: Locale) {
        let Some(mut tools) = self.borrow_mut() else {
            return;
        };
        // Favourites are only for the floating bar.
        tools.favourites = match tools.favourites_first {
            true => hand.favourites.clone(),
            false => Vec::new(),
        };
        // The measure is only for a moment, so it stays in the list.
        tools.favourites.retain(|one| one.id != "measure");
        let count = tools.favourites.len();
        tools.make_buttons(cx, count);
        for (button, tool) in tools.buttons.iter().zip(&tools.favourites) {
            let button = button.as_zt_button();
            button.update(cx, |button| button.icon = Icon::of_tool(tool.id));
            button.set_active(cx, hand.tool == Some(*tool));
            button.set_tooltip(cx, locale.drawing_tool(tool.id));
        }
        let own = hand.tool.filter(|one| !tools.favourites.contains(one));
        let popup = tools.view.popover(cx, ids!(popup));
        let button = tools.view.zt_button(cx, ids!(popup.button));
        button.set_active(cx, own.is_some());
        button.set_tooltip(cx, locale.text(Message::DrawingTools));
        let menu = popup.content().zt_menu(cx, ids!(menu));
        menu.set_entries(cx, DrawingTools::entries(hand, any, locale));
        tools.view.redraw(cx);
    }

    pub fn close(&self, cx: &mut Cx) {
        if let Some(tools) = self.borrow() {
            tools.view.popover(cx, ids!(popup)).close(cx);
        }
    }

    pub fn actions(&self, actions: &Actions) -> Vec<ToolsAction> {
        let found = actions.filter_widget_actions_cast::<ToolsAction>(self.widget_uid());
        found.into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hand_comes_back_as_it_was() {
        let mut hand = Hand {
            stay: true,
            magnet: Magnet::Weak,
            ..Hand::default()
        };
        hand.favour(Tool::of("rectangle").unwrap());
        hand.favour(Tool::of("trendline").unwrap());
        assert_eq!(hand.favourites[0].id, "trendline");
        assert_eq!(Hand::parse(&hand.text()), hand);
        hand.favour(Tool::of("trendline").unwrap());
        assert_eq!(hand.favourites.len(), 1);
        assert_eq!(Hand::parse(""), Hand::default());
    }
}
