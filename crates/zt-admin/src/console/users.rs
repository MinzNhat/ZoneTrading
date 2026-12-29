use super::{ask, strings, Console, Effect, Page, Step};
use crate::text::Own;
use serde_json::{json, Value};
use zt_ui::components::{Block, Cell, Press, Tone};

impl Console {
    fn people(&self) -> &[Value] {
        let users = self.get("users")["users"].as_array();
        users.map_or(&[], Vec::as_slice)
    }

    fn person(&self) -> Option<&Value> {
        let marked = self.marked.get(&Page::Users)?;
        self.people()
            .iter()
            .find(|user| user["id"] == json!(marked))
    }

    fn source_name(&self, choice: &Value) -> String {
        match choice["id"].as_str() {
            Some("default") => self.t("users.default_terminal"),
            Some("none") => self.t("users.no_mt5"),
            _ => choice["name"].as_str().unwrap_or_default().to_string(),
        }
    }

    fn sources(&self, kind: &str) -> Vec<(String, String)> {
        let choices = self.get("users")["choices"][kind].as_array();
        let choices = choices.into_iter().flatten();
        let name = |one: &Value| {
            let id = one["id"].as_str().unwrap_or_default();
            (id.to_string(), self.source_name(one))
        };
        choices.map(name).collect()
    }

    pub(super) fn users(&self, blocks: &mut Vec<Block>) {
        if self.get("users")["available"] == json!(false) {
            return blocks.push(Block::Note(self.t("users.unavailable"), Tone::Error));
        }
        let marked = self.person();
        let none = marked.is_none();
        let names = ["email", "display_name", "enabled", "live", "trade", "data"];
        let names = names.map(|name| self.t(&format!("users.col.{name}")));
        let yes = |on: &Value| {
            if *on == json!(true) {
                Cell(self.t("users.yes"), Tone::Positive)
            } else {
                Cell(self.t("users.no"), Tone::Muted)
            }
        };
        let kinds = [
            ("active", Own::UsersActive),
            ("locked", Own::UsersLocked),
            ("live", Own::UsersLive),
        ];
        let kinds = kinds.map(|(id, text)| (id.to_string(), self.own(text)));
        let people = self.people();
        let count = |test: &dyn Fn(&Value) -> bool| people.iter().filter(|one| test(one)).count();
        let locked = count(&|one| one["enabled"] == json!(false));
        let live = count(&|one| one["live"] == json!(true));
        let number = |value: usize| value.to_string();
        blocks.push(Block::Stats(vec![
            (number(people.len()), self.t("tab.users"), Tone::Foreground),
            (
                number(people.len() - locked),
                self.own(Own::UsersActive),
                Tone::Positive,
            ),
            (
                number(locked),
                self.own(Own::UsersLocked),
                if locked > 0 {
                    Tone::Warning
                } else {
                    Tone::Muted
                },
            ),
            (number(live), self.own(Own::UsersLive), Tone::AccentText),
        ]));
        let label = |name: &str| self.t(&format!("users.button.{name}"));
        let actions = vec![
            Press::new("user.policy_open", self.t("users.policy.title")),
            Press::new("user.new", label("create")).primary(),
        ];
        self.list_tools(blocks, "users", kinds.into(), actions);
        blocks.push(Block::Columns(names.into()));
        let mut shown = 0;
        for user in self.people() {
            let text = |name: &str| user[name].as_str().unwrap_or_default().to_string();
            let trade: Vec<&str> = strings(&user["trade"]).collect();
            let mut kinds = vec![if user["enabled"] == json!(false) {
                "locked"
            } else {
                "active"
            }];
            if user["live"] == json!(true) {
                kinds.push("live");
            }
            let words = [
                text("email"),
                text("displayName"),
                text("dataSource"),
                trade.join(" "),
            ];
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            if !self.list_keeps("users", &words, &kinds) {
                continue;
            }
            shown += 1;
            blocks.push(Block::Row {
                key: format!("mark|{}", text("id")),
                chosen: marked == Some(user),
                cells: vec![
                    Cell(text("email"), Tone::Foreground),
                    Cell(text("displayName"), Tone::Foreground),
                    yes(&user["enabled"]),
                    yes(&user["live"]),
                    Cell(trade.join(", "), Tone::Foreground),
                    Cell(text("dataSource"), Tone::Foreground),
                ],
            });
        }
        let empty = self.t("users.hint.empty");
        self.list_count(blocks, "users", shown, self.people().len(), empty);
        let locked = marked.is_some_and(|user| user["enabled"] == json!(false));
        let lock = self.t(if locked {
            "users.button.unlock"
        } else {
            "users.button.lock"
        });
        let presses = vec![
            Press::new("user.edit", label("edit")).enabled(!none),
            Press::new("user.password", label("reset_password")).enabled(!none),
            Press::new("user.lock", lock).enabled(!none),
            Press::new("user.delete", label("delete"))
                .danger()
                .enabled(!none),
        ];
        // What the buttons below act on.
        let picked = marked.map_or_else(
            || self.own(Own::PickRow),
            |user| user["email"].as_str().unwrap_or_default().to_string(),
        );
        blocks.push(Block::Buttons(picked, presses));
    }

    pub(super) fn policy(&self, blocks: &mut Vec<Block>) {
        blocks.push(Block::Heading(self.t("users.policy.title")));
        blocks.push(self.switch("policy.registration", self.t("users.policy.registration")));
        blocks.push(self.switch("policy.guest", self.t("users.policy.guest")));
        let source = self.t("users.policy.guest_source");
        blocks.push(self.choice("policy.guestSource", source, self.sources("guest")));
        let save = Press::new("user.policy", self.t("users.button.save_policy")).primary();
        blocks.push(Block::Buttons(String::new(), vec![save]));
    }

    pub(super) fn user_edit(&self, blocks: &mut Vec<Block>) {
        let new = self.typed("user.id").is_empty();
        let host_id = self.get("users")["host"].as_str();
        let is_member = if new {
            host_id.is_some()
        } else {
            host_id != Some(self.typed("user.id").as_str())
        };
        let label = |name: &str| self.t(&format!("users.field.{name}"));
        blocks.push(Block::Heading(self.t(if new {
            "users.dialog.create"
        } else {
            "users.dialog.edit"
        })));
        if new {
            blocks.push(self.field("user.email", label("email")));
        } else {
            blocks.push(Block::Fact(
                label("email"),
                self.typed("user.email"),
                Tone::Muted,
            ));
        }
        blocks.push(self.field("user.displayName", label("display_name")));
        if new {
            self.new_password(blocks);
        }
        blocks.push(self.switch("user.enabled", label("enabled")));
        if is_member {
            blocks.push(self.switch("user.hostData", self.own(Own::UsersHostData)));
        } else {
            blocks.push(self.switch("user.live", label("live")));
            blocks.push(Block::Heading(label("trade")));
            let trade = self.sources("trade");
            if trade.is_empty() {
                blocks.push(Block::Note(self.t("users.no_trade_instances"), Tone::Muted));
            }
            for (id, name) in trade {
                blocks.push(self.switch(&format!("user.trade.{id}"), name));
            }
        }
        blocks.push(Block::Heading(label("data_sources")));
        for (id, name) in self.sources("data") {
            blocks.push(self.switch(&format!("user.source.{id}"), name));
        }
        blocks.push(self.choice("user.dataSource", label("data"), self.sources("data")));
        let save = Press::new("user.save", self.t("button.save")).primary();
        blocks.push(Block::Buttons(String::new(), vec![save]));
    }

    fn new_password(&self, blocks: &mut Vec<Block>) {
        let least = json!({ "n": self.get("users")["passwordMin"] });
        let rule = self.with("users.password_rule", least);
        let (first, again) = (
            self.t("users.field.password"),
            self.t("users.field.confirm"),
        );
        blocks.push(self.field_with("user.password", first, rule, true));
        blocks.push(self.field_with("user.confirm", again, String::new(), true));
    }

    pub(super) fn user_password(&self, blocks: &mut Vec<Block>) {
        blocks.push(Block::Heading(self.t("users.dialog.reset")));
        self.new_password(blocks);
        let save = Press::new("user.password_save", self.t("button.save")).primary();
        blocks.push(Block::Buttons(String::new(), vec![save]));
    }

    /// The ids switched on under `prefix`.
    fn ids(&self, prefix: &str, kind: &str) -> Vec<String> {
        let ids = self.sources(kind).into_iter().map(|(id, _)| id);
        ids.filter(|id| self.on(&format!("{prefix}{id}"))).collect()
    }

    pub(super) fn user_press(&mut self, name: &str, _one: &str) -> Vec<Effect> {
        let person = self.person().cloned().unwrap_or_default();
        let id = person["id"].clone();
        let email = json!({ "email": person["email"] });
        match name {
            "user.new" => {
                self.forget("user.");
                self.set("user.enabled", json!(true));
                self.set("user.hostData", json!(false));
                self.set("user.dataSource", json!("default"));
                self.set("user.source.default", json!(true));
                self.go(Step::UserEdit);
                Vec::new()
            }
            "user.edit" => {
                self.forget("user.");
                for key in ["id", "email", "displayName", "enabled", "live"] {
                    self.set(&format!("user.{key}"), person[key].clone());
                }
                for key in ["mt5Indicators", "hostData", "dataSource"] {
                    self.set(&format!("user.{key}"), person[key].clone());
                }
                for one in strings(&person["trade"]) {
                    self.set(&format!("user.trade.{one}"), json!(true));
                }
                for one in strings(&person["sources"]) {
                    self.set(&format!("user.source.{one}"), json!(true));
                }
                self.go(Step::UserEdit);
                Vec::new()
            }
            "user.password" => {
                self.forget("user.");
                self.set("user.id", id);
                self.go(Step::UserPassword);
                Vec::new()
            }
            "user.save" => {
                let params = json!({
                    "id": self.typed("user.id"),
                    "email": self.typed("user.email").trim(),
                    "displayName": self.typed("user.displayName").trim(),
                    "enabled": self.on("user.enabled"),
                    "live": self.on("user.live"),
                    "mt5Indicators": self.on("user.mt5Indicators"),
                    "hostData": self.on("user.hostData"),
                    "trade": self.ids("user.trade.", "trade"),
                    "sources": self.ids("user.source.", "data"),
                    "dataSource": self.typed("user.dataSource"),
                    "password": self.typed("user.password"),
                    "confirm": self.typed("user.confirm"),
                });
                if self.typed("user.id").is_empty() {
                    ask("user_create", params)
                } else {
                    ask("user_update", params)
                }
            }
            "user.password_save" => ask(
                "user_password",
                json!({
                    "id": self.typed("user.id"),
                    "password": self.typed("user.password"),
                    "confirm": self.typed("user.confirm"),
                }),
            ),
            "user.lock" if person["enabled"] == json!(false) => {
                ask("user_lock", json!({ "id": id, "locked": false }))
            }
            "user.lock" => vec![Effect::Confirm {
                text: self.with("users.confirm.lock", email),
                button: self.t("users.button.lock"),
                yes: "user.lock_now".into(),
            }],
            "user.lock_now" => ask("user_lock", json!({ "id": id, "locked": true })),
            "user.delete" => vec![Effect::Confirm {
                text: self.with("users.confirm.delete", email),
                button: self.t("users.button.delete"),
                yes: "user.delete_now".into(),
            }],
            "user.delete_now" => ask("user_delete", json!({ "id": id })),
            "user.policy_open" => {
                let saved = self.get("users")["policy"].clone();
                for name in ["registration", "guest", "guestSource"] {
                    self.set(&format!("policy.{name}"), saved[name].clone());
                }
                self.go(Step::Policy);
                Vec::new()
            }
            "user.policy" => {
                let params = json!({
                    "registration": self.on("policy.registration"),
                    "guest": self.on("policy.guest"),
                    "guestSource": self.typed("policy.guestSource"),
                });
                self.forget("policy.");
                ask("users_policy", params)
            }
            _ => Vec::new(),
        }
    }
}
