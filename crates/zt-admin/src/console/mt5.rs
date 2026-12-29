//! MT5 accounts: the table with its three groups of actions, and the forms behind them.
use super::{ask, strings, Console, Effect, Page, Step};
use crate::{product::Product, text::Own};
use serde_json::{json, Value};
use zt_ui::components::{Block, Cell, Press, Tone};

const ROLES: [&str; 3] = ["data", "trade", "both"];
/// What a form row holds besides the name, place and account.
const SWITCHES: [(&str, &str); 4] = [
    ("autostart", "mt5.field.autostart"),
    ("startHidden", "mt5.field.start_hidden"),
    ("defaultData", "mt5.field.default_data"),
    ("portable", "mt5.field.portable"),
];

impl Console {
    fn accounts(&self) -> &[Value] {
        let items = self.get("mt5_list")["items"].as_array();
        items.map_or(&[], Vec::as_slice)
    }

    fn account(&self) -> Option<&Value> {
        let marked = self.marked.get(&Page::Mt5)?;
        let mut rows = self.accounts().iter();
        rows.find(|row| row["instance"]["id"] == json!(marked))
    }

    fn account_row(&self, row: &Value) -> Block {
        let one = &row["instance"];
        let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
        let connected = row["connected"] == json!(true);
        let account = &row["account"];
        let login = if account["login"].is_null() {
            &one["login"]
        } else {
            &account["login"]
        };
        let broker = account["company"].as_str().or(one["server"].as_str());
        let broker = match (broker, login.is_null()) {
            (Some(broker), false) if !broker.is_empty() => format!("{broker} / {login}"),
            (_, false) => login.to_string(),
            (broker, true) => broker.unwrap_or_default().to_string(),
        };
        let status = row["status"].as_str().unwrap_or("stopped");
        let label = match row["errorText"].as_str() {
            Some(problem) if !problem.is_empty() => problem.to_string(),
            _ => self.t(&format!("mt5.status.{status}")),
        };
        let (label, tone) = match status {
            _ if connected => {
                let ping = row["ping"].as_f64();
                let ping = ping.map_or(String::new(), |ping| format!(" · {ping:.0} ms"));
                (format!("{label}{ping}"), Tone::Positive)
            }
            "stopped" => (label, Tone::Muted),
            "starting" => (label, Tone::Warning),
            _ => (label, Tone::Error),
        };
        let flag = |value: &Value, on: &str, off: &str| match value.as_bool() {
            Some(true) => Cell(self.t(on), Tone::Positive),
            Some(false) => Cell(self.t(off), Tone::Warning),
            None => Cell("—".into(), Tone::Muted),
        };
        let role = one["role"].as_str().unwrap_or("data");
        let id = text(&one["id"]);
        let member = self.product == Product::Connector;
        let link = member.then(|| self.link_of(&id));
        let cells = [
            Cell(text(&one["name"]), Tone::Foreground),
            Cell(self.t(&format!("mt5.role.{role}")), Tone::Foreground),
            Cell(broker, Tone::Foreground),
            Cell(label, tone),
            flag(&row["algo"], "mt5.algo.on", "mt5.algo.off"),
            flag(&row["python"], "mt5.python.yes", "mt5.python.no"),
        ];
        let link = link.map(|(text, tone, _)| Cell(text, tone));
        Block::Row {
            key: format!("mark|{id}"),
            chosen: self.account() == Some(row),
            cells: cells.into_iter().chain(link).collect(),
        }
    }

    pub(super) fn mt5(&self, blocks: &mut Vec<Block>) {
        if self.get("mt5_list")["available"] == json!(false) {
            return blocks.push(Block::Note(self.t("mt5.unavailable"), Tone::Error));
        }
        let member = self.product == Product::Connector;
        self.mt5_list(blocks, member);
        self.mt5_action_cards(blocks, member);
    }

    /// Renders the MT5 summary stats, filter toolbar, and filtered terminal rows.
    fn mt5_list(&self, blocks: &mut Vec<Block>, member: bool) {
        let columns = ["name", "role", "account", "status", "algo", "python"];
        let columns = columns.map(|name| self.t(&format!("mt5.col.{name}")));
        let link = member.then(|| self.own(Own::LinkColumn));
        let columns = columns.into_iter().chain(link).collect();
        let kinds = [
            ("running", Own::Mt5Running),
            ("stopped", Own::Mt5Stopped),
            ("problem", Own::Mt5Problem),
        ];
        let kinds = kinds.map(|(id, text)| (id.to_string(), self.own(text)));
        let all = self.accounts();
        let running = all
            .iter()
            .filter(|row| row["status"].as_str().unwrap_or("stopped") != "stopped")
            .count();
        let problem = all
            .iter()
            .filter(|row| row["errorText"].as_str().is_some_and(|one| !one.is_empty()))
            .count();
        let stopped = all.len() - running;
        let number = |value: usize| value.to_string();
        blocks.push(Block::Stats(vec![
            (number(all.len()), self.t("tab.mt5"), Tone::Foreground),
            (number(running), self.own(Own::Mt5Running), Tone::Positive),
            (number(stopped), self.own(Own::Mt5Stopped), Tone::Muted),
            (
                number(problem),
                self.own(Own::Mt5Problem),
                if problem > 0 {
                    Tone::Error
                } else {
                    Tone::Muted
                },
            ),
        ]));
        let actions = vec![
            Press::new("install.open", self.t("mt5.button.install")),
            Press::new("mt5.add", self.t("mt5.button.add")).primary(),
        ];
        self.list_tools(blocks, "mt5list", kinds.into(), actions);
        blocks.push(Block::Columns(columns));
        let mut shown = 0;
        for row in self.accounts() {
            let one = &row["instance"];
            let text = |value: &Value| match value {
                Value::String(text) => text.clone(),
                Value::Null => String::new(),
                other => other.to_string(),
            };
            let status = row["status"].as_str().unwrap_or("stopped");
            let problem = row["errorText"].as_str().is_some_and(|one| !one.is_empty());
            let mut kinds = vec![if status == "stopped" {
                "stopped"
            } else {
                "running"
            }];
            if problem {
                kinds.push("problem");
            }
            let words = [
                text(&one["name"]),
                text(&one["login"]),
                text(&one["server"]),
                text(&row["account"]["company"]),
                text(&one["role"]),
            ];
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            if !self.list_keeps("mt5list", &words, &kinds) {
                continue;
            }
            shown += 1;
            blocks.push(self.account_row(row));
        }
        let empty = self.t("host.mt5_empty");
        self.list_count(blocks, "mt5list", shown, self.accounts().len(), empty);
        if !self.accounts().is_empty() && self.account().is_none() {
            blocks.push(Block::Note(self.t("mt5.select"), Tone::Muted));
        }
    }

    /// Renders the MT5 Setup, Run, Auto, and optional Connector link action cards.
    fn mt5_action_cards(&self, blocks: &mut Vec<Block>, member: bool) {
        let (one, free) = (self.account(), !self.busy());
        let chosen = one.is_some();
        let status = one.and_then(|row| row["status"].as_str());
        let stopped = matches!(status, None | Some("stopped"));
        let connected = one.is_some_and(|row| row["connected"] == json!(true));
        let button = |key: &str, text: &str| Press::new(key, self.t(text));
        let setup = vec![
            button("mt5.edit", "mt5.button.edit").enabled(chosen),
            button("mt5.test", "mt5.button.test").enabled(chosen && free),
            button("mt5.map", "mt5.mapping.button").enabled(chosen),
            button("installs.open", "mt5.button.manage").enabled(free),
            button("mt5.remove", "mt5.button.remove")
                .danger()
                .enabled(chosen),
        ];
        let run = vec![
            button("mt5.start", "mt5.button.start").enabled(chosen && stopped),
            button("mt5.stop", "mt5.button.stop").enabled(chosen && !stopped),
            button("mt5.show", "mt5.button.open_terminal").enabled(chosen && free),
            button("mt5.hide", "mt5.button.hide_terminal").enabled(chosen && free),
        ];
        let auto = vec![
            button("mt5.python_on", "mt5.python.button.on").enabled(chosen && free),
            button("mt5.python_off", "mt5.python.button.off").enabled(chosen && free),
            button("mt5.algo", "mt5.algo.button.toggle").enabled(connected && free),
            button("mt5.startup|on", "mt5.algo.button.startup_on").enabled(chosen),
            button("mt5.startup|off", "mt5.algo.button.startup_off").enabled(chosen),
            button("mt5.journal", "mt5.python.button.journal"),
        ];
        if member {
            let id = one.and_then(|row| row["instance"]["id"].as_str());
            let (_, _, on) = self.link_of(id.unwrap_or_default());
            let press = |key: &str, text| Press::new(key, self.own(text));
            let link = vec![
                press("member.share|on", Own::LinkOn).enabled(chosen && !on),
                press("member.share|off", Own::LinkOff).enabled(chosen && on),
            ];
            blocks.push(Block::Card(self.own(Own::LinkCard), link));
        }
        blocks.push(Block::Card(self.t("mt5.group.setup"), setup));
        blocks.push(Block::Card(self.t("mt5.group.run"), run));
        blocks.push(Block::Card(self.t("mt5.group.auto"), auto));
    }

    pub(super) fn mt5_edit(&self, blocks: &mut Vec<Block>) {
        let label = |name: &str| self.t(&format!("mt5.field.{name}"));
        let find = Press::new("mt5.browse", self.t("mt5.button.browse"));
        let roles = ROLES.map(|id| (id.to_string(), self.t(&format!("mt5.role.{id}"))));
        blocks.push(Block::Heading(self.t("mt5.dialog.edit")));
        blocks.push(self.field("mt5.name", label("name")));
        let options = self.terminal_choices();
        if !options.is_empty() {
            blocks.push(
                self.choice("mt5.pick", label("installed"), options)
                    .dropdown(),
            );
        }
        blocks.push(self.field_and("mt5.terminalPath", label("path"), find));
        blocks.push(self.choice("mt5.role", label("role"), roles.into()));
        blocks.push(Block::Heading(label("login_optional")));
        blocks.push(self.field("mt5.login", label("login")));
        self.broker_choices(blocks);
        let kept = if self.on("mt5.passwordKept") {
            label("password_kept")
        } else {
            String::new()
        };
        blocks.push(self.field_with("mt5.password", label("password"), kept, true));
        blocks.push(self.switch("mt5.askPassword", label("ask_password")));
        blocks.push(self.switch("mt5.investorPassword", label("investor")));
        blocks.push(Block::Heading(self.own(Own::PlatformsTitle)));
        for (key, text) in SWITCHES {
            blocks.push(self.switch(&format!("mt5.{key}"), self.t(text)));
        }
        let free = !self.busy();
        let testing = self.job_method() == Some("mt5_test");
        let save = Press::new("mt5.save", self.t("button.save"));
        let test_label = if testing {
            self.own(Own::TestingShort)
        } else {
            self.t("mt5.button.test")
        };
        let test = Press::new("mt5.try", test_label);
        blocks.push(Block::Note(self.t("mt5.save.connect_hint"), Tone::Muted));
        let presses = vec![save.primary().enabled(free), test.enabled(free)];
        blocks.push(Block::Buttons(String::new(), presses));
    }

    /// Broker search and server selection are independent, even for an exact query.
    fn broker_choices(&self, blocks: &mut Vec<Block>) {
        let found = self.get("brokers");
        let selected = self.typed("mt5.broker");
        let names = strings(&found["names"]);
        let options = names
            .map(|name| Press::new(format!("mt5.broker|{name}"), name).active(name == selected))
            .collect();
        blocks.push(Block::SearchSelect {
            label: self.t("mt5.broker.label"),
            value: selected.clone(),
            query_key: "mt5.brokerQuery".into(),
            query: self.typed("mt5.brokerQuery"),
            hint: self.t("mt5.broker.search_hint"),
            options,
        });
        let mut servers: Vec<(String, String)> = found["servers"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|server| server["name"].as_str())
            .map(|name| (name.to_string(), name.to_string()))
            .collect();
        let current = self.typed("mt5.server");
        if !current.is_empty() && !servers.iter().any(|(name, _)| *name == current) {
            servers.insert(0, (current.clone(), current));
        }
        if servers.is_empty() && !selected.is_empty() && found["servers"].is_array() {
            blocks.push(self.field("mt5.server", self.t("mt5.field.server")));
        } else {
            blocks.push(
                self.choice("mt5.server", self.t("mt5.field.server"), servers)
                    .dropdown(),
            );
        }
    }

    pub(super) fn broker_request(&self) -> Vec<Effect> {
        ask(
            "brokers",
            json!({ "query": self.typed("mt5.brokerQuery"),
            "broker": self.typed("mt5.broker"), "server": self.typed("mt5.server") }),
        )
    }

    pub(super) fn mt5_password(&self, blocks: &mut Vec<Block>) {
        let one = self.account().map_or(&Value::Null, |row| &row["instance"]);
        let who = json!({ "name": one["name"], "login": one["login"] });
        let text = self.with("mt5.password.prompt", who);
        let label = self.t("mt5.field.password");
        let start = Press::new("mt5.start_with", self.t("mt5.button.start")).primary();
        blocks.push(Block::Heading(self.t("mt5.password.title")));
        blocks.push(Block::Note(text, Tone::Muted));
        blocks.push(self.field_with("mt5.password", label, String::new(), true));
        blocks.push(Block::Buttons(String::new(), vec![start]));
    }

    pub(super) fn mapping(&self, blocks: &mut Vec<Block>) {
        let one = self.account().map_or(&Value::Null, |row| &row["instance"]);
        let title = self.with("mt5.mapping.title", json!({ "name": one["name"] }));
        blocks.push(Block::Heading(title));
        blocks.push(self.field("map.prefix", self.t("mt5.mapping.prefix")));
        blocks.push(self.field("map.suffix", self.t("mt5.mapping.suffix")));
        let example = "BTCUSD=BTCUSDm, XAUUSD=GOLD".to_string();
        let pairs = self.t("mt5.mapping.pairs");
        blocks.push(self.field_with("map.pairs", pairs, example, false));
        let save = Press::new("mt5.map_save", self.t("button.save")).primary();
        blocks.push(Block::Buttons(String::new(), vec![save]));
    }

    pub(super) fn mapping_arrived(&mut self, value: &Value) {
        let pairs = value["pairs"].as_object().into_iter().flatten();
        let pairs = pairs.map(|(from, to)| format!("{from}={}", to.as_str().unwrap_or_default()));
        let pairs: Vec<String> = pairs.collect();
        self.set("map.prefix", value["prefix"].clone());
        self.set("map.suffix", value["suffix"].clone());
        self.set("map.pairs", json!(pairs.join(", ")));
    }

    pub(super) fn journal(&self, blocks: &mut Vec<Block>) {
        blocks.push(Block::Heading(self.t("mt5.python.journal.title")));
        let lines = self.get("mt5_python_journal").as_array();
        let lines = lines.map_or(&[][..], Vec::as_slice);
        if lines.is_empty() {
            blocks.push(Block::Note(self.t("mt5.python.journal.empty"), Tone::Muted));
        }
        for line in lines.iter().rev() {
            let action = line["action"].as_str().unwrap_or_default();
            let action = self.t(&format!("mt5.python.action.{action}"));
            let name = line["name"].as_str().unwrap_or_default();
            let good = line["ok"].as_bool().unwrap_or(true);
            let detail = line["detail"].as_str().unwrap_or_default();
            let when = clock(line["at"].as_f64().unwrap_or_default());
            let mark = if good { "" } else { "✕ " };
            blocks.push(Block::Line(format!(
                "{when}  {name}  {mark}{action} {detail}"
            )));
        }
    }

    pub(super) fn account_arrived(&mut self, value: &Value) -> Vec<Effect> {
        self.forget("mt5.");
        for (name, value) in value.as_object().into_iter().flatten() {
            self.set(&format!("mt5.{name}"), value.clone());
        }
        let login = &value["login"];
        let login = login
            .as_i64()
            .map_or(String::new(), |login| login.to_string());
        self.set("mt5.login", json!(login));
        self.go(Step::Mt5Edit);
        self.terminal_choices_arrived();
        let mut effects = self.broker_request();
        if !self.get("installations").is_array() {
            effects.extend(ask("installations", json!({})));
        }
        effects
    }

    pub(super) fn terminal_choices_arrived(&mut self) {
        if self.step != Some(Step::Mt5Edit) {
            return;
        }
        if self.typed("mt5.terminalPath").trim().is_empty() {
            if let [(path, _)] = self.terminal_choices().as_slice() {
                self.set("mt5.terminalPath", json!(path));
            }
        }
        self.set("mt5.pick", json!(self.typed("mt5.terminalPath")));
    }

    fn account_params(&self) -> Value {
        let mut one = serde_json::Map::new();
        for name in ["id", "name", "terminalPath", "role", "server"] {
            let text = self.typed(&format!("mt5.{name}"));
            one.insert(name.into(), json!(text.trim()));
        }
        let login = self.typed("mt5.login");
        let login = login.trim();
        let login = if login.is_empty() {
            Value::Null
        } else {
            login
                .parse::<i64>()
                .map_or_else(|_| json!(login), |number| json!(number))
        };
        one.insert("login".into(), login);
        let more = ["askPassword", "investorPassword", "managedFolder"];
        for name in SWITCHES.iter().map(|(name, _)| *name).chain(more) {
            one.insert(name.into(), json!(self.on(&format!("mt5.{name}"))));
        }
        json!({ "instance": one, "password": self.typed("mt5.password") })
    }

    fn map_params(&self) -> Value {
        let pairs = self.typed("map.pairs");
        let pairs = pairs.split([',', ';', '\n']);
        let pairs = pairs.filter_map(|pair| pair.split_once('='));
        let pairs = pairs.map(|(from, to)| (from.trim().to_string(), json!(to.trim())));
        let pairs: serde_json::Map<String, Value> = pairs.collect();
        json!({
            "prefix": self.typed("map.prefix").trim(),
            "suffix": self.typed("map.suffix").trim(),
            "pairs": pairs,
        })
    }

    pub(super) fn mt5_press(&mut self, name: &str, one: &str) -> Vec<Effect> {
        let instance = self.account().map(|row| row["instance"].clone());
        let instance = instance.unwrap_or_default();
        let id = json!({ "id": instance["id"] });
        let sure = |text: &str, button: &str, yes: &str| {
            vec![Effect::Confirm {
                text: self.with(text, json!({ "name": instance["name"] })),
                button: self.t(button),
                yes: yes.into(),
            }]
        };
        match name {
            "mt5.add" => ask("mt5_new", json!({})),
            "mt5.edit" => self.account_arrived(&instance),
            "mt5.pick" => {
                self.set("mt5.terminalPath", json!(one));
                Vec::new()
            }
            "mt5.browse" => vec![Effect::PickFile("mt5.terminalPath".into(), "exe")],
            "mt5.broker" => {
                self.set("mt5.broker", json!(one));
                self.set("mt5.brokerQuery", json!(""));
                self.set("mt5.server", json!(""));
                self.data.remove("brokers");
                self.broker_request()
            }
            "mt5.save" => ask("mt5_save", self.account_params()),
            "mt5.try" => ask("mt5_test", self.account_params()),
            "mt5.test" => ask("mt5_test", id),
            "mt5.remove" => sure(
                "mt5.manage.remove_app_confirm",
                "mt5.button.remove",
                "mt5.remove_now",
            ),
            "mt5.remove_now" => ask("mt5_remove", id),
            "mt5.start" if instance["askPassword"] == json!(true) => {
                self.forget("mt5.password");
                self.go(Step::Mt5Password);
                Vec::new()
            }
            "mt5.start" => ask("mt5_start", id),
            "mt5.start_with" => {
                let password = self.typed("mt5.password");
                self.forget("mt5.password");
                self.step = None;
                ask(
                    "mt5_start",
                    json!({ "id": instance["id"], "password": password }),
                )
            }
            "mt5.stop" => ask("mt5_stop", id),
            "mt5.show" | "mt5.hide" => ask(
                "mt5_window",
                json!({ "id": instance["id"], "show": name == "mt5.show" }),
            ),
            "mt5.python_on" => sure(
                "mt5.python.confirm_on",
                "mt5.python.button.on",
                "mt5.python_now|on",
            ),
            "mt5.python_off" => sure(
                "mt5.python.confirm_off",
                "mt5.python.button.off",
                "mt5.python_now|off",
            ),
            "mt5.python_now" => ask(
                "mt5_python_trading",
                json!({ "id": instance["id"], "allow": one == "on" }),
            ),
            "mt5.algo" => ask("mt5_algo_toggle", id),
            "mt5.startup" => ask(
                "mt5_algo_startup",
                json!({ "id": instance["id"], "enable": one == "on" }),
            ),
            "mt5.journal" => {
                self.go(Step::Mt5Journal);
                self.load()
            }
            "mt5.map" => {
                self.forget("map.");
                self.go(Step::Mt5Mapping);
                ask("mt5_mapping", id)
            }
            "mt5.map_save" => ask(
                "mt5_mapping_save",
                json!({ "id": instance["id"], "rules": self.map_params() }),
            ),
            _ => Vec::new(),
        }
    }
}

/// Seconds since 1970 as a UTC time of day; the list only covers the last days.
fn clock(at: f64) -> String {
    let seconds = at as u64 % 86_400;
    format!(
        "{:02}:{:02}:{:02}Z",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}
