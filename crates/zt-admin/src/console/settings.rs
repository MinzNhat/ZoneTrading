use super::{ask, strings, Console, Effect, Step};
use crate::text::Own;
use serde_json::{json, Value};
use zt_ui::components::{Block, Press, Tone};

impl Console {
    pub(super) fn settings(&self, blocks: &mut Vec<Block>) {
        let saved = self.get("settings");
        let fact = |label: String, value: String| Block::Fact(label, value, Tone::Foreground);
        let open = saved["host"] == json!("0.0.0.0");
        let access = if open {
            "settings.lan"
        } else {
            "settings.local_only"
        };
        blocks.push(fact(self.t("settings.port"), saved["port"].to_string()));
        blocks.push(fact(self.t("settings.access"), self.t(access)));
        if open {
            blocks.push(Block::Note(self.t("settings.lan_warning"), Tone::Warning));
        }
        for id in strings(&saved["knownProviders"]) {
            let on = strings(&saved["providers"]).any(|one| one == id);
            let (state, tone) = if on {
                (Own::SwitchedOn, Tone::Positive)
            } else {
                (Own::SwitchedOff, Tone::Muted)
            };
            let label = self.t(&format!("settings.provider.{id}"));
            // What stands in brackets explains the switch of the form.
            let label = label.split(" (").next().unwrap_or_default().to_string();
            blocks.push(Block::Fact(label.clone(), self.own(state), tone));
            // Switched here at once: no need to open the whole form for one source.
            let flip = if on { Own::SwitchOff } else { Own::SwitchOn };
            let press = Press::new(format!("set.flip.{id}"), self.own(flip));
            let press = if on { press.danger() } else { press };
            blocks.push(Block::Buttons(
                String::new(),
                vec![press.enabled(!saved["port"].is_null())],
            ));
        }
        let level = saved["logLevel"].as_str().unwrap_or_default();
        blocks.push(fact(self.t("settings.log_level"), level.into()));
        let edit = Press::new("set.open", self.own(Own::EditSettings)).primary();
        let reset = Press::new("set.reset", self.t("settings.reset")).danger();
        let known = !saved["port"].is_null();
        blocks.push(Block::Buttons(
            String::new(),
            vec![edit.enabled(known), reset],
        ));
    }

    pub(super) fn settings_edit(&self, blocks: &mut Vec<Block>) {
        let saved = self.get("settings");
        let access = vec![
            ("127.0.0.1".into(), self.t("settings.local_only")),
            ("0.0.0.0".into(), self.t("settings.lan")),
        ];
        blocks.push(Block::Heading(self.own(Own::EditSettings)));
        blocks.push(self.field("set.port", self.t("settings.port")));
        blocks.push(self.choice("set.host", self.t("settings.access"), access));
        if self.typed("set.host") == "0.0.0.0" {
            blocks.push(Block::Note(self.t("settings.lan_warning"), Tone::Warning));
        }
        let providers: Vec<&str> = strings(&saved["knownProviders"]).collect();
        if !providers.is_empty() {
            blocks.push(Block::Heading(self.t("settings.sources")));
            for id in providers {
                let label = self.t(&format!("settings.provider.{id}"));
                blocks.push(self.switch(&format!("set.source.{id}"), label));
            }
        }

        let levels = strings(&saved["logLevels"]).map(|id| (id.to_string(), id.to_string()));
        let save = Press::new("set.save", self.t("settings.save")).primary();
        blocks.push(Block::Heading(self.t("settings.advanced")));
        blocks.push(self.choice(
            "set.logLevel",
            self.t("settings.log_level"),
            levels.collect(),
        ));
        blocks.push(Block::Buttons(String::new(), vec![save]));
    }

    fn open_settings(&mut self) {
        let value = self.get("settings").clone();
        self.set("set.port", json!(value["port"].to_string()));
        for name in ["host", "logLevel"] {
            self.set(&format!("set.{name}"), value[name].clone());
        }
        for id in strings(&value["knownProviders"]) {
            let on = strings(&value["providers"]).any(|one| one == id);
            self.set(&format!("set.source.{id}"), json!(on));
        }
        self.go(Step::Settings);
    }

    pub(super) fn settings_press(&mut self, name: &str) -> Vec<Effect> {
        match name {
            "set.open" => {
                self.open_settings();
                Vec::new()
            }
            flip if flip.starts_with("set.flip.") => {
                let id = &flip["set.flip.".len()..];
                self.open_settings();
                let key = format!("set.source.{id}");
                let now = self.on(&key);
                self.set(&key, json!(!now));
                let mut effects = self.settings_press("set.save");
                self.step = None;
                effects.extend(self.load());
                effects
            }
            "set.save" => {
                let saved = self.get("settings");
                let sources: Vec<&str> = strings(&saved["knownProviders"])
                    .filter(|id| self.on(&format!("set.source.{id}")))
                    .collect();
                let params = json!({
                    "port": self.typed("set.port").trim().parse::<u16>().unwrap_or(0),
                    "host": self.typed("set.host"),
                    "logLevel": self.typed("set.logLevel"),
                    "providers": sources,
                    // An empty key leaves what is stored; its feature is not offered for now.
                    "groqKey": "",
                    "models": saved["models"],
                    "language": self.language.code(),
                });
                ask("settings_save", params)
            }
            "set.reset" => vec![Effect::Confirm {
                text: self.t("settings.reset_confirm"),
                button: self.t("host.yes"),
                yes: "set.reset_now".into(),
            }],
            "set.reset_now" => {
                let mut effects = ask("settings_reset", json!({}));
                effects.extend(self.load());
                effects
            }
            "set.restart_core" => ask("restart_app", json!({})),
            "set.restart_server" => ask("restart_server", json!({})),
            _ => Vec::new(),
        }
    }

    pub(super) fn settings_saved(&mut self, value: &Value) -> Vec<Effect> {
        self.step = None;
        self.say(self.own(Own::Saved), Tone::Positive);
        let mut effects = self.load();
        let restart = if value["restartApp"] == json!(true) {
            Some(("settings.restart_app", "set.restart_core"))
        } else if value["serverChanged"] == json!(true) {
            Some(("settings.restart_server", "set.restart_server"))
        } else {
            None
        };
        if let Some((text, yes)) = restart {
            effects.push(Effect::Confirm {
                text: self.t(text),
                button: self.t("host.yes"),
                yes: yes.into(),
            });
        }
        effects
    }
}
