//! The button with the kept looks of a drawing: save this one under a name, put on another.
use crate::i18n::{Locale, Message};
use makepad_widgets::{popover::PopoverWidgetExt, text_input::TextInputAction, *};
use serde_json::{Map, Value};
use zt_application::chart_settings::parse_colour;
use zt_core::drawings::presets::presets;
use zt_core::drawings::presets::Preset;
use zt_core::drawings::templates::Change;
use zt_core::drawings::templates::Looks;
use zt_core::drawings::templates::Template;
use zt_core::drawings::Drawing;
use zt_ui::{
    components::{
        Icon, MenuEntry, MenuItem, Side, Trailing, ZtButtonWidgetExt, ZtButtonWidgetRefExt,
        ZtInputWidgetRefExt, ZtMenuWidgetRefExt,
    },
    tokens::rgb,
};

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.DrawingTemplatesBase = #(DrawingTemplates::register_widget(vm))
        mod.widgets.DrawingTemplates = set_type_default() do mod.widgets.DrawingTemplatesBase{
            width: Fit height: Fit
            popup := ZtPopover{
                button := ZtButton{ height: 28 radius: 4 padding_x: 6 gap: 5 icon: IconName.Template icon_size: 13 icon_stroke: 1.7 tone: Tone.Muted touch_margin: Inset{top: 8 bottom: 8 left: 4 right: 4} }
                content := ZtPanel{
                    width: 236
                    flow: Down
                    padding: 4
                    surface: Surface.Card
                    edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                    radius: 6
                    list := View{
                        width: Fill height: Fit
                        menu := ZtMenu{ row_height: 28 detail_height: 42 row_gap: 3 padding_x: 8 reserve: 240 }
                    }
                    form := View{
                        visible: false
                        width: Fill height: Fit
                        flow: Right spacing: 5
                        align: Align{x: 0.0 y: 0.5}
                        padding: 4
                        name := ZtField{ height: 28 radius: 4 surface: Surface.Field spacing: 0 icon.visible: false }
                        save := ZtButton{ height: 28 radius: 4 padding_x: 10 variant: ButtonVariant.Primary }
                    }
                }
            }
        }
    }
}
use dsl::script_mod as templates_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    templates_script_mod(vm);
}

/// The kept looks, for every button that shows them.
#[derive(Default)]
pub struct KeptLooks(pub Looks);

#[derive(Clone, Debug, Default, PartialEq)]
pub enum TemplateAction {
    /// Put this look on the drawing, or that of a new one.
    Dress(Option<Map<String, Value>>),
    Keep(Change),
    #[default]
    None,
}

#[derive(Script, ScriptHook, Widget)]
pub struct DrawingTemplates {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    #[rust]
    drawing: Option<Drawing>,
    #[rust]
    shown: Vec<Template>,
    /// The looks that come with the app for this type.
    #[rust]
    presets: Vec<Preset>,
    /// The looks that come with the app are folded away under one row until it is opened.
    #[rust]
    builtin_open: bool,
    #[rust]
    focus_next: NextFrame,
    /// Without words, as on the bar over a chart.
    #[live]
    plain: bool,
    #[rust]
    locale: Locale,
}

fn row_id(place: usize) -> LiveId {
    LiveId::from_str("template").bytes_append(&place.to_le_bytes())
}

/// The colour that tells a look apart in a list.
pub fn preset_colour(one: &Preset) -> Option<u32> {
    let colour = one.style.get("color").and_then(Value::as_str);
    let colour = colour.or_else(|| one.style.get("profitColor").and_then(Value::as_str));
    let colour = colour.or_else(|| one.style.get("backgroundColor").and_then(Value::as_str));
    colour.and_then(parse_colour)
}

fn preset_id(place: usize) -> LiveId {
    LiveId::from_str("preset").bytes_append(&place.to_le_bytes())
}

impl DrawingTemplates {
    fn content(&self, cx: &Cx) -> WidgetRef {
        self.view.popover(cx, ids!(popup)).content()
    }

    /// The list, or the field for a name in its place.
    fn fill(&mut self, cx: &mut Cx, naming: bool) {
        let text = |message| self.locale.text(message);
        let kind = self.drawing.as_ref().and_then(|one| one.word("type"));
        let kind = kind.unwrap_or_default();
        self.shown = cx.global::<KeptLooks>().0.templates_for(kind);
        self.presets = presets(kind);
        let mut entries = vec![
            MenuEntry::Row(MenuItem::new(
                live_id!(save_as),
                Icon::Save,
                text(Message::SaveLookAs),
            )),
            MenuEntry::Row(MenuItem::new(
                live_id!(as_new),
                Icon::Undo,
                text(Message::DefaultLook),
            )),
            MenuEntry::Separator,
        ];
        let locale = self.locale;
        // The person's own looks first: they are the ones used most.
        entries.push(MenuEntry::Heading(text(Message::MyLooks).to_string()));
        if self.shown.is_empty() {
            let none = text(Message::NoLooks).to_string();
            entries.push(MenuEntry::Heading(none));
        }
        entries.extend(self.shown.iter().enumerate().map(|(place, one)| {
            let colour = one.style.get("color").and_then(Value::as_str);
            let mut item = MenuItem::new(row_id(place), Icon::None, one.name.as_str());
            item.swatch = colour.and_then(parse_colour).map(rgb);
            item.side = Side::Close;
            MenuEntry::Row(item)
        }));
        if !self.presets.is_empty() {
            entries.push(MenuEntry::Separator);
            let mut folder = MenuItem::new(
                live_id!(builtin),
                Icon::Template,
                format!("{} ({})", text(Message::BuiltinLooks), self.presets.len()),
            );
            folder.trailing = Trailing::Chevron;
            folder.active = self.builtin_open;
            entries.push(MenuEntry::Row(folder));
        }
        if self.builtin_open {
            entries.extend(self.presets.iter().enumerate().map(|(place, one)| {
                let (name, about) = locale.drawing_preset(one.key);
                let mut item = MenuItem::new(preset_id(place), Icon::None, name);
                item.detail = about;
                item.swatch = preset_colour(one).map(rgb);
                MenuEntry::Row(item)
            }));
        }
        let content = self.content(cx);
        content.zt_menu(cx, ids!(menu)).set_entries(cx, entries);
        content.widget(cx, ids!(list)).set_visible(cx, !naming);
        content.widget(cx, ids!(form)).set_visible(cx, naming);
        let save = content.zt_button(cx, ids!(save));
        save.set_text(cx, text(Message::SaveLook));
        content.redraw(cx);
    }

    fn save(&mut self, cx: &mut Cx) {
        let content = self.content(cx);
        let name = content.widget(cx, ids!(name.input)).text();
        let drawing = self.drawing.as_ref();
        let Some(template) = drawing.and_then(|one| Template::of(&name, one)) else {
            return;
        };
        self.tell(cx, TemplateAction::Keep(Change::Save(template)));
        self.view.popover(cx, ids!(popup)).close(cx);
        cx.set_key_focus(Area::Empty);
    }

    fn tell(&self, cx: &mut Cx, action: TemplateAction) {
        cx.widget_action(self.widget_uid(), action);
    }

    fn pick(&mut self, cx: &mut Cx, picked: LiveId) {
        let popup = self.view.popover(cx, ids!(popup));
        if picked == live_id!(builtin) {
            self.builtin_open = !self.builtin_open;
            return self.fill(cx, false);
        }
        if picked == live_id!(save_as) {
            self.fill(cx, true);
            let name = self.content(cx).zt_input(cx, ids!(name.input));
            name.set_text(cx, "");
            name.set_placeholder(cx, self.locale.text(Message::LookName));
            // It takes the keyboard once it has a place.
            self.focus_next = cx.new_next_frame();
            return;
        }
        popup.close(cx);
        if picked == live_id!(as_new) {
            return self.tell(cx, TemplateAction::Dress(None));
        }
        let mut all = self.shown.iter().enumerate();
        if let Some((_, one)) = all.find(|(place, _)| row_id(*place) == picked) {
            let style = Some(one.style.clone());
            return self.tell(cx, TemplateAction::Dress(style));
        }
        let mut all = self.presets.iter().enumerate();
        if let Some((_, one)) = all.find(|(place, _)| preset_id(*place) == picked) {
            let style = Some(one.style.clone());
            self.tell(cx, TemplateAction::Dress(style));
        }
    }
}

impl Widget for DrawingTemplates {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        if self.focus_next.is_event(event).is_some() {
            let name = self.content(cx).zt_input(cx, ids!(name.input));
            if name.area().is_empty() {
                self.focus_next = cx.new_next_frame();
            } else {
                name.edit(cx);
            }
        }
        self.view.handle_event(cx, event, scope);
        let Event::Actions(actions) = event else {
            return;
        };
        if self.view.zt_button(cx, ids!(button)).clicked(actions) {
            self.fill(cx, false);
        }
        let content = self.content(cx);
        let menu = content.zt_menu(cx, ids!(menu));
        if let Some(picked) = menu.selected(actions) {
            self.pick(cx, picked);
        }
        if let Some(picked) = menu.side(actions) {
            let mut all = self.shown.iter().enumerate();
            let found = all.find(|(place, _)| row_id(*place) == picked);
            if let Some((_, one)) = found {
                let change = Change::Delete(one.name.clone(), one.kind.clone());
                cx.global::<KeptLooks>().0.apply(&change);
                self.tell(cx, TemplateAction::Keep(change));
                self.fill(cx, false);
            }
        }
        let name = content.zt_input(cx, ids!(name.input)).widget_uid();
        let typed = actions.filter_widget_actions_cast::<TextInputAction>(name);
        let returned = typed
            .into_iter()
            .any(|action| matches!(action, TextInputAction::Returned(..)));
        if returned || content.zt_button(cx, ids!(save)).clicked(actions) {
            self.save(cx);
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        self.view.draw_walk(cx, scope, walk)
    }
}

impl DrawingTemplatesRef {
    pub fn show(&self, cx: &mut Cx, drawing: &Drawing, locale: Locale) {
        let Some(mut inner) = self.borrow_mut() else {
            return;
        };
        (inner.drawing, inner.locale) = (Some(drawing.clone()), locale);
        let button = inner.view.zt_button(cx, ids!(button));
        let name = locale.text(Message::Looks);
        if inner.plain {
            button.set_tooltip(cx, name);
        } else {
            button.set_text(cx, name);
        }
    }

    pub fn actions(&self, actions: &Actions) -> Vec<TemplateAction> {
        actions
            .filter_widget_actions_cast::<TemplateAction>(self.widget_uid())
            .collect()
    }
}
