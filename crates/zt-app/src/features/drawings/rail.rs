//! The drawing toolbar of the old app, over the charts: docked to one of their edges (the charts
//! keep room for it) or floating where its grip put it. Docked, it shows the groups of tools, each
//! behind one button or spread out; floating, the starred favourites and one list of the rest.
//! Both end with the measure, the magnet and a button that hides the bar until it is asked back.
use super::stickers::StickerGridWidgetRefExt;
use super::tools::{Hand, ToolsAction};
use crate::i18n::{Locale, Message};
use makepad_widgets::makepad_draw::event::TouchState;
use makepad_widgets::{
    popover::{PopoverPlacement, PopoverWidgetExt},
    *,
};
use zt_application::chart_settings::Side;
use zt_application::chart_settings::ToolbarLook;
use zt_core::drawings::Magnet;
use zt_core::drawings::Tool;
use zt_core::drawings::GROUPS;
use zt_core::drawings::MEASURE;
use zt_ui::{
    components::{
        Icon, MenuEntry, MenuItem, Painter, Side as Star, ZtButtonWidgetExt, ZtButtonWidgetRefExt,
        ZtMenuWidgetRefExt,
    },
    tokens::{alpha, Theme},
};

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.DrawingRailBase = #(DrawingRail::register_widget(vm))
        mod.widgets.DrawingRail = set_type_default() do mod.widgets.DrawingRailBase{
            width: Fill height: Fill
            // Behind the buttons over the whole bar: anywhere that is not a button moves it.
            grip := View{
                width: 28 height: 28
            }
            like := ZtIconButton{ width: 28 height: 28 icon_size: 15 icon_stroke: 1.7 radius: 4 tone: Tone.Muted }
            popup := ZtPopover{
                trigger: Manual
                offset: 4
                content := ZtPanel{
                    width: 268
                    padding: 4
                    surface: Surface.Card
                    edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                    radius: 6
                    menu := ZtMenu{ row_height: 28 row_gap: 1 padding_x: 7 gap: 8 icon_size: 17 radius: 4 tallest: 440 }
                }
            }
            // The pictures behind the icon button.
            stickers := ZtPopover{
                trigger: Manual
                offset: 4
                content := ZtPanel{
                    width: 306 height: 362
                    padding: 1
                    surface: Surface.Card
                    edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                    radius: 6
                    grid := StickerGrid{}
                }
            }
        }
    }
}
use dsl::script_mod as rail_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    rail_script_mod(vm);
}

/// The sizes of the old rail: its thickness, its buttons, the space between and around them.
const SIZE: f64 = 34.0;
const BUTTON: f64 = 26.0;
const GAP: f64 = 2.0;
const PAD: f64 = 4.0;
/// What a separator takes along the bar, and how long its line is across.
const LINE: f64 = 5.0;
const LINE_LONG: f64 = 18.0;
/// Where the floating bar starts: below the words of the first chart.
const FIRST: DVec2 = DVec2 { x: 8.0, y: 52.0 };
/// A grip dropped this close to an edge of the charts docks the bar there.
const SNAP: f64 = 64.0;
/// These groups are always behind one button; the others spread out when there is room.
const ALWAYS_GROUPED: [&str; 5] = ["channels", "fib", "patterns", "trade", "stickers"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ToolSpot {
    /// Directly visible button on the rail.
    Direct(Rect),
    /// Inside a grouped button (`GROUPS[group]`) on the rail.
    InGroup { group: usize, button: Rect },
    /// Behind the "All tools" button on a floating/squeezed rail.
    InAll { button: Rect },
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Press {
    Pointer,
    Tool(Tool),
    /// A group of `GROUPS`, by its place.
    Group(usize),
    /// Everything but the favourites, on the floating bar.
    All,
    Measure,
    Magnet,
    Undo,
    Redo,
    Hide,
    Show,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Item {
    Line,
    Button(Press),
}

impl Item {
    fn length(self) -> f64 {
        match self {
            Self::Line => LINE,
            Self::Button(_) => BUTTON,
        }
    }
}

/// A bar that is still longer than `room` (a short phone): first its lines go, then the
/// tools and groups at its end step behind the all-tools button, then measure, undo and redo.
fn squeeze(mut items: Vec<Item>, room: f64) -> Vec<Item> {
    if length(&items) <= room {
        return items;
    }
    items.retain(|one| *one != Item::Line);
    let is_tool = |one: &Item| {
        matches!(
            one,
            Item::Button(Press::Tool(_) | Press::Group(_) | Press::All)
        )
    };
    while length(&items) > room {
        let tools: Vec<usize> = (0..items.len()).filter(|at| is_tool(&items[*at])).collect();
        // Keep at least one tool before the all-tools button.
        if tools.len() <= 2 {
            break;
        }
        let last = tools[tools.len() - 1];
        let before = tools[tools.len() - 2];
        items.remove(last);
        items[before] = Item::Button(Press::All);
    }
    for gone in [Press::Measure, Press::Redo, Press::Undo] {
        if length(&items) <= room {
            break;
        }
        items.retain(|one| *one != Item::Button(gone));
    }
    items
}

fn length(items: &[Item]) -> f64 {
    let gaps = GAP * items.len().saturating_sub(1) as f64;
    PAD * 2.0 + gaps + items.iter().map(|one| one.length()).sum::<f64>()
}

#[derive(Script, ScriptHook, Widget)]
pub struct DrawingRail {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    #[live]
    paint: Painter,
    #[rust]
    look: Option<ToolbarLook>,
    #[rust]
    hand: Hand,
    #[rust]
    locale: Locale,
    #[rust]
    hidden: bool,
    /// Where the hidden bar's button was dragged to on a docked bar (from the charts' corner);
    /// `None` keeps it in the corner of its edge.
    #[rust]
    hidden_at: Option<DVec2>,
    #[rust]
    items: Vec<Item>,
    /// One for each button among the items, in their order, then unused ones.
    #[rust]
    buttons: Vec<WidgetRef>,
    #[rust]
    presses: Vec<Press>,
    /// Where each item was drawn.
    #[rust]
    places: Vec<Rect>,
    #[rust(FIRST)]
    offset: DVec2,
    /// Where the finger went down on the grip, and where the bar was then.
    #[rust]
    dragged: Option<(DVec2, DVec2)>,
    /// While the grip is dragged: the edge it would dock to, or `None` to float.
    #[rust]
    drop: Option<Option<Side>>,
    /// A drag just ended on a button: its click is not a press.
    #[rust]
    swallow: bool,
    #[rust]
    room: Rect,
    #[rust]
    bar: Rect,
    /// The group whose list is open.
    #[rust]
    open: Option<Press>,
    /// Which buttons are lit, in the order of `presses`: the mark in their corner is too.
    #[rust]
    lit: Vec<bool>,
}

fn group_icon(index: usize) -> Icon {
    if GROUPS[index].id == "stickers" {
        return Icon::Rocket;
    }
    let id = match GROUPS[index].id {
        "lines" => "trendline",
        "channels" => "channel",
        "fib" => "fibonacci",
        "patterns" => "xabcd",
        "trade" => "long-position",
        "shapes" => "rectangle",
        _ => "text",
    };
    Icon::of_tool(id)
}

fn hint(tool: &Tool) -> &'static str {
    match tool.id {
        "trendline" => "Alt+T",
        "horizontal" => "Alt+H",
        "fibonacci" => "Alt+F",
        "rectangle" => "Alt+R",
        "measure" => "Shift",
        _ => "",
    }
}

impl DrawingRail {
    fn vertical(&self) -> bool {
        self.look.is_some_and(|look| look.vertical())
    }

    /// What the bar holds; `folded` groups at the end are behind one button for lack of room.
    fn items(&self, folded: usize) -> Vec<Item> {
        let Some(look) = self.look else {
            return Vec::new();
        };
        if self.hidden {
            return vec![Item::Button(Press::Show)];
        }
        let mut items = Vec::new();
        if !look.docked {
            items.extend([Item::Button(Press::Pointer), Item::Line]);
            let favourites = self
                .hand
                .favourites
                .iter()
                .filter(|one| one.id != MEASURE.id);
            items.extend(favourites.map(|one| Item::Button(Press::Tool(*one))));
            items.extend([Item::Button(Press::All), Item::Line]);
        } else {
            items.push(Item::Button(Press::Pointer));
            if !look.grouped {
                items.push(Item::Line);
            }
            for (index, group) in GROUPS.iter().enumerate() {
                let folded = index >= GROUPS.len() - folded;
                if look.grouped || folded || ALWAYS_GROUPED.contains(&group.id) {
                    items.push(Item::Button(Press::Group(index)));
                    continue;
                }
                let tools = group.tools.iter().filter(|one| one.id != MEASURE.id);
                items.extend(tools.map(|one| Item::Button(Press::Tool(*one))));
                items.push(Item::Line);
            }
            if look.grouped {
                items.push(Item::Line);
            }
        }
        // Undo and redo on every screen. The groups before end with a line already.
        items.extend([
            Item::Button(Press::Undo),
            Item::Button(Press::Redo),
            Item::Line,
        ]);
        let ends = [Press::Measure, Press::Magnet, Press::Hide];
        items.extend(ends.map(Item::Button));
        items
    }

    /// The bar's place in the charts' room, with as many groups folded as it takes to fit.
    fn arrange(&mut self) {
        let room = self.room;
        let Some(look) = self.look else {
            (self.items, self.bar) = (Vec::new(), Rect::default());
            return;
        };
        let along = |vertical: bool| if vertical { room.size.y } else { room.size.x };
        let mut items = self.items(0);
        if look.docked && !self.hidden && !look.grouped {
            for folded in 1..=GROUPS.len() {
                if length(&items) <= along(look.vertical()) {
                    break;
                }
                items = self.items(folded);
            }
        }
        if !self.hidden {
            // Docked or floating, the bar never grows past the charts' room.
            items = squeeze(items, along(look.vertical()));
        }
        let long = length(&items);
        let vertical = look.vertical();
        let size = if vertical {
            dvec2(SIZE, long)
        } else {
            dvec2(long, SIZE)
        };
        self.bar = if self.hidden {
            let most = room.size - dvec2(SIZE, SIZE);
            let clamp = |at: DVec2| {
                dvec2(
                    at.x.clamp(0.0, most.x.max(0.0)),
                    at.y.clamp(0.0, most.y.max(0.0)),
                )
            };
            // Dragged, the button follows the pointer; else it waits where it was put, or in
            // the lower corner of its edge, clear of the charts' headers.
            let dragging = self.dragged.is_some() && self.drop.is_some();
            let corner = match (look.docked, look.edge) {
                (false, _) => room.pos + clamp(self.offset),
                (true, _) if dragging => room.pos + clamp(self.offset),
                (true, _) if self.hidden_at.is_some() => {
                    room.pos + clamp(self.hidden_at.unwrap_or_default())
                }
                (true, Side::Right) => {
                    room.pos + dvec2(room.size.x - SIZE - 4.0, room.size.y - SIZE - 4.0)
                }
                _ => room.pos + dvec2(4.0, room.size.y - SIZE - 4.0),
            };
            Rect {
                pos: corner,
                size: dvec2(SIZE, SIZE),
            }
        } else if look.docked {
            match look.edge {
                Side::Left => Rect {
                    pos: room.pos,
                    size: dvec2(SIZE, room.size.y),
                },
                Side::Right => Rect {
                    pos: room.pos + dvec2(room.size.x - SIZE, 0.0),
                    size: dvec2(SIZE, room.size.y),
                },
                Side::Top => Rect {
                    pos: room.pos,
                    size: dvec2(room.size.x, SIZE),
                },
                Side::Bottom => Rect {
                    pos: room.pos + dvec2(0.0, room.size.y - SIZE),
                    size: dvec2(room.size.x, SIZE),
                },
            }
        } else {
            let most = room.size - size;
            self.offset = dvec2(
                self.offset.x.min(most.x).max(0.0),
                self.offset.y.min(most.y).max(0.0),
            );
            Rect {
                pos: room.pos + self.offset,
                size,
            }
        };
        // The buttons stand in the middle of a docked bar, from its start on a floating one.
        let bar = self.bar;
        let free = if vertical { bar.size.y } else { bar.size.x } - long;
        let mut at = PAD
            + if look.docked && !self.hidden {
                free.max(0.0) * 0.5
            } else {
                0.0
            };
        if self.hidden {
            at = (SIZE - BUTTON) * 0.5;
        }
        let across = (SIZE - BUTTON) * 0.5;
        self.places = items
            .iter()
            .map(|item| {
                let long = item.length();
                let place = if vertical {
                    Rect {
                        pos: bar.pos + dvec2(across, at),
                        size: dvec2(BUTTON, long),
                    }
                } else {
                    Rect {
                        pos: bar.pos + dvec2(at, across),
                        size: dvec2(long, BUTTON),
                    }
                };
                at += long + GAP;
                place
            })
            .collect();
        self.items = items;
    }

    /// The edge a grip at `at` docks to, or `None` in the middle of the charts.
    fn edge_at(&self, at: DVec2) -> Option<Side> {
        let room = self.room;
        let far = room.pos + room.size;
        [
            (Side::Left, at.x - room.pos.x),
            (Side::Right, far.x - at.x),
            (Side::Top, at.y - room.pos.y),
            (Side::Bottom, far.y - at.y),
        ]
        .into_iter()
        .filter(|(_, gap)| *gap < SNAP)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(edge, _)| edge)
    }

    /// The edge nearest to `at`, wherever it is.
    fn nearest_edge(&self, at: DVec2) -> Side {
        let room = self.room;
        let far = room.pos + room.size;
        [
            (Side::Left, at.x - room.pos.x),
            (Side::Right, far.x - at.x),
            (Side::Top, at.y - room.pos.y),
            (Side::Bottom, far.y - at.y),
        ]
        .into_iter()
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(Side::Left, |(edge, _)| edge)
    }

    /// The hidden button laid against `edge`, where it was along it.
    fn against(&self, edge: Side, at: DVec2) -> DVec2 {
        let most = self.room.size - dvec2(SIZE + 4.0, SIZE + 4.0);
        match edge {
            Side::Left => dvec2(4.0, at.y),
            Side::Right => dvec2(most.x, at.y),
            Side::Top => dvec2(at.x, 4.0),
            Side::Bottom => dvec2(at.x, most.y),
        }
    }

    /// Where a drop would put the bar, drawn under the pointer while dragging.
    fn drop_preview(&self, look: ToolbarLook) -> Option<Rect> {
        let room = self.room;
        match self.drop? {
            Some(edge) => Some(match edge {
                Side::Left => Rect {
                    pos: room.pos,
                    size: dvec2(SIZE, room.size.y),
                },
                Side::Right => Rect {
                    pos: room.pos + dvec2(room.size.x - SIZE, 0.0),
                    size: dvec2(SIZE, room.size.y),
                },
                Side::Top => Rect {
                    pos: room.pos,
                    size: dvec2(room.size.x, SIZE),
                },
                Side::Bottom => Rect {
                    pos: room.pos + dvec2(0.0, room.size.y - SIZE),
                    size: dvec2(room.size.x, SIZE),
                },
            }),
            // Pulled off its edge: the floating bar's place, at the length it will have.
            None if look.docked => {
                let long = 8.0 * (BUTTON + GAP) + PAD * 2.0;
                let size = if look.upright {
                    dvec2(SIZE, long)
                } else {
                    dvec2(long, SIZE)
                };
                Some(Rect {
                    pos: room.pos + self.offset,
                    size,
                })
            }
            None => None,
        }
    }

    /// Room the charts keep: left, top, right and bottom.
    fn inset(&self) -> [f64; 4] {
        match self.look {
            Some(look) if look.docked && !self.hidden => match look.edge {
                Side::Left => [SIZE, 0.0, 0.0, 0.0],
                Side::Top => [0.0, SIZE, 0.0, 0.0],
                Side::Right => [0.0, 0.0, SIZE, 0.0],
                Side::Bottom => [0.0, 0.0, 0.0, SIZE],
            },
            _ => [0.0; 4],
        }
    }

    fn make_buttons(&mut self, cx: &mut Cx, count: usize) {
        let like = self.view.zt_button(cx, ids!(like));
        let Some(like) = like.borrow().map(|button| button.like()) else {
            return;
        };
        for place in self.buttons.len()..count {
            let value: ScriptValue = like.as_object().into();
            let button = cx.with_vm(|vm| WidgetRef::script_from_value(vm, value));
            let id = LiveId::from_str("rail").bytes_append(&[place as u8]);
            cx.widget_tree_insert_child_deep(self.widget_uid(), id, button.clone());
            self.buttons.push(button);
        }
    }

    /// Gives each button its icon, state and hint.
    fn dress(&mut self, cx: &mut Cx) {
        let presses: Vec<Press> = self
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Button(press) => Some(*press),
                _ => None,
            })
            .collect();
        self.make_buttons(cx, presses.len());
        let mut lit = Vec::with_capacity(presses.len());
        let (hand, locale) = (&self.hand, self.locale);
        for (button, press) in self.buttons.iter().zip(&presses) {
            let (icon, active, tip) = match press {
                Press::Pointer => (
                    Icon::Crosshair,
                    hand.tool.is_none(),
                    locale.text(Message::PointerTool).to_string(),
                ),
                Press::Tool(tool) => (
                    Icon::of_tool(tool.id),
                    hand.tool == Some(*tool),
                    locale.drawing_tool(tool.id).to_string(),
                ),
                Press::Group(index) => {
                    let group = &GROUPS[*index];
                    let chosen = hand.tool.filter(|one| group.tools.contains(one));
                    let icon = chosen.map_or(group_icon(*index), |one| Icon::of_tool(one.id));
                    let open = self.open == Some(*press);
                    (
                        icon,
                        chosen.is_some() || open,
                        locale.drawing_group(group.id).to_string(),
                    )
                }
                Press::All => {
                    let chosen = hand.tool.filter(|one| !hand.favourites.contains(one));
                    let open = self.open == Some(*press);
                    let chosen = chosen.filter(|one| one.id != MEASURE.id);
                    (
                        Icon::Grid,
                        chosen.is_some() || open,
                        locale.text(Message::AllDrawingTools).to_string(),
                    )
                }
                Press::Measure => (
                    Icon::of_tool(MEASURE.id),
                    hand.tool == Some(MEASURE),
                    locale.text(Message::MeasureTool).to_string(),
                ),
                Press::Magnet => {
                    let state = match hand.magnet {
                        Magnet::Off => Message::MagnetOff,
                        Magnet::Weak => Message::MagnetWeak,
                        Magnet::Strong => Message::MagnetStrong,
                    };
                    (
                        Icon::Magnet,
                        hand.magnet != Magnet::Off,
                        locale.text(state).to_string(),
                    )
                }
                Press::Undo => (
                    Icon::Undo,
                    false,
                    locale.text(Message::UndoDrawing).to_string(),
                ),
                Press::Redo => (
                    Icon::Redo,
                    false,
                    locale.text(Message::RedoDrawing).to_string(),
                ),
                Press::Hide => (
                    Icon::EyeOff,
                    false,
                    locale.text(Message::HideToolbar).to_string(),
                ),
                Press::Show => (
                    Icon::PenTool,
                    false,
                    locale.text(Message::ShowToolbar).to_string(),
                ),
            };
            let enabled = match press {
                Press::Undo => hand.can_undo,
                Press::Redo => hand.can_redo,
                _ => true,
            };
            let button = button.as_zt_button();
            button.update(cx, |button| {
                button.icon = icon;
                button.enabled = enabled;
            });
            button.set_active(cx, active);
            button.set_tooltip(cx, &tip);
            lit.push(active);
        }
        self.presses = presses;
        self.lit = lit;
    }

    fn entries(&self, press: Press) -> Vec<MenuEntry> {
        let (hand, locale) = (&self.hand, self.locale);
        let row = |tool: &Tool| {
            let id = LiveId::from_str(tool.id);
            let mut item = MenuItem::new(id, Icon::of_tool(tool.id), locale.drawing_tool(tool.id));
            item.active = hand.tool == Some(*tool);
            item.side = Star::Star(hand.favourites.contains(tool));
            item.hint = hint(tool).into();
            MenuEntry::Row(item)
        };
        let mut entries = Vec::new();
        match press {
            Press::Group(index) => entries.extend(GROUPS[index].tools.iter().map(row)),
            _ => {
                if !hand.favourites.is_empty() {
                    entries.push(MenuEntry::Heading(locale.text(Message::Favourites).into()));
                    entries.extend(hand.favourites.iter().map(row));
                }
                for group in GROUPS {
                    let rest: Vec<&Tool> = group
                        .tools
                        .iter()
                        .filter(|one| !hand.favourites.contains(one))
                        .collect();
                    if rest.is_empty() {
                        continue;
                    }
                    entries.push(MenuEntry::Heading(
                        locale.drawing_group(group.id).to_string(),
                    ));
                    entries.extend(rest.into_iter().map(row));
                }
            }
        }
        entries
    }

    /// The list opens beside the bar, away from the edge it is docked to.
    fn open_list(&mut self, cx: &mut Cx, press: Press, at: Rect) {
        let popup = self.view.popover(cx, ids!(popup));
        if self.open == Some(press) {
            self.open = None;
            popup.close(cx);
            return;
        }
        self.view.popover(cx, ids!(stickers)).close(cx);
        let placement = self.placement();
        if let Some(mut inner) = popup.borrow_mut() {
            inner.placement = placement;
        }
        let entries = self.entries(press);
        popup
            .content()
            .zt_menu(cx, ids!(menu))
            .set_entries(cx, entries);
        self.open = Some(press);
        popup.open_at(cx, at);
    }

    /// A list opens beside the bar, away from the edge it is docked to.
    fn placement(&self) -> PopoverPlacement {
        match (self.look, self.vertical()) {
            (Some(look), true) if look.docked && look.edge == Side::Right => {
                PopoverPlacement::LeftStart
            }
            (_, true) => PopoverPlacement::RightStart,
            (Some(look), false) if look.docked && look.edge == Side::Bottom => {
                PopoverPlacement::TopStart
            }
            _ => PopoverPlacement::BottomStart,
        }
    }

    fn press(&mut self, cx: &mut Cx, press: Press, at: Rect) {
        if Self::is_stickers(press) {
            return self.open_stickers(cx, press, at);
        }
        let action = match press {
            Press::Group(_) | Press::All => return self.open_list(cx, press, at),
            Press::Pointer => ToolsAction::Pointer,
            Press::Tool(tool) => ToolsAction::Pick(tool),
            Press::Measure => ToolsAction::Pick(MEASURE),
            Press::Magnet => ToolsAction::Magnet,
            Press::Undo => ToolsAction::Undo,
            Press::Redo => ToolsAction::Redo,
            Press::Hide | Press::Show => {
                self.hidden = press == Press::Hide;
                if self.hidden {
                    self.hidden_at = None;
                }
                self.close_list(cx);
                cx.widget_action(self.widget_uid(), RailAction::Room);
                self.view.redraw(cx);
                return;
            }
        };
        self.close_list(cx);
        cx.widget_action(self.widget_uid(), action);
    }

    fn close_list(&mut self, cx: &mut Cx) {
        if self.open.take().is_some() {
            self.view.popover(cx, ids!(popup)).close(cx);
            self.view.popover(cx, ids!(stickers)).close(cx);
        }
    }

    /// Whether `press` is the icon button: it opens the pictures rather than a list.
    fn is_stickers(press: Press) -> bool {
        match press {
            Press::Group(index) => GROUPS[index].id == "stickers",
            Press::Tool(tool) => tool.id == "sticker",
            _ => false,
        }
    }

    fn open_stickers(&mut self, cx: &mut Cx, press: Press, at: Rect) {
        let was = self.open;
        self.close_list(cx);
        if was == Some(press) {
            return;
        }
        let popup = self.view.popover(cx, ids!(stickers));
        let placement = self.placement();
        if let Some(mut inner) = popup.borrow_mut() {
            inner.placement = placement;
        }
        let grid = popup.content().sticker_grid(cx, ids!(grid));
        grid.show(cx, self.locale, &self.hand.sticker);
        self.open = Some(press);
        popup.open_at(cx, at);
        self.dress(cx);
    }
}

/// What the bar tells the page besides the tools: the room the charts keep.
#[derive(Clone, Debug, Default)]
pub enum RailAction {
    /// Hidden or shown again: ask for `inset` anew.
    Room,
    /// The grip was dropped on an edge (`Some`) or in the middle of the charts (`None`).
    Dock(Option<Side>),
    #[default]
    None,
}

impl DrawingRail {
    fn begin_drag(&mut self, at: DVec2) {
        let docked = self.look.is_some_and(|look| look.docked);
        let from = if docked {
            self.bar.pos - self.room.pos
        } else {
            self.offset
        };
        self.dragged = Some((at, from));
    }

    fn drag_to(&mut self, cx: &mut Cx, at: DVec2) {
        let Some((start, from)) = self.dragged else {
            return;
        };
        let moved = at - start;
        if moved.length() < 6.0 && self.drop.is_none() {
            return;
        }
        let most = self.room.size - dvec2(SIZE, SIZE);
        let to = from + moved;
        self.offset = dvec2(
            to.x.clamp(0.0, most.x.max(0.0)),
            to.y.clamp(0.0, most.y.max(0.0)),
        );
        // The hidden button of a docked bar goes to the nearest edge, where the bar comes back;
        // a floating one stays where it is let go and the bar opens there.
        let docked = self.look.is_some_and(|look| look.docked);
        self.drop = Some(match (self.hidden, docked) {
            (true, true) => Some(self.nearest_edge(at)),
            (true, false) => None,
            (false, _) => self.edge_at(at),
        });
        self.view.redraw(cx);
    }

    fn end_drag(&mut self, cx: &mut Cx) {
        self.dragged = None;
        if self.hidden {
            if let (Some(drop), Some(look)) = (self.drop.take(), self.look) {
                if let (Some(edge), true) = (drop, look.docked) {
                    self.hidden_at = Some(self.against(edge, self.offset));
                    if edge != look.edge {
                        cx.widget_action(self.widget_uid(), RailAction::Dock(Some(edge)));
                    }
                }
                self.view.redraw(cx);
            }
            return;
        }
        if let (Some(drop), Some(look)) = (self.drop.take(), self.look) {
            let change = match drop {
                Some(edge) if !look.docked || edge != look.edge => {
                    Some(RailAction::Dock(Some(edge)))
                }
                None if look.docked => Some(RailAction::Dock(None)),
                _ => None,
            };
            if let Some(change) = change {
                cx.widget_action(self.widget_uid(), change);
            }
            self.view.redraw(cx);
        }
    }
}

impl Widget for DrawingRail {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        if self.look.is_none() {
            return;
        }
        self.view
            .widget(cx, ids!(popup))
            .handle_event(cx, event, scope);
        self.view
            .widget(cx, ids!(stickers))
            .handle_event(cx, event, scope);
        for button in self.buttons.iter().take(self.presses.len()) {
            button.handle_event(cx, event, scope);
        }
        if !self.hidden {
            let grip = self.view.view(cx, ids!(grip)).area();
            match event.hits(cx, grip) {
                Hit::FingerHoverIn(_) | Hit::FingerHoverOver(_) => cx.set_cursor(MouseCursor::Move),
                Hit::FingerDown(press) if press.is_primary_hit() && !press.device.is_mouse() => {
                    self.begin_drag(press.abs);
                    cx.claim_finger_drag(press.digit_id);
                }
                Hit::FingerMove(press) if !press.device.is_mouse() => self.drag_to(cx, press.abs),
                Hit::FingerUp(press) if !press.device.is_mouse() => self.end_drag(cx),
                _ => {}
            }
        }
        // Hidden, its one button can be moved too (a mouse or a finger); a tap still shows the bar.
        if self.hidden {
            let (down, moved, up) = match event {
                Event::MouseDown(e) if e.button.is_primary() => (Some(e.abs), None, false),
                Event::MouseMove(e) => (None, Some(e.abs), false),
                Event::MouseUp(_) => (None, None, true),
                Event::TouchUpdate(t) => match t.touches.first() {
                    Some(one) if one.state == TouchState::Start => (Some(one.abs), None, false),
                    Some(one) if one.state == TouchState::Move => (None, Some(one.abs), false),
                    Some(one) if matches!(one.state, TouchState::Stop | TouchState::Cancel) => {
                        (None, None, true)
                    }
                    _ => (None, None, false),
                },
                _ => (None, None, false),
            };
            if let Some(at) = down.filter(|at| self.bar.contains(*at)) {
                self.swallow = false;
                self.begin_drag(at);
            }
            if let Some(at) = moved.filter(|_| self.dragged.is_some()) {
                self.drag_to(cx, at);
            }
            if up && self.dragged.is_some() {
                if self.drop.is_some() {
                    self.swallow = true;
                }
                self.end_drag(cx);
            }
        }
        if !self.hidden {
            // The mouse may take the bar anywhere, also on a button; a click stays a click.
            match event {
                Event::MouseDown(down)
                    if down.button.is_primary() && self.bar.contains(down.abs) =>
                {
                    self.swallow = false;
                    self.begin_drag(down.abs);
                }
                Event::MouseMove(moved) if self.dragged.is_some() => self.drag_to(cx, moved.abs),
                Event::MouseUp(_) if self.dragged.is_some() => {
                    if self.drop.is_some() {
                        self.swallow = true;
                    }
                    self.end_drag(cx);
                }
                _ => {}
            }
        }
        let Event::Actions(actions) = event else {
            return;
        };
        let popup = self.view.popover(cx, ids!(popup));
        let stickers = self.view.popover(cx, ids!(stickers));
        let gone = popup.closed(actions) || popup.dismissed(actions);
        let gone = gone || stickers.closed(actions) || stickers.dismissed(actions);
        if gone && self.open.take().is_some() {
            self.dress(cx);
        }
        if let Some(emoji) = stickers
            .content()
            .sticker_grid(cx, ids!(grid))
            .picked(actions)
        {
            self.close_list(cx);
            cx.widget_action(self.widget_uid(), ToolsAction::Sticker(emoji));
        }
        let menu = popup.content().zt_menu(cx, ids!(menu));
        let tool_of = |id: LiveId| Tool::all().find(|one| LiveId::from_str(one.id) == id);
        if let Some(tool) = menu.selected(actions).and_then(tool_of) {
            self.close_list(cx);
            cx.widget_action(self.widget_uid(), ToolsAction::Pick(tool));
        }
        if let Some(tool) = menu.side(actions).and_then(tool_of) {
            cx.widget_action(self.widget_uid(), ToolsAction::Favour(tool));
        }
        let pressed: Vec<(Press, Rect)> = self
            .buttons
            .iter()
            .zip(&self.presses)
            .filter(|(button, _)| button.as_zt_button().clicked(actions))
            .map(|(button, press)| (*press, button.area().rect(cx)))
            .collect();
        if std::mem::take(&mut self.swallow) {
            return;
        }
        for (press, at) in pressed {
            self.press(cx, press, at);
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        if self.look.is_none() {
            return DrawStep::done();
        }
        cx.begin_turtle(walk, Layout::flow_overlay());
        self.room = cx.turtle().rect();
        self.arrange();
        self.dress(cx);
        let palette = Theme::current(cx).palette();
        let (bar, look) = (
            self.bar,
            self.look.unwrap_or(ToolbarLook {
                shown: None,
                docked: true,
                edge: Side::Bottom,
                grouped: true,
                upright: false,
            }),
        );
        if self.hidden || !look.docked {
            let fill = palette.surface;
            self.paint.outlined(cx, bar, fill, 6.0, palette.border);
        } else {
            self.paint.face(cx, bar, palette.surface, 0.0);
            // One device pixel, on a whole pixel: half of one fades away on a light ground.
            let thin = 1.0 / cx.current_dpi_factor().max(1.0);
            let line = match look.edge {
                Side::Left => Rect {
                    pos: bar.pos + dvec2(bar.size.x - thin, 0.0),
                    size: dvec2(thin, bar.size.y),
                },
                Side::Right => Rect {
                    pos: bar.pos,
                    size: dvec2(thin, bar.size.y),
                },
                Side::Top => Rect {
                    pos: bar.pos + dvec2(0.0, bar.size.y - thin),
                    size: dvec2(bar.size.x, thin),
                },
                Side::Bottom => Rect {
                    pos: bar.pos,
                    size: dvec2(bar.size.x, thin),
                },
            };
            self.paint.face(cx, line, palette.border, 0.0);
        }
        let vertical = look.vertical() && !self.hidden;
        if let Some(ghost) = self.drop_preview(look) {
            self.paint.layer(cx);
            match self.drop {
                // Docking: the strip it will take, in the accent.
                Some(Some(_)) => {
                    let fill = alpha(palette.accent, 0.16);
                    self.paint.outlined(cx, ghost, fill, 6.0, palette.accent);
                }
                // Floating: a faint copy of the bar where it will be.
                _ => {
                    let fill = alpha(palette.surface, 0.55);
                    let edge = alpha(palette.border, 0.9);
                    self.paint.outlined(cx, ghost, fill, 6.0, edge);
                }
            }
        }
        if !self.hidden {
            let grip = self.view.widget(cx, ids!(grip));
            let whole = Walk {
                abs_pos: Some(bar.pos),
                width: Size::Fixed(bar.size.x),
                height: Size::Fixed(bar.size.y),
                ..Walk::default()
            };
            grip.draw_walk_all(cx, scope, whole);
        }
        let mut buttons = self.buttons.iter();
        let mut groups = Vec::new();
        let mut shown = 0;
        for (item, place) in self.items.clone().iter().zip(self.places.clone()) {
            match item {
                Item::Line => {
                    let middle = place.pos + place.size * 0.5;
                    let line = if vertical {
                        Rect {
                            pos: middle - dvec2(LINE_LONG * 0.5, 0.25),
                            size: dvec2(LINE_LONG, 0.5),
                        }
                    } else {
                        Rect {
                            pos: middle - dvec2(0.25, LINE_LONG * 0.5),
                            size: dvec2(0.5, LINE_LONG),
                        }
                    };
                    self.paint.face(cx, line, palette.border, 0.0);
                }
                Item::Button(press) => {
                    let lit = self.lit.get(shown).copied().unwrap_or(false);
                    shown += 1;
                    if let Some(button) = buttons.next() {
                        let at = Walk {
                            abs_pos: Some(place.pos),
                            width: Size::Fixed(BUTTON),
                            height: Size::Fixed(BUTTON),
                            ..Walk::default()
                        };
                        button.draw_walk_all(cx, scope, at);
                    }
                    if matches!(press, Press::Group(_) | Press::All) {
                        groups.push((place, lit));
                    }
                }
            }
        }
        // A small mark in the corner of a button that opens a list.
        self.paint.layer(cx);
        for (place, lit) in groups {
            // An arrow toward the corner, as the old toolbar has.
            let corner = place.pos + place.size - dvec2(7.5, 7.5);
            let mark = Rect {
                pos: corner,
                size: dvec2(7.0, 7.0),
            };
            let ink = if lit {
                palette.accent
            } else {
                alpha(palette.muted, 0.8)
            };
            self.paint.icon(cx, Icon::ArrowDownRight, mark, 2.2, ink);
        }
        self.view.widget(cx, ids!(popup)).draw_all(cx, scope);
        self.view.widget(cx, ids!(stickers)).draw_all(cx, scope);
        cx.end_turtle();
        DrawStep::done()
    }
}

impl DrawingRailRef {
    /// `None` hides the bar for good: there is no chart to draw on.
    pub fn show(&self, cx: &mut Cx, look: Option<ToolbarLook>, hand: &Hand, locale: Locale) {
        let Some(mut rail) = self.borrow_mut() else {
            return;
        };
        let docked_again = rail.look.map(|one| one.docked) != look.map(|one| one.docked);
        if docked_again {
            rail.close_list(cx);
        }
        rail.look = look;
        rail.hand = hand.clone();
        rail.locale = locale;
        rail.view.redraw(cx);
    }

    pub fn close(&self, cx: &mut Cx) {
        if let Some(mut rail) = self.borrow_mut() {
            rail.close_list(cx);
        }
    }

    /// The room the charts keep for it now.
    pub fn inset(&self) -> [f64; 4] {
        self.borrow().map_or([0.0; 4], |rail| rail.inset())
    }

    pub fn actions(&self, actions: &Actions) -> Vec<ToolsAction> {
        let found = actions.filter_widget_actions_cast::<ToolsAction>(self.widget_uid());
        found
            .into_iter()
            .filter(|one| !matches!(one, ToolsAction::None))
            .collect()
    }

    /// Where a dropped grip asked the bar to go: an edge, or floating (`Some(None)`).
    pub fn docked(&self, actions: &Actions) -> Option<Option<Side>> {
        let found = actions.filter_widget_actions_cast::<RailAction>(self.widget_uid());
        found.into_iter().find_map(|one| match one {
            RailAction::Dock(edge) => Some(edge),
            _ => None,
        })
    }

    pub fn moved_room(&self, actions: &Actions) -> bool {
        let found = actions.filter_widget_actions_cast::<RailAction>(self.widget_uid());
        found.into_iter().any(|one| matches!(one, RailAction::Room))
    }

    /// Returns where `tool` lives on the current rail (works docked left/right/top/bottom,
    /// floating, or squeezed behind groups / All tools).
    pub fn tool_spot(&self, tool: Tool) -> Option<ToolSpot> {
        let rail = self.borrow()?;
        if rail.look.is_none() || rail.hidden {
            return None;
        }
        // 1. Direct button on the rail.
        for (item, place) in rail.items.iter().zip(&rail.places) {
            if let Item::Button(Press::Tool(t)) = item {
                if *t == tool {
                    return Some(ToolSpot::Direct(*place));
                }
            }
        }
        // 2. Inside a group button.
        let group_idx = GROUPS.iter().position(|g| g.tools.contains(&tool));
        if let Some(g) = group_idx {
            for (item, place) in rail.items.iter().zip(&rail.places) {
                if *item == Item::Button(Press::Group(g)) {
                    return Some(ToolSpot::InGroup {
                        group: g,
                        button: *place,
                    });
                }
            }
        }
        // 3. Behind the "All tools" button.
        for (item, place) in rail.items.iter().zip(&rail.places) {
            if *item == Item::Button(Press::All) {
                return Some(ToolSpot::InAll { button: *place });
            }
        }
        None
    }

    /// Returns the Pointer button's rect on the rail, when shown.
    pub fn pointer_spot(&self) -> Option<Rect> {
        let rail = self.borrow()?;
        if rail.look.is_none() || rail.hidden {
            return None;
        }
        rail.items
            .iter()
            .zip(&rail.places)
            .find_map(|(item, place)| (*item == Item::Button(Press::Pointer)).then_some(*place))
    }

    /// Opens the group flyout at `button` so Zoni can click the tool inside it.
    pub fn open_group(&self, cx: &mut Cx, group: usize, at: Rect) {
        if let Some(mut rail) = self.borrow_mut() {
            let target = Press::Group(group);
            if rail.open != Some(target) {
                rail.open_list(cx, target, at);
            }
        }
    }

    /// Opens the "All tools" flyout at `button`.
    pub fn open_all(&self, cx: &mut Cx, at: Rect) {
        if let Some(mut rail) = self.borrow_mut() {
            if rail.open != Some(Press::All) {
                rail.open_list(cx, Press::All, at);
            }
        }
    }

    /// Rect of `tool`'s row inside the currently open rail popup menu.
    pub fn popup_item_spot(&self, cx: &Cx, tool: Tool) -> Option<Rect> {
        let rail = self.borrow()?;
        rail.open?;
        let menu = rail
            .view
            .popover(cx, ids!(popup))
            .content()
            .zt_menu(cx, ids!(menu));
        menu.place_of(cx, LiveId::from_str(tool.id))
    }

    /// Emits `ToolsAction::Pick(tool)` through the exact same action path a user click takes.
    pub fn pick_tool(&self, cx: &mut Cx, tool: Tool) {
        if let Some(mut rail) = self.borrow_mut() {
            rail.close_list(cx);
            cx.widget_action(rail.widget_uid(), ToolsAction::Pick(tool));
        }
    }

    /// Emits `ToolsAction::Pointer` through the exact same action path a user click takes.
    pub fn pick_pointer(&self, cx: &mut Cx) {
        if let Some(mut rail) = self.borrow_mut() {
            rail.close_list(cx);
            cx.widget_action(rail.widget_uid(), ToolsAction::Pointer);
        }
    }

    /// Whether the rail is currently collapsed behind its show button.
    pub fn is_hidden(&self) -> bool {
        self.borrow().is_some_and(|rail| rail.hidden)
    }

    /// Expands or collapses the rail (used to temporarily reveal a hidden rail while Zoni draws).
    pub fn set_hidden(&self, cx: &mut Cx, hidden: bool) {
        if let Some(mut rail) = self.borrow_mut() {
            if rail.hidden != hidden {
                rail.hidden = hidden;
                rail.close_list(cx);
                cx.widget_action(rail.widget_uid(), RailAction::Room);
                rail.view.redraw(cx);
            }
        }
    }
}
