//! The rows of the dialog: a name, and what can be set about it beside it.
use crate::i18n::{Locale, Message};
use makepad_widgets::{text_input::TextInputAction, *};
use zt_core::drawings::settings::level_of;
use zt_core::setting_rows::Held;
use zt_core::setting_rows::Part;
use zt_core::setting_rows::Row;
use zt_studies as indicators;
use zt_ui::components::{
    civil_from_days, Icon, MenuEntry, MenuItem, Trailing, ZtButtonWidgetExt, ZtInputWidgetExt,
    ZtSwitchWidgetExt,
};

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        let Reach = Inset{top: 8 bottom: 8 left: 4 right: 4}
        let Field = ZtField{ visible: false width: 92 height: 24 radius: 4 surface: Surface.Field spacing: 0 icon.visible: false }

        mod.widgets.SettingRowBase = #(SettingRow::register_widget(vm))
        mod.widgets.SettingRow = set_type_default() do mod.widgets.SettingRowBase{
            width: Fill height: Fit
            flow: Down
            heading := ZtPanel{
                visible: false
                width: Fill height: 24
                margin: Inset{top: 12}
                edges: Inset{bottom: 1}
                name := ZtLabel{ width: Fill weight: Weight.Semibold }
            }
            line := ZtPanel{
                width: Fill height: 36
                flow: Right spacing: 5
                align: Align{x: 0.0 y: 0.5}
                edges: Inset{bottom: 0.5}
                label := ZtLabel{ width: Fill }
                on := ZtSwitch{ visible: false }
                words := Field{ width: 190 }
                session_time := View{
                    visible: false
                    width: Fit height: 24
                    flow: Right spacing: 4
                    align: Align{x: 0.0 y: 0.5}
                    time_start := ZtButton{ width: 82 height: 24 radius: 4 padding_x: 6 gap: 4 variant: ButtonVariant.Outline weight: Weight.Regular icon: IconName.Clock icon_size: 12 icon_end: IconName.ChevronDown justify: 0.0 touch_margin: Reach }
                    ZtLabel{ text: "–" tone: Tone.Muted size: 11 }
                    time_end := ZtButton{ width: 70 height: 24 radius: 4 padding_x: 6 gap: 4 variant: ButtonVariant.Outline weight: Weight.Regular icon_end: IconName.ChevronDown justify: 0.0 touch_margin: Reach }
                }
                number_a := Field{}
                number_b := Field{}
                pick := ZtButton{ visible: false width: 104 height: 24 radius: 4 padding_x: 8 variant: ButtonVariant.Outline weight: Weight.Regular icon_end: IconName.ChevronDown justify: 0.0 touch_margin: Reach }
                colour := ZtButton{ visible: false width: 34 height: 24 radius: 4 variant: ButtonVariant.Outline touch_margin: Reach }
                drop := ZtIconButton{ visible: false width: 22 height: 22 icon: IconName.Close icon_size: 11 icon_stroke: 1.7 radius: 4 tone: Tone.Muted touch_margin: Reach }
            }
        }

        mod.widgets.SettingRowsBase = #(SettingRows::register_widget(vm))
        mod.widgets.SettingRows = set_type_default() do mod.widgets.SettingRowsBase{
            width: Fill height: Fit
            flow: Down
            first := SettingRow{}
        }
    }
}
use dsl::script_mod as rows_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    rows_script_mod(vm);
}

const NUMBERS: [LiveId; 2] = [live_id!(number_a), live_id!(number_b)];

/// What a person did in a row.
#[derive(Clone, Debug, PartialEq)]
pub enum RowAction {
    Put(String, Held),
    /// The colour at this path wants a picker by its button.
    Colour(String, Rect),
    /// A moment to pick on the calendar: its path, its milliseconds, where its button is.
    When(String, i64, Rect),
    /// This list wants to open under its button.
    List(Part, Rect),
    /// A session time range (`HHMM-HHMM`) wants to pick start or end time under its button.
    TimePick {
        path: String,
        start: bool,
        current: String,
        other: String,
        suffix: String,
        at: Rect,
    },
    /// What could not be used goes back to what is.
    Left,
    /// This level leaves its list.
    DropLevel(&'static str, usize),
}

#[derive(Script, ScriptHook, Widget)]
pub struct SettingRow {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    #[rust]
    parts: Vec<Part>,
}

impl Widget for SettingRow {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        self.view.draw_walk(cx, scope, walk)
    }
}

fn read_number(text: &str) -> Option<f64> {
    let text = text.trim().trim_end_matches('%').trim();
    let number: f64 = text.replace(',', ".").parse().ok()?;
    number.is_finite().then_some(number)
}

fn number_text(value: f64, percent: bool) -> String {
    // Prices of a point show to six places, small numbers to eight; both fit the field.
    let places = if value.abs() >= 1.0 { 1e6 } else { 1e8 };
    let rounded = (value * places).round() / places;
    let unit = if percent { "%" } else { "" };
    format!("{rounded}{unit}")
}

fn valid_hhmm(hhmm: &str) -> bool {
    let bytes = hhmm.as_bytes();
    if bytes.len() != 4 || !bytes.iter().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let h: u8 = hhmm[..2].parse().unwrap_or(99);
    let m: u8 = hhmm[2..].parse().unwrap_or(99);
    h < 24 && m < 60
}

/// Parses `"HHMM-HHMM"` (optionally followed by `":days"`) into `(start, end, suffix)`.
pub fn parse_session_time(text: &str) -> Option<(&str, &str, &str)> {
    let trimmed = text.trim();
    if trimmed.len() < 9 || trimmed.as_bytes()[4] != b'-' {
        return None;
    }
    let start = &trimmed[..4];
    let end = &trimmed[5..9];
    let suffix = &trimmed[9..];
    if !suffix.is_empty() && !suffix.starts_with(':') {
        return None;
    }
    if valid_hhmm(start) && valid_hhmm(end) {
        Some((start, end, suffix))
    } else {
        None
    }
}

fn format_hhmm(hhmm: &str) -> String {
    if hhmm.len() == 4 {
        format!("{}:{}", &hhmm[..2], &hhmm[2..])
    } else {
        hhmm.to_string()
    }
}

/// All 15-minute time slots (`00:00`..`23:45`), plus `current` if it is off-grid.
pub fn time_slot_entries(current_hhmm: &str) -> Vec<MenuEntry> {
    let mut slots: Vec<String> = Vec::with_capacity(97);
    for h in 0..24u8 {
        for m in [0u8, 15, 30, 45] {
            slots.push(format!("{h:02}{m:02}"));
        }
    }
    if valid_hhmm(current_hhmm) && !slots.iter().any(|s| s == current_hhmm) {
        slots.push(current_hhmm.to_string());
        slots.sort();
    }
    slots
        .into_iter()
        .map(|hhmm| {
            let mut item = MenuItem::new(LiveId::from_str(&hhmm), Icon::None, format_hhmm(&hhmm));
            item.active = hhmm == current_hhmm;
            MenuEntry::Row(item.trailing(Trailing::Check))
        })
        .collect()
}

/// Resolves a picked `LiveId` from [`time_slot_entries`] back to `"HHMM"`.
pub fn time_slot_from_id(picked: LiveId) -> Option<String> {
    for h in 0..24u8 {
        for m in 0..60u8 {
            let hhmm = format!("{h:02}{m:02}");
            if LiveId::from_str(&hhmm) == picked {
                return Some(hhmm);
            }
        }
    }
    None
}

impl SettingRow {
    /// Shows this row; a text under the user's fingers stays unless the row is a fresh one.
    fn show(&mut self, cx: &mut Cx, row: &Row, picking: Option<&str>, locale: Locale, fresh: bool) {
        self.parts = row.parts.clone();
        let heading = self.view.widget(cx, ids!(heading));
        heading.set_visible(cx, row.heading.is_some());
        if let Some(name) = row.heading {
            let text = locale.drawing_setting(name);
            self.view.widget(cx, ids!(name)).set_text(cx, text);
        }
        let mut label = match &row.title {
            Some(title) => title.clone(),
            None => locale.drawing_setting(row.name).to_string(),
        };
        if let Some(index) = row.index {
            label = format!("{label} {index}");
        }
        self.view.widget(cx, ids!(label)).set_text(cx, &label);
        let level = self.level();
        let drop = self.view.zt_button(cx, ids!(drop));
        drop.set_visible(cx, level.is_some());
        if level.is_some() {
            drop.set_tooltip(cx, locale.text(Message::DropLevel));
        }
        for id in [
            live_id!(on),
            live_id!(words),
            live_id!(session_time),
            live_id!(number_a),
            live_id!(number_b),
            live_id!(pick),
            live_id!(colour),
        ] {
            let used = self.places().any(|(place, _)| place == id);
            self.view.widget(cx, &[id]).set_visible(cx, used);
        }
        for (id, part) in self.places() {
            match &part.held {
                Held::Switch(on) => self.view.zt_switch(cx, &[id]).show(cx, *on, &label),
                Held::Colour(colour) => {
                    let button = self.view.zt_button(cx, &[id]);
                    button.update(cx, |button| {
                        button.swatch = Some(*colour);
                        button.active = picking == Some(part.path.as_str());
                    });
                }
                Held::Choice { now, .. } => {
                    let button = self.view.zt_button(cx, &[id]);
                    button.set_text(cx, &choice_name(&part.path, now, locale));
                }
                Held::Options { now, .. } => {
                    let shown = if now.is_empty() { "—" } else { now.as_str() };
                    self.view.zt_button(cx, &[id]).set_text(cx, shown);
                }
                Held::Time(at) => {
                    let text = moment_text(*at);
                    self.view.zt_button(cx, &[id]).set_text(cx, &text);
                }
                Held::Number { value, percent, .. } => {
                    self.write(cx, id, &number_text(*value, *percent), fresh);
                }
                Held::Words(text) => {
                    if let Some((start, end, _)) = parse_session_time(text) {
                        self.view
                            .zt_button(cx, ids!(session_time.time_start))
                            .set_text(cx, &format_hhmm(start));
                        self.view
                            .zt_button(cx, ids!(session_time.time_end))
                            .set_text(cx, &format_hhmm(end));
                    } else {
                        self.write(cx, id, text, fresh);
                    }
                }
            }
        }
    }

    fn write(&self, cx: &mut Cx, id: LiveId, text: &str, fresh: bool) {
        let input = self.view.zt_input(cx, &[id, live_id!(input)]);
        if fresh || !input.focused(cx) {
            input.set_text(cx, text);
        }
    }

    /// Where each value of the row shows.
    fn places(&self) -> impl Iterator<Item = (LiveId, &Part)> {
        let mut numbers = NUMBERS.into_iter();
        self.parts.iter().filter_map(move |part| {
            let place = match &part.held {
                Held::Switch(_) => live_id!(on),
                Held::Colour(_) => live_id!(colour),
                Held::Choice { .. } | Held::Options { .. } | Held::Time(_) => live_id!(pick),
                Held::Words(text) if parse_session_time(text).is_some() => live_id!(session_time),
                Held::Words(_) => live_id!(words),
                Held::Number { .. } => numbers.next()?,
            };
            Some((place, part))
        })
    }

    /// The list of levels this row is one of, and its place there.
    fn level(&self) -> Option<(&'static str, usize)> {
        self.parts.iter().find_map(|part| level_of(&part.path))
    }

    fn actions(&self, cx: &mut Cx, actions: &Actions) -> Vec<RowAction> {
        let mut done = Vec::new();
        if let Some((list, at)) = self.level() {
            if self.view.zt_button(cx, ids!(drop)).clicked(actions) {
                done.push(RowAction::DropLevel(list, at));
            }
        }
        for (id, part) in self.places() {
            let path = part.path.clone();
            match &part.held {
                Held::Switch(_) => {
                    let switch = self.view.zt_switch(cx, &[id]);
                    if let Some(on) = switch.changed(actions) {
                        done.push(RowAction::Put(path, Held::Switch(on)));
                    }
                }
                Held::Colour(_) | Held::Choice { .. } | Held::Options { .. } | Held::Time(_) => {
                    let button = self.view.zt_button(cx, &[id]);
                    if button.clicked(actions) {
                        let at = button.area().rect(cx);
                        done.push(match part.held {
                            Held::Colour(_) => RowAction::Colour(path, at),
                            Held::Time(now) => RowAction::When(path, now, at),
                            _ => RowAction::List(part.clone(), at),
                        });
                    }
                }
                Held::Words(text) if parse_session_time(text).is_some() => {
                    if let Some((start, end, suffix)) = parse_session_time(text) {
                        let start_btn = self.view.zt_button(cx, ids!(session_time.time_start));
                        if start_btn.clicked(actions) {
                            done.push(RowAction::TimePick {
                                path,
                                start: true,
                                current: start.to_string(),
                                other: end.to_string(),
                                suffix: suffix.to_string(),
                                at: start_btn.area().rect(cx),
                            });
                        } else {
                            let end_btn = self.view.zt_button(cx, ids!(session_time.time_end));
                            if end_btn.clicked(actions) {
                                done.push(RowAction::TimePick {
                                    path,
                                    start: false,
                                    current: end.to_string(),
                                    other: start.to_string(),
                                    suffix: suffix.to_string(),
                                    at: end_btn.area().rect(cx),
                                });
                            }
                        }
                    }
                }
                Held::Number { .. } | Held::Words(_) => {
                    let input = self.view.zt_input(cx, &[id, live_id!(input)]);
                    let input = input.widget_uid();
                    for action in actions.filter_widget_actions_cast::<TextInputAction>(input) {
                        match action {
                            TextInputAction::Changed(text) => {
                                let held = typed(&part.held, &text);
                                done.extend(held.map(|held| RowAction::Put(path.clone(), held)));
                            }
                            TextInputAction::KeyFocusLost => done.push(RowAction::Left),
                            _ => {}
                        }
                    }
                }
            }
        }
        done
    }
}

/// Milliseconds since 1970 as `YYYY-MM-DD HH:MM` (UTC).
pub fn moment_text(ms: i64) -> String {
    let seconds = ms.div_euclid(1000);
    let (year, month, day) = civil_from_days(seconds.div_euclid(86_400));
    let rest = seconds.rem_euclid(86_400);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}",
        rest / 3600,
        rest % 3600 / 60
    )
}

/// A typed text as a value, if it is one by now.
fn typed(held: &Held, text: &str) -> Option<Held> {
    Some(match *held {
        Held::Number {
            least,
            most,
            percent,
            ..
        } => Held::Number {
            value: read_number(text).filter(|one| (least..=most).contains(one))?,
            least,
            most,
            percent,
        },
        _ => Held::Words(text.to_string()),
    })
}

/// A solid line and a solid field have different names.
fn choice_name(path: &str, word: &str, locale: Locale) -> String {
    if let Some(key) = path.strip_prefix("inputs/") {
        if let Some(label) = indicators::choice_label(key, word) {
            return locale.drawing_setting(label).to_string();
        }
    }
    let field = word == "solid" && path.ends_with("fillStyle");
    locale.drawing_choice(if field { "solid-fill" } else { word })
}

/// The words of a list, with a mark at the chosen one.
pub fn list_entries(part: &Part, locale: Locale) -> Vec<MenuEntry> {
    if let Held::Options { now, all, .. } = &part.held {
        let row = |word: &String| {
            let label = if word.is_empty() {
                "—"
            } else {
                word.as_str()
            };
            let mut item = MenuItem::new(LiveId::from_str(word), Icon::None, label);
            item.active = word == now;
            MenuEntry::Row(item.trailing(Trailing::Check))
        };
        return all.iter().map(row).collect();
    }
    let Held::Choice { now, all } = &part.held else {
        return Vec::new();
    };
    let row = |word: &&'static str| {
        let label = choice_name(&part.path, word, locale);
        let mut item = MenuItem::new(LiveId::from_str(word), Icon::None, label);
        item.active = *word == now;
        MenuEntry::Row(item.trailing(Trailing::Check))
    };
    all.iter().map(row).collect()
}

#[derive(Script, ScriptHook, Widget)]
pub struct SettingRows {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    /// The rows after the first, made when there are first so many.
    #[rust]
    more: Vec<SettingRowRef>,
    #[rust]
    count: usize,
}

impl SettingRows {
    fn make(&mut self, cx: &mut Cx, count: usize) {
        let first = self.view.setting_row(cx, ids!(first));
        let Some(like) = first.borrow().map(|row| row.source.clone()) else {
            return;
        };
        for place in self.more.len() + 1..count {
            let value: ScriptValue = like.as_object().into();
            let row = cx.with_vm(|vm| WidgetRef::script_from_value(vm, value));
            let id = LiveId::from_str("setting").bytes_append(&[place as u8]);
            cx.widget_tree_insert_child_deep(self.widget_uid(), id, row.clone());
            self.more.push(row.as_setting_row());
        }
    }

    fn rows(&self, cx: &Cx) -> Vec<SettingRowRef> {
        let first = self.view.setting_row(cx, ids!(first));
        let all = std::iter::once(first).chain(self.more.iter().cloned());
        all.take(self.count).collect()
    }
}

impl Widget for SettingRows {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        for row in self.rows(cx) {
            row.handle_event(cx, event, scope);
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        cx.begin_turtle(walk, Layout::flow_down());
        for row in self.rows(cx) {
            let walk = row.walk(cx);
            row.draw_walk_all(cx, scope, walk);
        }
        cx.end_turtle();
        DrawStep::done()
    }
}

impl SettingRowsRef {
    pub fn show(
        &self,
        cx: &mut Cx,
        all: &[Row],
        picking: Option<&str>,
        locale: Locale,
        fresh: bool,
    ) {
        let Some(mut rows) = self.borrow_mut() else {
            return;
        };
        rows.make(cx, all.len());
        rows.count = all.len();
        for (place, row) in rows.rows(cx).into_iter().zip(all) {
            if let Some(mut place) = place.borrow_mut() {
                place.show(cx, row, picking, locale, fresh);
            }
        }
    }

    pub fn actions(&self, cx: &mut Cx, actions: &Actions) -> Vec<RowAction> {
        let Some(rows) = self.borrow() else {
            return Vec::new();
        };
        let mut done = Vec::new();
        for row in rows.rows(cx) {
            if let Some(row) = row.borrow() {
                done.extend(row.actions(cx, actions));
            }
        }
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_typed_with_and_without_a_unit() {
        assert_eq!(read_number(" 14% "), Some(14.0));
        assert_eq!(read_number("1,5"), Some(1.5));
        assert_eq!(read_number("-"), None);
        assert_eq!(number_text(0.07 * 100.0, true), "7%");
        let held = Held::Number {
            value: 1.0,
            least: 1.0,
            most: 6.0,
            percent: false,
        };
        assert_eq!(typed(&held, "60"), None);
    }

    #[test]
    fn session_time_parses_and_roundtrips_slots() {
        assert_eq!(parse_session_time("2000-0000"), Some(("2000", "0000", "")));
        assert_eq!(
            parse_session_time("0830-1200:23456"),
            Some(("0830", "1200", ":23456"))
        );
        assert_eq!(parse_session_time("2500-0000"), None);
        assert_eq!(parse_session_time("hello"), None);
        let entries = time_slot_entries("0830");
        assert_eq!(entries.len(), 96);
        assert_eq!(
            time_slot_from_id(LiveId::from_str("0830")),
            Some("0830".to_string())
        );
    }
}
