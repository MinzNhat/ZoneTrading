//! The connector's first page: which ZoneTrading account this PC works for.
use super::{ask, Console, Effect, Page, Step};
use crate::text::Own;
use serde_json::{json, Value};
use zt_ui::components::{Block, Press, Tone};

impl Console {
    pub(super) fn link(&self, blocks: &mut Vec<Block>) {
        let member = self.get("member");
        if member["signedIn"] == json!(true) {
            return self.linked(blocks, member);
        }
        if let Some(code) = member["problem"].as_str().filter(|code| !code.is_empty()) {
            blocks.push(Block::Note(self.member_text(code), Tone::Error));
        }
        let state = Block::Fact(
            self.own(Own::LinkState),
            self.own(Own::NotLinked),
            Tone::Muted,
        );
        let presses = vec![
            Press::new("member.open_code", self.own(Own::LinkCode)).primary(),
            Press::new("member.open", self.own(Own::LinkSignIn)),
        ];
        blocks.push(state);
        blocks.push(Block::Note(self.own(Own::LinkCodeWhy), Tone::Muted));
        blocks.push(Block::Buttons(String::new(), presses));
    }

    /// Why the last try to link did not work, below the title of the form.
    fn link_problem(&self, blocks: &mut Vec<Block>) {
        let code = self.get("member")["problem"].as_str().unwrap_or_default();
        if !code.is_empty() {
            blocks.push(Block::Note(self.member_text(code), Tone::Error));
        }
    }

    pub(super) fn sign_in(&self, blocks: &mut Vec<Block>) {
        let free = !self.busy();
        blocks.push(Block::Heading(self.own(Own::LinkSignIn)));
        self.link_problem(blocks);
        blocks.push(Block::Note(self.own(Own::LinkPasswordOnly), Tone::Muted));
        let example = "https://chart.example.com".to_string();
        blocks.push(self.field_with("member.server", self.own(Own::LinkServer), example, false));
        blocks.push(self.field("member.email", "Email".into()));
        let password = self.t("mt5.field.password");
        blocks.push(self.field_with("member.password", password, String::new(), true));
        let sign_in = Press::new("member.sign_in", self.own(Own::LinkGo)).primary();
        blocks.push(Block::Buttons(String::new(), vec![sign_in.enabled(free)]));
    }

    pub(super) fn code(&self, blocks: &mut Vec<Block>) {
        let free = !self.busy();
        blocks.push(Block::Heading(self.own(Own::LinkCode)));
        self.link_problem(blocks);
        let hint = "https://…/#ABCDE-FGHJK".to_string();
        blocks.push(self.field_with("member.code", self.own(Own::LinkCodeLabel), hint, false));
        let join = Press::new("member.join", self.own(Own::LinkCodeGo))
            .primary()
            .enabled(free);
        blocks.push(Block::Buttons(String::new(), vec![join]));
    }

    fn linked(&self, blocks: &mut Vec<Block>, member: &Value) {
        let text = |name: &str| member[name].as_str().unwrap_or_default().to_string();
        let fact = |label: Own, value, tone| Block::Fact(self.own(label), value, tone);
        let state = self.own(Own::LinkedState);
        blocks.push(fact(Own::LinkState, state, Tone::Positive));
        blocks.push(fact(Own::LinkServer, text("server"), Tone::Foreground));
        if !text("email").is_empty() {
            let email = Block::Fact("Email".into(), text("email"), Tone::Foreground);
            blocks.push(email);
        }
        if !text("problem").is_empty() {
            blocks.push(Block::Note(self.member_text(&text("problem")), Tone::Error));
        }
        let accounts = member["accounts"].as_object().into_iter().flatten();
        let states: Vec<&Value> = accounts.map(|(_, one)| &one["state"]).collect();
        let online = states.iter().filter(|state| **state == "online").count();
        let tone = if online > 0 {
            Tone::Positive
        } else {
            Tone::Warning
        };
        let count = format!("{online} / {}", states.len());
        blocks.push(fact(Own::LinkAccounts, count, tone));
        let manage = Press::new("goto|mt5", self.own(Own::LinkManage)).primary();
        let sources = Press::new("goto|sources", self.own(Own::LinkSources));
        let out = Press::new("member.out", self.own(Own::LinkOut)).danger();
        blocks.push(Block::Buttons(String::new(), vec![manage, sources, out]));
    }

    pub(super) fn member_sources(&self, blocks: &mut Vec<Block>) {
        let member = self.get("member");
        let signed = member["signedIn"] == json!(true);
        blocks.push(Block::Note(self.own(Own::LinkSourcesWhy), Tone::Muted));
        if let Some(code) = member["problem"].as_str().filter(|code| !code.is_empty()) {
            blocks.push(Block::Note(self.member_text(code), Tone::Error));
        }
        if !signed {
            blocks.push(Block::Note(
                self.own(Own::LinkSourcesNeedSignIn),
                Tone::Warning,
            ));
            blocks.push(Block::Buttons(
                String::new(),
                vec![Press::new("goto|account", self.own(Own::LinkGoAccount)).primary()],
            ));
        }
        let Some(sources) = member["sources"].as_array() else {
            return;
        };
        for source in sources {
            let id = source["id"].as_str().unwrap_or_default();
            let name = source["name"].as_str().unwrap_or(id);
            let on = source["on"].as_bool().unwrap_or(false);
            let auto_start = source["autoStart"].as_bool().unwrap_or(false);
            let (state_text, state_tone) = match source["state"].as_str() {
                Some("online") => (Own::LinkedState, Tone::Positive),
                Some("connecting" | "waiting") => (Own::StateStarting, Tone::Warning),
                Some("refused") => (Own::StateError, Tone::Error),
                _ => (Own::StateOff, Tone::Muted),
            };
            blocks.push(Block::Fact(
                name.to_string(),
                self.own(state_text),
                state_tone,
            ));
            let toggle = if on {
                Press::new(format!("member.source_off|{id}"), self.own(Own::LinkOff))
            } else {
                Press::new(format!("member.source_on|{id}"), self.own(Own::LinkOn)).primary()
            };
            let auto = if auto_start {
                Press::new(
                    format!("member.source_auto_off|{id}"),
                    self.own(Own::LinkSourceAutoOn),
                )
            } else {
                Press::new(
                    format!("member.source_auto_on|{id}"),
                    self.own(Own::LinkSourceAutoOff),
                )
            };
            blocks.push(Block::Buttons(
                String::new(),
                vec![toggle.enabled(signed), auto],
            ));
        }
    }

    fn member_text(&self, code: &str) -> String {
        let key = format!("member.{code}");
        let text = self.t(&key);
        if text == key {
            self.t("member.refused")
        } else {
            text
        }
    }

    /// How one MT5 account is linked: its text and tone, and whether it is switched on.
    pub(super) fn link_of(&self, id: &str) -> (String, Tone, bool) {
        let one = &self.get("member")["accounts"][id];
        let on = one["on"].as_bool().unwrap_or(true);
        let (text, tone) = match one["state"].as_str() {
            Some("online") => (Own::LinkedState, Tone::Positive),
            Some("connecting" | "waiting") => (Own::StateStarting, Tone::Warning),
            Some("refused") => (Own::StateError, Tone::Error),
            _ => (Own::StateOff, Tone::Muted),
        };
        (self.own(text), tone, on)
    }

    pub(super) fn member_arrived(&mut self, value: &Value) {
        if !self.form.contains_key("member.server") {
            self.set("member.server", value["server"].clone());
        }
        if value["signedIn"] == json!(true) {
            self.forget("member.password");
            self.forget("member.code");
        }
    }

    /// The trade app passes a code, so nothing has to be typed.
    pub fn use_code(&mut self, code: &str) -> Vec<Effect> {
        ask("member_code", json!({ "code": code }))
    }

    pub(super) fn member_press(&mut self, name: &str, one: &str) -> Vec<Effect> {
        match name {
            "member.open" => {
                self.go(Step::SignIn);
                Vec::new()
            }
            "member.open_code" => {
                self.go(Step::Code);
                Vec::new()
            }
            "member.sign_in" => {
                let params = json!({
                    "server": self.typed("member.server"),
                    "email": self.typed("member.email").trim(),
                    "password": self.typed("member.password"),
                });
                self.forget("member.password");
                ask("member_sign_in", params)
            }
            "member.join" => {
                let code = self.typed("member.code");
                self.use_code(code.trim())
            }
            "member.out" => vec![Effect::Confirm {
                text: self.own(Own::LinkOutText),
                button: self.own(Own::LinkOut),
                yes: "member.out_now".into(),
            }],
            "member.out_now" => ask("member_sign_out", json!({})),
            "member.source_on" => ask("member_share", json!({ "id": one, "on": true })),
            "member.source_off" => ask("member_share", json!({ "id": one, "on": false })),
            "member.source_auto_on" => ask(
                "member_source_autostart",
                json!({ "id": one, "autoStart": true }),
            ),
            "member.source_auto_off" => ask(
                "member_source_autostart",
                json!({ "id": one, "autoStart": false }),
            ),
            "member.share" => {
                let id = self.marked.get(&Page::Mt5).cloned().unwrap_or_default();
                ask("member_share", json!({ "id": id, "on": one == "on" }))
            }
            _ => Vec::new(),
        }
    }
}
