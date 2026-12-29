//! The pages beside the chart: Portfolio, Strategies and AI Agent, ported from the web's
//! pages of the same names as layout only. Nothing here talks to Core yet: every table is
//! empty, choices and typed text stay on the page, and the other buttons only say so.
use crate::features::navbar::Page;
use crate::i18n::Locale;
use makepad_widgets::*;
use std::collections::HashMap;
use zt_ui::components::{
    Block, Icon, MenuEntry, MenuItem, Press, SheetAction, Tone, ZtChoice, ZtLabelWidgetExt,
    ZtMenuWidgetExt, ZtSheetWidgetExt, ZtStripWidgetExt,
};

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.HubPageBase = #(HubPage::register_widget(vm))
        mod.widgets.HubPage = set_type_default() do mod.widgets.HubPageBase{
            width: Fill height: Fill
            flow: Right
            side := ZtPanel{
                width: 206 height: Fill
                flow: Down
                padding: Inset{top: 12 left: 8 right: 8}
                surface: Surface.Bar
                edges: Inset{right: 1}
                page_title := ZtLabel{ width: Fill margin: Inset{left: 8 bottom: 8} size: 10 weight: Weight.Semibold tone: Tone.Muted }
                sections := ZtMenu{ row_height: 34 row_gap: 4 size: 12 }
            }
            View{
                width: Fill height: Fill
                flow: Down
                padding: Inset{top: 14 left: 20 right: 20}
                tabs_row := View{
                    visible: false
                    width: Fill height: Fit
                    margin: Inset{bottom: 10}
                    tabs := ZtStrip{ height: 30 size: 11 }
                }
                title := ZtLabel{ width: Fill size: 16 weight: Weight.Semibold }
                note := ZtLabel{ width: Fill wrap: true size: 11 tone: Tone.Muted margin: Inset{top: 4 bottom: 12} }
                sheet := ZtSheet{}
            }
        }
    }
}
use dsl::script_mod as hub_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    hub_script_mod(vm);
}

/// Below this width the section list becomes a row of tabs.
const NARROW: f64 = 720.0;

/// The sections of each page: (id, icon).
fn sections(page: Page) -> &'static [(&'static str, Icon)] {
    match page {
        Page::Portfolio => &[
            ("p.overview", Icon::PieChart),
            ("p.holdings", Icon::Wallet),
            ("p.accounts", Icon::Users),
            ("p.vault", Icon::Lock),
        ],
        Page::Strategies => &[
            ("s.list", Icon::List),
            ("s.backtest", Icon::History),
            ("s.runtime", Icon::Activity),
            ("s.compare", Icon::BarChart),
        ],
        Page::Agent => &[
            ("a.proposals", Icon::Inbox),
            ("a.risk", Icon::Shield),
            ("a.tokens", Icon::Bolt),
            ("a.llm", Icon::Agent),
        ],
        Page::Chart | Page::MarketMap | Page::News => &[],
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct HubPage {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    #[rust]
    page: Page,
    #[rust]
    locale: Locale,
    /// The open section of each page.
    #[rust]
    open: HashMap<Page, usize>,
    /// Choices made with "pick|group|value" buttons and chips.
    #[rust]
    picked: HashMap<String, String>,
    /// What was typed, by field key, so a refresh keeps it.
    #[rust]
    typed: HashMap<String, String>,
    /// Shown under the title after a button that needs Core.
    #[rust]
    said: bool,
    /// Not known until the first draw.
    #[rust]
    narrow: Option<bool>,
}

impl HubPage {
    fn text(&self, id: &str) -> String {
        self.locale.hub(id).to_string()
    }

    fn section(&self) -> &'static str {
        let list = sections(self.page);
        let index = self.open.get(&self.page).copied().unwrap_or(0);
        list.get(index).map_or("", |(id, _)| *id)
    }

    fn pick(&self, group: &str, first: &str) -> String {
        self.picked
            .get(group)
            .cloned()
            .unwrap_or_else(|| first.to_string())
    }

    /// Buttons of which one is chosen, keyed "pick|group|value".
    fn choice(&self, group: &str, label: &str, values: &[&str]) -> Block {
        let chosen = self.pick(group, values[0]);
        let presses = values
            .iter()
            .map(|value| {
                Press::new(format!("pick|{group}|{value}"), self.text(value))
                    .active(chosen == *value)
            })
            .collect();
        Block::Buttons(self.text(label), presses)
    }

    fn filters(&self, group: &str, values: &[&str]) -> Vec<Press> {
        let chosen = self.pick(group, values[0]);
        values
            .iter()
            .map(|value| {
                Press::new(format!("pick|{group}|{value}"), self.text(value))
                    .active(chosen == *value)
            })
            .collect()
    }

    fn field(&self, key: &str, label: &str, hint: &str, secret: bool) -> Block {
        Block::Field {
            key: format!("type|{key}"),
            label: self.text(label),
            value: self.typed.get(key).cloned().unwrap_or_default(),
            hint: self.text(hint),
            secret,
            side: None,
        }
    }

    fn toolbar(&self, key: &str, hint: &str, filters: Vec<Press>, actions: Vec<Press>) -> Block {
        Block::Toolbar {
            query_key: format!("type|{key}"),
            query: self.typed.get(key).cloned().unwrap_or_default(),
            hint: self.text(hint),
            filters,
            actions,
        }
    }

    /// A button that needs Core: pressing it only says so.
    fn action(&self, id: &str) -> Press {
        Press::new(format!("do|{id}"), self.text(id))
    }

    fn columns(&self, ids: &[&str]) -> Block {
        Block::Columns(ids.iter().map(|id| self.text(id)).collect())
    }

    fn stats(&self, list: &[(&str, &str, Tone)]) -> Block {
        Block::Stats(
            list.iter()
                .map(|(value, label, tone)| (value.to_string(), self.text(label), *tone))
                .collect(),
        )
    }

    fn blocks(&self) -> Vec<Block> {
        let section = self.section();
        match section {
            "p.overview" | "p.holdings" | "p.accounts" | "p.vault" => {
                self.portfolio_blocks(section)
            }
            "s.list" | "s.backtest" | "s.runtime" | "s.compare" => self.strategy_blocks(section),
            "a.proposals" | "a.risk" | "a.tokens" | "a.llm" => self.agent_blocks(section),
            _ => Vec::new(),
        }
    }

    /// Builds the UI blocks for the Portfolio hub sections.
    fn portfolio_blocks(&self, section: &str) -> Vec<Block> {
        use Tone::{Foreground as Fg, Muted, Warning};
        let t = |id: &str| self.text(id);
        match section {
            "p.overview" => vec![
                self.stats(&[
                    ("—", "p.net_worth", Fg),
                    ("—", "p.virtual", Muted),
                    ("—", "p.unrealized", Fg),
                    ("0", "p.connected", Fg),
                ]),
                Block::Buttons(
                    String::new(),
                    vec![
                        self.action("p.add").primary(),
                        self.action("p.refresh"),
                        self.action("p.flatten").danger(),
                    ],
                ),
                Block::Heading(t("p.nav")),
                self.choice("nav_book", "p.book", &["p.real_book", "p.paper_book"]),
                self.choice(
                    "nav_span",
                    "p.span",
                    &["p.1w", "p.1m", "p.3m", "p.1y", "p.all"],
                ),
                Block::Note(t("p.nav_empty"), Muted),
                Block::Heading(t("p.health")),
                self.columns(&["p.provider", "p.account", "p.mode", "p.status", "p.ping"]),
                Block::Empty(t("p.no_brokers")),
            ],
            "p.holdings" => vec![
                self.toolbar(
                    "holdings.q",
                    "p.search_symbol",
                    self.filters(
                        "holdings",
                        &["p.all", "p.fx", "p.spot", "p.futures", "p.us", "p.vn"],
                    ),
                    vec![self.action("p.export")],
                ),
                self.columns(&[
                    "p.symbol",
                    "p.side",
                    "p.size",
                    "p.entry_mark",
                    "p.value",
                    "p.unrealized",
                    "p.sltp",
                ]),
                Block::Empty(t("p.no_holdings")),
            ],
            "p.accounts" => vec![
                self.toolbar(
                    "accounts.q",
                    "p.search_account",
                    self.filters("accounts", &["p.all", "p.real", "p.demo", "p.paper"]),
                    vec![self.action("p.add").primary()],
                ),
                self.columns(&[
                    "p.provider",
                    "p.account",
                    "p.mode",
                    "p.status",
                    "p.balance",
                    "p.equity",
                    "p.free_margin",
                ]),
                Block::Empty(t("p.no_accounts")),
                Block::Heading(t("p.add")),
                Block::Note(t("p.steps"), Muted),
                self.choice(
                    "provider",
                    "p.provider",
                    &[
                        "p.mt5",
                        "p.binance",
                        "p.okx",
                        "p.bybit",
                        "p.alpaca",
                        "p.dnse",
                        "p.ssi",
                        "p.paper_broker",
                    ],
                ),
                self.choice(
                    "environment",
                    "p.environment",
                    &["p.demo_env", "p.live_env"],
                ),
                self.choice("permission", "p.permission", &["p.read_only", "p.trade"]),
                self.field("label", "p.label", "p.optional", false),
                self.field("api_key", "p.api_key", "p.paste_key", false),
                self.field("api_secret", "p.api_secret", "p.paste_secret", true),
                self.field("passphrase", "p.passphrase", "p.okx_only", true),
                Block::Buttons(
                    String::new(),
                    vec![self.action("p.verify").primary(), self.action("p.oauth")],
                ),
            ],
            "p.vault" => vec![
                Block::Fact(t("p.status"), t("p.not_configured"), Warning),
                Block::Fact(t("p.keystore"), t("p.dpapi"), Muted),
                Block::Heading(t("p.pin")),
                Block::Note(t("p.pin_note"), Muted),
                self.field("pin", "p.pin", "p.pin_hint", true),
                Block::Buttons(
                    String::new(),
                    vec![
                        self.action("p.setup_pin").primary(),
                        self.action("p.unlock"),
                        self.action("p.lock"),
                    ],
                ),
                Block::Heading(t("p.backup")),
                self.field("backup", "p.backup_pass", "p.backup_hint", true),
                Block::Buttons(
                    String::new(),
                    vec![self.action("p.export_vault"), self.action("p.import_vault")],
                ),
            ],
            _ => Vec::new(),
        }
    }

    /// Builds the UI blocks for the Strategies hub sections.
    fn strategy_blocks(&self, section: &str) -> Vec<Block> {
        use Tone::{Foreground as Fg, Muted};
        let t = |id: &str| self.text(id);
        match section {
            "s.list" => vec![
                self.stats(&[
                    ("0", "s.total", Fg),
                    ("0", "s.live", Fg),
                    ("0", "s.paper", Fg),
                    ("0", "s.drafts", Muted),
                ]),
                self.toolbar(
                    "strategies.q",
                    "s.search",
                    self.filters(
                        "stage",
                        &[
                            "p.all",
                            "s.draft",
                            "s.backtested",
                            "s.paper_run",
                            "s.live_run",
                            "s.paused",
                        ],
                    ),
                    vec![self.action("s.new").primary()],
                ),
                self.columns(&[
                    "s.name", "s.market", "s.source", "s.stage", "s.net", "s.win", "s.dd",
                ]),
                Block::Empty(t("s.empty")),
                Block::Heading(t("s.new")),
                self.field("strategy_name", "s.name", "s.name_hint", false),
                self.field("strategy_symbol", "p.symbol", "s.symbol_hint", false),
                self.choice("engine", "s.engine", &["s.pine", "s.python"]),
                Block::Buttons(String::new(), vec![self.action("s.create").primary()]),
            ],
            "s.backtest" => vec![
                Block::Note(t("s.pick_first"), Muted),
                self.field("bt_symbol", "p.symbol", "s.symbol_hint", false),
                self.field("bt_timeframe", "s.timeframe", "s.timeframe_hint", false),
                self.field("bt_from", "s.from", "s.date_hint", false),
                self.field("bt_to", "s.to", "s.date_hint", false),
                self.field("bt_capital", "s.capital", "s.capital_hint", false),
                Block::Buttons(String::new(), vec![self.action("s.run").primary()]),
                Block::Heading(t("s.results")),
                self.stats(&[
                    ("—", "s.net", Fg),
                    ("—", "s.win", Fg),
                    ("—", "s.pf", Fg),
                    ("—", "s.dd", Fg),
                ]),
                Block::Empty(t("s.no_backtest")),
            ],
            "s.runtime" => vec![
                Block::Fact(t("s.worker"), t("s.stopped"), Muted),
                Block::Fact(t("s.feed_age"), "—".to_string(), Muted),
                Block::Fact(t("s.ticks"), "0".to_string(), Muted),
                Block::Fact(t("s.breaker"), t("s.ready"), Muted),
                self.choice("runtime_mode", "p.mode", &["p.paper", "p.live_env"]),
                self.field("max_lot", "s.max_lot", "s.number_hint", false),
                self.field("max_loss", "s.max_loss", "s.number_hint", false),
                Block::Buttons(
                    String::new(),
                    vec![
                        self.action("s.deploy").primary(),
                        self.action("s.stop"),
                        self.action("s.halt").danger(),
                        self.action("s.reset_breaker"),
                    ],
                ),
                Block::Heading(t("s.orders")),
                self.columns(&["s.time", "p.side", "s.entry", "s.exit", "s.reason"]),
                Block::Empty(t("s.no_orders")),
            ],
            "s.compare" => vec![
                Block::Note(t("s.compare_note"), Muted),
                self.columns(&[
                    "s.name",
                    "p.side",
                    "s.net",
                    "s.sharpe",
                    "s.win",
                    "s.dd",
                    "s.expectancy",
                ]),
                Block::Empty(t("s.compare_empty")),
            ],
            _ => Vec::new(),
        }
    }

    /// Builds the UI blocks for the Agents hub sections.
    fn agent_blocks(&self, section: &str) -> Vec<Block> {
        use Tone::{Muted, Warning};
        let t = |id: &str| self.text(id);
        match section {
            "a.proposals" => vec![
                Block::Note(t("a.notice"), Warning),
                self.toolbar(
                    "proposals.q",
                    "a.filter",
                    self.filters("proposals", &["a.pending", "p.all"]),
                    vec![self.action("p.refresh")],
                ),
                self.columns(&[
                    "p.symbol",
                    "p.side",
                    "p.size",
                    "a.source",
                    "a.gate",
                    "a.expires",
                ]),
                Block::Empty(t("a.no_proposals")),
            ],
            "a.risk" => vec![
                self.choice(
                    "autonomy",
                    "a.autonomy",
                    &["a.approval", "a.auto_paper", "a.auto_live"],
                ),
                self.field("risk_lot", "a.max_lot", "s.number_hint", false),
                self.field("risk_positions", "a.max_positions", "s.number_hint", false),
                self.field("risk_drawdown", "a.max_drawdown", "s.number_hint", false),
                self.field("risk_symbols", "a.symbols", "a.symbols_hint", false),
                Block::Buttons(String::new(), vec![self.action("a.save_risk").primary()]),
                Block::Heading(t("a.emergency")),
                Block::Note(t("a.kill_note"), Muted),
                Block::Buttons(
                    String::new(),
                    vec![self.action("a.kill").danger(), self.action("a.reset_kill")],
                ),
            ],
            "a.tokens" => vec![
                Block::Heading(t("a.create_token")),
                self.field("token_name", "a.token_name", "a.token_hint", false),
                self.field("token_days", "a.expires_days", "a.never_hint", false),
                Block::Buttons(String::new(), vec![self.action("a.create").primary()]),
                Block::Heading(t("a.tokens_list")),
                self.columns(&["s.name", "a.prefix", "a.scopes", "a.expires", "p.status"]),
                Block::Empty(t("a.no_tokens")),
                Block::Heading(t("a.mcp")),
                self.choice(
                    "mcp",
                    "a.client",
                    &["a.claude", "a.codex_json", "a.codex_toml"],
                ),
                Block::Note(t("a.mcp_note"), Muted),
                Block::Buttons(String::new(), vec![self.action("a.copy")]),
            ],
            "a.llm" => vec![
                self.choice(
                    "llm",
                    "p.provider",
                    &[
                        "a.openrouter",
                        "a.openai",
                        "a.anthropic",
                        "a.gemini",
                        "a.groq",
                        "a.ollama",
                    ],
                ),
                self.field("llm_model", "a.model", "a.model_hint", false),
                self.field("llm_key", "p.api_key", "a.key_hint", true),
                self.field("llm_url", "a.base_url", "p.optional", false),
                self.field("llm_context", "a.context", "s.number_hint", false),
                Block::Buttons(
                    String::new(),
                    vec![
                        self.action("a.save_llm").primary(),
                        self.action("a.openrouter_sign"),
                    ],
                ),
            ],
            _ => Vec::new(),
        }
    }

    fn refresh(&mut self, cx: &mut Cx) {
        let list = sections(self.page);
        let open = self.open.get(&self.page).copied().unwrap_or(0);
        let entries = list
            .iter()
            .enumerate()
            .map(|(index, (id, icon))| {
                MenuEntry::Row(MenuItem {
                    active: index == open,
                    ..MenuItem::new(LiveId(index as u64 + 1), *icon, self.text(id))
                })
            })
            .collect();
        self.view
            .zt_menu(cx, ids!(sections))
            .set_entries(cx, entries);
        let choices = list
            .iter()
            .map(|(id, _)| ZtChoice {
                label: self.text(id),
                ..ZtChoice::default()
            })
            .collect();
        self.view.zt_strip(cx, ids!(tabs)).show(cx, choices, open);
        let page_title = match self.page {
            Page::Portfolio => "page.portfolio",
            Page::Strategies => "page.strategies",
            _ => "page.agent",
        };
        self.view
            .zt_label(cx, ids!(page_title))
            .set_text(cx, &self.text(page_title).to_uppercase());
        self.view
            .zt_label(cx, ids!(title))
            .set_text(cx, &self.text(self.section()));
        let note = if self.said {
            "hub.pressed"
        } else {
            "hub.preview"
        };
        self.view
            .zt_label(cx, ids!(note))
            .set_text(cx, &self.text(note));
        let blocks = self.blocks();
        self.view.zt_sheet(cx, ids!(sheet)).show(cx, blocks);
        self.view.redraw(cx);
    }

    fn choose(&mut self, cx: &mut Cx, index: usize) {
        self.open.insert(self.page, index);
        self.said = false;
        self.refresh(cx);
        self.view.zt_sheet(cx, ids!(sheet)).scroll_to_top(cx);
    }
}

impl Widget for HubPage {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
        let Event::Actions(actions) = event else {
            return;
        };
        if let Some(row) = self.view.zt_menu(cx, ids!(sections)).selected(actions) {
            return self.choose(cx, row.0.saturating_sub(1) as usize);
        }
        if let Some(index) = self.view.zt_strip(cx, ids!(tabs)).picked(actions) {
            return self.choose(cx, index);
        }
        for action in self.view.zt_sheet(cx, ids!(sheet)).actions(actions) {
            match action {
                SheetAction::Pressed(key) => {
                    let mut parts = key.splitn(3, '|');
                    match (parts.next(), parts.next(), parts.next()) {
                        (Some("pick"), Some(group), Some(value)) => {
                            self.picked.insert(group.to_string(), value.to_string());
                            self.said = false;
                        }
                        _ => self.said = true,
                    }
                    self.refresh(cx);
                }
                SheetAction::Typed(key, text) => {
                    if let Some(field) = key.strip_prefix("type|") {
                        self.typed.insert(field.to_string(), text);
                    }
                }
                _ => {}
            }
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let narrow = cx.current_pass_size().x < NARROW;
        if Some(narrow) != self.narrow {
            self.narrow = Some(narrow);
            self.view.widget(cx, ids!(side)).set_visible(cx, !narrow);
            self.view.widget(cx, ids!(tabs_row)).set_visible(cx, narrow);
        }
        self.view.draw_walk(cx, scope, walk)
    }
}

impl HubPageRef {
    /// Opens `page` in `locale`; the open section and what was typed stay as they were.
    pub fn show(&self, cx: &mut Cx, page: Page, locale: Locale) {
        if let Some(mut hub) = self.borrow_mut() {
            if hub.page != page {
                hub.said = false;
            }
            hub.page = page;
            hub.locale = locale;
            hub.refresh(cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_section_has_words_in_both_languages() {
        for page in [Page::Portfolio, Page::Strategies, Page::Agent] {
            for (id, _) in sections(page) {
                assert_ne!(Locale::En.hub(id), *id);
                assert_ne!(Locale::Vi.hub(id), *id);
            }
        }
    }

    /// Every word id the pages use, read from this file, has both languages.
    #[test]
    fn every_word_is_translated() {
        let source = include_str!("mod.rs");
        let mut missing = Vec::new();
        for part in source.split('"').skip(1).step_by(2) {
            let id = part.strip_prefix("pick|").unwrap_or(part);
            let known = ["p.", "s.", "a.", "hub.", "page."]
                .iter()
                .any(|lead| id.starts_with(lead));
            if known && !id.contains(' ') && !id.contains('{') {
                for locale in [Locale::En, Locale::Vi] {
                    if locale.hub(id) == id {
                        missing.push(format!("{locale:?} {id}"));
                    }
                }
            }
        }
        assert!(missing.is_empty(), "{missing:?}");
    }
}
