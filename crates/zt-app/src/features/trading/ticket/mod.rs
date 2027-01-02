//! The right panel, like the old terminal: a row of five tabs, and under Orders the ticket —
//! the symbol and 1-click, Sell / Bid and Buy / Ask, the kind, volume, stop loss and take
//! profit, sizing from risk money, partial take profits, what SL and TP come to, the send
//! button, and grids of orders. The other tabs show a table filled by the app.
use super::quote::SideQuoteWidgetExt;
use super::slider::{LotSliderWidgetExt, LotSliderWidgetRefExt};
use super::table::{self, TradeTableWidgetRefExt};
use super::{Note, TradingController};
use crate::i18n::{Locale, Message};
use makepad_widgets::{popover::PopoverWidgetExt, *};
use zt_core::market::symbols::short_name;
use zt_core::trading::order_planning::{
    build_grid, lots_for_risk, profit_at, snap_lots, stop_for_risk, Grid, GridPlan, PlanError, Spec,
};
use zt_core::trading::{too_far, Kind, Refusal, Ticket};
use zt_ui::{
    components::{
        Icon, MenuEntry, MenuItem, Tone, Trailing, ZtButtonWidgetExt, ZtButtonWidgetRefExt,
        ZtInputWidgetExt, ZtInputWidgetRefExt, ZtLabelWidgetExt, ZtLabelWidgetRefExt,
        ZtMenuWidgetExt,
    },
    tokens::Theme,
};

mod events;
mod show;

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        let Entry = ZtField{ height: 32 radius: 5 surface: Surface.Field spacing: 0 icon.visible: false }
        let Caption = View{
            width: Fill height: Fit flow: Right
            align: Align{x: 0.0 y: 0.5}
            name := ZtLabel{ width: Fill size: 11 tone: Tone.Muted }
            unit := ZtLabel{ width: Fit size: 10 tone: Tone.Muted }
        }
        let Heading = ZtLabel{ width: Fill size: 11 weight: Weight.Medium }
        let Small = ZtButton{ height: 24 radius: 4 padding_x: 7 size: 10 icon_size: 12 icon_stroke: 1.7 variant: ButtonVariant.Outline tone: Tone.Muted }
        let Kind = ZtButton{ width: Fill height: 26 radius: 4 size: 11 tone: Tone.Muted }
        let Tab = ZtButton{ width: Fill height: 26 radius: 4 size: 11 gap: 5 padding_x: 8 icon_size: 14 icon_stroke: 1.7 tone: Tone.Muted slid: true }
        let ClusterCard = ZtPanel{
            visible: false
            width: Fill height: Fit
            flow: Down spacing: 5
            padding: Inset{top: 7 bottom: 7 left: 8 right: 8}
            surface: Surface.Field
            edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
            radius: 5
            View{
                width: Fill height: Fit flow: Right
                align: Align{x: 0.0 y: 0.5}
                c_title := ZtLabel{ width: Fill size: 11 weight: Weight.Medium }
                c_pnl := ZtLabel{ width: Fit size: 11 weight: Weight.Semibold }
            }
            View{
                width: Fill height: Fit flow: Right
                align: Align{x: 0.0 y: 0.5}
                c_be_lbl := ZtLabel{ width: Fill size: 10 tone: Tone.Muted }
                c_be_val := ZtLabel{ width: Fit size: 10 weight: Weight.Medium }
            }
            // Break-even: each position at its own entry, or all of them at the basket's.
            View{
                width: Fill height: Fit flow: Right spacing: 4
                c_be_each := Small{ width: Fill }
                c_be := Small{ width: Fill }
            }
            // SL or TP at one typed price for every position of the side.
            View{
                width: Fill height: Fit flow: Right spacing: 4
                align: Align{x: 0.0 y: 0.5}
                c_price := ZtField{ width: Fill height: 24 radius: 4 surface: Surface.Field spacing: 0 padding: Inset{left: 6 right: 6} icon.visible: false }
                c_sl := Small{ width: Fit tone: Tone.Error }
                c_tp := Small{ width: Fit tone: Tone.Positive }
            }
            c_slider := LotSlider{}
            View{
                width: Fill height: Fit flow: Right spacing: 4
                c_half := Small{ width: Fill }
                c_close := Small{ width: Fill tone: Tone.Error }
            }
        }
        let Figure = View{
            width: Fill height: Fit flow: Right
            name := ZtLabel{ width: Fill size: 10 tone: Tone.Muted }
            value := ZtLabel{ width: Fit size: 11 weight: Weight.Medium }
        }
        let Target = View{
            visible: false
            width: Fill height: Fit flow: Right spacing: 4
            align: Align{x: 0.0 y: 0.5}
            tp_price := Entry{}
            tp_lots := Entry{ width: 72 }
            tp_remove := ZtIconButton{ width: 26 height: 26 icon: IconName.Trash icon_size: 13 icon_stroke: 1.7 radius: 4 tone: Tone.Muted }
        }
        let Pair = View{ width: Fill height: Fit flow: Right spacing: 6 }
        let Half = View{ width: Fill height: Fit flow: Down spacing: 4 }

        mod.widgets.TradeTicketBase = #(TradeTicket::register_widget(vm))
        mod.widgets.TradeTicket = set_type_default() do mod.widgets.TradeTicketBase{
            visible: false
            width: 272 height: Fill
            flow: Down
            ZtPanel{
                width: Fill height: Fill
                flow: Down
                surface: Surface.Card
                edges: Inset{left: 1}
                ZtPanel{
                    width: Fill height: 34
                    flow: Right spacing: 5
                    // A little more below than above: the line under the row reads as
                    // part of the gap, so centred buttons looked low.
                    padding: Inset{left: 5 right: 5 bottom: 2}
                    align: Align{x: 0.0 y: 0.5}
                    edges: Inset{bottom: 1}
                    ZtSlideTabs{
                        width: Fill
                        spacing: 5
                        tab_order := Tab{ icon: IconName.ArrowUpDown }
                        tab_watch := Tab{ icon: IconName.ListFilter }
                        tab_dom := Tab{ icon: IconName.BookOpen }
                        tab_analysis := Tab{ icon: IconName.ChartCombined }
                    }
                }
                side_page := View{
                    visible: false
                    width: Fill height: Fill
                    flow: Down
                    ZtPanel{
                        width: Fill height: Fit
                        flow: Down spacing: 7
                        padding: Inset{top: 8 left: 8 right: 8 bottom: 10}
                        edges: Inset{bottom: 1}
                        View{
                            width: Fill height: Fit flow: Right spacing: 6
                            align: Align{x: 0.0 y: 0.5}
                            side_title := ZtLabel{ width: Fill size: 12 weight: Weight.Medium }
                            side_count := ZtLabel{ width: Fit size: 10 weight: Weight.Medium tone: Tone.Muted }
                        }
                        // The markets sit behind a filter at the end of the search.
                        side_search := ZtField{
                            visible: false height: 28 radius: 5 surface: Surface.Field
                            padding: Inset{left: 9 right: 2}
                            side_market := ZtSelect{
                                width: Fit height: Fit
                                placement: BottomEnd
                                trigger_button +: {
                                    width: 24 height: 24 radius: 4 padding_x: 0 gap: 0 spread: false justify: 0.5
                                    variant: ButtonVariant.Ghost tone: Tone.Muted
                                    icon: IconName.ListFilter icon_size: 14 icon_stroke: 1.7
                                    icon_end: IconName.None
                                }
                                content +: { width: 280 }
                            }
                        }
                        side_text := ZtLabel{ width: Fill size: 10 tone: Tone.Muted wrap: true }
                        side_meter := View{
                            visible: false
                            width: Fill height: 6
                            flow: Right spacing: 2
                            meter_sell := View{ width: 0 height: Fill show_bg: true draw_bg.color: #f23645 }
                            meter_neut := View{ width: 0 height: Fill show_bg: true draw_bg.color: #787b86 }
                            meter_buy := View{ width: 0 height: Fill show_bg: true draw_bg.color: #089981 }
                        }
                    }
                    side_scroll := ScrollYView{
                        width: Fill height: Fill
                        side_table := TradeTable{}
                    }
                    watch_card := SymbolCard{ visible: false }
                    side_footer := ZtPanel{
                        visible: false
                        width: Fill height: 44
                        flow: Right
                        edges: Inset{top: 1}
                        ZtPanel{
                            width: Fill height: Fill
                            flow: Down spacing: 2
                            padding: Inset{top: 5 bottom: 5 left: 8 right: 8}
                            align: Align{x: 0.0 y: 0.5}
                            edges: Inset{right: 1}
                            dom_bid_label := ZtLabel{ width: Fit size: 10 tone: Tone.Muted }
                            dom_bid_val := ZtLabel{ width: Fit size: 13 weight: Weight.Medium tone: Tone.Positive }
                        }
                        View{
                            width: Fill height: Fill
                            flow: Down spacing: 2
                            padding: Inset{top: 5 bottom: 5 left: 8 right: 8}
                            align: Align{x: 1.0 y: 0.5}
                            dom_ask_label := ZtLabel{ width: Fit size: 10 tone: Tone.Muted }
                            dom_ask_val := ZtLabel{ width: Fit size: 13 weight: Weight.Medium tone: Tone.Error }
                        }
                    }
                }
                order_page := ScrollYView{
                    width: Fill height: Fill
                    flow: Down
                    ZtPanel{
                        width: Fill height: Fit
                        flow: Right spacing: 8
                        padding: Inset{top: 8 bottom: 8 left: 8 right: 8}
                        align: Align{x: 0.0 y: 0.5}
                        edges: Inset{bottom: 1}
                        View{
                            width: Fill height: Fit flow: Down spacing: 3
                            symbol := ZtLabel{ width: Fill size: 12 weight: Weight.Semibold }
                            source := ZtLabel{ width: Fill size: 10 tone: Tone.Muted }
                        }
                        View{
                            width: Fit height: Fit flow: Down spacing: 3
                            align: Align{x: 1.0 y: 0.0}
                            one_click := Small{ height: 26 icon: IconName.Zap }
                            mode := ZtLabel{ width: Fit size: 9 tone: Tone.Muted }
                        }
                    }
                    route_box := ZtPanel{
                        visible: false
                        width: Fill height: Fit
                        flow: Down spacing: 5
                        padding: Inset{top: 7 bottom: 7 left: 8 right: 8}
                        edges: Inset{bottom: 1}
                        route_target := ZtSelect{
                            width: Fill height: Fit
                            trigger_button +: { width: Fill height: 28 radius: 5 padding_x: 8 size: 10 }
                            content +: { width: 256 }
                        }
                        route_match_row := View{
                            visible: false
                            width: Fill height: Fit
                            flow: Right spacing: 6
                            align: Align{x: 0.0 y: 0.5}
                            route_match_label := ZtLabel{ width: Fill size: 10 tone: Tone.Muted }
                            route_match_btn := Small{ height: 22 padding_x: 6 size: 10 }
                        }
                    }
                    View{
                    width: Fill height: Fit
                    flow: Down spacing: 9
                    padding: Inset{top: 8 bottom: 12 left: 8 right: 8}
                    View{
                        width: Fill height: Fit flow: Right spacing: 5
                        sell := SideQuote{}
                        buy := SideQuote{}
                    }
                    View{
                        width: Fill height: Fit flow: Right
                        padding: Inset{left: 1 right: 1}
                        spread_caption := ZtLabel{ width: Fill size: 10 tone: Tone.Muted }
                        spread := ZtLabel{ width: Fit size: 10 tone: Tone.Muted }
                    }
                    ZtPanel{
                        width: Fill height: Fit
                        flow: Right spacing: 2
                        padding: Inset{top: 2 bottom: 2 left: 2 right: 2}
                        surface: Surface.Page
                        edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                        radius: 5
                        market := Kind{}
                        limit := Kind{}
                        stop := Kind{}
                    }
                    Half{
                        volume_caption := Caption{}
                        View{
                            width: Fill height: Fit flow: Right spacing: 4
                            less := ZtIconButton{ width: 32 height: 32 icon: IconName.Minus icon_size: 12 radius: 5 variant: ButtonVariant.Outline }
                            lots := Entry{}
                            more := ZtIconButton{ width: 32 height: 32 icon: IconName.Plus icon_size: 12 radius: 5 variant: ButtonVariant.Outline }
                        }
                        lot_slider := LotSlider{}
                    }
                    price_box := Half{
                        price_caption := Caption{}
                        price := Entry{}
                    }
                    Pair{
                        Half{
                            stop_caption := Caption{}
                            stop_loss := Entry{}
                        }
                        Half{
                            target_caption := Caption{}
                            take_profit := Entry{}
                        }
                    }
                    View{
                        width: Fill height: Fit flow: Down spacing: 6
                        View{
                            width: Fill height: Fit flow: Right
                            align: Align{x: 0.0 y: 0.5}
                            risk_caption := Heading{}
                            risk_toggle := Small{}
                        }
                        risk_box := View{
                            visible: false
                            width: Fill height: Fit flow: Down spacing: 6
                            Half{
                                risk_money_caption := Caption{}
                                risk_money := Entry{}
                            }
                            View{
                                width: Fill height: Fit flow: Right spacing: 5
                                risk_lots := Small{ width: Fill }
                                risk_stop := Small{ width: Fill }
                            }
                            risk_note := ZtLabel{ width: Fill size: 10 wrap: true }
                        }
                    }
                    View{
                        width: Fill height: Fit flow: Down spacing: 5
                        View{
                            width: Fill height: Fit flow: Right
                            align: Align{x: 0.0 y: 0.5}
                            targets_caption := Heading{}
                            add_target := Small{ icon: IconName.Plus }
                        }
                        target_1 := Target{}
                        target_2 := Target{}
                        target_3 := Target{}
                        target_4 := Target{}
                    }
                    summary := View{
                        visible: false
                        width: Fill height: Fit flow: Down spacing: 3
                        at_stop := Figure{}
                        at_target := Figure{}
                    }
                    send := ZtButton{ width: Fill height: 32 radius: 5 size: 11 weight: Weight.Semibold }
                    note := ZtLabel{ visible: false width: Fill size: 10 wrap: true }
                    ZtPanel{
                        width: Fill height: Fit
                        flow: Down spacing: 6
                        padding: Inset{top: 8}
                        edges: Inset{top: 1}
                        grid_toggle := ZtButton{ width: Fill height: 26 radius: 4 size: 11 justify: 0.0 padding_x: 2 icon: IconName.ChevronRight icon_size: 13 tone: Tone.Muted }
                        grid_box := View{
                            visible: false
                            width: Fill height: Fit flow: Down spacing: 6
                            Pair{
                                Half{ grid_start_caption := Caption{} grid_start := Entry{} }
                                Half{ grid_count_caption := Caption{} grid_count := Entry{} }
                            }
                            Pair{
                                Half{ grid_step_caption := Caption{} grid_step := Entry{} }
                                Half{ grid_factor_caption := Caption{} grid_factor := Entry{} }
                            }
                            Pair{
                                Half{ grid_stop_caption := Caption{} grid_stop := Entry{} }
                                Half{ grid_target_caption := Caption{} grid_target := Entry{} }
                            }
                            grid_preview := ZtLabel{ width: Fill size: 10 tone: Tone.Muted wrap: true }
                            grid_send := ZtButton{ width: Fill height: 30 radius: 5 size: 11 weight: Weight.Medium }
                        }
                    }
                    cluster_box := ZtPanel{
                        visible: false
                        width: Fill height: Fit
                        flow: Down spacing: 6
                        padding: Inset{top: 8}
                        edges: Inset{top: 1}
                        cluster_heading := Heading{}
                        cluster_buy := ClusterCard{}
                        cluster_sell := ClusterCard{}
                    }
                }
            }
            }
        }
    }
}
use dsl::script_mod as ticket_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    ticket_script_mod(vm);
}

/// Menu ids of the watchlist's markets.
const MARKET_IDS: u64 = 0x006d_6b00;
/// Menu ids of the execution target accounts.
const TARGET_IDS: u64 = 0x0074_6700;

const TARGETS: [&[LiveId]; 4] = [
    ids!(target_1),
    ids!(target_2),
    ids!(target_3),
    ids!(target_4),
];

#[derive(Clone, Debug, Default, PartialEq)]
pub enum TicketAction {
    /// One order, and whether it goes without the review.
    Send(Ticket, bool),
    /// The orders of a grid; always reviewed first.
    Grid(Vec<Ticket>),
    /// Another tab was chosen.
    Tab(Side),
    /// A row of a tab's table, such as a symbol of the watchlist.
    Row(Side, usize),
    /// The search of the watchlist.
    Search(String),
    /// The market the watchlist shows, by its place in the list given to `show_side`.
    Market(usize),
    /// The star of a watchlist row.
    Star(usize),
    /// User chose an execution target account (`0` = default/paper, `1+` = index into trade_accounts).
    Target(usize),
    /// User pressed Match to map the active chart symbol to a trade symbol on the chosen target.
    MatchSymbol,
    /// Cluster BE all (`long`, `be_price`, `as_tp`).
    ClusterBe(bool, f64, bool),
    /// Cluster close (`long`, `Some(lots)` for partial or `None` for close all).
    ClusterClose(bool, Option<f64>),
    /// Every position of the side gets its stop at its own entry (`long`).
    ClusterBeEach(bool),
    /// Every position of the side gets this stop (`true`) or target (`false`): `(long, stop, price)`.
    ClusterLevel(bool, bool, f64),
    /// User toggled one-click trading (persisted per account).
    OneClick(bool),
    /// The volume field settled on a new number of lots.
    Lots(f64),
    #[default]
    None,
}

/// The width of a tab that shows only its icon.
const TAB_ICON_WIDTH: f64 = 30.0;

/// The tabs of the right panel, in the old order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    #[default]
    Order,
    Watch,
    Dom,
    Analysis,
}

impl Side {
    pub const ALL: [Side; 4] = [Side::Order, Side::Watch, Side::Dom, Side::Analysis];

    /// The short name the chosen tab shows.
    pub fn tab_message(self) -> Message {
        match self {
            Side::Watch => Message::WatchTab,
            other => other.message(),
        }
    }

    pub fn message(self) -> Message {
        match self {
            Side::Order => Message::TradeOrderTab,
            Side::Watch => Message::Watchlist,
            Side::Dom => Message::Depth,
            Side::Analysis => Message::Analysis,
        }
    }
}

pub fn plan_message(error: PlanError) -> Message {
    match error {
        PlanError::NoRisk => Message::PlanNoRisk,
        PlanError::NoPrices => Message::PlanNoPrices,
        PlanError::StopAtEntry => Message::PlanStopAtEntry,
        PlanError::RiskTooSmall => Message::PlanRiskTooSmall,
        PlanError::GridCount => Message::PlanGridCount,
        PlanError::GridStart => Message::PlanGridStart,
        PlanError::GridStep => Message::PlanGridStep,
        PlanError::GridFactor => Message::PlanGridFactor,
        PlanError::GridBracket => Message::PlanGridBracket,
        PlanError::GridVolume(_) => Message::PlanGridVolume,
        PlanError::GridBelowZero => Message::PlanGridBelowZero,
        PlanError::GridSide(_) => Message::PlanGridSide,
    }
}

pub fn refusal_message(why: Refusal) -> Message {
    match why {
        Refusal::NoAccount => Message::TradeUnavailable,
        Refusal::NoVolume => Message::TradeNoVolume,
        Refusal::NoPrice => Message::TradeNoPrice,
        Refusal::StopSide => Message::TradeStopSide,
        Refusal::TargetSide => Message::TradeTargetSide,
        Refusal::TargetVolume => Message::TradeTargetVolume,
        Refusal::ReadOnlySource => Message::TradeReadOnly,
        Refusal::PriceGap => Message::TradePriceGap,
    }
}

pub fn kind_message(kind: Kind) -> Message {
    match kind {
        Kind::Market => Message::TradeMarket,
        Kind::Limit => Message::TradeLimit,
        Kind::Stop => Message::TradeStop,
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct TradeTicket {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    /// The book last scrolled to its middle, so it is done once and then left to the person.
    #[rust]
    centred: Option<String>,
    #[rust(true)]
    buy: bool,
    #[rust]
    kind: Kind,
    #[rust]
    symbol: String,
    #[rust]
    started: bool,
    /// The volume the app last gave or heard, so the first show keeps it and a
    /// change is told only once.
    #[rust]
    told_lots: f64,
    #[rust]
    side: Side,
    /// Market and pending orders go at the first press, without the review.
    #[rust]
    one_click: bool,
    #[rust]
    risk_on: bool,
    /// What the last sizing came to, or why it could not.
    #[rust]
    risk_note: Option<Result<String, Message>>,
    /// Partial take profits shown.
    #[rust]
    targets: usize,
    #[rust]
    grid_open: bool,
    #[rust]
    spec: Option<Spec>,
    #[rust]
    quote: Option<(f64, f64)>,
    #[rust]
    digits: usize,
    #[rust]
    currency: String,
    #[rust]
    locale: Locale,
    /// Two-click confirmation state for cluster actions: `(long, action_kind: 0=be, 1=half, 2=close)`.
    #[rust]
    cluster_armed: Option<(bool, u8)>,
    /// Last computed basket BE `[buy, sell]` as `(be_price, as_tp)`.
    #[rust]
    cluster_be: [Option<(f64, bool)>; 2],
    /// User-chosen partial close volume for `[buy, sell]` clusters.
    #[rust]
    cluster_partial: [Option<f64>; 2],
    /// The SL / TP price typed in the `[buy, sell]` cluster cards.
    #[rust]
    cluster_price: [Option<f64>; 2],
}

pub(super) fn number(text: &str) -> Option<f64> {
    text.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|one| one.is_finite() && *one > 0.0)
}

impl TradeTicket {
    fn field(&self, cx: &Cx, id: &[LiveId]) -> String {
        self.view.zt_input(cx, id).text()
    }

    fn value(&self, cx: &Cx, id: &[LiveId]) -> Option<f64> {
        number(&self.field(cx, id))
    }

    fn set_field(&self, cx: &mut Cx, id: &[LiveId], text: &str) {
        self.view.zt_input(cx, id).set_text(cx, text);
    }

    fn lots(&self, cx: &Cx) -> f64 {
        self.value(cx, ids!(lots.input)).unwrap_or(0.0)
    }

    /// The price the order would enter at: the quote of its side, or the typed price.
    fn entry(&self, cx: &Cx) -> Option<f64> {
        match self.kind {
            Kind::Market => self
                .quote
                .map(|(bid, ask)| if self.buy { ask } else { bid })
                .filter(|one| *one > 0.0),
            _ => self.value(cx, ids!(price.input)),
        }
    }

    fn partials(&self, cx: &Cx) -> Vec<(f64, f64)> {
        TARGETS[..self.targets]
            .iter()
            .map(|id| {
                let row = self.view.widget(cx, id);
                let read = |inner: &[LiveId]| number(&row.zt_input(cx, inner).text());
                (
                    read(ids!(tp_price.input)).unwrap_or(0.0),
                    read(ids!(tp_lots.input)).unwrap_or(0.0),
                )
            })
            .collect()
    }

    fn ticket(&self, cx: &Cx) -> Ticket {
        Ticket {
            symbol: self.symbol.clone(),
            buy: self.buy,
            kind: self.kind,
            lots: self.lots(cx),
            price: self.value(cx, ids!(price.input)),
            stop_loss: self.value(cx, ids!(stop_loss.input)),
            take_profit: self.value(cx, ids!(take_profit.input)),
            targets: self.partials(cx),
            group: None,
        }
    }

    fn shown(&self, price: f64) -> String {
        format!("{price:.*}", self.digits)
    }

    fn size_from_risk(&mut self, cx: &mut Cx, lots: bool) {
        let text = |message| self.locale.text(message);
        let Some(spec) = self.spec else {
            self.risk_note = Some(Err(Message::TradeNoSpec));
            return;
        };
        let Some(entry) = self.entry(cx) else {
            self.risk_note = Some(Err(Message::TradeNeedQuote));
            return;
        };
        let risk = self.value(cx, ids!(risk_money.input)).unwrap_or(0.0);
        let answer = match lots {
            true => match self.value(cx, ids!(stop_loss.input)) {
                Some(stop) => lots_for_risk(risk, entry, stop, &spec).map(|(lots, risk)| {
                    self.set_field(cx, ids!(lots.input), &format!("{lots}"));
                    format!(
                        "{lots} {} · {} {risk:.2} {}",
                        text(Message::TradeLots),
                        text(Message::TradeRiskWord),
                        self.currency
                    )
                }),
                None => Err(PlanError::NoPrices),
            },
            false => {
                let found = stop_for_risk(risk, entry, self.lots(cx), self.buy, &spec);
                found.map(|(stop, risk)| {
                    let stop = self.shown(stop);
                    self.set_field(cx, ids!(stop_loss.input), &stop);
                    format!(
                        "SL {stop} · {} {risk:.2} {}",
                        text(Message::TradeRiskWord),
                        self.currency
                    )
                })
            }
        };
        self.risk_note = Some(answer.map_err(plan_message));
    }

    fn grid(&self, cx: &Cx) -> Option<Result<GridPlan, PlanError>> {
        let spec = self.spec?;
        let (bid, ask) = self.quote?;
        let read = |id: &[LiveId]| self.value(cx, id);
        let grid = Grid {
            buy: self.buy,
            start: read(ids!(grid_start.input)).unwrap_or(0.0),
            count: read(ids!(grid_count.input)).unwrap_or(0.0) as usize,
            step: read(ids!(grid_step.input)).unwrap_or(0.0),
            base_lots: self.lots(cx),
            factor: read(ids!(grid_factor.input)).unwrap_or(1.0),
            stop_offset: read(ids!(grid_stop.input)),
            target_offset: read(ids!(grid_target.input)),
        };
        Some(build_grid(&grid, bid, ask, &spec))
    }

    fn grid_tickets(&self, cx: &Cx, plan: &GridPlan) -> Vec<Ticket> {
        // One tag for the whole grid, as Core keeps it in the order comment.
        let group = format!("{:08x}", (Cx::time_now() * 1000.0) as u64 & 0xffff_ffff);
        let _ = cx;
        plan.legs
            .iter()
            .map(|leg| Ticket {
                symbol: self.symbol.clone(),
                buy: self.buy,
                kind: leg.kind,
                lots: leg.lots,
                price: (leg.kind != Kind::Market).then_some(leg.price),
                stop_loss: leg.stop_loss,
                take_profit: leg.take_profit,
                targets: Vec::new(),
                group: Some(group.clone()),
            })
            .collect()
    }
}
