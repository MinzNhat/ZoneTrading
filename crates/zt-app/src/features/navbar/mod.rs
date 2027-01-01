//! The top bar: brand, pages, workspaces, search, settings and, in the Windows app, the window
//! buttons. It shows the state it is given and reports every request as a [`NavAction`].
pub mod tabs;

use crate::features::workspaces::{SyncState, WorkspacesController};
use crate::i18n::{Locale, Message};
use makepad_widgets::{popover::PopoverWidgetExt, text_input::TextInputAction, *};
use tabs::{TabsAction, WorkspaceTabsWidgetExt, FOOT};
use zt_application::auth::Account;
pub use zt_application::preferences::ui_scale::{UiScale, CHOICES};
use zt_application::workspaces::WorkspaceId;
use zt_core::market::symbols::short_name;
use zt_ui::{
    components::{
        ButtonVariant, Icon, MenuEntry, MenuItem, Notice, Side, Trailing,
        ZtAccentPresetsWidgetRefExt, ZtButtonWidgetExt, ZtButtonWidgetRefExt,
        ZtColourPickerWidgetRefExt, ZtIconWidgetExt, ZtInputWidgetExt, ZtMenuWidgetExt,
        ZtNoticesWidgetExt,
    },
    tokens::{accent_name, rgb, Theme, ACCENTS, NAVBAR_HEIGHT, PHONE_WIDTH, TABLET_WIDTH},
};

/// Only the Windows app draws its own window buttons.
const OWN_WINDOW: bool = cfg!(target_os = "windows");

/// The parts of the phone bar and the width each takes with its gap, least needed first. A bar
/// that is too narrow drops them in this order. The window buttons are not in the list: they
/// stay at any width.
const PHONE_PARTS: [(&[LiveId], f64); 10] = [
    (ids!(tour), 31.0),
    (ids!(reload), NARROW_WINDOW_BUTTON),
    (ids!(brand), 32.0),
    // The symbol search outlasts the tab row: without it a phone cannot change symbol.
    (ids!(tabs), 34.0),
    (ids!(search), 31.0),
    (ids!(pages), 50.0),
    (ids!(workspaces), 52.0),
    (ids!(accounts), 31.0),
    (ids!(settings), 31.0),
    (ids!(sign_in), 36.0),
];
/// Padding of the bar and of the block with the window buttons.
const PHONE_EDGES: f64 = 16.0;
const WINDOW_BUTTON: f64 = 46.0;
/// The same button when every pixel counts.
const NARROW_WINDOW_BUTTON: f64 = 36.0;

/// Below this width the search box shows only its icon.
const MIN_SEARCH: f64 = 96.0;

/// What the window buttons of the Windows app take from the bar.
const WINDOW_TOOLS_WIDTH: f64 = 178.0;

/// The width left for the bar's own content; it decides between the three layouts.
fn own_room(width: f64) -> f64 {
    if OWN_WINDOW {
        width - WINDOW_TOOLS_WIDTH
    } else {
        width
    }
}

pub fn script_mod(vm: &mut ScriptVm) {
    tabs::script_mod(vm);
    self::bar_script_mod(vm);
}

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        let Reach = Inset{top: 8 bottom: 8 left: 2 right: 2}

        let Segment = ZtIconButton{
            width: 28
            height: 21
            radius: 4.5
            icon_stroke: 1.7
            tone: Tone.Muted
            touch_margin: Inset{top: 10 bottom: 10}
            slid: true
        }
        let Action = ZtIconButton{ tone: Tone.Foreground icon_stroke: 1.7 touch_margin: Reach }
        let Tool = ZtIconButton{ width: 32 height: 32 tone: Tone.Muted icon_size: 19 icon_stroke: 1.5 }
        let WindowButton = ZtIconButton{ width: 46 height: Fill radius: 0 tone: Tone.Foreground icon_stroke: 1.5 }
        let Card = ZtPanel{
            flow: Down
            surface: Surface.Card
            edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
            radius: 6
        }
        let Line = ZtPanel{ width: Fill height: 1 margin: Inset{top: 4 bottom: 4} edges: Inset{top: 1} }
        let Setting = View{
            width: Fill height: 36
            flow: Right spacing: 9
            padding: Inset{left: 8 right: 6}
            align: Align{x: 0.0 y: 0.5}
        }

        mod.widgets.NavbarBase = #(Navbar::register_widget(vm))
        mod.widgets.Navbar = set_type_default() do mod.widgets.NavbarBase{
            width: Fill
            height: #(NAVBAR_HEIGHT)
            bar := ZtPanel{
                width: Fill height: Fill
                flow: Right spacing: 6
                padding: Inset{left: 8}
                align: Align{x: 0.0 y: 0.5}
                surface: Surface.Bar
                edges: Inset{bottom: 1}

                brand := View{
                    width: 28 height: 28
                    flow: Overlay
                    logo_dark := Image{ width: 28 height: 28 fit: ImageFit.Stretch src: crate_resource("self:resources/logo-dark.png") }
                    logo_light := Image{ visible: false width: 28 height: 28 fit: ImageFit.Stretch src: crate_resource("self:resources/logo-light.png") }
                }

                segments := ZtPanel{
                    width: Fit height: 26.5
                    flow: Right spacing: 1.75
                    padding: Inset{left: 2.75 right: 2.75}
                    align: Align{x: 0.0 y: 0.5}
                    surface: Surface.Card
                    edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                    radius: 6
                    ZtSlideTabs{
                        spacing: 1.75
                        radius: 4.5
                        page_chart := Segment{ icon: IconName.Chart }
                        page_market_map := Segment{ icon: IconName.Grid }
                        page_news := Segment{ icon: IconName.Newspaper }
                        page_portfolio := Segment{ visible: false icon: IconName.Portfolio }
                        page_strategies := Segment{ visible: false icon: IconName.Activity }
                        page_agent := Segment{ visible: false icon: IconName.Agent }
                    }
                }

                pages := ZtPopover{
                    visible: false
                    pages_button := ZtButton{
                        variant: ButtonVariant.Outline
                        icon: IconName.Chart
                        icon_end: IconName.ChevronDown
                        icon_stroke: 1.7
                        gap: 5
                        padding_x: 7
                        touch_margin: Reach
                    }
                    content := Card{
                        width: 180
                        padding: 4
                        pages_menu := ZtMenu{ row_height: 34 }
                    }
                }

                workspaces := ZtPopover{
                    workspaces_button := ZtButton{
                        variant: ButtonVariant.Secondary
                        tone: Tone.AccentText
                        icon: IconName.Layers
                        gap: 5
                        size: 10
                        weight: Weight.Semibold
                        touch_margin: Reach
                    }
                    content := Card{
                        width: 312
                        padding: 9
                        find := ZtField{}
                        View{ width: Fill height: 4 }
                        workspaces_menu := ZtMenu{ reserve: 190 }
                        sync_notice := View{
                            visible: false
                            width: Fill height: Fit
                            flow: Down spacing: 6
                            padding: Inset{top: 8 left: 8 right: 8 bottom: 4}
                            sync_text := ZtLabel{ width: Fill wrap: true tone: Tone.Muted }
                            sync_fix := ZtButton{ height: 26 radius: 6 padding_x: 10 gap: 6 icon: IconName.Reload icon_size: 13 icon_stroke: 1.7 variant: ButtonVariant.Outline weight: Weight.Medium touch_margin: Reach }
                        }
                    }
                }

                tabs := WorkspaceTabs{}

                // Holds the rest at the right edge when there is no search box to fill the bar.
                // The margin takes back the bar's spacing.
                filler := View{ visible: false width: Fill height: 1 margin: Inset{right: -4} }

                actions := View{
                    width: Fit height: Fill
                    flow: Right spacing: 7
                    align: Align{x: 0.0 y: 0.5}
                    search := ZtButton{
                        width: 230
                        variant: ButtonVariant.Secondary
                        tone: Tone.Muted
                        icon: IconName.Search
                        weight: Weight.Regular
                        hint: "Ctrl K"
                        justify: 0.0
                        touch_margin: Reach
                    }
                    // A newer build on the server; beside the other actions, so Android, web and
                    // Windows all show it.
                    update_box := View{
                        visible: false
                        width: Fit height: Fit
                        flow: Overlay
                        update := Action{ icon: IconName.Download tone: Tone.AccentText }
                        // One new build is waiting.
                        View{
                            width: Fill height: Fill
                            align: Align{x: 1.0 y: 0.0}
                            ZtPanel{
                                // Inside the button's own box: past it the round count is cut.
                                width: 12 height: 12
                                radius: 6
                                surface: Surface.Accent
                                align: Align{x: 0.5 y: 0.5}
                                ZtLabel{ text: "1" size: 8 weight: Weight.Semibold tone: Tone.OnAccent }
                            }
                        }
                    }
                    // Zoni AI, the assistant that arranges the app.
                    ai_button := Action{ icon: IconName.Agent }
                    // This session's notifications; they are kept in memory only.
                    bell := ZtPopover{
                        placement: BottomEnd
                        bell_box := View{
                            width: Fit height: Fit
                            flow: Overlay
                            bell_button := Action{ icon: IconName.Bell }
                            bell_badge := View{
                                visible: false
                                width: Fill height: Fill
                                align: Align{x: 1.0 y: 0.0}
                                ZtPanel{
                                    width: Fit height: 12
                                    padding: Inset{left: 3.5 right: 3.5}
                                    radius: 6
                                    surface: Surface.Accent
                                    align: Align{x: 0.5 y: 0.5}
                                    bell_count := ZtLabel{ width: Fit text: "1" size: 8 weight: Weight.Semibold tone: Tone.OnAccent }
                                }
                            }
                        }
                        content := Card{
                            width: 344
                            height: Fit
                            bell_head := View{
                                width: Fill height: 38
                                flow: Right
                                padding: Inset{left: 12 right: 6}
                                align: Align{x: 0.0 y: 0.5}
                                bell_title := ZtLabel{ width: Fill size: 12 weight: Weight.Semibold }
                                bell_clear := ZtButton{ height: 24 radius: 4 padding_x: 8 size: 10.5 variant: ButtonVariant.Ghost tone: Tone.Muted icon: IconName.Trash icon_size: 12 }
                            }
                            ZtPanel{ width: Fill height: 1 edges: Inset{top: 1} }
                            bell_scroll := ScrollYView{
                                width: Fill height: Fit
                                padding: 8
                                notice_list := ZtNotices{ list: true width: Fill }
                            }
                        }
                    }
                    accounts := Action{ icon: IconName.Server }
                    tour := Action{ icon: IconName.Help }
                    // Optional top-bar action contributed by an installed HostPlugin.
                    plugin_button := Action{ visible: false icon: IconName.MessageCircle }
                    settings := ZtPopover{
                        placement: BottomEnd
                        settings_button := Action{ icon: IconName.Sliders }
                        content := Card{
                            width: 288
                            padding: 9
                            account := View{
                                visible: false
                                width: Fill height: Fit
                                flow: Down
                                View{
                                    width: Fill height: 44
                                    flow: Right spacing: 9
                                    padding: Inset{left: 8 right: 8 bottom: 2}
                                    align: Align{x: 0.0 y: 0.5}
                                    ZtPanel{
                                        width: 30 height: 30
                                        align: Align{x: 0.5 y: 0.5}
                                        surface: Surface.Filled
                                        edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                                        radius: 15
                                        account_initials := ZtLabel{ weight: Weight.Medium }
                                    }
                                    View{
                                        width: Fill height: Fit
                                        flow: Down spacing: 1
                                        account_email := ZtLabel{ width: Fill weight: Weight.Medium }
                                        account_note := ZtLabel{ width: Fill size: 10 tone: Tone.Muted }
                                    }
                                }
                                Line{}
                            }
                            // The trading account is chosen like the theme; what it offers comes below.
                            Setting{
                                ZtIcon{ icon: IconName.Wallet tone: Tone.Muted stroke: 1.7 }
                                account_mode_label := ZtLabel{ width: Fill }
                                account_select := ZtSelect{
                                    trigger_button +: { width: Fit }
                                    content +: { width: 280 }
                                }
                            }
                            settings_top := ZtMenu{ row_height: 36 padding_x: 8 gap: 9 }
                            Setting{
                                ZtIcon{ icon: IconName.Moon tone: Tone.Muted stroke: 1.7 }
                                theme_label := ZtLabel{ width: Fill }
                                theme_select := ZtSelect{}
                            }
                            Setting{
                                ZtIcon{ icon: IconName.Palette tone: Tone.Muted stroke: 1.7 }
                                accent_label := ZtLabel{ width: Fill }
                                accent_select := ZtPopover{
                                    // As in the old app: beside the menu, and the current accent with a chevron.
                                    placement: LeftStart
                                    trigger_button := ZtButton{ height: 26 radius: 5 padding_x: 6 gap: 6 size: 11 icon_end: IconName.ChevronRight icon_end_size: 12 }
                                    content := ZtPanel{
                                        width: 264 height: Fit
                                        flow: Down
                                        surface: Surface.Card
                                        edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                                        radius: 8
                                        // A short screen scrolls it, so Reset stays in reach.
                                        accent_scroll := ScrollYView{
                                        width: Fill height: Fit
                                        flow: Down spacing: 8 padding: 8
                                        // Reset beside the title: always in sight, never scrolled away.
                                        View{
                                            width: Fill height: Fit
                                            flow: Right align: Align{y: 0.5}
                                            accent_heading := ZtLabel{ width: Fill size: 12 weight: Weight.Medium margin: Inset{left: 3} }
                                            accent_reset := ZtButton{ width: Fit height: 24 radius: 5 padding_x: 6 gap: 5 size: 11 icon: IconName.RotateCcw icon_size: 12 tone: Tone.Muted }
                                        }
                                        // How large the whole app is drawn on this device.
                                        View{
                                            width: Fill height: 18
                                            flow: Right spacing: 6 align: Align{y: 0.5}
                                            padding: Inset{left: 3}
                                            ZtIcon{ width: 13 height: 13 icon: IconName.TextSize tone: Tone.Muted stroke: 1.7 }
                                            scale_heading := ZtLabel{ size: 10 tone: Tone.Muted }
                                        }
                                        View{
                                            width: Fill height: Fit
                                            flow: Right spacing: 4
                                            scale_auto := ZtButton{ width: Fit height: 26 radius: 5 padding_x: 8 size: 11 variant: ButtonVariant.Ghost }
                                            scale_100 := ZtButton{ width: Fill height: 26 radius: 5 padding_x: 4 size: 11 variant: ButtonVariant.Ghost }
                                            scale_110 := ZtButton{ width: Fill height: 26 radius: 5 padding_x: 4 size: 11 variant: ButtonVariant.Ghost }
                                            scale_125 := ZtButton{ width: Fill height: 26 radius: 5 padding_x: 4 size: 11 variant: ButtonVariant.Ghost }
                                            scale_150 := ZtButton{ width: Fill height: 26 radius: 5 padding_x: 4 size: 11 variant: ButtonVariant.Ghost }
                                        }
                                        Line{}
                                        View{
                                            width: Fill height: 18
                                            flow: Right spacing: 6 align: Align{y: 0.5}
                                            padding: Inset{left: 3}
                                            ZtIcon{ width: 13 height: 13 icon: IconName.Palette tone: Tone.Muted stroke: 1.7 }
                                            accent_presets_label := ZtLabel{ size: 10 tone: Tone.Muted }
                                        }
                                        accent_presets := ZtAccentPresets{}
                                        Line{}
                                        accent_custom_label := ZtLabel{ size: 10 tone: Tone.Muted margin: Inset{left: 3} }
                                        accent_picker := ZtColourPicker{}
                                        }
                                    }
                                }
                            }
                            Setting{
                                ZtIcon{ icon: IconName.Languages tone: Tone.Muted stroke: 1.7 }
                                language_label := ZtLabel{ width: Fill }
                                language_select := ZtSelect{}
                            }
                            settings_bottom := ZtMenu{ row_height: 36 padding_x: 8 gap: 9 reserve: 320 }
                        }
                    }
                    sign_in := ZtButton{
                        height: 24.5
                        variant: ButtonVariant.Secondary
                        tone: Tone.AccentText
                        weight: Weight.Semibold
                        padding_x: 10.5
                        touch_margin: Reach
                    }
                }

                window_tools := ZtPanel{
                    width: Fit height: Fill
                    flow: Right
                    align: Align{x: 0.0 y: 0.5}
                    edges: Inset{left: 1}
                    // Shaped like the window buttons beside it.
                    reload := WindowButton{ icon: IconName.Reload }
                    minimize := WindowButton{ icon: IconName.Minimize }
                    maximize := WindowButton{ icon: IconName.Maximize }
                    close := WindowButton{ icon: IconName.Close variant: ButtonVariant.Close }
                }
            }
        }
    }
}
use dsl::script_mod as bar_script_mod;

/// The Portfolio, Strategies and Agent pages wait until they are finished: only the chart is
/// offered, so the bar shows no page switch and the account menu no links to them.
const OTHER_PAGES: bool = false;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Page {
    #[default]
    Chart,
    MarketMap,
    News,
    Portfolio,
    Strategies,
    Agent,
}

impl Page {
    const LIVE: [Self; 3] = [Self::Chart, Self::MarketMap, Self::News];

    pub fn message(self) -> Message {
        match self {
            Self::Chart => Message::PageChart,
            Self::MarketMap => Message::PageMarketMap,
            Self::News => Message::News,
            Self::Portfolio => Message::PagePortfolio,
            Self::Strategies => Message::PageStrategies,
            Self::Agent => Message::PageAgent,
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::Chart => Icon::Chart,
            Self::MarketMap => Icon::Grid,
            Self::News => Icon::Newspaper,
            Self::Portfolio => Icon::Portfolio,
            Self::Strategies => Icon::Activity,
            Self::Agent => Icon::Agent,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum NavAction {
    Page(Page),
    SelectTab(WorkspaceId),
    CloseTab(WorkspaceId),
    RenameTab(WorkspaceId, String),
    StepTab(isize),
    AddTab,
    CopyTab,
    OpenLayouts,
    SaveTemplate,
    OpenTemplates,
    ImportTemplate,
    ExportTemplate,
    FixSync,
    Theme(Theme),
    Locale(Locale),
    /// How large the whole interface is drawn on this device.
    UiScale(UiScale),
    Reload,
    /// Installs the newer build the server offers.
    Update,
    Minimize,
    ToggleMaximize,
    Close,
    SignIn,
    SignOut,
    Search,
    Connections,
    /// Custom accent colour (`None` restores the theme default).
    Accent(Option<u32>),
    /// Paper or live, the other one of what Core says now.
    /// One of the trading accounts, by the bottom panel's id for it.
    TradeAccount(LiveId),
    ResetPaper,
    Telegram,
    Assistant,
    /// Action contributed by an installed `HostPlugin` (top-bar button or account menu item).
    PluginAction(String),
    /// The app's own notifications on or off.
    AppNotices,
    /// The quick ring's settings.
    QuickRing,
    Shortcuts,
    /// Zoni's walk through the main screen.
    Tour,
    /// The bell opened: what it lists has been seen.
    NoticesSeen,
    /// The phone's menu entry: the history in a dialog.
    OpenNotices,
    NoticeRemoved(u64),
    NoticesCleared,
    QuickTradeBar(u8),
    #[default]
    None,
}

/// What the bar shows.
pub struct NavState<'a> {
    pub workspaces: &'a WorkspacesController,
    /// What a tab without a symbol of its own shows.
    pub symbol: &'a str,
    /// `None` for a guest.
    pub account: Option<&'a Account>,
    pub page: Page,
    pub theme: Theme,
    pub locale: Locale,
    pub accent: Option<u32>,
    pub scale: UiScale,
    /// The accounts trading can switch to, as the bottom panel lists them: (id, name, chosen).
    pub trade_accounts: Vec<(LiveId, String, bool)>,
    /// Quick Buy/Sell bar placement: 0 = Off, 1 = Top, 2 = Bottom.
    pub quick_bar: u8,
}

#[derive(Script, ScriptHook, Widget)]
pub struct Navbar {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    /// Notifications not seen yet, for the phone's menu entry.
    #[rust]
    unread: usize,
    /// The app's own notifications, on or off; `None` where there are none (all but Android).
    #[rust]
    app_notices: Option<bool>,
    /// Optional top-bar button contributed by an installed `HostPlugin`.
    #[rust]
    plugin_button: Option<crate::plugin::PluginNavButton>,
    /// Optional account-menu items contributed by an installed `HostPlugin`.
    #[rust]
    plugin_menu_items: Vec<crate::plugin::PluginMenuItem>,
    /// The keys that open the symbol search; `None` keeps Ctrl+K.
    #[rust]
    search_keys: Option<Vec<zt_application::preferences::shortcuts::Chord>>,
    #[rust]
    page: Page,
    #[rust]
    theme: Theme,
    #[rust]
    locale: Locale,
    #[rust]
    quick_bar: u8,
    #[rust]
    accent: Option<u32>,
    #[rust]
    scale: UiScale,
    #[rust]
    trade_accounts: Vec<(LiveId, String, bool)>,
    /// Open tabs with the line shown under their name.
    #[rust]
    open: Vec<(WorkspaceId, String, String)>,
    #[rust]
    sync: SyncState,
    #[rust]
    active: usize,
    #[rust]
    filter: String,
    #[rust]
    account: Option<Account>,
    /// The workspace menu's field holds the active tab's new name instead of a filter.
    #[rust]
    renaming: bool,
    #[rust]
    width: f64,
    /// Width of everything but the tab row, or the search box in the compact bar, measured after each draw.
    #[rust(700.0)]
    taken: f64,
    #[rust]
    remeasure: NextFrame,
}

impl Navbar {
    fn report(&self, cx: &mut Cx, action: NavAction) {
        cx.widget_action(self.widget_uid(), action);
    }

    /// Picks the layout for the width, then gives the tabs whatever the rest leaves free.
    fn arrange(&mut self, cx: &mut Cx, width: f64) {
        let own = own_room(width);
        let phone = own < PHONE_WIDTH;
        if width != self.width {
            self.width = width;
            self.fill_menus(cx);
            let segments = !phone;
            self.view.view(cx, ids!(segments)).set_visible(cx, segments);
            self.view
                .widget(cx, ids!(segments))
                .set_visible(cx, segments);
            let tools = OWN_WINDOW;
            self.view
                .widget(cx, ids!(window_tools))
                .set_visible(cx, tools);
            self.drop_parts(cx, phone, width);
            let sign_in = self.view.zt_button(cx, ids!(sign_in));
            let label = self.locale.text(Message::SignIn);
            sign_in.set_text(cx, if phone { "" } else { label });
            sign_in.update(cx, |button| {
                button.icon = if phone { Icon::User } else { Icon::None };
                button.padding_x = if phone { 6.0 } else { 10.5 };
            });
            let spacing = if phone { 4.0 } else { 6.0 };
            let between = if phone { 3.0 } else { 7.0 };
            let end = if tools { 0.0 } else { 8.0 };
            if let Some(mut bar) = self
                .view
                .widget(cx, ids!(bar))
                .borrow_mut::<zt_ui::components::ZtPanel>()
            {
                bar.set_spacing(spacing, if phone { 6.0 } else { 8.0 }, end);
            }
            if let Some(mut actions) = self.view.view(cx, ids!(actions)).borrow_mut() {
                actions.layout.spacing = between;
            }
        }
        let room = (width - self.taken).max(0.0);
        let search = if phone {
            room
        } else if own >= TABLET_WIDTH {
            (width * 0.18).clamp(150.0, 260.0)
        } else {
            0.0
        };
        self.show_search(cx, search);
        self.view
            .workspace_tabs(cx, ids!(tabs))
            .set_space(room, phone);
    }

    /// Hides what does not fit, so nothing is ever pushed over the right edge.
    fn drop_parts(&mut self, cx: &mut Cx, phone: bool, width: f64) {
        let button = if phone {
            NARROW_WINDOW_BUTTON
        } else {
            WINDOW_BUTTON
        };
        for id in [ids!(reload), ids!(minimize), ids!(maximize), ids!(close)] {
            self.view
                .zt_button(cx, id)
                .update(cx, |shown| shown.set_width(button));
        }
        // A phone keeps the bell in the account menu, so the symbol search keeps its room.
        self.view.widget(cx, ids!(bell)).set_visible(cx, !phone);
        self.view
            .widget(cx, ids!(ai_button))
            .set_visible(cx, !phone);
        // Optional plugin button sits beside the guide; a phone finds compact items in the menu.
        let show_plugin = !phone && self.plugin_button.is_some();
        self.view
            .widget(cx, ids!(plugin_button))
            .set_visible(cx, show_plugin);
        let mut taken = PHONE_EDGES + PHONE_PARTS.iter().map(|(_, width)| width).sum::<f64>();
        if phone {
            // A phone's bar is too short for the logo: its room goes to the rest.
            taken -= 32.0;
            self.view.widget(cx, ids!(brand)).set_visible(cx, false);
        }
        if OWN_WINDOW {
            taken += button * 3.0;
        } else {
            // This one belongs to the window block.
            taken -= 32.0;
        }
        for (id, part) in PHONE_PARTS {
            if phone && *id == [live_id!(brand)] {
                continue;
            }
            let fits = !phone || taken <= width;
            if !fits {
                taken -= part;
            }
            // The page list is the phone's form of the segments.
            // On a phone the guide waits in the settings menu instead.
            // The workspaces, tabs, symbol search, guide and accounts belong to the chart.
            let chart_part = [
                ids!(workspaces),
                ids!(tabs),
                ids!(search),
                ids!(tour),
                ids!(accounts),
            ]
            .iter()
            .any(|part| part[..] == id[..]);
            let shown = fits
                && (self.page == Page::Chart || !chart_part)
                && (phone || *id != [live_id!(pages)])
                && (!phone || *id != [live_id!(tour)])
                && (self.account.is_none() || *id != [live_id!(sign_in)]);
            self.view.widget(cx, id).set_visible(cx, shown);
            if *id == [live_id!(search)] {
                self.view.widget(cx, ids!(filler)).set_visible(cx, !shown);
            }
        }
    }

    /// The search box, or only its icon when there is no room for a word.
    fn show_search(&mut self, cx: &mut Cx, width: f64) {
        let named = width >= MIN_SEARCH;
        let label = self.locale.text(Message::SearchSymbols);
        let button = self.view.zt_button(cx, ids!(search));
        button.set_text(cx, if named { label } else { "" });
        if let Some(mut button) = button.borrow_mut() {
            button.set_width(width.max(28.0));
            if cfg!(target_os = "android") {
                button.hint.clear();
            }
            button.padding_x = if named { 8.0 } else { 7.0 };
        };
    }

    /// Everything but the tab row has a size of its own, known once it was drawn.
    fn measure(&mut self, cx: &mut Cx2d, bar: Rect) {
        let edge = |rect: Rect| rect.pos.x + rect.size.x;
        let left = edge(self.view.widget(cx, ids!(workspaces)).area().rect(cx)) - bar.pos.x;
        let phone = own_room(self.width) < PHONE_WIDTH;
        let gap = if phone { 4.0 } else { 6.0 };
        let actions = self.view.view(cx, ids!(actions)).area().rect(cx).size.x;
        let mut taken = left + gap * 2.0 + actions;
        if phone {
            // "+" keeps its size; the search box among the actions takes the room.
            let tabs = self.view.widget(cx, ids!(tabs)).area().rect(cx);
            let search = self.view.widget(cx, ids!(search)).area().rect(cx);
            taken += tabs.size.x - search.size.x;
        } else {
            taken -= FOOT;
        }
        taken += if OWN_WINDOW {
            gap + self
                .view
                .widget(cx, ids!(window_tools))
                .area()
                .rect(cx)
                .size
                .x
        } else {
            8.0
        };
        if (taken - self.taken).abs() > 0.5 {
            self.taken = taken;
            self.remeasure = cx.new_next_frame();
        }
    }

    fn fill_menus(&mut self, cx: &mut Cx) {
        let text = |message| self.locale.text(message);
        let pages = Page::LIVE
            .map(|page| {
                let item =
                    MenuItem::new(LiveId(page as u64 + 1), page.icon(), text(page.message()));
                MenuEntry::Row(MenuItem {
                    active: page == self.page,
                    ..item.trailing(Trailing::Check)
                })
            })
            .to_vec();

        // Without tabs in the bar, this list is also where they are closed.
        let compact = own_room(self.width) < PHONE_WIDTH;
        let wanted = self.filter.to_lowercase();
        let mut entries = vec![MenuEntry::Heading(text(Message::OpenTabs).into())];
        for (index, (id, name, detail)) in self.open.iter().enumerate() {
            if name.to_lowercase().contains(&wanted) {
                entries.push(MenuEntry::Row(MenuItem {
                    detail: detail.clone(),
                    active: index == self.active,
                    trailing: Trailing::Bar,
                    side: if compact { Side::Close } else { Side::None },
                    ..MenuItem::new(LiveId(id.0), Icon::Layers, name.clone())
                }));
            }
        }
        if entries.len() == 1 {
            entries = vec![MenuEntry::Heading(text(Message::NoTabFound).into())];
        }
        let item = |id, icon, message| MenuItem::new(id, icon, text(message));
        entries.extend([
            MenuEntry::Separator,
            MenuEntry::Row(item(live_id!(new), Icon::Plus, Message::NewLayout)),
            MenuEntry::Row(item(live_id!(open), Icon::FolderOpen, Message::OpenLayout)),
            MenuEntry::Separator,
            MenuEntry::Row(item(live_id!(save), Icon::Save, Message::SaveTemplate)),
            MenuEntry::Row(item(live_id!(saved), Icon::Layers, Message::SavedTemplates)),
            MenuEntry::Separator,
            MenuEntry::Grid(vec![
                item(live_id!(import), Icon::Upload, Message::ImportTemplate),
                item(live_id!(export), Icon::Download, Message::ExportTemplate),
                item(live_id!(rename), Icon::Pencil, Message::Rename),
                item(live_id!(copy), Icon::Restore, Message::SaveCopy),
            ]),
        ]);

        // The same accounts as the bottom panel's switch, in a list like the theme's; below
        // it what the chosen one offers: paper resets its balance.
        let accounts: Vec<MenuEntry> = self
            .trade_accounts
            .iter()
            .map(|(id, name, chosen)| {
                MenuEntry::Row(MenuItem {
                    active: *chosen,
                    ..MenuItem::new(*id, Icon::None, name.as_str()).trailing(Trailing::Check)
                })
            })
            .collect();
        let on_paper = self
            .trade_accounts
            .iter()
            .any(|(id, _, chosen)| *chosen && *id == live_id!(paper));
        let mut top = Vec::new();
        if on_paper {
            top.push(MenuEntry::Row(item(
                live_id!(reset_paper),
                Icon::Undo,
                Message::ResetPaper,
            )));
        }
        top.push(MenuEntry::Separator);
        let more =
            |id, icon, message| MenuEntry::Row(item(id, icon, message).trailing(Trailing::Chevron));
        let mut bottom = vec![
            more(live_id!(shortcuts), Icon::Zap, Message::KeyboardShortcuts),
            more(live_id!(quick_ring), Icon::Crosshair, Message::QuickRing),
            more(live_id!(telegram), Icon::Send, Message::TelegramAlerts),
            more(live_id!(zoni_ai), Icon::Agent, Message::ZoniAi),
        ];
        if let Some(on) = self.app_notices {
            let row = item(live_id!(app_notices), Icon::Bell, Message::AppNotifications);
            bottom.push(MenuEntry::Row(row.trailing(Trailing::Switch(on))));
        }
        if OTHER_PAGES {
            bottom.extend([
                more(live_id!(portfolio), Icon::Wallet, Message::PortfolioLink),
                more(live_id!(agent), Icon::Agent, Message::AgentLink),
            ]);
        }
        // Wider screens have the "?" in the bar; a phone keeps the guide here, last
        // before signing out.
        if compact {
            let notices = item(live_id!(notices), Icon::Bell, Message::Notifications);
            let notices = if self.unread > 0 {
                notices.trailing(Trailing::Pill(self.unread.to_string()))
            } else {
                notices.trailing(Trailing::Chevron)
            };
            bottom.insert(0, MenuEntry::Row(notices));
            bottom.push(more(live_id!(tour), Icon::Help, Message::TourOpen));
        }
        if compact {
            for entry in &self.plugin_menu_items {
                if entry.compact_only {
                    let row_id = LiveId::from_str(&format!("plugin:{}", entry.id));
                    bottom.push(MenuEntry::Row(
                        MenuItem::new(row_id, entry.icon, entry.label.clone())
                            .trailing(Trailing::Chevron),
                    ));
                }
            }
        }
        if self.account.is_some() {
            bottom.push(MenuEntry::Separator);
            for entry in &self.plugin_menu_items {
                if !entry.compact_only {
                    let row_id = LiveId::from_str(&format!("plugin:{}", entry.id));
                    bottom.push(MenuEntry::Row(MenuItem {
                        danger: entry.danger,
                        ..MenuItem::new(row_id, entry.icon, entry.label.clone())
                    }));
                }
            }
            bottom.push(MenuEntry::Row(MenuItem {
                danger: true,
                ..item(live_id!(sign_out), Icon::SignOut, Message::SignOut)
            }));
        }
        let choice = |id, label: &str, active| {
            MenuEntry::Row(MenuItem {
                active,
                ..MenuItem::new(id, Icon::None, label).trailing(Trailing::Check)
            })
        };
        let dark = self.theme == Theme::Dark;
        let themes = vec![
            choice(live_id!(light), text(Message::Light), !dark),
            choice(live_id!(dark), text(Message::Dark), dark),
        ];
        let vietnamese = self.locale == Locale::Vi;
        let languages = vec![
            choice(live_id!(vi), "Tiếng Việt", vietnamese),
            choice(live_id!(en), "English", !vietnamese),
        ];
        let lists: [(&[LiveId], Vec<MenuEntry>); 7] = [
            (ids!(account_select.menu), accounts),
            (ids!(pages_menu), pages),
            (ids!(workspaces_menu), entries),
            (ids!(settings_top), top),
            (ids!(settings_bottom), bottom),
            (ids!(theme_select.menu), themes),
            (ids!(language_select.menu), languages),
        ];
        for (id, entries) in lists {
            self.view.zt_menu(cx, id).set_entries(cx, entries);
        }
    }

    fn fill_texts(&mut self, cx: &mut Cx) {
        let locale = self.locale;
        let text = |message| locale.text(message);
        for (id, page) in [
            (ids!(page_chart), Page::Chart),
            (ids!(page_market_map), Page::MarketMap),
            (ids!(page_news), Page::News),
            (ids!(page_portfolio), Page::Portfolio),
            (ids!(page_strategies), Page::Strategies),
            (ids!(page_agent), Page::Agent),
        ] {
            let button = self.view.zt_button(cx, id);
            button.set_tooltip(cx, text(page.message()));
            button.set_active(cx, page == self.page);
        }
        for (id, tooltip) in [
            (ids!(pages_button), Message::Pages),
            (ids!(workspaces_button), Message::WorkspaceMenu),
            (ids!(search), Message::SearchSymbols),
            (ids!(accounts), Message::Accounts),
            (ids!(tour), Message::TourOpen),
            (ids!(ai_button), Message::ZoniAi),
            (ids!(settings_button), Message::Settings),
            (ids!(sign_in), Message::SignIn),
            (ids!(reload), Message::ReloadApp),
            (ids!(update), Message::UpdateApp),
        ] {
            self.view.zt_button(cx, id).set_tooltip(cx, text(tooltip));
        }
        let page = self.page;
        let pages = self.view.zt_button(cx, ids!(pages_button));
        pages.update(cx, |button| button.icon = page.icon());
        let count = self.open.len().to_string();
        let button = self.view.zt_button(cx, ids!(workspaces_button));
        button.set_text(cx, &count);
        let theme = match self.theme {
            Theme::Dark => Message::Dark,
            Theme::Light => Message::Light,
        };
        let language = match self.locale {
            Locale::Vi => "Tiếng Việt",
            Locale::En => "English",
        };
        // The chosen account, without its server: the list beside it has the whole name.
        let chosen_account = self
            .trade_accounts
            .iter()
            .find(|one| one.2)
            .map(|one| one.1.split(" (").next().unwrap_or(&one.1).to_string())
            .unwrap_or_default();
        let accent_hex = self.accent.unwrap_or(ACCENTS[0].1);
        let accent_text = accent_name(self.accent)
            .map(str::to_string)
            .unwrap_or_else(|| format!("#{accent_hex:06X}"));
        for (id, value) in [
            (ids!(account_select.trigger_button), chosen_account.as_str()),
            (ids!(theme_select.trigger_button), text(theme)),
            (ids!(language_select.trigger_button), language),
            (ids!(accent_select.trigger_button), accent_text.as_str()),
        ] {
            self.view.zt_button(cx, id).set_text(cx, value);
        }
        self.view
            .zt_button(cx, ids!(accent_select.trigger_button))
            .update(cx, |button| button.tint = Some(rgb(accent_hex)));
        let accent_content = self.view.popover(cx, ids!(accent_select)).content();
        accent_content
            .zt_colour_picker(cx, ids!(accent_picker))
            .show(cx, accent_hex);
        accent_content
            .zt_accent_presets(cx, ids!(accent_presets))
            .show(cx, self.accent);
        for (id, message) in [
            (ids!(accent_reset), Message::AccentReset),
            (ids!(accent_heading), Message::Appearance),
            (ids!(accent_presets_label), Message::AccentPresets),
            (ids!(accent_custom_label), Message::AccentCustom),
            (ids!(scale_heading), Message::InterfaceSize),
        ] {
            accent_content.widget(cx, id).set_text(cx, text(message));
        }
        let auto = accent_content.zt_button(cx, ids!(scale_auto));
        auto.set_text(cx, text(Message::SizeAuto));
        auto.set_active(cx, self.scale == UiScale::Auto);
        for (id, percent) in scale_buttons() {
            let button = accent_content.zt_button(cx, id);
            button.set_text(cx, &format!("{percent}%"));
            button.set_active(cx, self.scale == UiScale::Percent(percent));
        }
        for (id, message) in [
            (ids!(account_mode_label), Message::TradingAccount),
            (ids!(theme_label), Message::ColourMode),
            (ids!(language_label), Message::LanguageLabel),
            (ids!(accent_label), Message::Appearance),
        ] {
            self.view.widget(cx, id).set_text(cx, text(message));
        }
        self.view
            .zt_input(cx, ids!(find.input))
            .set_placeholder(cx, text(Message::SearchLayouts));
        let account = self.account.as_ref();
        self.view
            .widget(cx, ids!(account))
            .set_visible(cx, account.is_some());
        self.view
            .widget(cx, ids!(sign_in))
            .set_visible(cx, account.is_none());
        let initials = account.map(Account::initials).unwrap_or_default();
        let email = account.map_or("", |account| account.email.as_str());
        for (id, value) in [
            (ids!(account_initials), initials.as_str()),
            (ids!(account_email), email),
            (ids!(account_note), text(Message::Settings)),
        ] {
            self.view.widget(cx, id).set_text(cx, value);
        }
        let button = self.view.zt_button(cx, ids!(settings_button));
        button.set_text(cx, &initials);
        let signed_in = account.is_some();
        button.update(cx, |button| {
            (button.variant, button.icon) = if signed_in {
                (ButtonVariant::Soft, Icon::None)
            } else {
                (ButtonVariant::Ghost, Icon::Sliders)
            };
            (button.radius, button.disc) = if signed_in { (14.0, 22.0) } else { (6.0, 0.0) };
            button.size = 9.0;
        });
        let (problem, fix) = match self.sync {
            SyncState::Offline => (Some(Message::SyncOffline), Message::Retry),
            SyncState::Conflict => (Some(Message::SyncConflict), Message::SaveCopyAndSync),
            _ => (None, Message::Retry),
        };
        self.view
            .widget(cx, ids!(sync_notice))
            .set_visible(cx, problem.is_some());
        let problem = problem.map_or("", text);
        self.view.widget(cx, ids!(sync_text)).set_text(cx, problem);
        self.view
            .zt_button(cx, ids!(sync_fix))
            .set_text(cx, text(fix));
    }

    fn close_popovers(&self, cx: &mut Cx) {
        for id in [ids!(pages), ids!(workspaces), ids!(settings)] {
            self.view.popover(cx, id).close(cx);
        }
    }

    fn pick_workspace_entry(&mut self, cx: &mut Cx, id: LiveId) {
        let action = match id {
            live_id!(new) => NavAction::AddTab,
            live_id!(copy) => NavAction::CopyTab,
            live_id!(open) => NavAction::OpenLayouts,
            live_id!(save) => NavAction::SaveTemplate,
            live_id!(saved) => NavAction::OpenTemplates,
            live_id!(import) => NavAction::ImportTemplate,
            live_id!(export) => NavAction::ExportTemplate,
            live_id!(rename) => {
                if own_room(self.width) < PHONE_WIDTH {
                    self.rename_in_menu(cx);
                } else {
                    let tabs = self.view.workspace_tabs(cx, ids!(tabs));
                    tabs.rename_active(cx);
                }
                return;
            }
            LiveId(tab) => NavAction::SelectTab(WorkspaceId(tab)),
        };
        self.report(cx, action);
    }

    /// Without tabs the new name is typed at the top of the menu.
    fn rename_in_menu(&mut self, cx: &mut Cx) {
        let Some((_, name, _)) = self.open.get(self.active).cloned() else {
            return;
        };
        self.renaming = true;
        self.show_find(cx, &name);
        self.view.zt_input(cx, ids!(find.input)).edit(cx);
    }

    fn show_find(&mut self, cx: &mut Cx, text: &str) {
        let icon = if self.renaming {
            Icon::Pencil
        } else {
            Icon::Search
        };
        self.view.zt_icon(cx, ids!(find.icon)).set_icon(cx, icon);
        self.view.widget(cx, ids!(find.input)).set_text(cx, text);
    }

    fn pick_setting(&self, id: LiveId) -> NavAction {
        match id {
            live_id!(light) => NavAction::Theme(Theme::Light),
            live_id!(dark) => NavAction::Theme(Theme::Dark),
            live_id!(vi) => NavAction::Locale(Locale::Vi),
            live_id!(en) => NavAction::Locale(Locale::En),
            live_id!(portfolio) => NavAction::Page(Page::Portfolio),
            live_id!(agent) => NavAction::Page(Page::Agent),
            id if self.trade_accounts.iter().any(|one| one.0 == id) => NavAction::TradeAccount(id),
            live_id!(reset_paper) => NavAction::ResetPaper,
            live_id!(sign_out) => NavAction::SignOut,
            live_id!(telegram) => NavAction::Telegram,
            live_id!(zoni_ai) => NavAction::Assistant,
            live_id!(app_notices) => NavAction::AppNotices,
            live_id!(shortcuts) => NavAction::Shortcuts,
            live_id!(quick_ring) => NavAction::QuickRing,
            live_id!(tour) => NavAction::Tour,
            live_id!(notices) => NavAction::OpenNotices,
            other => {
                if let Some(entry) = self
                    .plugin_menu_items
                    .iter()
                    .find(|one| LiveId::from_str(&format!("plugin:{}", one.id)) == other)
                {
                    NavAction::PluginAction(entry.id.clone())
                } else {
                    NavAction::None
                }
            }
        }
    }

    fn handle_menus(&mut self, cx: &mut Cx, actions: &Actions) {
        let popovers: [[&[LiveId]; 3]; 6] = [
            [
                ids!(account_select),
                ids!(account_select.trigger_button),
                ids!(account_select.menu),
            ],
            [ids!(pages), ids!(pages_button), ids!(pages_menu)],
            [
                ids!(workspaces),
                ids!(workspaces_button),
                ids!(workspaces_menu),
            ],
            [ids!(settings), ids!(settings_button), ids!(settings_top)],
            [
                ids!(theme_select),
                ids!(theme_select.trigger_button),
                ids!(theme_select.menu),
            ],
            [
                ids!(language_select),
                ids!(language_select.trigger_button),
                ids!(language_select.menu),
            ],
        ];
        for [popover, button, menu] in popovers {
            let popover = self.view.popover(cx, popover);
            let button = self.view.zt_button(cx, button);
            if button.clicked_by_key(actions) {
                popover.toggle(cx);
            }
            if popover.opened(actions) {
                self.view.zt_menu(cx, menu).focus(cx);
                button.set_open(cx, true);
            }
            if popover.closed(actions) || popover.dismissed(actions) {
                button.set_open(cx, false);
                if self.renaming || !self.filter.is_empty() {
                    self.renaming = false;
                    self.filter.clear();
                    self.show_find(cx, "");
                    self.fill_menus(cx);
                }
            }
        }
        if let Some(id) = self.view.zt_menu(cx, ids!(pages_menu)).selected(actions) {
            self.close_popovers(cx);
            let idx = (id.0 as usize).saturating_sub(1);
            let page = Page::LIVE.get(idx).copied().unwrap_or(Page::Chart);
            self.report(cx, NavAction::Page(page));
        }
        if let Some(id) = self
            .view
            .zt_menu(cx, ids!(workspaces_menu))
            .selected(actions)
        {
            let rename = id == live_id!(rename) && own_room(self.width) < PHONE_WIDTH;
            if !rename {
                self.close_popovers(cx);
            }
            self.pick_workspace_entry(cx, id);
        }
        if let Some(LiveId(tab)) = self.view.zt_menu(cx, ids!(workspaces_menu)).side(actions) {
            self.report(cx, NavAction::CloseTab(WorkspaceId(tab)));
        }
        if let Some(id) = self
            .view
            .zt_menu(cx, ids!(account_select.menu))
            .selected(actions)
        {
            self.view.popover(cx, ids!(account_select)).close(cx);
            self.close_popovers(cx);
            self.report(cx, self.pick_setting(id));
        }
        for menu in [ids!(theme_select.menu), ids!(language_select.menu)] {
            if let Some(id) = self.view.zt_menu(cx, menu).selected(actions) {
                self.view.popover(cx, ids!(theme_select)).close(cx);
                self.view.popover(cx, ids!(language_select)).close(cx);
                self.report(cx, self.pick_setting(id));
            }
        }
        let accent_pop = self.view.popover(cx, ids!(accent_select));
        let accent_content = accent_pop.content();
        if let Some(colour) = accent_content
            .zt_colour_picker(cx, ids!(accent_picker))
            .changed(actions)
        {
            self.accent = Some(colour);
            self.fill_texts(cx);
            self.report(cx, NavAction::Accent(Some(colour)));
        }
        if let Some(colour) = accent_content
            .zt_accent_presets(cx, ids!(accent_presets))
            .picked(actions)
        {
            // The default preset is the theme's own accent.
            let colour = (colour != ACCENTS[0].1).then_some(colour);
            self.accent = colour;
            self.fill_texts(cx);
            self.report(cx, NavAction::Accent(colour));
        }
        if accent_content
            .zt_button(cx, ids!(accent_reset))
            .clicked(actions)
        {
            self.accent = None;
            accent_pop.close(cx);
            self.fill_texts(cx);
            self.report(cx, NavAction::Accent(None));
        }
        let mut picked = accent_content
            .zt_button(cx, ids!(scale_auto))
            .clicked(actions)
            .then_some(UiScale::Auto);
        for (id, percent) in scale_buttons() {
            if accent_content.zt_button(cx, id).clicked(actions) {
                picked = Some(UiScale::Percent(percent));
            }
        }
        if let Some(scale) = picked {
            self.scale = scale;
            self.fill_texts(cx);
            self.report(cx, NavAction::UiScale(scale));
        }
        for menu in [ids!(settings_top), ids!(settings_bottom)] {
            if let Some(id) = self.view.zt_menu(cx, menu).selected(actions) {
                self.close_popovers(cx);
                self.report(cx, self.pick_setting(id));
            }
        }
        let find = self.view.zt_input(cx, ids!(find.input)).widget_uid();
        for action in actions.filter_widget_actions_cast::<TextInputAction>(find) {
            match action {
                TextInputAction::Changed(text) if !self.renaming => {
                    self.filter = text;
                    self.fill_menus(cx);
                }
                TextInputAction::Returned(name, _) if self.renaming => {
                    if let Some((id, ..)) = self.open.get(self.active) {
                        self.report(cx, NavAction::RenameTab(*id, name));
                    }
                    self.close_popovers(cx);
                }
                _ => {}
            }
        }
    }

    fn handle_buttons(&mut self, cx: &mut Cx, actions: &Actions) {
        let bell = self.view.popover(cx, ids!(bell));
        if bell.opened(actions) {
            self.report(cx, NavAction::NoticesSeen);
        }
        if let Some(id) = self.view.zt_notices(cx, ids!(notice_list)).closed(actions) {
            self.report(cx, NavAction::NoticeRemoved(id));
        }
        for (id, action) in [
            (ids!(page_chart), NavAction::Page(Page::Chart)),
            (ids!(page_market_map), NavAction::Page(Page::MarketMap)),
            (ids!(page_news), NavAction::Page(Page::News)),
            (ids!(page_portfolio), NavAction::Page(Page::Portfolio)),
            (ids!(page_strategies), NavAction::Page(Page::Strategies)),
            (ids!(page_agent), NavAction::Page(Page::Agent)),
            (ids!(search), NavAction::Search),
            (ids!(sync_fix), NavAction::FixSync),
            (ids!(accounts), NavAction::Connections),
            (ids!(tour), NavAction::Tour),
            (ids!(ai_button), NavAction::Assistant),
            (ids!(sign_in), NavAction::SignIn),
            (ids!(reload), NavAction::Reload),
            (ids!(update), NavAction::Update),
            (ids!(bell_clear), NavAction::NoticesCleared),
            (ids!(minimize), NavAction::Minimize),
            (ids!(maximize), NavAction::ToggleMaximize),
            (ids!(close), NavAction::Close),
        ] {
            if self.view.zt_button(cx, id).clicked(actions) {
                if matches!(action, NavAction::FixSync) {
                    self.close_popovers(cx);
                }
                self.report(cx, action);
            }
        }
        if self
            .view
            .zt_button(cx, ids!(plugin_button))
            .clicked(actions)
        {
            if let Some(button) = &self.plugin_button {
                self.report(cx, NavAction::PluginAction(button.id.clone()));
            }
        }
        let tabs = self.view.workspace_tabs(cx, ids!(tabs));
        if let Some(action) = tabs.action(actions) {
            let action = match action {
                TabsAction::Select(id) => NavAction::SelectTab(id),
                TabsAction::Close(id) => NavAction::CloseTab(id),
                TabsAction::Rename(id, name) => NavAction::RenameTab(id, name),
                TabsAction::Step(offset) => NavAction::StepTab(offset),
                TabsAction::Add => NavAction::AddTab,
                TabsAction::None => NavAction::None,
            };
            self.report(cx, action);
        }
    }
}

impl Widget for Navbar {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        if self.remeasure.is_event(event).is_some() {
            self.view.redraw(cx);
        }
        self.view.handle_event(cx, event, scope);
        match event {
            Event::Actions(actions) => {
                self.handle_menus(cx, actions);
                self.handle_buttons(cx, actions);
            }
            Event::KeyDown(key) if !key.is_repeat => {
                let command = key.modifiers.control || key.modifiers.logo;
                let pressed = crate::features::shortcuts::chord_of(key);
                let search = match (&self.search_keys, &pressed) {
                    (Some(keys), Some(one)) => keys.contains(one),
                    (None, _) => command && key.key_code == KeyCode::KeyK,
                    _ => false,
                };
                if search {
                    return self.report(cx, NavAction::Search);
                }
                match key.key_code {
                    KeyCode::F5 => self.report(cx, NavAction::Reload),
                    KeyCode::KeyR if command => self.report(cx, NavAction::Reload),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        // The appearance panel is about 750 tall: a lower window (or a larger interface size)
        // scrolls it instead of cutting its end off. The popover keeps itself inside the window.
        let tall = cx.current_pass_size().y;
        let content = self.view.popover(cx, ids!(accent_select)).content();
        if let Some(mut scroll) = content.view(cx, ids!(accent_scroll)).borrow_mut() {
            scroll.walk.height = Size::fit();
            scroll.walk.max_height = Some(FitBound::Abs((tall - 48.0).max(240.0)));
        }
        let width = cx.peek_walk_turtle(walk).size.x;
        self.arrange(cx, width);
        self.view.draw_walk_all(cx, scope, walk);
        let bar = self.view.area().rect(cx);
        self.measure(cx, bar);
        DrawStep::done()
    }
}

impl NavbarRef {
    /// The keys that open the symbol search, as chosen in Keyboard shortcuts.
    pub fn set_search_keys(&self, keys: Vec<zt_application::preferences::shortcuts::Chord>) {
        if let Some(mut inner) = self.borrow_mut() {
            inner.search_keys = Some(keys);
        }
    }

    /// A tab is being given a new name.
    pub fn is_typing(&self, cx: &Cx) -> bool {
        self.borrow()
            .is_some_and(|bar| bar.view.workspace_tabs(cx, ids!(tabs)).is_renaming())
    }

    pub fn show(&self, cx: &mut Cx, state: &NavState) {
        let Some(mut bar) = self.borrow_mut() else {
            return;
        };
        if bar.page != state.page {
            // The chart's own parts come and go with the page.
            bar.width = f64::NAN;
        }
        bar.page = state.page;
        bar.theme = state.theme;
        bar.locale = state.locale;
        bar.accent = state.accent;
        bar.scale = state.scale;
        bar.trade_accounts.clone_from(&state.trade_accounts);
        bar.quick_bar = state.quick_bar;
        let signed = state.account.is_some();
        if bar.account.is_some() != signed {
            // The support button depends on being signed in: lay the bar out again.
            bar.width = 0.0;
        }
        bar.account = state.account.cloned();
        bar.sync = state.workspaces.state();
        let workspaces = state.workspaces.tabs();
        let open = workspaces.open();
        let states = open.iter().map(|one| match bar.sync {
            // Only an edit waits for the problem to be solved.
            SyncState::Offline | SyncState::Conflict if !one.dirty => SyncState::Saved,
            SyncState::Saved if one.dirty => SyncState::Saving,
            state => state,
        });
        let states = states.collect();
        bar.open = open
            .iter()
            .map(|workspace| {
                let symbol = match workspace.symbol.as_str() {
                    "" => state.symbol,
                    symbol => symbol,
                };
                let timeframe = workspace.timeframe.as_str();
                let detail = format!("{} · {timeframe}", short_name(symbol));
                (workspace.id, workspace.name.clone(), detail)
            })
            .collect();
        let active = workspaces.active().id;
        bar.active = open
            .iter()
            .position(|one| one.id == active)
            .unwrap_or_default();
        let tabs = bar
            .open
            .iter()
            .map(|(id, name, _)| (*id, name.clone()))
            .collect();
        let row = bar.view.workspace_tabs(cx, ids!(tabs));
        row.set_tabs(cx, tabs, bar.active);
        row.set_states(cx, states, state.locale);
        let dark = state.theme == Theme::Dark;
        bar.view.image(cx, ids!(logo_dark)).set_visible(cx, dark);
        bar.view.image(cx, ids!(logo_light)).set_visible(cx, !dark);
        bar.fill_texts(cx);
        bar.fill_menus(cx);
        // The texts that depend on the width are set with the layout.
        bar.width = 0.0;
        bar.redraw(cx);
    }

    /// Sets the optional navbar button and account menu entries contributed by a `HostPlugin`.
    pub fn set_plugin_items(
        &self,
        cx: &mut Cx,
        button: Option<crate::plugin::PluginNavButton>,
        items: Vec<crate::plugin::PluginMenuItem>,
    ) {
        if let Some(mut bar) = self.borrow_mut() {
            if bar.plugin_button != button || bar.plugin_menu_items != items {
                bar.plugin_button = button;
                bar.plugin_menu_items = items;
                if let Some(btn) = bar.plugin_button.clone() {
                    let widget = bar.view.zt_button(cx, ids!(plugin_button));
                    widget.update(cx, |shown| shown.icon = btn.icon);
                    widget.set_tooltip(cx, &btn.tooltip);
                }
                bar.fill_menus(cx);
                // Re-run layout so the plugin button visibility updates with the current width.
                bar.width = 0.0;
                bar.redraw(cx);
            }
        }
    }

    /// The switch of the app's own notifications; `None` hides it.
    pub fn show_app_notices(&self, cx: &mut Cx, on: Option<bool>) {
        if let Some(mut bar) = self.borrow_mut() {
            if bar.app_notices != on {
                bar.app_notices = on;
                bar.fill_menus(cx);
            }
        }
    }

    pub fn show_notices(&self, cx: &mut Cx, items: Vec<Notice>, unread: usize, locale: Locale) {
        if let Some(mut bar) = self.borrow_mut() {
            bar.unread = unread;
        }
        if let Some(bar) = self.borrow() {
            let vi = locale == Locale::Vi;
            let words = |en: &'static str, vi_text: &'static str| if vi { vi_text } else { en };
            bar.view
                .widget(cx, ids!(bell_badge))
                .set_visible(cx, unread > 0);
            let count = if unread > 9 {
                "9+".to_string()
            } else {
                unread.to_string()
            };
            bar.view.widget(cx, ids!(bell_count)).set_text(cx, &count);
            bar.view
                .zt_button(cx, ids!(bell_button))
                .set_tooltip(cx, words("Notifications", "Thông báo"));
            bar.view
                .widget(cx, ids!(bell_title))
                .set_text(cx, words("Notifications", "Thông báo"));
            let clear = bar.view.zt_button(cx, ids!(bell_clear));
            clear.set_text(cx, words("Clear", "Xoá hết"));
            bar.view
                .widget(cx, ids!(bell_clear))
                .set_visible(cx, !items.is_empty());
            // A long history scrolls instead of growing past the window.
            if let Some(mut scroll) = bar.view.view(cx, ids!(bell_scroll)).borrow_mut() {
                scroll.walk.height = if items.len() > 5 {
                    Size::Fixed(420.0)
                } else {
                    Size::fit()
                };
            }
            let empty = words(
                "No notifications in this session",
                "Chưa có thông báo nào trong phiên này",
            );
            bar.view
                .zt_notices(cx, ids!(notice_list))
                .set_list(cx, items, empty);
            bar.view.widget(cx, ids!(bar)).redraw(cx);
        }
    }

    /// The update button: shown while the server offers a newer build.
    pub fn show_update(&self, cx: &mut Cx, available: bool, installing: bool, locale: Locale) {
        if let Some(bar) = self.borrow() {
            bar.view
                .widget(cx, ids!(update_box))
                .set_visible(cx, available);
            let button = bar.view.zt_button(cx, ids!(update));
            let tip = if installing {
                Message::UpdateInstalling
            } else {
                Message::UpdateApp
            };
            button.set_tooltip(cx, locale.text(tip));
            bar.view.widget(cx, ids!(bar)).redraw(cx);
        }
    }

    pub fn show_maximized(&self, cx: &mut Cx, maximized: bool) {
        if let Some(bar) = self.borrow() {
            let icon = if maximized {
                Icon::Restore
            } else {
                Icon::Maximize
            };
            let button = bar.view.zt_button(cx, ids!(maximize));
            button.update(cx, |button| button.icon = icon);
        }
    }

    /// The free part of the bar drags the window. While a popover is open the whole bar takes
    /// presses, so one beside it closes it.
    pub fn drag_region(&self, cx: &mut Cx) -> Option<(WidgetRef, Vec<WidgetRef>)> {
        let bar = self.borrow()?;
        let whole = bar.view.widget(cx, ids!(bar));
        let mut clients: Vec<WidgetRef> = [
            ids!(segments),
            ids!(pages),
            ids!(workspaces),
            ids!(tabs),
            ids!(search),
            ids!(tour),
            ids!(plugin_button),
            ids!(update_box),
            ids!(ai_button),
            ids!(bell),
            ids!(accounts),
            ids!(settings),
            ids!(sign_in),
            ids!(window_tools),
        ]
        .into_iter()
        .map(|id| bar.view.widget(cx, id))
        .collect();
        let open = [ids!(pages), ids!(workspaces), ids!(settings)]
            .into_iter()
            .any(|id| bar.view.popover(cx, id).is_open());
        if open {
            clients.push(whole.clone());
        }
        Some((whole, clients))
    }

    pub fn actions(&self, actions: &Actions) -> Vec<NavAction> {
        actions
            .filter_widget_actions_cast::<NavAction>(self.widget_uid())
            .filter(|action| *action != NavAction::None)
            .collect()
    }
}

/// The fixed sizes' buttons in the appearance popover.
fn scale_buttons() -> [(&'static [LiveId], u16); 4] {
    let ids: [&'static [LiveId]; 4] = [
        ids!(scale_100),
        ids!(scale_110),
        ids!(scale_125),
        ids!(scale_150),
    ];
    [
        (ids[0], CHOICES[0]),
        (ids[1], CHOICES[1]),
        (ids[2], CHOICES[2]),
        (ids[3], CHOICES[3]),
    ]
}
