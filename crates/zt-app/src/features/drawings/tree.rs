//! Every drawing of the symbol in a list over the chart, newest first: choose one, hide it, lock
//! it, or open its menu.
use crate::i18n::{Locale, Message};
use makepad_widgets::*;
use zt_assistant::analysis::is_zoni_drawing;
use zt_core::drawings::Drawing;
use zt_core::drawings::Tool;
use zt_ui::components::{Icon, MenuEntry, MenuItem, ZtButtonWidgetExt, ZtMenuWidgetExt};

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.DrawingTreeBase = #(DrawingTree::register_widget(vm))
        mod.widgets.DrawingTree = set_type_default() do mod.widgets.DrawingTreeBase{
            width: Fill height: Fill
            visible: false
            padding: Inset{left: 8 right: 8 top: 38 bottom: 40}
            align: Align{x: 1.0 y: 0.0}
            panel := ZtPanel{
                width: 280 height: Fill
                flow: Down
                cursor: MouseCursor.Default
                surface: Surface.Card
                edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                radius: 8
                ZtPanel{
                    width: Fill height: 38
                    flow: Right spacing: 7
                    padding: Inset{left: 10 right: 8}
                    align: Align{x: 0.0 y: 0.5}
                    edges: Inset{bottom: 1}
                    ZtIcon{ icon: IconName.ListTree tone: Tone.Muted stroke: 1.7 }
                    title := ZtLabel{ width: Fit size: 11 weight: Weight.Semibold }
                    count := ZtLabel{ width: Fill size: 10 tone: Tone.Muted }
                    remove_all := ZtIconButton{ width: 24 height: 24 icon: IconName.Trash icon_size: 13 icon_stroke: 1.7 radius: 4 tone: Tone.Muted touch_margin: Inset{top: 8 bottom: 8 left: 4 right: 4} }
                    close := ZtIconButton{ width: 24 height: 24 icon: IconName.Close icon_stroke: 1.7 radius: 4 tone: Tone.Muted touch_margin: Inset{top: 8 bottom: 8 left: 8 right: 8} }
                }
                none := View{
                    width: Fill height: Fit
                    flow: Down spacing: 4
                    padding: Inset{left: 16 right: 16 top: 24}
                    none_title := ZtLabel{ width: Fill justify: 0.5 weight: Weight.Semibold }
                    none_text := ZtLabel{ width: Fill size: 10 justify: 0.5 wrap: true tone: Tone.Muted }
                }
                View{
                    width: Fill height: Fill
                    padding: 4
                    list := ZtMenu{ width: Fill height: Fill detail_height: 38 row_gap: 1 padding_x: 7 gap: 8 icon_size: 15 radius: 4 }
                }
            }
        }
    }
}
use dsl::script_mod as tree_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    tree_script_mod(vm);
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum TreeAction {
    Choose(String),
    /// Hides it, or shows it again.
    Hide(String),
    Lock(String),
    Menu(String, Vec2d),
    /// Every drawing of the symbol goes.
    RemoveAll,
    /// Every unlocked Zoni-authored drawing goes.
    RemoveZoni,
    Close,
    #[default]
    None,
}

#[derive(Script, ScriptHook, Widget)]
pub struct DrawingTree {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    /// The drawings in the order of the list.
    #[rust]
    ids: Vec<String>,
    #[rust]
    pointer: Vec2d,
}

/// What the list shows of a chart.
pub struct TreeState<'a> {
    pub drawings: &'a [Drawing],
    pub chosen: Vec<&'a str>,
    pub timeframe: &'a str,
    pub decimals: usize,
    pub offset: f64,
    pub locale: Locale,
}

fn row(drawing: &Drawing, state: &TreeState) -> MenuItem {
    let locale = state.locale;
    let tool = Tool::made(drawing);
    let name = tool.map_or("", |tool| locale.drawing_tool(tool.id));
    let words = drawing.word("text").unwrap_or_default().trim();
    let own = !words.is_empty() && drawing.word("type") != Some("price-note");
    let label = if own {
        words.replace('\n', " ")
    } else {
        name.into()
    };
    let price = drawing.number("price").unwrap_or_default() + state.offset;
    let mut detail = format!("{price:.*}", state.decimals);
    let hidden = drawing.flag("hidden", false);
    let intervals = drawing.timeframes();
    let away = intervals.filter(|all| !all.contains(&state.timeframe));
    if let Some(all) = &away {
        let names = match all.is_empty() {
            true => locale.text(Message::NoIntervals).to_string(),
            false => all.join(", "),
        };
        detail = format!("{detail} · {names}");
    }
    let eye = if hidden { Icon::EyeOff } else { Icon::Eye };
    let lock = if drawing.is_locked() {
        Icon::Lock
    } else {
        Icon::LockOpen
    };
    MenuItem {
        id: LiveId::from_str(drawing.id()),
        icon: tool.map_or(Icon::None, |tool| Icon::of_tool(tool.id)),
        swatch: Some(drawing.ink()),
        label,
        detail,
        active: state.chosen.contains(&drawing.id()),
        faint: hidden || away.is_some(),
        tools: vec![
            (live_id!(hide), eye),
            (live_id!(lock), lock),
            (live_id!(more), Icon::More),
        ],
        ..MenuItem::default()
    }
}

impl DrawingTree {
    fn tell(&self, cx: &mut Cx, action: TreeAction) {
        cx.widget_action(self.widget_uid(), action);
    }

    fn id_of(&self, picked: LiveId) -> Option<String> {
        let mut ids = self.ids.iter();
        ids.find(|id| LiveId::from_str(id) == picked).cloned()
    }
}

impl Widget for DrawingTree {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        match event {
            Event::MouseUp(press) => self.pointer = press.abs,
            Event::TouchUpdate(touch) => {
                if let Some(touch) = touch.touches.first() {
                    self.pointer = touch.abs;
                }
            }
            _ => {}
        }
        self.view.handle_event(cx, event, scope);
        let Event::Actions(actions) = event else {
            return;
        };
        if self.view.zt_button(cx, ids!(close)).clicked(actions) {
            self.tell(cx, TreeAction::Close);
        }
        if self.view.zt_button(cx, ids!(remove_all)).clicked(actions) {
            self.tell(cx, TreeAction::RemoveAll);
        }
        let list = self.view.zt_menu(cx, ids!(list));
        if let Some(picked) = list.selected(actions) {
            if picked == live_id!(remove_zoni_all) {
                self.tell(cx, TreeAction::RemoveZoni);
            } else if let Some(id) = self.id_of(picked) {
                self.tell(cx, TreeAction::Choose(id));
            }
        }
        if let Some((row, tool)) = list.tool(actions) {
            if let Some(id) = self.id_of(row) {
                self.tell(
                    cx,
                    match tool {
                        live_id!(hide) => TreeAction::Hide(id),
                        live_id!(lock) => TreeAction::Lock(id),
                        _ => TreeAction::Menu(id, self.pointer),
                    },
                );
            }
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        self.view.draw_walk(cx, scope, walk)
    }
}

impl DrawingTreeRef {
    pub fn show(&self, cx: &mut Cx, state: Option<TreeState>) {
        let Some(mut tree) = self.borrow_mut() else {
            return;
        };
        tree.view.set_visible(cx, state.is_some());
        let Some(state) = state else {
            return;
        };
        let text = |message| state.locale.text(message);
        let count = state.drawings.len().to_string();
        for (id, value) in [
            (ids!(title), text(Message::DrawingTree)),
            (ids!(count), count.as_str()),
            (ids!(none_title), text(Message::NoDrawings)),
            (ids!(none_text), text(Message::NoDrawingsHint)),
        ] {
            tree.view.widget(cx, id).set_text(cx, value);
        }
        let remove = tree.view.zt_button(cx, ids!(remove_all));
        remove.set_visible(cx, !state.drawings.is_empty());
        let label = text(Message::RemoveDrawings).replace("{}", &count);
        remove.set_tooltip(cx, &label);
        let none = tree.view.widget(cx, ids!(none));
        none.set_visible(cx, state.drawings.is_empty());
        let newest: Vec<&Drawing> = state.drawings.iter().rev().collect();
        tree.ids = newest.iter().map(|one| one.id().to_string()).collect();
        let (zoni, mine): (Vec<&Drawing>, Vec<&Drawing>) =
            newest.into_iter().partition(|one| is_zoni_drawing(one));
        let mut rows: Vec<MenuEntry> = Vec::new();
        if !zoni.is_empty() {
            rows.push(MenuEntry::Heading(format!("Zoni ({})", zoni.len())));
            rows.push(MenuEntry::Row(MenuItem {
                id: live_id!(remove_zoni_all),
                icon: Icon::Trash,
                label: text(Message::RemoveZoniDrawings).to_string(),
                ..MenuItem::default()
            }));
            rows.extend(zoni.into_iter().map(|one| MenuEntry::Row(row(one, &state))));
            if !mine.is_empty() {
                rows.push(MenuEntry::Heading(text(Message::DrawingTree).to_string()));
            }
        }
        rows.extend(mine.into_iter().map(|one| MenuEntry::Row(row(one, &state))));
        tree.view.zt_menu(cx, ids!(list)).set_entries(cx, rows);
        tree.view.redraw(cx);
    }

    pub fn actions(&self, actions: &Actions) -> Vec<TreeAction> {
        actions
            .filter_widget_actions_cast::<TreeAction>(self.widget_uid())
            .collect()
    }
}
