//! The settings of one drawing or one indicator: its pages side by side, and under them the rows
//! of the open one. What can be set comes from the thing itself; a change shows on the chart at
//! once.
mod rows;
mod subject;

pub use subject::Subject;

use crate::features::drawings::{preset_colour, DrawingTemplatesWidgetExt, TemplateAction};
use crate::i18n::{Locale, Message};
use makepad_widgets::{
    makepad_draw::event::TouchState, modal::ModalWidgetExt, popover::PopoverWidgetExt,
    text_input::TextInputAction, *,
};
use rows::{list_entries, time_slot_entries, time_slot_from_id, RowAction, SettingRowsWidgetExt};
use zt_application::chart_settings::colour_text;
use zt_application::chart_settings::parse_colour;
use zt_core::drawings::presets::presets;
use zt_core::market::Timeframe;
use zt_core::setting_rows::Held;
use zt_core::setting_rows::Part;
use zt_ui::{
    components::{
        Icon, MenuEntry, MenuItem, ZtButtonWidgetExt, ZtChoice, ZtColourPickerWidgetExt,
        ZtDateTimeAction, ZtDateTimeWidgetRefExt, ZtDialogWidgetExt, ZtInputWidgetExt,
        ZtMenuWidgetExt, ZtMenuWidgetRefExt, ZtStripWidgetExt, PICKER_HEIGHT,
    },
    tokens::rgb,
};

fn look_id(place: usize) -> LiveId {
    LiveId::from_str("look").bytes_append(&place.to_le_bytes())
}

/// The picker with its padding and the row under it.
const PICKER_CARD: f64 = PICKER_HEIGHT + 58.0;

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        let Reach = Inset{top: 8 bottom: 8 left: 4 right: 4}
        let Interval = ZtButton{ margin: Inset{bottom: 4} width: 52 height: 28 radius: 4 padding_x: 0 variant: ButtonVariant.Outline tone: Tone.Muted weight: Weight.Regular touch_margin: Inset{top: 2 bottom: 2} }
        let Low = ZtButton{ height: 28 radius: 4 padding_x: 6 gap: 5 icon_size: 13 icon_stroke: 1.7 tone: Tone.Muted touch_margin: Reach }

        mod.widgets.SettingsDialogBase = #(SettingsDialog::register_widget(vm))
        mod.widgets.SettingsDialog = set_type_default() do mod.widgets.SettingsDialogBase{
            width: Fit height: Fit
            modal := ZtModal{
                // Light, so the chart still shows what a change does.
                bg_view.draw_bg.color: #00000066
                content := ZtDialog{
                    wide: 480 tall: 520 lowest: 360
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
                            title_icon := ZtIcon{ icon: IconName.Sliders tone: Tone.Muted stroke: 1.7 }
                            title := ZtLabel{ width: Fill size: 13 weight: Weight.Semibold }
                            close := ZtIconButton{ width: 24 height: 24 icon: IconName.Close icon_stroke: 1.7 radius: 4 tone: Tone.Muted touch_margin: Inset{top: 8 bottom: 8 left: 8 right: 8} }
                        }
                        ZtPanel{
                            width: Fill height: 38
                            flow: Right
                            padding: Inset{left: 6 right: 6}
                            align: Align{x: 0.0 y: 0.5}
                            edges: Inset{bottom: 1}
                            pages := ZtStrip{ height: 28 size: 11 }
                        }
                        list := ScrollYView{
                            width: Fill height: Fill
                            flow: Down
                            View{
                                width: Fill height: Fit
                                flow: Down
                                padding: Inset{left: 14 right: 14 top: 4 bottom: 12}
                                rows := SettingRows{}
                                more_levels := View{
                                    visible: false
                                    width: Fill height: Fit
                                    flow: Right spacing: 6
                                    margin: Inset{top: 8}
                                    add_a := ZtButton{ height: 26 radius: 4 padding_x: 8 gap: 5 icon: IconName.Plus icon_size: 12 icon_stroke: 1.7 variant: ButtonVariant.Outline weight: Weight.Regular touch_margin: Reach }
                                    add_b := ZtButton{ height: 26 radius: 4 padding_x: 8 gap: 5 icon: IconName.Plus icon_size: 12 icon_stroke: 1.7 variant: ButtonVariant.Outline weight: Weight.Regular touch_margin: Reach }
                                }
                                presets := ZtMenu{ row_height: 32 detail_height: 44 row_gap: 4 padding_x: 8 }
                                intervals := View{
                                    visible: false
                                    width: Fill height: Fit
                                    flow: Flow.Right{wrap: true} spacing: 4
                                    margin: Inset{top: 10}
                                    tf_0 := Interval{} tf_1 := Interval{} tf_2 := Interval{} tf_3 := Interval{}
                                    tf_4 := Interval{} tf_5 := Interval{} tf_6 := Interval{} tf_7 := Interval{}
                                    tf_8 := Interval{} tf_9 := Interval{} tf_10 := Interval{} tf_11 := Interval{}
                                    tf_12 := Interval{} tf_13 := Interval{} tf_14 := Interval{} tf_15 := Interval{}
                                    tf_16 := Interval{} tf_17 := Interval{} tf_18 := Interval{} tf_19 := Interval{}
                                    tf_20 := Interval{} tf_21 := Interval{} tf_22 := Interval{} tf_23 := Interval{}
                                }
                            }
                        }
                        ZtPanel{
                            width: Fill height: 43
                            flow: Right spacing: 4
                            padding: Inset{bottom: 0.4 left: 8 right: 10}
                            align: Align{x: 0.0 y: 0.5}
                            edges: Inset{top: 1}
                            templates := DrawingTemplates{}
                            reset := Low{ icon: IconName.Undo }
                            keep := Low{ icon: IconName.Save }
                            kept := ZtLabel{ width: Fill size: 10 tone: Tone.Muted }
                            remove := ZtIconButton{ width: 28 height: 28 icon: IconName.Trash icon_size: 14 icon_stroke: 1.7 radius: 4 tone: Tone.Muted touch_margin: Reach }
                            done := ZtButton{ width: 60 height: 28 radius: 4 variant: ButtonVariant.Primary touch_margin: Reach }
                        }
                    }
                    when := ZtPopover{
                        trigger: Manual
                        offset: 4
                        content := ZtPanel{
                            width: 276
                            padding: 10
                            surface: Surface.Card
                            edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                            radius: 8
                            when_picker := ZtDateTime{}
                        }
                    }
                    choices := ZtPopover{
                        trigger: Manual
                        offset: 4
                        content := ZtPanel{
                            width: 170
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
                            hex := ZtField{ height: 28 radius: 5 surface: Surface.Field spacing: 0 icon.visible: false }
                        }
                    }
                }
            }
        }
    }
}
use dsl::script_mod as settings_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    rows::script_mod(vm);
    settings_script_mod(vm);
}

const INTERVALS: [&[LiveId]; 24] = [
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

/// Every value at once, so a text under the fingers goes too.
const RESET: &str = "reset";

/// What was done to the open thing.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum SettingsChange {
    /// Another value at this path; the thing has it by now.
    Changed(String, Subject),
    /// The next drawings of its tool look as this one.
    KeepLook,
    Template(TemplateAction),
    Delete,
    #[default]
    None,
}

#[derive(Script, ScriptHook, Widget)]
pub struct SettingsDialog {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    #[rust]
    subject: Option<Subject>,
    /// Which of its pages is open.
    #[rust]
    page: usize,
    /// The interval of the chart it is on.
    #[rust]
    interval: Option<Timeframe>,
    #[rust]
    picking: Option<String>,
    #[rust]
    choosing: Option<Part>,
    #[rust]
    choosing_time: Option<(String, bool, String, String)>,
    /// The path of the moment being picked on the calendar.
    #[rust]
    choosing_when: Option<String>,
    /// The look was just kept for the next drawings.
    #[rust]
    kept: bool,
    #[rust]
    locale: Locale,
}

impl SettingsDialog {
    fn refresh(&mut self, cx: &mut Cx, fresh: bool) {
        let Some(subject) = &self.subject else {
            return;
        };
        let locale = self.locale;
        let text = |message| locale.text(message);
        let kept = if self.kept {
            text(Message::LookKept)
        } else {
            ""
        };
        for (id, value) in [
            (ids!(title), subject.title(locale)),
            (ids!(reset), text(Message::ResetDrawing)),
            (ids!(keep), text(Message::KeepLook)),
            (ids!(kept), kept),
            (ids!(done), text(Message::GuideDone)),
        ] {
            self.view.widget(cx, id).set_text(cx, value);
        }
        self.view
            .zt_button(cx, ids!(close))
            .set_tooltip(cx, text(Message::CloseDialog));
        self.view
            .zt_button(cx, ids!(remove))
            .set_tooltip(cx, text(subject.delete_tip()));
        let drawing = subject.drawing();
        for id in [ids!(templates), ids!(keep)] {
            let part = self.view.widget(cx, id);
            part.set_visible(cx, drawing.is_some());
        }
        if let Some(drawing) = drawing {
            let templates = self.view.drawing_templates(cx, ids!(templates));
            templates.show(cx, drawing, locale);
        }
        let pages = subject.pages(locale);
        self.page = self.page.min(pages.len().saturating_sub(1));
        let choice = |page: &String| ZtChoice {
            label: page.clone(),
            ..ZtChoice::default()
        };
        let choices = pages.iter().map(choice).collect();
        let strip = self.view.zt_strip(cx, ids!(pages));
        strip.show(cx, choices, self.page);
        let rows = subject.rows(self.page);
        let list = self.view.setting_rows(cx, ids!(rows));
        list.show(cx, &rows, self.picking.as_deref(), locale, fresh);
        let lists = subject.level_lists(self.page);
        self.view
            .widget(cx, ids!(more_levels))
            .set_visible(cx, !lists.is_empty());
        for (at, id) in [ids!(add_a), ids!(add_b)].into_iter().enumerate() {
            let button = self.view.zt_button(cx, id);
            button.set_visible(cx, at < lists.len());
            if let Some(list) = lists.get(at) {
                let mut name = text(Message::AddLevel).to_string();
                if lists.len() > 1 {
                    let key = list.rsplit('/').next().unwrap_or(list);
                    name = format!("{name} · {}", locale.drawing_setting(key));
                }
                button.set_text(cx, &name);
            }
        }
        let looks = subject.is_templates(self.page);
        let presets_menu = self.view.zt_menu(cx, ids!(presets));
        presets_menu.set_visible(cx, looks);
        if looks {
            let kind = subject.drawing().and_then(|one| one.word("type"));
            let entries = presets(kind.unwrap_or_default())
                .iter()
                .enumerate()
                .map(|(place, one)| {
                    let (name, about) = locale.drawing_preset(one.key);
                    let mut item = MenuItem::new(look_id(place), Icon::None, name);
                    item.detail = about;
                    item.swatch = preset_colour(one).map(rgb);
                    MenuEntry::Row(item)
                })
                .collect();
            presets_menu.set_entries(cx, entries);
        }
        let visibility = subject.is_visibility(self.page);
        let intervals = self.view.widget(cx, ids!(intervals));
        intervals.set_visible(cx, visibility);
        if visibility {
            let chosen = subject.timeframes();
            for (id, one) in INTERVALS.into_iter().zip(Timeframe::all()) {
                let name = one.as_str();
                let on = chosen.as_ref().is_none_or(|all| all.contains(&name));
                let button = self.view.zt_button(cx, id);
                button.set_text(cx, name);
                button.set_active(cx, on);
            }
        }
        self.refresh_picker(cx);
        self.view.redraw(cx);
    }

    fn tell(&self, cx: &mut Cx, change: SettingsChange) {
        cx.widget_action(self.widget_uid(), change);
    }

    /// Changes the open thing and tells the chart how it is now.
    fn change(&mut self, cx: &mut Cx, what: &str, edit: impl FnOnce(&mut Subject)) {
        let Some(subject) = &mut self.subject else {
            return;
        };
        let before = subject.clone();
        edit(subject);
        if *subject != before {
            self.kept = false;
            let now = subject.clone();
            self.tell(cx, SettingsChange::Changed(what.to_string(), now));
        }
        self.refresh(cx, what == RESET);
    }

    fn put(&mut self, cx: &mut Cx, path: &str, held: &Held) {
        let interval = self.interval.map_or("", Timeframe::as_str);
        self.change(cx, path, |subject| subject.put(path, held, interval));
    }

    fn toggle_interval(&mut self, cx: &mut Cx, picked: Timeframe) {
        let chosen = self.subject.as_ref().and_then(Subject::timeframes);
        let shown = |one: &Timeframe| {
            let on = chosen
                .as_ref()
                .is_none_or(|all| all.contains(&one.as_str()));
            on != (*one == picked)
        };
        let all: Vec<&str> = Timeframe::all()
            .filter(shown)
            .map(Timeframe::as_str)
            .collect();
        self.change(cx, "timeframes", |subject| subject.show_on(all));
    }

    fn open_page(&mut self, cx: &mut Cx, page: usize) {
        self.page = page;
        self.picking = None;
        // A hidden field must not keep the keyboard.
        cx.set_key_focus(Area::Empty);
        self.refresh(cx, true);
    }

    /// The colour that is being picked.
    fn picked_colour(&self) -> Option<u32> {
        let (subject, path) = (self.subject.as_ref()?, self.picking.as_ref()?);
        let rows = subject.rows(self.page);
        let mut parts = rows.iter().flat_map(|row| &row.parts);
        match parts.find(|one| one.path == *path)?.held {
            Held::Colour(colour) => {
                let parts = colour.iter().take(3);
                Some(parts.fold(0, |sum, part| sum << 8 | (part * 255.0).round() as u32))
            }
            _ => None,
        }
    }

    fn refresh_picker(&mut self, cx: &mut Cx) {
        let colour = self.picked_colour();
        let place = self.view.widget(cx, ids!(picker_place));
        place.set_visible(cx, colour.is_some());
        let Some(colour) = colour else {
            return;
        };
        let picker = self.view.zt_colour_picker(cx, ids!(picker));
        picker.show(cx, colour);
        let hex = self.view.zt_input(cx, ids!(hex.input));
        if !hex.focused(cx) {
            hex.set_text(cx, &colour_text(colour));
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
            cx.set_key_focus(Area::Empty);
            self.refresh(cx, false);
        }
    }

    fn handle_picker(&mut self, cx: &mut Cx, actions: &Actions) {
        let Some(path) = self.picking.clone() else {
            return;
        };
        let picker = self.view.zt_colour_picker(cx, ids!(picker));
        let hex = self.view.zt_input(cx, ids!(hex.input)).widget_uid();
        let typed = actions.filter_widget_actions_cast::<TextInputAction>(hex);
        let typed = typed.filter_map(|action| match action {
            TextInputAction::Changed(text) => {
                parse_colour(&format!("#{}", text.trim().trim_start_matches('#')))
            }
            _ => None,
        });
        if let Some(colour) = picker.changed(actions).or(typed.last()) {
            self.put(cx, &path, &Held::Colour(rgb(colour)));
        }
    }

    fn handle_rows(&mut self, cx: &mut Cx, actions: &Actions) {
        let list = self.view.setting_rows(cx, ids!(rows));
        for action in list.actions(cx, actions) {
            match action {
                RowAction::Put(path, held) => self.put(cx, &path, &held),
                RowAction::Colour(path, at) => {
                    self.place_picker(cx, at);
                    self.picking = Some(path);
                    self.refresh(cx, false);
                }
                RowAction::List(part, at) => {
                    let popup = self.view.popover(cx, ids!(choices));
                    let menu = popup.content().zt_menu(cx, ids!(menu));
                    menu.set_entries(cx, list_entries(&part, self.locale));
                    self.choosing_time = None;
                    self.choosing = Some(part);
                    popup.open_at(cx, at);
                }
                RowAction::TimePick {
                    path,
                    start,
                    current,
                    other,
                    suffix,
                    at,
                } => {
                    let popup = self.view.popover(cx, ids!(choices));
                    let menu = popup.content().zt_menu(cx, ids!(menu));
                    menu.set_entries(cx, time_slot_entries(&current));
                    self.choosing = None;
                    self.choosing_time = Some((path, start, other, suffix));
                    popup.open_at(cx, at);
                }
                RowAction::When(path, now, at) => {
                    let popup = self.view.popover(cx, ids!(when));
                    let picker = popup.content().zt_date_time(cx, ids!(when_picker));
                    let vi = self.locale == Locale::Vi;
                    let days = match vi {
                        true => ["T2", "T3", "T4", "T5", "T6", "T7", "CN"],
                        false => ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"],
                    };
                    let buttons = match vi {
                        true => ["Bây giờ", "Xoá", "Áp dụng"],
                        false => ["Now", "Clear", "Apply"],
                    };
                    picker.set_words(days.map(String::from), buttons.map(String::from));
                    let today = (Cx::time_now() as i64).div_euclid(86_400);
                    let shown = (now > 0).then_some(now.div_euclid(1000));
                    picker.show(cx, shown, today);
                    self.choosing_when = Some(path);
                    popup.open_at(cx, at);
                }
                RowAction::Left => self.refresh(cx, false),
                RowAction::DropLevel(list, at) => {
                    cx.set_key_focus(Area::Empty);
                    self.change(cx, RESET, |subject| subject.drop_level(list, at));
                }
            }
        }
        let when = self.view.popover(cx, ids!(when));
        let picker = when.content().zt_date_time(cx, ids!(when_picker));
        if let Some(picked) = picker.picked(actions) {
            when.close(cx);
            if let Some(path) = self.choosing_when.take() {
                let ms = match picked {
                    ZtDateTimeAction::Picked(at) => at * 1000,
                    _ => 0,
                };
                self.put(cx, &path, &Held::Time(ms));
            }
        }
        let popup = self.view.popover(cx, ids!(choices));
        let menu = popup.content().zt_menu(cx, ids!(menu));
        let Some(picked) = menu.selected(actions) else {
            return;
        };
        popup.close(cx);
        if let Some((path, start, other, suffix)) = self.choosing_time.take() {
            if let Some(hhmm) = time_slot_from_id(picked) {
                let next = if start {
                    format!("{hhmm}-{other}{suffix}")
                } else {
                    format!("{other}-{hhmm}{suffix}")
                };
                self.put(cx, &path, &Held::Words(next));
            }
            return;
        }
        if let Some(Part {
            path,
            held: Held::Options { all, numbers, .. },
        }) = self.choosing.clone()
        {
            self.choosing = None;
            if let Some(word) = all.iter().find(|one| LiveId::from_str(one) == picked) {
                let now = word.clone();
                self.put(cx, &path, &Held::Options { now, all, numbers });
            }
            return;
        }
        if let Some(Part {
            path,
            held: Held::Choice { all, .. },
        }) = self.choosing.take()
        {
            let word = all.iter().find(|one| LiveId::from_str(one) == picked);
            if let Some(word) = word {
                let now = word.to_string();
                self.put(cx, &path, &Held::Choice { now, all });
            }
        }
    }

    fn close(&mut self, cx: &mut Cx) {
        self.view.modal(cx, ids!(modal)).close(cx);
        self.forget();
    }

    fn forget(&mut self) {
        (
            self.subject,
            self.picking,
            self.choosing,
            self.choosing_time,
            self.choosing_when,
        ) = (None, None, None, None, None);
    }
}

impl Widget for SettingsDialog {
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
        if self.subject.is_none() {
            return;
        }
        if self.view.modal(cx, ids!(modal)).dismissed(actions) {
            return self.forget();
        }
        let strip = self.view.zt_strip(cx, ids!(pages));
        if let Some(picked) = strip.picked(actions) {
            return self.open_page(cx, picked);
        }
        self.handle_rows(cx, actions);
        let lists = self.subject.as_ref().map(|one| one.level_lists(self.page));
        for (at, id) in [ids!(add_a), ids!(add_b)].into_iter().enumerate() {
            let list = lists.as_ref().and_then(|all| all.get(at).copied());
            if let Some(list) = list.filter(|_| self.view.zt_button(cx, id).clicked(actions)) {
                cx.set_key_focus(Area::Empty);
                self.change(cx, RESET, |subject| subject.add_level(list));
            }
        }
        self.handle_picker(cx, actions);
        if let Some(picked) = self.view.zt_menu(cx, ids!(presets)).selected(actions) {
            let kind = self.subject.as_ref().and_then(Subject::drawing);
            let kind = kind.and_then(|one| one.word("type")).unwrap_or_default();
            let all = presets(kind);
            let found = (0..all.len()).find(|place| look_id(*place) == picked);
            if let Some(one) = found.and_then(|place| all.get(place)) {
                let style = Some(one.style.clone());
                self.tell(cx, SettingsChange::Template(TemplateAction::Dress(style)));
            }
        }
        let templates = self.view.drawing_templates(cx, ids!(templates));
        for action in templates.actions(actions) {
            self.tell(cx, SettingsChange::Template(action));
        }
        for (id, one) in INTERVALS.into_iter().zip(Timeframe::all()) {
            if self.view.zt_button(cx, id).clicked(actions) {
                self.toggle_interval(cx, one);
            }
        }
        if self.view.zt_button(cx, ids!(reset)).clicked(actions) {
            let page = self.page;
            cx.set_key_focus(Area::Empty);
            self.change(cx, RESET, |subject| subject.reset(page));
        }
        if self.view.zt_button(cx, ids!(keep)).clicked(actions) {
            self.kept = true;
            self.tell(cx, SettingsChange::KeepLook);
            self.refresh(cx, false);
        }
        if self.view.zt_button(cx, ids!(remove)).clicked(actions) {
            self.tell(cx, SettingsChange::Delete);
            return self.close(cx);
        }
        for id in [ids!(close), ids!(done)] {
            if self.view.zt_button(cx, id).clicked(actions) {
                self.close(cx);
            }
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        self.view.draw_walk(cx, scope, walk)
    }
}

impl SettingsDialogRef {
    pub fn open(
        &self,
        cx: &mut Cx,
        subject: Subject,
        page: usize,
        interval: Timeframe,
        locale: Locale,
    ) {
        if let Some(mut dialog) = self.borrow_mut() {
            dialog.page = page;
            dialog.subject = Some(subject);
            dialog.interval = Some(interval);
            dialog.locale = locale;
            dialog.kept = false;
            dialog.picking = None;
            dialog.refresh(cx, true);
            dialog.view.zt_dialog(cx, ids!(content)).reset();
            dialog.view.modal(cx, ids!(modal)).open(cx);
        }
    }

    pub fn close(&self, cx: &mut Cx) {
        if let Some(mut dialog) = self.borrow_mut() {
            dialog.close(cx);
        }
    }

    pub fn is_open(&self, cx: &Cx) -> bool {
        self.borrow()
            .is_some_and(|dialog| dialog.view.modal(cx, ids!(modal)).is_open())
    }

    /// The open thing with another look.
    pub fn renew(&self, cx: &mut Cx, subject: Subject) {
        if let Some(mut dialog) = self.borrow_mut() {
            if dialog.subject.is_some() {
                dialog.subject = Some(subject);
                dialog.refresh(cx, true);
            }
        }
    }

    pub fn changes(&self, actions: &Actions) -> Vec<SettingsChange> {
        actions
            .filter_widget_actions_cast::<SettingsChange>(self.widget_uid())
            .collect()
    }
}
