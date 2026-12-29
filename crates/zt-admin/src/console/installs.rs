//! Installing MT5 and looking after the installations on this PC. Core checks every path again
//! before it removes anything, and asks for the name of the installation.
use super::{ask, strings, Console, Effect, Step};
use crate::text::Own;
use serde_json::{json, Value};
use zt_ui::components::{Block, Cell, Press, Tone};

impl Console {
    pub(super) fn install(&self, blocks: &mut Vec<Block>) {
        let ways = ["official", "url", "file"]
            .map(|id| (id.to_string(), self.t(&format!("mt5.install.{id}"))));
        let browse = |key: &str| {
            let press = Press::new(key, self.t("mt5.button.browse"));
            Block::Buttons(String::new(), vec![press])
        };
        blocks.push(Block::Heading(self.t("mt5.install.title")));
        blocks.push(self.choice("install.source", self.t("mt5.install.source"), ways.into()));
        match self.typed("install.source").as_str() {
            "url" => blocks.push(self.field("install.url", self.t("mt5.install.url"))),
            "file" => {
                blocks.push(self.field("install.file", self.t("mt5.install.file")));
                blocks.push(browse("install.browse"));
            }
            _ => {}
        }
        blocks.push(self.field("install.target", self.t("mt5.install.target")));
        let free = !self.busy();
        let installing = self.job_method() == Some("install_start");
        let start_label = if installing {
            self.own(Own::InstallingShort)
        } else {
            self.t("mt5.install.start")
        };
        let start = Press::new("install.start", start_label).primary();
        let stop = Press::new("install.cancel", self.t("button.cancel"));
        let presses = vec![start.enabled(free), stop.enabled(!free)];
        blocks.push(Block::Buttons(String::new(), presses));
    }

    pub(super) fn installed(&mut self, value: &Value) -> Vec<Effect> {
        match strings(&value["found"]).next() {
            Some(path) => ask("mt5_new", json!({ "terminalPath": path })),
            None => {
                self.say(self.t("mt5.install.none"), Tone::Warning);
                Vec::new()
            }
        }
    }

    fn found(&self) -> &[Value] {
        let found = self.get("installations").as_array();
        found.map_or(&[], Vec::as_slice)
    }

    pub(super) fn terminal_choices(&self) -> Vec<(String, String)> {
        self.found()
            .iter()
            .filter(|one| one["stale"] != true && one["missing"] != true)
            .filter_map(|one| {
                let folder = one["path"].as_str()?.trim_end_matches(['\\', '/']);
                if folder.is_empty() {
                    return None;
                }
                let name = one["name"].as_str().unwrap_or(folder);
                Some((
                    format!("{folder}\\terminal64.exe"),
                    format!("{name} — {folder}"),
                ))
            })
            .collect()
    }

    fn installation(&self) -> Option<&Value> {
        let marked = self.typed("installs.marked").parse().ok();
        let mut found = self.found().iter();
        found.find(|one| marked.is_some() && one["index"].as_u64() == marked)
    }

    pub(super) fn installs(&self, blocks: &mut Vec<Block>) {
        let (one, free) = (self.installation(), !self.busy());
        let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
        let names = ["name", "path", "size", "configured", "running"];
        let names = names.map(|name| self.t(&format!("mt5.manage.col.{name}")));
        blocks.push(Block::Heading(self.t("mt5.manage.title")));
        blocks.push(Block::Note(self.t("mt5.manage.warning"), Tone::Warning));
        let kinds = [
            ("used", Own::InstallsUsed),
            ("free", Own::InstallsFree),
            ("running", Own::Mt5Running),
        ];
        let kinds = kinds.map(|(id, text)| (id.to_string(), self.own(text)));
        self.list_tools(blocks, "installs", kinds.into(), Vec::new());
        blocks.push(Block::Columns(names.into()));
        let mut shown = 0;
        for item in self.found() {
            let stale = item["stale"] == json!(true);
            let running = item["running"] == json!(true);
            let used = item["configured"]
                .as_array()
                .is_some_and(|ids| !ids.is_empty());
            let mut kinds = vec![if used { "used" } else { "free" }];
            if running {
                kinds.push("running");
            }
            let words = [text(&item["name"]), text(&item["path"])];
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            if !self.list_keeps("installs", &words, &kinds) {
                continue;
            }
            shown += 1;
            let yes = |on: bool| self.t(if on { "mt5.yes" } else { "mt5.no" });
            let place = if stale {
                self.t("mt5.manage.stale")
            } else {
                text(&item["path"])
            };
            blocks.push(Block::Row {
                key: format!("installs.mark|{}", item["index"]),
                chosen: one == Some(item),
                cells: vec![
                    Cell(text(&item["name"]), Tone::Foreground),
                    Cell(place, if stale { Tone::Muted } else { Tone::Foreground }),
                    Cell(text(&item["size"]), Tone::Foreground),
                    Cell(yes(used), if used { Tone::Positive } else { Tone::Muted }),
                    Cell(
                        yes(running),
                        if running { Tone::Positive } else { Tone::Muted },
                    ),
                ],
            });
        }
        let empty = self.own(Own::EmptyInstalls);
        if free || !self.found().is_empty() {
            self.list_count(blocks, "installs", shown, self.found().len(), empty);
        }
        let Some(one) = one else {
            let again = Press::new("installs.scan", self.t("mt5.manage.refresh"));
            let presses = vec![again.enabled(free)];
            return blocks.push(Block::Buttons(String::new(), presses));
        };
        let is = |name: &str| one[name] == json!(true);
        let used = one["configured"]
            .as_array()
            .is_some_and(|ids| !ids.is_empty());
        let button = |key: &str, text: &str| Press::new(key, self.t(text));
        let presses = vec![
            button("installs.scan", "mt5.manage.refresh").enabled(free),
            button("installs.forget", "mt5.manage.remove_app").enabled(used),
            button("installs.close", "mt5.manage.close_terminal").enabled(is("running")),
            button("installs.plan", "mt5.manage.delete_folder")
                .danger()
                .enabled(free && !is("stale")),
            button("installs.uninstall", "mt5.manage.uninstall")
                .danger()
                .enabled(free && is("uninstaller") && !is("stale")),
            button("installs.clean", "mt5.manage.clean_registry").enabled(free && is("stale")),
        ];
        blocks.push(Block::Card(text(&one["name"]), presses));
        blocks.push(self.switch("installs.backup", self.t("mt5.manage.backup")));
        blocks.push(self.switch("installs.data", self.t("mt5.manage.delete_data")));
        let label = self.own(Own::DeleteName);
        blocks.push(self.field_with("installs.name", label, text(&one["name"]), false));
    }

    /// What is taken away: the folder, with its data when that is switched on.
    fn removal(&self) -> Value {
        let one = self.installation().unwrap_or(&Value::Null);
        json!({
            "index": one["index"],
            "deleteFolder": true,
            "deleteData": self.on("installs.data"),
            "backup": self.on("installs.backup"),
            "confirmName": self.typed("installs.name").trim(),
            "silent": false,
        })
    }

    pub(super) fn plan_arrived(&mut self, _params: &Value, value: &Value) -> Vec<Effect> {
        let mut lines = vec![self.t("mt5.delete.paths")];
        lines.extend(strings(&value["lines"]).map(str::to_string));
        lines.push(self.with("mt5.delete.total", json!({ "size": value["total"] })));
        vec![Effect::Confirm {
            text: lines.join("\n"),
            button: self.t("mt5.delete.confirm"),
            yes: "installs.delete_now".into(),
        }]
    }

    pub(super) fn install_press(&mut self, name: &str, one: &str) -> Vec<Effect> {
        let index = self.installation().map(|item| item["index"].clone());
        let index = json!({ "index": index });
        match name {
            "install.open" => {
                self.forget("install.");
                self.set("install.source", json!("official"));
                self.go(Step::Mt5Install);
                ask("install_defaults", json!({}))
            }
            "install.browse" => vec![Effect::PickFile("install.file".into(), "exe")],
            "install.start" => ask(
                "install_start",
                json!({
                    "source": self.typed("install.source"),
                    "url": self.typed("install.url").trim(),
                    "file": self.typed("install.file").trim(),
                    "target": self.typed("install.target").trim(),
                }),
            ),
            "install.cancel" => match &self.job {
                Some(job) => ask("job_cancel", json!({ "id": job.id })),
                None => Vec::new(),
            },
            "installs.open" => {
                self.forget("installs.");
                self.set("installs.backup", json!(true));
                self.go(Step::Mt5Installs);
                ask("installations", json!({}))
            }
            "installs.scan" => ask("installations", json!({})),
            "installs.mark" => {
                self.set("installs.marked", json!(one));
                self.set("installs.name", json!(""));
                Vec::new()
            }
            "installs.forget" => ask("installation_remove_app", index),
            "installs.close" => ask("installation_close", index),
            "installs.clean" => ask("installation_clean_registry", index),
            "installs.plan" => ask("installation_plan", self.removal()),
            "installs.delete_now" => ask("installation_delete", self.removal()),
            "installs.uninstall" => ask("installation_uninstall", self.removal()),
            _ => Vec::new(),
        }
    }
}
