//! The symbol picker: type to search, or narrow the list by source and kind.
mod list;

use crate::i18n::{Locale, Message};
use list::{Entry, Pick, Row, SymbolListWidgetExt};
use makepad_widgets::{
    modal::ModalWidgetExt, popover::PopoverWidgetExt, text_input::TextInputAction, *,
};
use zt_application::workspaces::name_rank;
use zt_application::workspaces::WorkspaceId;
use zt_core::market::symbols::broker_mark;
use zt_core::market::symbols::display_name;
use zt_core::market::symbols::search;
use zt_core::market::symbols::source_choices;
use zt_core::market::symbols::symbol_mark;
use zt_core::market::symbols::tag_choices;
use zt_core::market::symbols::SourceChoice;
use zt_core::market::symbols::Symbol;
use zt_core::market::symbols::Tag;
use zt_core::market::symbols::{US_STOCK, VN_STOCK};
use zt_core::market::Timeframe;
use zt_ui::{
    components::{
        Icon, MenuEntry, MenuItem, Trailing, ZtButtonWidgetExt, ZtChoice, ZtDialogWidgetExt,
        ZtInputWidgetExt, ZtMenuWidgetExt, ZtStripWidgetExt,
    },
    tokens::{rgb, Rgba},
};

/// Other open workspaces offered before anything is typed, and the most a search finds.
const IDLE_WORKSPACES: usize = 5;
const MOST_WORKSPACES: usize = 8;

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        let Key = ZtPanel{
            width: Fit height: 18
            padding: Inset{left: 5 right: 5}
            align: Align{x: 0.5 y: 0.5}
            edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
            radius: 3
        }

        mod.widgets.SymbolSearchBase = #(SymbolSearch::register_widget(vm))
        mod.widgets.SymbolSearch = set_type_default() do mod.widgets.SymbolSearchBase{
            width: Fit height: Fit
            modal := ZtModal{
                bg_view.draw_bg.color: #000000a6
                content := ZtDialog{
                    wide: 640 tall: 596
                    flow: Down
                    View{
                        width: Fill height: 40
                        flow: Right
                        padding: Inset{left: 12 right: 8}
                        align: Align{x: 0.0 y: 0.5}
                        title := ZtLabel{ width: Fill size: 12 weight: Weight.Semibold }
                        close := ZtIconButton{ icon: IconName.Close radius: 5 tone: Tone.Muted touch_margin: Inset{top: 8 bottom: 4 left: 8 right: 8} }
                    }
                    View{
                        width: Fill height: 48
                        flow: Overlay
                        padding: 8
                        field := ZtField{ width: Fill radius: 5 surface: Surface.Field icon.width: 13 icon.height: 13 padding: Inset{left: 10 right: 32} }
                        View{
                            width: Fill height: Fill
                            padding: Inset{right: 4}
                            align: Align{x: 1.0 y: 0.5}
                            clear := ZtIconButton{ visible: false width: 24 height: 24 icon: IconName.Close icon_size: 12 icon_stroke: 1.7 radius: 4 tone: Tone.Muted }
                        }
                    }
                    filters := View{
                        width: Fill height: Fit
                        flow: Down spacing: 6
                        padding: Inset{left: 8 right: 8 bottom: 8}
                        sources := ZtStrip{}
                        kinds := ZtSelect{
                            width: Fill
                            trigger_button := ZtButton{
                                width: Fill height: 28
                                variant: ButtonVariant.Outline
                                icon_end: IconName.ChevronDown
                                weight: Weight.Regular
                                justify: 0.0
                                size: 10
                                padding_x: 7
                            }
                            content := ZtPanel{
                                width: 240
                                flow: Down padding: 4
                                surface: Surface.Card
                                edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                                radius: 6
                                menu := ZtMenu{ row_height: 28 padding_x: 8 reserve: 420 }
                            }
                        }
                    }
                    ZtPanel{
                        width: Fill height: 30
                        flow: Right
                        padding: Inset{left: 12 right: 12}
                        align: Align{x: 0.0 y: 0.5}
                        edges: Inset{top: 1}
                        group := ZtLabel{ width: Fill tone: Tone.Muted weight: Weight.Medium }
                        count := ZtLabel{ tone: Tone.Muted weight: Weight.Medium }
                    }
                    View{
                        width: Fill height: Fill
                        flow: Overlay
                        found := SymbolList{}
                        empty := View{
                            visible: false
                            width: Fill height: Fill
                            flow: Down spacing: 10
                            padding: 24
                            align: Align{x: 0.5 y: 0.4}
                            ZtIcon{ width: 22 height: 22 icon: IconName.SearchOff tone: Tone.Muted }
                            reason := ZtLabel{ width: Fill justify: 0.5 wrap: true tone: Tone.Muted size: 12 }
                            again := ZtButton{ height: 30 variant: ButtonVariant.Outline padding_x: 14 }
                        }
                    }
                    ZtPanel{
                        width: Fill height: 31
                        flow: Right spacing: 6
                        padding: Inset{left: 12 right: 12}
                        align: Align{x: 0.0 y: 0.5}
                        edges: Inset{top: 1}
                        Key{ ZtLabel{ text: "↑ ↓" size: 10 tone: Tone.Muted } }
                        key_move := ZtLabel{ size: 10 tone: Tone.Muted }
                        View{ width: 1 height: 1 }
                        Key{ ZtIcon{ width: 10 height: 10 icon: IconName.Enter tone: Tone.Muted } }
                        key_open := ZtLabel{ size: 10 tone: Tone.Muted }
                        View{ width: 1 height: 1 }
                        Key{ ZtLabel{ text: "Esc" size: 10 tone: Tone.Muted } }
                        key_close := ZtLabel{ size: 10 tone: Tone.Muted }
                    }
                }
            }
        }
    }
}
use dsl::script_mod as search_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    list::script_mod(vm);
    search_script_mod(vm);
}

/// A saved workspace; the open ones come first, in the order of the tabs.
#[derive(Clone, Debug, PartialEq)]
pub struct FoundWorkspace {
    pub id: WorkspaceId,
    pub name: String,
    /// Its symbol and timeframe.
    pub detail: String,
    pub open: bool,
    pub active: bool,
}

pub struct SearchState<'a> {
    /// `None` while the list is on its way.
    pub symbols: Option<&'a [Symbol]>,
    pub failed: bool,
    pub open: &'a str,
    pub recent: &'a [String],
    pub workspaces: Vec<FoundWorkspace>,
    pub locale: Locale,
}

#[derive(Clone, Debug, Default)]
pub enum SearchAction {
    Picked(String),
    Workspace(WorkspaceId),
    /// An interval was typed instead of a symbol.
    Interval(Timeframe),
    /// The list could not be loaded and is wanted again.
    Retry,
    /// Enter on text that matched nothing.
    Typed(String),
    #[default]
    None,
}

#[derive(Script, ScriptHook, Widget)]
pub struct SymbolSearch {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    #[rust]
    symbols: Vec<Symbol>,
    #[rust]
    loaded: bool,
    #[rust]
    failed: bool,
    #[rust]
    open: String,
    #[rust]
    recent: Vec<String>,
    #[rust]
    workspaces: Vec<FoundWorkspace>,
    #[rust]
    locale: Locale,
    #[rust]
    text: String,
    /// All sources is an empty key.
    #[rust]
    chosen: String,
    #[rust]
    kind: Option<Tag>,
    #[rust]
    sources: Vec<SourceChoice>,
    #[rust]
    kinds: Vec<(Tag, usize)>,
    /// The text field can take the keyboard only once it has been drawn.
    #[rust]
    wants_keyboard: bool,
}

/// `H1` or `M15` in the search changes the interval, as in the old app.
fn interval(text: &str) -> Option<Timeframe> {
    let mut letters = text.trim().chars();
    let unit = letters.next()?.to_ascii_lowercase();
    let number = letters.as_str();
    let digits = !number.is_empty() && number.bytes().all(|one| one.is_ascii_digit());
    let typed = "smhdw".contains(unit) && digits;
    typed.then(|| Timeframe::typed(text)).flatten()
}

/// The name of a source: its own, or ours where the server has none.
pub fn source_label(source: &str, label: &str, locale: Locale) -> String {
    match label {
        "" if source == VN_STOCK => locale.text(Message::SourceVietnam).to_string(),
        "" if source == US_STOCK => locale.text(Message::MarketMapUsStocks).to_string(),
        "" if source == "binance-futures" => "Binance Futures".to_string(),
        "" if source.starts_with("binance") => "Binance Spot".to_string(),
        "" => "MT5".to_string(),
        label => label.to_string(),
    }
}

/// The mark of a source and its colour.
fn source_icon(source: &str, label: &str) -> (Icon, Rgba) {
    match source {
        VN_STOCK => (Icon::Star, rgb(0xe0453a)),
        US_STOCK => (Icon::Star, rgb(0x7e22ce)),
        _ if label.eq_ignore_ascii_case("VN Stocks") => (Icon::Star, rgb(0xe0453a)),
        _ if label.eq_ignore_ascii_case("US Stocks") => (Icon::Star, rgb(0x7e22ce)),
        source if source.starts_with("binance") => (Icon::Binance, rgb(0xf0b90b)),
        _ => (Icon::Chart, rgb(0x3b8eea)),
    }
}

pub fn tag_label(tag: &Tag, locale: Locale) -> String {
    let message = match tag {
        Tag::Metals => Message::TagMetals,
        Tag::Forex => Message::TagForex,
        Tag::Crypto => Message::TagCrypto,
        Tag::Indices => Message::TagIndices,
        Tag::Energy => Message::TagEnergy,
        Tag::Stocks => Message::TagStocks,
        Tag::Commodities => Message::TagCommodities,
        Tag::Cfd => return "CFD".into(),
        Tag::Spot => Message::TagSpot,
        Tag::Perpetual => Message::TagPerpetual,
        Tag::Folder(name) | Tag::Sector(name) => return name.clone(),
    };
    locale.text(message).to_string()
}

impl SymbolSearch {
    fn is_open(&self, cx: &Cx) -> bool {
        self.view.modal(cx, ids!(modal)).is_open()
    }

    /// Another list or source changes what there is to choose from.
    fn fill_filters(&mut self, cx: &mut Cx) {
        let locale = self.locale;
        self.sources = source_choices(&self.symbols);
        let at = self.sources.iter().position(|one| one.key == self.chosen);
        if at.is_none() {
            self.chosen.clear();
        }
        let all = locale.text(Message::AllSources).to_string();
        let all = ZtChoice {
            label: all,
            ..ZtChoice::default()
        };
        let names = self.sources.iter().map(|one| {
            let label = source_label(&one.source, &one.label, locale);
            let (icon, fallback_tint) = source_icon(&one.source, &label);
            let brand = if !one.broker.is_empty() {
                one.broker.as_str()
            } else {
                label.as_str()
            };
            let logo_key = if !one.broker.is_empty() {
                one.broker.clone()
            } else {
                one.source.clone()
            };
            let (mark, colour) = broker_mark(&one.source, brand);
            let tint = if mark.is_empty() {
                fallback_tint
            } else {
                rgb(colour)
            };
            ZtChoice {
                icon,
                logo_key,
                mark,
                tint,
                label,
            }
        });
        let names: Vec<ZtChoice> = std::iter::once(all).chain(names).collect();
        let chosen = at.map_or(0, |at| at + 1);
        self.view
            .zt_strip(cx, ids!(sources))
            .show(cx, names, chosen);

        self.kinds = tag_choices(&self.symbols, &self.chosen);
        if !self
            .kinds
            .iter()
            .any(|(tag, _)| Some(tag) == self.kind.as_ref())
        {
            self.kind = None;
        }
        let all = locale.text(Message::AllKinds).to_string();
        let shown = self.kind.as_ref().map(|kind| tag_label(kind, locale));
        let shown = shown.unwrap_or_else(|| all.clone());
        self.view
            .zt_button(cx, ids!(kinds.trigger_button))
            .set_text(cx, &shown);
        let row = |id: usize, label: String, active: bool| {
            let mut item = MenuItem::new(LiveId(id as u64 + 1), Icon::None, label);
            item.active = active;
            MenuEntry::Row(item.trailing(Trailing::Check))
        };
        let mut entries = vec![row(0, all, self.kind.is_none())];
        for (index, (tag, count)) in self.kinds.iter().enumerate() {
            let label = format!("{} ({count})", tag_label(tag, locale));
            entries.push(row(index + 1, label, self.kind.as_ref() == Some(tag)));
        }
        self.view
            .zt_menu(cx, ids!(kinds.menu))
            .set_entries(cx, entries);
    }

    fn find(&mut self, cx: &mut Cx) {
        let locale = self.locale;
        let mut recent = vec![self.open.clone()];
        recent.extend(self.recent.iter().filter(|one| **one != self.open).cloned());
        let tag = self.kind.as_ref();
        let found = search(&self.symbols, &self.text, &self.chosen, tag, &recent);
        let instruments: Vec<Row> = found
            .into_iter()
            .map(|index| {
                let symbol = &self.symbols[index];
                let detail = symbol.display_name.as_ref().or(symbol.category.as_ref());
                let source = source_label(&symbol.source, symbol.source_name(), locale);
                let (icon, fallback_tint) = source_icon(&symbol.source, &source);
                let brand = symbol
                    .server
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&source);
                let logo_source = if symbol.is_vn_stock() {
                    VN_STOCK
                } else if symbol.is_us_stock() {
                    US_STOCK
                } else {
                    symbol
                        .server
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .unwrap_or(&symbol.source)
                };
                let (mark, tint) = if let Some((sym_mark, colour)) = symbol_mark(&symbol.name) {
                    (sym_mark.to_string(), rgb(colour))
                } else {
                    let (b_mark, colour) = broker_mark(&symbol.source, brand);
                    let tint = if b_mark.is_empty() {
                        fallback_tint
                    } else {
                        rgb(colour)
                    };
                    (b_mark, tint)
                };
                Row::Entry(Entry {
                    pick: Pick::Symbol(symbol.id.clone()),
                    icon,
                    logo_key: format!("{}|{}", logo_source, symbol.name),
                    mark,
                    tint: Some(tint),
                    name: if symbol.is_terminal() {
                        display_name(&symbol.name).to_string()
                    } else {
                        symbol.name.clone()
                    },
                    detail: detail.cloned().unwrap_or_default(),
                    badge: source.to_uppercase(),
                    kind: symbol.category.clone().unwrap_or_default(),
                    open: symbol.id == self.open,
                })
            })
            .collect();
        let (workspaces, first) = self.find_workspaces(&instruments);
        let found_name = match self.text.trim() {
            "" => Message::RecentAndMarkets,
            _ => Message::Instruments,
        };
        let mut groups = vec![
            (Message::WorkspacesGroup, workspaces),
            (found_name, instruments),
        ];
        if !first {
            groups.reverse();
        }
        let nothing = groups.iter().all(|(_, rows)| rows.is_empty());
        groups.retain(|(name, rows)| !rows.is_empty() || nothing && *name == found_name);
        let mut rows = Vec::new();
        for (index, (name, entries)) in groups.into_iter().enumerate() {
            let (name, count) = (locale.text(name), entries.len());
            if index == 0 {
                // The first group is named above the list and stays there.
                self.view.widget(cx, ids!(group)).set_text(cx, name);
                let count = count.to_string();
                self.view.widget(cx, ids!(count)).set_text(cx, &count);
            } else {
                rows.push(Row::Heading(name.to_string(), count));
            }
            rows.extend(entries);
        }
        let reason = match () {
            _ if self.failed && !self.loaded => Message::SymbolsFailed,
            _ if !self.loaded => Message::SymbolsLoading,
            _ => Message::SymbolsNone,
        };
        let empty = rows.is_empty();
        for (id, visible) in [
            (ids!(empty), empty),
            (ids!(found), !empty),
            (ids!(again), self.failed && !self.loaded),
            (ids!(filters), self.loaded),
            (ids!(clear), !self.text.is_empty()),
        ] {
            self.view.widget(cx, id).set_visible(cx, visible);
        }
        for (id, message) in [(ids!(reason), reason), (ids!(again), Message::Retry)] {
            self.view.widget(cx, id).set_text(cx, locale.text(message));
        }
        self.view.symbol_list(cx, ids!(found)).set_rows(cx, rows);
        self.view.redraw(cx);
    }

    /// The workspaces that match, and whether they come before the instruments: typing a symbol
    /// and pressing Enter must still open that symbol.
    fn find_workspaces(&self, instruments: &[Row]) -> (Vec<Row>, bool) {
        let text = self.text.trim();
        let all = self.workspaces.iter();
        let mut found: Vec<(u8, &FoundWorkspace)> = if text.is_empty() {
            let others = all
                .filter(|one| one.open && !one.active)
                .take(IDLE_WORKSPACES);
            others.map(|one| (0, one)).collect()
        } else {
            all.filter_map(|one| Some((name_rank(&one.name, &one.detail, text)?, one)))
                .collect()
        };
        found.sort_by_key(|(rank, _)| *rank);
        found.truncate(MOST_WORKSPACES);
        let exact = instruments.iter().any(|row| match row {
            Row::Entry(entry) => {
                entry.name.eq_ignore_ascii_case(text)
                    || matches!(&entry.pick, Pick::Symbol(id)
                    if zt_core::market::symbols::short_name(id).eq_ignore_ascii_case(text))
            }
            Row::Heading(..) => false,
        });
        let named = found.first().is_some_and(|(rank, _)| *rank < 3);
        let first = instruments.is_empty() || named && !exact;
        let rows = found.into_iter().map(|(_, one)| {
            let badge = match () {
                _ if one.active => self.locale.text(Message::WorkspaceActive),
                _ if one.open => self.locale.text(Message::WorkspaceOpen),
                _ => "",
            };
            Row::Entry(Entry {
                pick: Pick::Workspace(one.id),
                icon: Icon::Grid,
                logo_key: String::new(),
                mark: String::new(),
                tint: None,
                name: one.name.clone(),
                detail: one.detail.clone(),
                badge: badge.to_string(),
                kind: String::new(),
                open: one.active,
            })
        });
        (rows.collect(), first)
    }

    fn close(&mut self, cx: &mut Cx) {
        cx.set_key_focus(Area::Empty);
        self.view.modal(cx, ids!(modal)).close(cx);
    }

    fn enter(&mut self, cx: &mut Cx) {
        let action = match interval(&self.text) {
            Some(timeframe) => SearchAction::Interval(timeframe),
            None => match self.view.symbol_list(cx, ids!(found)).current_pick() {
                Some(Pick::Symbol(id)) => SearchAction::Picked(id),
                Some(Pick::Workspace(id)) => SearchAction::Workspace(id),
                None => {
                    let text = self.text.trim().to_string();
                    if !text.is_empty() {
                        cx.widget_action(self.widget_uid(), SearchAction::Typed(text));
                    }
                    return;
                }
            },
        };
        cx.widget_action(self.widget_uid(), action);
        self.close(cx);
    }

    fn handle_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        let input = self.view.zt_input(cx, ids!(field.input)).widget_uid();
        let list = self.view.symbol_list(cx, ids!(found));
        for action in actions.filter_widget_actions_cast::<TextInputAction>(input) {
            match action {
                TextInputAction::Changed(text) => {
                    self.text = text;
                    self.find(cx);
                }
                TextInputAction::Returned(..) => return self.enter(cx),
                TextInputAction::Escaped => return self.close(cx),
                _ => {}
            }
        }
        if self.view.zt_button(cx, ids!(close)).clicked(actions) {
            return self.close(cx);
        }
        if self.view.zt_button(cx, ids!(clear)).clicked(actions) {
            self.text.clear();
            self.view.widget(cx, ids!(field.input)).set_text(cx, "");
            self.view.zt_input(cx, ids!(field.input)).edit(cx);
            self.find(cx);
        }
        if let Some(pick) = list.picked(actions) {
            let action = match pick {
                Pick::Symbol(id) => SearchAction::Picked(id),
                Pick::Workspace(id) => SearchAction::Workspace(id),
            };
            cx.widget_action(self.widget_uid(), action);
            return self.close(cx);
        }
        if self.view.zt_button(cx, ids!(again)).clicked(actions) {
            cx.widget_action(self.widget_uid(), SearchAction::Retry);
        }
        if let Some(at) = self.view.zt_strip(cx, ids!(sources)).picked(actions) {
            let source = at.checked_sub(1).and_then(|at| self.sources.get(at));
            self.chosen = source.map_or(String::new(), |one| one.key.clone());
            self.fill_filters(cx);
            self.find(cx);
        }
        let menu = self.view.zt_menu(cx, ids!(kinds.menu));
        if let Some(LiveId(at)) = menu.selected(actions) {
            self.view.popover(cx, ids!(kinds)).close(cx);
            let kind = (at as usize).checked_sub(2);
            let kind = kind.and_then(|at| self.kinds.get(at));
            self.kind = kind.map(|(tag, _)| tag.clone());
            self.fill_filters(cx);
            self.find(cx);
        }
    }
}

impl Widget for SymbolSearch {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        if self.is_open(cx) && self.view.zt_input(cx, ids!(field.input)).focused(cx) {
            if let Event::KeyDown(key) = event {
                if matches!(key.key_code, KeyCode::ReturnKey | KeyCode::NumpadEnter) {
                    return self.enter(cx);
                }
                let offset = match key.key_code {
                    KeyCode::ArrowDown => 1,
                    KeyCode::ArrowUp => -1,
                    KeyCode::PageDown => 8,
                    KeyCode::PageUp => -8,
                    _ => 0,
                };
                if offset != 0 {
                    return self.view.symbol_list(cx, ids!(found)).step(cx, offset);
                }
            }
        }
        self.view.handle_event(cx, event, scope);
        if let Event::Actions(actions) = event {
            self.handle_actions(cx, actions);
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        self.view.draw_walk_all(cx, scope, walk);
        if self.wants_keyboard && self.is_open(cx) {
            self.wants_keyboard = false;
            // Typing goes on behind a key pressed over the chart.
            self.view.zt_input(cx, ids!(field.input)).focus_end(cx);
        }
        DrawStep::done()
    }
}

impl SymbolSearchRef {
    pub fn close(&self, cx: &mut Cx) {
        if let Some(mut search) = self.borrow_mut() {
            search.close(cx);
        }
    }

    /// Opens with what was typed so far, or empty.
    pub fn open(&self, cx: &mut Cx, typed: &str) {
        self.open_inner(cx, typed, true);
    }

    /// Opens visually for automated Zoni actions without popping up the user's virtual keyboard.
    pub fn open_without_keyboard(&self, cx: &mut Cx, typed: &str) {
        self.open_inner(cx, typed, false);
    }

    fn open_inner(&self, cx: &mut Cx, typed: &str, focus: bool) {
        if let Some(mut search) = self.borrow_mut() {
            if search.is_open(cx) {
                return;
            }
            search.text = typed.to_string();
            search.chosen.clear();
            search.kind = None;
            search.fill_filters(cx);
            let field = search.view.widget(cx, ids!(field.input));
            field.set_text(cx, typed);
            search.find(cx);
            search.view.zt_dialog(cx, ids!(content)).reset();
            search.view.modal(cx, ids!(modal)).open(cx);
            search.wants_keyboard = focus;
        }
    }

    /// Puts `typed` in the open search, as if typed there.
    pub fn type_text(&self, cx: &mut Cx, typed: &str) {
        if let Some(mut search) = self.borrow_mut() {
            if search.text == typed {
                return;
            }
            search.text = typed.to_string();
            let field = search.view.widget(cx, ids!(field.input));
            field.set_text(cx, typed);
            search.find(cx);
        }
    }

    pub fn is_open(&self, cx: &Cx) -> bool {
        self.borrow().is_some_and(|search| search.is_open(cx))
    }

    pub fn show(&self, cx: &mut Cx, state: SearchState) {
        let Some(mut search) = self.borrow_mut() else {
            return;
        };
        let symbols = state.symbols.unwrap_or_default();
        let other = search.symbols.len() != symbols.len() || search.symbols != symbols;
        let other = other || search.locale != state.locale;
        if other {
            search.symbols = symbols.to_vec();
        }
        search.loaded = state.symbols.is_some();
        search.failed = state.failed;
        search.open = state.open.to_string();
        search.recent = state.recent.to_vec();
        search.locale = state.locale;
        search.workspaces = state.workspaces;
        let text = |message| state.locale.text(message);
        search
            .view
            .zt_input(cx, ids!(field.input))
            .set_placeholder(cx, text(Message::SearchPlaceholder));
        search
            .view
            .zt_button(cx, ids!(close))
            .set_tooltip(cx, text(Message::CloseDialog));
        for (id, message) in [
            (ids!(title), Message::SearchSymbols),
            (ids!(key_move), Message::KeyMove),
            (ids!(key_open), Message::KeyOpen),
            (ids!(key_close), Message::CloseDialog),
        ] {
            search.view.widget(cx, id).set_text(cx, text(message));
        }
        search
            .view
            .zt_button(cx, ids!(clear))
            .set_tooltip(cx, text(Message::ClearSearch));
        if other {
            search.fill_filters(cx);
        }
        search.find(cx);
    }

    pub fn actions(&self, actions: &Actions) -> Vec<SearchAction> {
        actions
            .filter_widget_actions_cast::<SearchAction>(self.widget_uid())
            .collect()
    }
}
