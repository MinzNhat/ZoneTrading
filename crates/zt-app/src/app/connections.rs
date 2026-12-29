use super::*;
use crate::features::connections;

impl App {
    pub(in crate::app) fn refresh_connections(&mut self, cx: &mut Cx) {
        let own = self.connections.own();
        let personal: Vec<crate::features::trading::TradeAccount> = own
            .map(|o| o.connectors.as_slice())
            .unwrap_or_default()
            .iter()
            .filter(|c| {
                c.online
                    && matches!(
                        c.role,
                        zt_core::market::connections::Role::Trade
                            | zt_core::market::connections::Role::Both
                    )
            })
            .map(|c| {
                let (name, server) = match &c.account {
                    Some(acc) => (format!("{} · {}", acc.login, c.name), acc.server.clone()),
                    None => (c.name.clone(), String::new()),
                };
                crate::features::trading::TradeAccount {
                    instance_id: format!("conn:{}", c.id),
                    name,
                    server,
                    connected: c.online && c.account.is_some(),
                    algo_enabled: c.account.as_ref().is_some_and(|a| a.trading_allowed),
                }
            })
            .collect();
        self.trading.set_personal_accounts(personal);
        let sharing: Vec<(String, String)> = own
            .map(|o| o.connectors.as_slice())
            .unwrap_or_default()
            .iter()
            .filter(|c| c.online && c.account.is_some())
            .filter(|c| !matches!(c.role, zt_core::market::connections::Role::Trade))
            .map(|c| (c.id.clone(), c.name.clone()))
            .collect();
        self.market.set_connectors(cx, sharing);
        let mapping = self.desk.mapping_connector.as_ref().map(|cid| {
            let inst = format!("conn:{cid}");
            let account_label = own
                .and_then(|o| o.connectors.iter().find(|c| &c.id == cid))
                .map(|c| match &c.account {
                    Some(a) => format!("{} · {}", a.login, a.server),
                    None => c.name.clone(),
                })
                .unwrap_or_else(|| cid.clone());
            let active_sym = self.market.symbol(self.place(cx)).to_string();
            let mut source_names: Vec<String> = Vec::new();
            let mut sources: Vec<(String, String, String, Option<String>)> = Vec::new();
            let mut push_sym = |id: &str, src: &str| {
                let short = id.rsplit(':').next().unwrap_or(id).to_string();
                let src_label = if src.is_empty() { "MT5" } else { src }.to_string();
                if !source_names.contains(&src_label) {
                    source_names.push(src_label.clone());
                }
                let matched = self
                    .trading
                    .connector_mapping_for(&inst, id)
                    .map(str::to_string);
                sources.push((id.to_string(), short, src_label, matched));
            };
            if let Some(all) = self.market.symbols() {
                // Active chart symbol first, then every real symbol from every source.
                if let Some(act) = all.iter().find(|s| s.id == active_sym) {
                    push_sym(&act.id, act.source_label.as_deref().unwrap_or(""));
                } else if !active_sym.is_empty() {
                    push_sym(&active_sym, "Chart");
                }
                for s in all.iter() {
                    if s.id != active_sym {
                        push_sym(&s.id, s.source_label.as_deref().unwrap_or(""));
                    }
                }
            } else if !active_sym.is_empty() {
                push_sym(&active_sym, "Chart");
            }
            let mut targets = self.trading.connector_symbols_for(&inst).to_vec();
            if targets.is_empty() {
                // Fallback while `/api/connector/{id}/market/symbols` is loading: use MT5
                // symbols already loaded for the same broker server in the market catalog.
                let server = own
                    .and_then(|o| o.connectors.iter().find(|c| &c.id == cid))
                    .and_then(|c| c.account.as_ref().map(|a| a.server.clone()))
                    .unwrap_or_default();
                if let Some(all) = self.market.symbols() {
                    targets = all
                        .iter()
                        .filter(|s| {
                            let sl = s.source_label.as_deref().unwrap_or("");
                            (!server.is_empty() && sl.eq_ignore_ascii_case(&server))
                                || s.id.starts_with("mt5")
                                || !s.id.contains(':')
                        })
                        .map(|s| s.id.rsplit(':').next().unwrap_or(&s.id).to_string())
                        .collect();
                    targets.sort();
                    targets.dedup();
                }
            }
            connections::MapState {
                connector_id: cid.clone(),
                account_label,
                source_names,
                sources,
                targets,
            }
        });
        let state = connections::DialogState {
            sources: self.connections.sources(),
            own,
            code: self.connections.code(),
            apps: self.connections.apps(),
            program_here: connector_program::is_here(),
            failed: self.connections.failed(),
            unsupported: self.connections.unsupported(),
            signed_in: self.auth.account().is_some(),
            locale: self.locale,
            mapping,
        };
        self.ui
            .connections_dialog(cx, ids!(connections))
            .show(cx, state);
        self.refresh_trading(cx);
        self.refresh_nav_accounts(cx);
    }

    pub(in crate::app) fn handle_connections(&mut self, cx: &mut Cx, action: ConnectionsAction) {
        let bearer = self.auth.bearer();
        let language = match self.locale {
            Locale::En => "en",
            Locale::Vi => "vi",
        };
        match action {
            ConnectionsAction::Closed => {
                self.desk.mapping_connector = None;
                self.connections.close(cx);
            }
            ConnectionsAction::SignIn => {
                self.ui.connections_dialog(cx, ids!(connections)).close(cx);
                self.connections.close(cx);
                self.navigate(cx, NavAction::SignIn);
            }
            ConnectionsAction::Download => self.connections.download(cx),
            ConnectionsAction::DownloadApp(platform) => {
                self.connections.download_app(cx, platform);
            }
            ConnectionsAction::OpenHere => {
                if let Some(bearer) = bearer {
                    self.connections.ask_code(cx, bearer, Some(language));
                } else {
                    connector_program::open(None, language);
                }
            }
            ConnectionsAction::AskCode | ConnectionsAction::ConnectHere => {
                if let Some(bearer) = bearer {
                    let here = (action == ConnectionsAction::ConnectHere).then_some(language);
                    self.connections.ask_code(cx, bearer, here);
                }
            }
            ConnectionsAction::Remove(id) => {
                if let Some(bearer) = bearer {
                    self.connections.remove(cx, bearer, &id);
                }
            }
            ConnectionsAction::MatchSymbols(id) => {
                self.desk.mapping_connector = Some(id.clone());
                let target = format!("conn:{id}");
                self.trading
                    .select_target_instance(cx, Some(target), bearer.clone());
                let sym = self.market.symbol(self.place(cx)).to_string();
                self.trading.suggest_symbol_mapping(cx, &sym, bearer);
                self.refresh_connections(cx);
            }
            ConnectionsAction::PairSymbol {
                connector_id,
                data_symbol,
                trade_symbol,
            } => {
                let target = format!("conn:{connector_id}");
                self.trading
                    .select_target_instance(cx, Some(target), bearer.clone());
                self.trading
                    .confirm_symbol_mapping(cx, &data_symbol, &trade_symbol, bearer);
                self.refresh_connections(cx);
                self.refresh_trading(cx);
            }
            ConnectionsAction::CloseMapping => {
                self.desk.mapping_connector = None;
                self.refresh_connections(cx);
            }
            ConnectionsAction::None => {}
        }
    }
}
