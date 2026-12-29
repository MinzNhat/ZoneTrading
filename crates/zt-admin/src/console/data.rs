//! Backups, restoring, export and import.
use super::{ask, strings, Console, Effect, Step};
use crate::text::Own;
use serde_json::{json, Value};
use zt_ui::components::{Block, Press, Tone};

const KINDS: [&str; 5] = ["documents", "journal", "history", "news_csv", "news_json"];
/// The line of buttons holds twelve, and one of them stands for everybody.
const PEOPLE: usize = 11;

impl Console {
    pub(super) fn backups(&self, blocks: &mut Vec<Block>) {
        let free = !self.busy();
        let data = self.get("data");
        let line = |presses| Block::Buttons(String::new(), presses);
        let now = Press::new("data.backup", self.t("data.backup.now")).primary();
        let folder = Press::new("folder|backups", self.t("data.backup.open_folder"));
        let schedule = Press::new("data.schedule_open", self.t("data.schedule.title"));
        blocks.push(Block::Heading(self.t("data.backup.title")));
        let last = data["schedule"]["lastRun"].as_str().unwrap_or_default();
        let last = match last {
            "" => self.t("data.schedule.never"),
            last => last.to_string(),
        };
        let last = self.with("data.schedule.last", json!({ "when": last }));
        let on = data["schedule"]["enabled"] == json!(true);
        let (state, tone) = if on {
            (Own::SwitchedOn, Tone::Positive)
        } else {
            (Own::SwitchedOff, Tone::Muted)
        };
        let label = self.t("data.schedule.title");
        blocks.push(Block::Fact(label, self.own(state), tone));
        blocks.push(Block::Note(last, Tone::Muted));
        blocks.push(line(vec![now.enabled(free), schedule, folder]));

        let choose = Press::new("data.choose", self.t("data.restore.choose"));
        blocks.push(Block::Heading(self.t("data.restore.title")));
        blocks.push(line(vec![choose.enabled(free)]));

        let export = Press::new("data.export_open", self.t("data.export.title"));
        blocks.push(Block::Heading(self.t("data.export.title")));
        blocks.push(line(vec![export.enabled(free)]));

        let choose = Press::new("data.import_choose", self.t("data.import.choose"));
        blocks.push(Block::Heading(self.t("data.import.title")));
        blocks.push(line(vec![choose.enabled(free)]));
    }

    pub(super) fn schedule(&self, blocks: &mut Vec<Block>) {
        let when = vec![
            ("daily".into(), self.t("data.schedule.daily")),
            ("startup".into(), self.t("data.schedule.startup")),
        ];
        let save = Press::new("data.schedule", self.t("data.schedule.save")).primary();
        let browse = Press::new("data.browse", self.t("data.schedule.browse"));
        blocks.push(Block::Heading(self.t("data.schedule.title")));
        blocks.push(self.switch("data.enabled", self.t("data.schedule.enabled")));
        blocks.push(self.choice("data.mode", self.t("data.schedule.mode"), when));
        blocks.push(self.field("data.time", self.t("host.backup_time")));
        blocks.push(self.field("data.retention", self.t("data.schedule.retention")));
        let folder = self.t("data.schedule.folder");
        blocks.push(self.field_and("data.folder", folder, browse));
        blocks.push(Block::Buttons(String::new(), vec![save]));
    }

    pub(super) fn export(&self, blocks: &mut Vec<Block>) {
        let (free, data) = (!self.busy(), self.get("data"));
        let mut people = vec![(String::new(), self.t("data.export.all"))];
        let emails = strings(&data["users"]).take(PEOPLE);
        people.extend(emails.map(|email| (email.to_string(), email.to_string())));
        let presses = KINDS.map(|kind| {
            let label = self.t(&format!("data.export.{kind}"));
            Press::new(format!("data.export|{kind}"), label).enabled(free)
        });
        blocks.push(Block::Heading(self.t("data.export.title")));
        blocks.push(self.choice("data.email", self.t("data.export.user"), people));
        blocks.push(Block::Buttons(String::new(), presses.into()));
    }

    fn open_schedule(&mut self) {
        let value = self.get("data").clone();
        let schedule = &value["schedule"];
        for name in ["enabled", "mode", "time"] {
            self.set(&format!("data.{name}"), schedule[name].clone());
        }
        self.set("data.retention", json!(schedule["retention"].to_string()));
        self.set("data.folder", value["folder"].clone());
        self.go(Step::Schedule);
    }

    pub(super) fn data_press(&mut self, name: &str, one: &str) -> Vec<Effect> {
        let path = |key: &str| json!({ "path": self.typed(key) });
        match name {
            "data.backup" => ask("backup_now", json!({})),
            "data.schedule" => ask(
                "backup_schedule",
                json!({
                    "enabled": self.on("data.enabled"),
                    "mode": self.typed("data.mode"),
                    "time": self.typed("data.time").trim(),
                    "retention": self.typed("data.retention").trim().parse::<u32>().ok(),
                    "folder": self.typed("data.folder").trim(),
                }),
            ),
            "data.schedule_open" => {
                self.open_schedule();
                Vec::new()
            }
            "data.export_open" => {
                self.set("data.email", json!(""));
                self.go(Step::Export);
                Vec::new()
            }
            "data.browse" => vec![Effect::PickFolder("data.folder".into())],
            "data.choose" => vec![Effect::PickFile("data.restore_file".into(), "zip")],
            "data.restore_file" => ask("restore_preview", path(name)),
            "data.restore" => ask("restore_apply", path("data.restore_file")),
            "data.import_choose" => vec![Effect::PickFile("data.import_file".into(), "json")],
            "data.import_file" => ask("import_preview", path(name)),
            "data.import" => ask("import_apply", path("data.import_file")),
            "data.export" => {
                self.set("data.kind", json!(one));
                ask("export_name", json!({ "kind": one }))
            }
            _ => Vec::new(),
        }
    }

    /// Exports go beside the backups, so there is no second dialog to answer.
    pub(super) fn export_named(&mut self, name: &Value) -> Vec<Effect> {
        let folder = self.get("data")["folder"].as_str().unwrap_or_default();
        let name = name.as_str().unwrap_or_default();
        let params = json!({
            "kind": self.typed("data.kind"),
            "email": self.typed("data.email"),
            "path": format!("{folder}\\{name}"),
        });
        ask("export", params)
    }

    pub(super) fn import_ready(&mut self, value: &Value) -> Vec<Effect> {
        let text = value["text"].as_str().unwrap_or_default().to_string();
        if value["importable"] != json!(true) {
            self.say(text, Tone::Warning);
            return Vec::new();
        }
        vec![Effect::Confirm {
            text,
            button: self.t("data.import.title"),
            yes: "data.import".into(),
        }]
    }
}
