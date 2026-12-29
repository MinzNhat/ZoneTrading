//! A page described by data: headings, tables, fields, switches and buttons from top to bottom.
//! Management screens are lists of such things, so they say what to show and this draws it.
use super::field::ZtFieldWidgetRefExt;
use super::{
    ButtonVariant, Icon, MenuEntry, MenuItem, Surface, Tone, ZtButtonRef, ZtButtonWidgetRefExt,
    ZtInputWidgetRefExt, ZtLabelWidgetRefExt, ZtMenuWidgetRefExt, ZtPanel, ZtSwitchWidgetRefExt,
};
use makepad_widgets::{text_input::TextInputAction, *};

const CELLS: [LiveId; 7] = [
    live_id!(cell_0),
    live_id!(cell_1),
    live_id!(cell_2),
    live_id!(cell_3),
    live_id!(cell_4),
    live_id!(cell_5),
    live_id!(cell_6),
];
/// Below this window width a sheet lays itself out for a phone.
const NARROW: f64 = 560.0;
const STATS: [LiveId; 4] = [live_id!(s0), live_id!(s1), live_id!(s2), live_id!(s3)];
const CHIPS: [LiveId; 6] = [
    live_id!(f0),
    live_id!(f1),
    live_id!(f2),
    live_id!(f3),
    live_id!(f4),
    live_id!(f5),
];
const ACTIONS: [LiveId; 4] = [live_id!(a0), live_id!(a1), live_id!(a2), live_id!(a3)];
const BUTTONS: [LiveId; 12] = [
    live_id!(b0),
    live_id!(b1),
    live_id!(b2),
    live_id!(b3),
    live_id!(b4),
    live_id!(b5),
    live_id!(b6),
    live_id!(b7),
    live_id!(b8),
    live_id!(b9),
    live_id!(b10),
    live_id!(b11),
];

/// A button of a sheet, which reports its `key` when pressed.
#[derive(Clone, Debug, PartialEq)]
pub struct Press {
    /// Reported when it is pressed.
    pub key: String,
    /// Its text.
    pub label: String,
    /// How it is filled.
    pub variant: ButtonVariant,
    /// Colour of its text.
    pub tone: Tone,
    /// It can be pressed.
    pub enabled: bool,
    /// The chosen one of several.
    pub active: bool,
}

impl Press {
    /// An outline button with this key and text.
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            variant: ButtonVariant::Outline,
            tone: Tone::Foreground,
            enabled: true,
            active: false,
        }
    }

    /// The same, filled with the accent.
    pub fn primary(mut self) -> Self {
        self.variant = ButtonVariant::Primary;
        self
    }

    /// Takes something away.
    pub fn danger(mut self) -> Self {
        self.tone = Tone::Error;
        self
    }

    /// The same, enabled or not.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// The same, chosen or not; the chosen one is filled with the accent.
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self.variant = if active {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Outline
        };
        self
    }
}

/// One cell of a table row: its text and its colour.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cell(pub String, pub Tone);

/// One part of a sheet, from top to bottom.
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    /// A heading.
    Heading(String),
    /// A line of text in a colour.
    Note(String, Tone),
    /// A label and a value side by side.
    Fact(String, String, Tone),
    /// Column headings of the table that follows.
    Columns(Vec<String>),
    /// A row of a table; pressing it reports `key`.
    Row {
        /// Reported when it is pressed.
        key: String,
        /// Its cells.
        cells: Vec<Cell>,
        /// It is the chosen row.
        chosen: bool,
    },
    /// A text field.
    Field {
        /// Reported with the text as it is typed.
        key: String,
        /// Text over the field.
        label: String,
        /// Its text.
        value: String,
        /// Shown while it is empty.
        hint: String,
        /// Hides what is typed.
        secret: bool,
        /// Beside the field, such as one that looks for a file.
        side: Option<Press>,
    },
    /// An on/off switch.
    Switch {
        /// Reported when it is switched.
        key: String,
        /// Text beside it.
        label: String,
        /// On.
        on: bool,
    },
    /// Buttons that wrap into the next line; up to twelve. The label may be empty.
    Buttons(String, Vec<Press>),
    /// A scrolling dropdown, without the button row's twelve-option limit.
    Select(String, Vec<Press>),
    /// A dropdown with a search box.
    SearchSelect {
        /// Text over it.
        label: String,
        /// The chosen value, shown on the button.
        value: String,
        /// Reported with the search text as it is typed.
        query_key: String,
        /// The search text.
        query: String,
        /// Shown while the search box is empty.
        hint: String,
        /// Choices.
        options: Vec<Press>,
    },
    /// The same in a frame with a title.
    Card(String, Vec<Press>),
    /// A PNG, such as a QR code, and the text beside it.
    Picture(Vec<u8>, String),
    /// A line of text.
    Line(String),
    /// Empty space of this height, in pixels.
    Space(f64),
    /// Numbers at a glance, side by side in cards: (value, label, tone); up to four.
    Stats(Vec<(String, String, Tone)>),
    /// One line above a table: a search box, filter chips and the page's own buttons.
    Toolbar {
        /// Reported with the search text as it is typed.
        query_key: String,
        /// The search text.
        query: String,
        /// Shown while the search box is empty.
        hint: String,
        /// Up to six; the active one is chosen.
        filters: Vec<Press>,
        /// At the right edge; up to four.
        actions: Vec<Press>,
    },
    /// A table, or a part of the page, with nothing in it yet.
    Empty(String),
}

/// What a sheet reports.
#[derive(Clone, Debug, Default)]
pub enum SheetAction {
    /// A button, row or choice with this key was pressed.
    Pressed(String),
    /// The field with this key now holds this text.
    Typed(String, String),
    /// The switch with this key was turned on or off.
    Switched(String, bool),
    /// Nothing happened.
    #[default]
    None,
}

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        let Edge = Inset{top: 1 right: 1 bottom: 1 left: 1}
        let Cell = ZtLabel{ visible: false width: Fill }
        let Head = ZtLabel{ visible: false width: Fill size: 10 tone: Tone.Muted weight: Weight.Semibold }
        let Press = ZtButton{ visible: false height: 28 radius: 6 padding_x: 11 size: 11 }
        let Chip = ZtButton{ visible: false height: 24 radius: 5 padding_x: 10 size: 11 }
        let Stat = ZtPanel{
            visible: false
            width: Fill height: Fit
            flow: Down spacing: 4
            padding: Inset{top: 12 bottom: 12 left: 14 right: 14}
            // A faint veil: the same as a card on dark, a soft grey on a white page.
            surface: Surface.Field
            edges: Edge
            radius: 8
            value := ZtLabel{ width: Fill size: 17 weight: Weight.Semibold wrap: true }
            label := ZtLabel{ width: Fill size: 10 tone: Tone.Muted wrap: true }
        }
        let Presses = View{
            width: Fill height: Fit
            flow: Right{wrap: true} spacing: 8 wrap_spacing: 8
            b0 := Press{}
            b1 := Press{}
            b2 := Press{}
            b3 := Press{}
            b4 := Press{}
            b5 := Press{}
            b6 := Press{}
            b7 := Press{}
            b8 := Press{}
            b9 := Press{}
            b10 := Press{}
            b11 := Press{}
        }

        mod.widgets.ZtRowBase = #(ZtRow::register_widget(vm))
        mod.widgets.ZtRow = set_type_default() do mod.widgets.ZtRowBase{
            width: Fill height: 34
            show_bg: true
            draw_bg: PanelGround{}
            flow: Right spacing: 10
            padding: Inset{left: 10 right: 10}
            align: Align{x: 0.0 y: 0.5}
            edges: Inset{bottom: 1}
        }

        mod.widgets.ZtSheetBase = #(ZtSheet::register_widget(vm))
        mod.widgets.ZtSheet = set_type_default() do mod.widgets.ZtSheetBase{
            width: Fill height: Fill
            list := PortalList{
                width: Fill height: Fill
                flow: Down
                drag_scrolling: false
                scroll_bar: ScrollBar{}

                Heading := View{
                    width: Fill height: Fit
                    padding: Inset{top: 18 bottom: 8}
                    label := ZtLabel{ width: Fill size: 12 weight: Weight.Semibold }
                }
                Stats := View{
                    width: Fill height: Fit
                    flow: Right spacing: 10
                    padding: Inset{top: 2 bottom: 12}
                    s0 := Stat{}
                    s1 := Stat{}
                    s2 := Stat{}
                    s3 := Stat{}
                }
                Toolbar := View{
                    width: Fill height: Fit
                    flow: Right spacing: 10
                    padding: Inset{top: 2 bottom: 10}
                    align: Align{x: 0.0 y: 0.5}
                    field := ZtField{ width: 240 height: 30 }
                    chips := ZtPanel{
                        width: Fit height: 30
                        flow: Right spacing: 2
                        padding: 2
                        align: Align{x: 0.0 y: 0.5}
                        surface: Surface.Field
                        edges: Edge
                        radius: 7
                        f0 := Chip{}
                        f1 := Chip{}
                        f2 := Chip{}
                        f3 := Chip{}
                        f4 := Chip{}
                        f5 := Chip{}
                    }
                    View{ width: Fill height: 1 }
                    a0 := Press{}
                    a1 := Press{}
                    a2 := Press{}
                    a3 := Press{}
                }
                Empty := View{
                    width: Fill height: Fit
                    padding: Inset{bottom: 6}
                    ZtPanel{
                        width: Fill height: 72
                        align: Align{x: 0.5 y: 0.5}
                        surface: Surface.Clear
                        edges: Inset{left: 1 right: 1 bottom: 1}
                        radius: 0
                        label := ZtLabel{ width: Fit size: 11 tone: Tone.Muted }
                    }
                }
                Note := View{
                    width: Fill height: Fit
                    padding: Inset{top: 3 bottom: 5}
                    label := ZtLabel{ width: Fill size: 11 wrap: true }
                }
                Fact := ZtPanel{
                    width: Fill height: 34
                    flow: Right spacing: 10
                    padding: Inset{left: 2 right: 2}
                    align: Align{x: 0.0 y: 0.5}
                    edges: Inset{bottom: 1}
                    label := ZtLabel{ width: 190 tone: Tone.Muted }
                    value := ZtLabel{ width: Fill weight: Weight.Medium }
                }
                Columns := ZtPanel{
                    width: Fill height: 32
                    flow: Right spacing: 10
                    padding: Inset{left: 10 right: 10}
                    align: Align{x: 0.0 y: 0.5}
                    surface: Surface.Field
                    edges: Edge
                    radius: 0
                    cell_0 := Head{}
                    cell_1 := Head{}
                    cell_2 := Head{}
                    cell_3 := Head{}
                    cell_4 := Head{}
                    cell_5 := Head{}
                    cell_6 := Head{}
                }
                Row := View{
                    width: Fill height: Fit
                    row := ZtRow{
                        edges: Inset{left: 1 right: 1 bottom: 1}
                        cell_0 := Cell{ weight: Weight.Medium }
                        cell_1 := Cell{}
                        cell_2 := Cell{}
                        cell_3 := Cell{}
                        cell_4 := Cell{}
                        cell_5 := Cell{}
                        cell_6 := Cell{}
                    }
                }
                Field := View{
                    width: Fill height: 40
                    flow: Right spacing: 8
                    align: Align{x: 0.0 y: 0.5}
                    label := ZtLabel{ width: 192 tone: Tone.Muted }
                    field := ZtField{ width: Fill{max: 460} icon.visible: false spacing: 0 }
                    side := ZtButton{ visible: false height: 32 padding_x: 12 }
                }
                Switch := View{
                    width: Fill height: 32
                    flow: Right spacing: 10
                    align: Align{x: 0.0 y: 0.5}
                    switch := ZtSwitch{}
                    label := ZtLabel{ width: Fill }
                }
                Select := View{
                    width: Fill height: 40
                    flow: Right spacing: 8
                    align: Align{x: 0.0 y: 0.5}
                    label := ZtLabel{ width: 192 tone: Tone.Muted }
                    select := ZtSelect{
                        width: Fill
                        trigger_button.width: Fill
                        content.width: 460
                    }
                }
                SearchSelect := View{
                    width: Fill height: 40
                    flow: Right spacing: 10
                    align: Align{x: 0.0 y: 0.5}
                    label := ZtLabel{ width: 192 tone: Tone.Muted }
                    select := ZtSearchSelect{
                        width: Fill
                        trigger_button.width: Fill
                        content.width: 460
                    }
                }
                Buttons := View{
                    width: Fill height: Fit
                    flow: Right spacing: 10
                    padding: Inset{top: 8 bottom: 5}
                    align: Align{x: 0.0 y: 0.5}
                    label := ZtLabel{ width: 190 tone: Tone.Muted }
                    presses := Presses{}
                }
                Card := View{
                    width: Fill height: Fit
                    padding: Inset{top: 5 bottom: 5}
                    ZtPanel{
                        width: Fill height: Fit
                        flow: Down spacing: 10
                        padding: 12
                        surface: Surface.Card
                        edges: Edge
                        radius: 8
                        label := ZtLabel{ width: Fill size: 10 tone: Tone.Muted weight: Weight.Semibold }
                        presses := Presses{}
                    }
                }
                Picture := View{
                    width: Fill height: Fit
                    flow: Right spacing: 14
                    padding: Inset{top: 8 bottom: 8}
                    align: Align{x: 0.0 y: 0.5}
                    image := Image{ width: 148 height: 148 fit: ImageFit.Stretch }
                    label := ZtLabel{ width: Fill wrap: true tone: Tone.Muted }
                }
                Space := View{ width: Fill height: 10 }
                Line := View{
                    width: Fill height: Fit
                    padding: Inset{top: 1 bottom: 1}
                    label := ZtLabel{ width: Fill size: 10 weight: Weight.Mono wrap: true }
                }
            }
        }
    }
}
use dsl::script_mod as sheet_script_mod;

pub fn script_mod(vm: &mut ScriptVm<'_>) {
    sheet_script_mod(vm);
}

#[derive(Clone, Debug, Default)]
enum RowAction {
    Pressed,
    #[default]
    None,
}

/// A table row: chosen by a press.
#[derive(Script, ScriptHook, Widget)]
pub struct ZtRow {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    panel: ZtPanel,
    #[rust]
    chosen: bool,
    #[rust]
    hover: bool,
}

impl Widget for ZtRow {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope<'_, '_>) {
        self.panel.handle_event(cx, event, scope);
        match event.hits(cx, self.panel.area()) {
            Hit::FingerHoverIn(_) => {
                cx.set_cursor(MouseCursor::Hand);
                self.hover = true;
                self.panel.redraw(cx);
            }
            Hit::FingerHoverOut(_) => {
                self.hover = false;
                self.panel.redraw(cx);
            }
            Hit::FingerUp(press) if press.is_over && !press.cancelled => {
                cx.widget_action(self.widget_uid(), RowAction::Pressed);
            }
            _ => {}
        }
    }

    fn draw_walk(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        scope: &mut Scope<'_, '_>,
        walk: Walk,
    ) -> DrawStep {
        self.panel.surface = match (self.chosen, self.hover) {
            (true, _) => Surface::Chosen,
            (_, true) => Surface::Field,
            _ => Surface::Clear,
        };
        self.panel.draw_walk(cx, scope, walk)
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct ZtSheet {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    #[rust]
    blocks: Vec<Block>,
    /// The picture that is loaded: decoding it for every frame would be a waste.
    #[rust]
    picture: Vec<u8>,
}

fn fill_presses(cx: &mut Cx, item: &WidgetRef, presses: &[Press]) {
    for (index, id) in BUTTONS.into_iter().enumerate() {
        let button = item.zt_button(cx, &[live_id!(presses), id]);
        let press = presses.get(index);
        button.set_visible(cx, press.is_some());
        if let Some(press) = press {
            show_press(cx, &button, press);
        }
    }
}

fn show_press(cx: &mut Cx, button: &ZtButtonRef, press: &Press) {
    button.set_text(cx, &press.label);
    button.update(cx, |button| {
        button.variant = press.variant;
        button.tone = press.tone;
        button.enabled = press.enabled;
    });
}

impl Block {
    /// Show a choice made with buttons as a dropdown instead.
    pub fn dropdown(self) -> Self {
        match self {
            Self::Buttons(label, options) => Self::Select(label, options),
            block => block,
        }
    }

    /// About how high it is in a panel, to give the panel its size.
    pub fn height(&self) -> f64 {
        match self {
            Self::Heading(_) => 44.0,
            Self::Note(text, _) => 8.0 + 17.0 * (text.chars().count() as f64 / 80.0).ceil(),
            Self::Fact(..) | Self::Columns(_) => 28.0,
            Self::Row { .. } => 34.0,
            Self::Field { .. } | Self::Select(..) | Self::SearchSelect { .. } => 40.0,
            Self::Switch { .. } => 32.0,
            Self::Buttons(label, presses) => {
                let budget = if label.is_empty() { 540.0 } else { 360.0 };
                let mut rows = 1usize;
                let mut used = 0.0;
                for press in presses {
                    let width = 28.0 + press.label.chars().count() as f64 * 7.2;
                    if used > 0.0 && used + width > budget {
                        rows += 1;
                        used = width;
                    } else {
                        used += width + 8.0;
                    }
                }
                8.0 + rows as f64 * 38.0
            }
            Self::Card(..) => 120.0,
            Self::Picture(..) => 164.0,
            Self::Line(_) => 18.0,
            Self::Space(tall) => *tall,
            Self::Stats(_) => 78.0,
            Self::Toolbar { .. } => 42.0,
            Self::Empty(_) => 78.0,
        }
    }

    /// About how wide a toolbar's parts are side by side: the search, the chips, the buttons.
    fn toolbar_width(&self) -> f64 {
        let Self::Toolbar {
            filters, actions, ..
        } = self
        else {
            return 0.0;
        };
        let word = |press: &Press| press.label.chars().count() as f64 * 7.0 + 24.0;
        let chips: f64 = filters.iter().map(word).sum::<f64>() + 6.0;
        let buttons: f64 = actions.iter().map(|press| word(press) + 10.0).sum();
        240.0 + 10.0 + chips + 20.0 + buttons + 24.0
    }

    fn template(&self) -> LiveId {
        match self {
            Self::Heading(_) => live_id!(Heading),
            Self::Note(..) => live_id!(Note),
            Self::Fact(..) => live_id!(Fact),
            Self::Columns(_) => live_id!(Columns),
            Self::Row { .. } => live_id!(Row),
            Self::Field { .. } => live_id!(Field),
            Self::Select(..) => live_id!(Select),
            Self::SearchSelect { .. } => live_id!(SearchSelect),
            Self::Switch { .. } => live_id!(Switch),
            Self::Buttons(..) => live_id!(Buttons),
            Self::Card(..) => live_id!(Card),
            Self::Picture(..) => live_id!(Picture),
            Self::Line(_) => live_id!(Line),
            Self::Space(_) => live_id!(Space),
            Self::Stats(_) => live_id!(Stats),
            Self::Toolbar { .. } => live_id!(Toolbar),
            Self::Empty(_) => live_id!(Empty),
        }
    }

    /// On a phone a label sits above its control instead of in a 190px column,
    /// and the toolbar stacks its search, filters and actions.
    fn fit(&self, cx: &mut Cx, item: &WidgetRef, narrow: bool) {
        let (wide_height, label_width) = match self {
            Self::Fact(..) => (Size::Fixed(34.0), 190.0),
            Self::Field { .. } | Self::Select(..) | Self::SearchSelect { .. } => {
                (Size::Fixed(40.0), 192.0)
            }
            Self::Buttons(..) => (Size::fit(), 190.0),
            Self::Toolbar { .. } => {
                if let Some(mut view) = item.as_view().borrow_mut() {
                    view.layout.flow = if narrow { Flow::Down } else { Flow::right() };
                }
                let width = if narrow {
                    Size::fill()
                } else {
                    Size::Fixed(240.0)
                };
                if let Some(mut field) = item.zt_field(cx, ids!(field)).borrow_mut() {
                    field.set_walk_width(width);
                }
                return;
            }
            _ => return,
        };
        if let Some(mut view) = item.as_view().borrow_mut() {
            view.layout.flow = if narrow { Flow::Down } else { Flow::right() };
            view.walk.height = if narrow { Size::fit() } else { wide_height };
            view.layout.spacing = if narrow { 4.0 } else { 10.0 };
            view.layout.padding.top = if narrow {
                6.0
            } else if matches!(self, Self::Buttons(..)) {
                8.0
            } else {
                0.0
            };
            view.layout.padding.bottom = if narrow {
                6.0
            } else if matches!(self, Self::Buttons(..)) {
                5.0
            } else {
                0.0
            };
        }
        let width = if narrow {
            Size::fill()
        } else {
            Size::Fixed(label_width)
        };
        item.zt_label(cx, ids!(label)).set_width(cx, width);
    }

    fn fill(&self, cx: &mut Cx, item: &WidgetRef) {
        let label = |cx: &mut Cx, text: &str| item.widget(cx, ids!(label)).set_text(cx, text);
        match self {
            Self::Heading(text) | Self::Line(text) => label(cx, text),
            Self::Note(text, tone) => {
                label(cx, text);
                item.zt_label(cx, ids!(label)).set_tone(cx, *tone);
            }
            Self::Fact(name, value, tone) => {
                label(cx, name);
                item.widget(cx, ids!(value)).set_text(cx, value);
                item.zt_label(cx, ids!(value)).set_tone(cx, *tone);
            }
            Self::Columns(names) => {
                for (index, id) in CELLS.into_iter().enumerate() {
                    let cell = item.widget(cx, &[id]);
                    cell.set_visible(cx, index < names.len());
                    cell.set_text(cx, names.get(index).map_or("", String::as_str));
                }
            }
            Self::Row { cells, chosen, .. } => {
                if let Some(mut row) = item.widget(cx, ids!(row)).borrow_mut::<ZtRow>() {
                    row.chosen = *chosen;
                }
                for (index, id) in CELLS.into_iter().enumerate() {
                    let cell = item.zt_label(cx, &[live_id!(row), id]);
                    cell.set_visible(cx, index < cells.len());
                    if let Some(Cell(text, tone)) = cells.get(index) {
                        cell.set_text(cx, text);
                        cell.set_tone(cx, *tone);
                    }
                }
            }
            Self::Field {
                label: name,
                value,
                hint,
                secret,
                side,
                ..
            } => {
                label(cx, name);
                let button = item.zt_button(cx, ids!(side));
                button.set_visible(cx, side.is_some());
                if let Some(press) = side {
                    show_press(cx, &button, press);
                }
                let input = item.zt_input(cx, ids!(field.input));
                if input.text() != *value {
                    input.set_text(cx, value);
                }
                input.set_placeholder(cx, hint);
                input.set_secret(cx, *secret);
            }
            Self::Switch {
                label: name, on, ..
            } => {
                label(cx, name);
                item.zt_switch(cx, ids!(switch)).show(cx, *on, name);
            }
            Self::Select(name, presses)
            | Self::SearchSelect {
                label: name,
                options: presses,
                ..
            } => {
                label(cx, name);
                let selected = presses.iter().find(|press| press.active);
                let fallback = match self {
                    Self::SearchSelect { value, .. } if !value.is_empty() => value,
                    _ => name,
                };
                let text = selected.map_or(fallback.as_str(), |press| press.label.as_str());
                item.widget(cx, ids!(select.trigger_button))
                    .set_text(cx, text);
                if let Self::SearchSelect { query, hint, .. } = self {
                    let input = item
                        .popover(cx, ids!(select))
                        .content()
                        .zt_input(cx, ids!(search.input));
                    if input.text() != *query {
                        input.set_text(cx, query);
                    }
                    input.set_placeholder(cx, hint);
                }
                let entries = presses.iter().map(|press| {
                    let mut row =
                        MenuItem::new(LiveId::from_str(&press.key), Icon::None, &press.label);
                    row.active = press.active;
                    MenuEntry::Row(row)
                });
                item.popover(cx, ids!(select))
                    .content()
                    .zt_menu(cx, ids!(menu))
                    .set_entries(cx, entries.collect());
            }
            Self::Buttons(name, presses) | Self::Card(name, presses) => {
                label(cx, name);
                if matches!(self, Self::Buttons(..)) {
                    item.widget(cx, ids!(label))
                        .set_visible(cx, !name.is_empty());
                }
                fill_presses(cx, item, presses);
            }
            Self::Picture(_, text) | Self::Empty(text) => label(cx, text),
            Self::Stats(stats) => {
                for (index, id) in STATS.into_iter().enumerate() {
                    let card = item.widget(cx, &[id]);
                    card.set_visible(cx, index < stats.len());
                    if let Some((value, name, tone)) = stats.get(index) {
                        item.widget(cx, &[id, live_id!(label)]).set_text(cx, name);
                        let shown = item.zt_label(cx, &[id, live_id!(value)]);
                        shown.set_text(cx, value);
                        shown.set_tone(cx, *tone);
                    }
                }
            }
            Self::Toolbar {
                query,
                hint,
                filters,
                actions,
                ..
            } => {
                let input = item.zt_input(cx, ids!(field.input));
                if input.text() != *query {
                    input.set_text(cx, query);
                }
                input.set_placeholder(cx, hint);
                item.widget(cx, ids!(chips))
                    .set_visible(cx, !filters.is_empty());
                for (index, id) in CHIPS.into_iter().enumerate() {
                    let chip = item.zt_button(cx, &[live_id!(chips), id]);
                    let press = filters.get(index);
                    chip.set_visible(cx, press.is_some());
                    if let Some(press) = press {
                        chip.set_text(cx, &press.label);
                        chip.update(cx, |chip| {
                            chip.variant = if press.active {
                                ButtonVariant::Outline
                            } else {
                                ButtonVariant::Ghost
                            };
                            chip.tone = if press.active {
                                Tone::Foreground
                            } else {
                                Tone::Muted
                            };
                            chip.enabled = press.enabled;
                        });
                    }
                }
                for (index, id) in ACTIONS.into_iter().enumerate() {
                    let button = item.zt_button(cx, &[id]);
                    let press = actions.get(index);
                    button.set_visible(cx, press.is_some());
                    if let Some(press) = press {
                        show_press(cx, &button, press);
                    }
                }
            }
            Self::Space(tall) => {
                if let Some(mut space) = item.borrow_mut::<View>() {
                    space.walk.height = Size::Fixed(*tall);
                }
            }
        }
    }

    fn action(&self, cx: &mut Cx, item: &WidgetRef, actions: &Actions) -> SheetAction {
        match self {
            Self::Row { key, .. } => {
                let row = item.widget(cx, ids!(row)).widget_uid();
                let pressed = actions
                    .filter_widget_actions_cast::<RowAction>(row)
                    .any(|action| matches!(action, RowAction::Pressed));
                if pressed {
                    return SheetAction::Pressed(key.clone());
                }
            }
            Self::Field { key, side, .. } => {
                if let Some(press) = side {
                    if press.enabled && item.zt_button(cx, ids!(side)).clicked(actions) {
                        return SheetAction::Pressed(press.key.clone());
                    }
                }
                let input = item.zt_input(cx, ids!(field.input)).widget_uid();
                for action in actions.filter_widget_actions_cast::<TextInputAction>(input) {
                    if let TextInputAction::Changed(text) = action {
                        return SheetAction::Typed(key.clone(), text);
                    }
                }
            }
            Self::Switch { key, .. } => {
                if let Some(on) = item.zt_switch(cx, ids!(switch)).changed(actions) {
                    return SheetAction::Switched(key.clone(), on);
                }
            }
            Self::Select(_, presses)
            | Self::SearchSelect {
                options: presses, ..
            } => {
                let popup = item.popover(cx, ids!(select));
                if let Self::SearchSelect { query_key, .. } = self {
                    let uid = popup
                        .content()
                        .zt_input(cx, ids!(search.input))
                        .widget_uid();
                    for action in actions.filter_widget_actions_cast::<TextInputAction>(uid) {
                        if let TextInputAction::Changed(text) = action {
                            return SheetAction::Typed(query_key.clone(), text);
                        }
                    }
                }
                let menu = popup.content().zt_menu(cx, ids!(menu));
                if let Some(id) = menu.selected(actions) {
                    popup.close(cx);
                    if let Some(press) = presses
                        .iter()
                        .find(|press| press.enabled && LiveId::from_str(&press.key) == id)
                    {
                        return SheetAction::Pressed(press.key.clone());
                    }
                }
            }
            Self::Toolbar {
                query_key,
                filters,
                actions: presses,
                ..
            } => {
                let input = item.zt_input(cx, ids!(field.input)).widget_uid();
                for action in actions.filter_widget_actions_cast::<TextInputAction>(input) {
                    if let TextInputAction::Changed(text) = action {
                        return SheetAction::Typed(query_key.clone(), text);
                    }
                }
                for (press, id) in filters.iter().zip(CHIPS) {
                    let chip = item.zt_button(cx, &[live_id!(chips), id]);
                    if press.enabled && chip.clicked(actions) {
                        return SheetAction::Pressed(press.key.clone());
                    }
                }
                for (press, id) in presses.iter().zip(ACTIONS) {
                    if press.enabled && item.zt_button(cx, &[id]).clicked(actions) {
                        return SheetAction::Pressed(press.key.clone());
                    }
                }
            }
            Self::Buttons(_, presses) | Self::Card(_, presses) => {
                for (press, id) in presses.iter().zip(BUTTONS) {
                    let button = item.zt_button(cx, &[live_id!(presses), id]);
                    if press.enabled && button.clicked(actions) {
                        return SheetAction::Pressed(press.key.clone());
                    }
                }
            }
            _ => {}
        }
        SheetAction::None
    }
}

/// `key` is meant exactly, or with more words behind it: `mark` finds `mark|a1`.
fn meant(have: &str, key: &str) -> bool {
    let rest = have.strip_prefix(key);
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('|'))
}

impl ZtSheet {
    /// The block with this key, and the button in it unless the whole line is meant.
    fn find(&self, key: &str) -> Option<(usize, Option<LiveId>)> {
        self.blocks.iter().enumerate().find_map(|(index, block)| {
            let whole = |have: &str| meant(have, key).then_some((index, None));
            match block {
                Block::Row { key: have, .. }
                | Block::Field { key: have, .. }
                | Block::Switch { key: have, .. } => whole(have),
                Block::Select(_, presses)
                | Block::SearchSelect {
                    options: presses, ..
                } => presses
                    .iter()
                    .any(|press| meant(&press.key, key))
                    .then_some((index, None)),
                Block::Toolbar {
                    filters, actions, ..
                } => {
                    let mut all = filters.iter().chain(actions);
                    all.any(|press| meant(&press.key, key))
                        .then_some((index, None))
                }
                Block::Buttons(_, presses) | Block::Card(_, presses) => {
                    let mut presses = presses.iter().zip(BUTTONS);
                    let (press, id) = presses.find(|(press, _)| meant(&press.key, key))?;
                    // Several buttons that choose one value belong together.
                    let one = !press.key.starts_with("pick|");
                    Some((index, one.then_some(id)))
                }
                _ => None,
            }
        })
    }
}

impl Widget for ZtSheet {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope<'_, '_>) {
        self.view.handle_event(cx, event, scope);
        let Event::Actions(actions) = event else {
            return;
        };
        let list = self.view.portal_list(cx, ids!(list));
        let mut seen = Vec::new();
        for (index, item) in list.items_with_actions(actions) {
            // The list names an item once for each of its actions.
            if seen.contains(&index) {
                continue;
            }
            seen.push(index);
            let Some(block) = self.blocks.get_mut(index) else {
                continue;
            };
            let action = block.action(cx, &item, actions);
            // What was typed is kept here too, so drawing does not bring the old text back.
            match (&action, block) {
                (SheetAction::Typed(_, text), Block::Field { value, .. }) => {
                    value.clone_from(text);
                }
                (SheetAction::Typed(_, text), Block::Toolbar { query, .. }) => {
                    query.clone_from(text);
                }
                (SheetAction::Typed(_, text), Block::SearchSelect { query, .. }) => {
                    query.clone_from(text);
                }
                (SheetAction::Switched(_, now), Block::Switch { on, .. }) => *on = *now,
                (SheetAction::None, _) => continue,
                _ => {}
            }
            cx.widget_action(self.widget_uid(), action);
        }
    }

    fn draw_walk(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        scope: &mut Scope<'_, '_>,
        walk: Walk,
    ) -> DrawStep {
        let narrow = cx.current_pass_size().x < NARROW;
        // The sheet's own width when it was last drawn: a toolbar with many parts stacks
        // when they do not fit beside each other, even in a wide window.
        let own = self.view.area().rect(cx).size.x;
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                list.set_item_range(cx, 0, self.blocks.len());
                while let Some(index) = list.next_visible_item(cx) {
                    if let Some(block) = self.blocks.get(index) {
                        let (item, known) = list.item_with_existed(cx, index, block.template());
                        block.fill(cx, &item);
                        let crowded = matches!(block, Block::Toolbar { .. })
                            && own > 0.0
                            && block.toolbar_width() > own;
                        block.fit(cx, &item, narrow || crowded);
                        if let Block::Picture(png, _) = block {
                            if !known || self.picture != *png {
                                self.picture.clone_from(png);
                                let image = item.image(cx, ids!(image));
                                if image.load_png_from_data(cx, png).is_err() {
                                    log!("A picture could not be shown");
                                }
                            }
                        }
                        item.draw_all_unscoped(cx);
                    }
                }
            }
        }
        DrawStep::done()
    }
}

impl ZtSheetRef {
    pub fn show(&self, cx: &mut Cx, blocks: Vec<Block>) {
        if let Some(mut sheet) = self.borrow_mut() {
            if sheet.blocks != blocks {
                sheet.blocks = blocks;
                sheet.view.redraw(cx);
            }
        }
    }

    /// Another page starts at its top.
    pub fn scroll_to_top(&self, cx: &mut Cx) {
        if let Some(sheet) = self.borrow_mut() {
            let list = sheet.view.portal_list(cx, ids!(list));
            list.set_first_id_and_scroll(0, 0.0);
        }
    }

    /// Where the control with this key is in the window, if it is on screen.
    pub fn place_of(&self, cx: &mut Cx, key: &str) -> Option<Rect> {
        let sheet = self.borrow()?;
        let (index, button) = sheet.find(key)?;
        let list = sheet.view.portal_list(cx, ids!(list));
        let (_, item) = list.get_item(index)?;
        let area = match button {
            Some(id) => item.widget(cx, &[live_id!(presses), id]).area(),
            None => item.area(),
        };
        if !area.is_valid(cx) {
            return None;
        }
        let (place, shown) = (area.rect(cx), list.area().rect(cx));
        let end = place.pos.y + place.size.y;
        let inside = place.pos.y >= shown.pos.y - 1.0 && end <= shown.pos.y + shown.size.y + 1.0;
        (inside && place.size.y > 0.0).then_some(place)
    }

    /// Scrolls until the control with this key is on screen.
    pub fn reveal(&self, cx: &mut Cx, key: &str) {
        if self.place_of(cx, key).is_some() {
            return;
        }
        if let Some(mut sheet) = self.borrow_mut() {
            if let Some((index, _)) = sheet.find(key) {
                let list = sheet.view.portal_list(cx, ids!(list));
                list.set_first_id_and_scroll(index.saturating_sub(1), 0.0);
                sheet.view.redraw(cx);
            }
        }
    }

    pub fn actions(&self, actions: &Actions) -> Vec<SheetAction> {
        actions
            .filter_widget_actions_cast::<SheetAction>(self.widget_uid())
            .collect()
    }
}
