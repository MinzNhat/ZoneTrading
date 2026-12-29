//! The first page: whether the host runs and where it is reached.
use super::{ask, strings, Console, Effect};
use crate::text::Own;
use serde_json::json;
use zt_ui::components::{Block, Press, Tone};

/// How many of the latest log lines are shown.
const RECENT: usize = 14;

impl Console {
    pub(super) fn server(&self, blocks: &mut Vec<Block>) {
        let server = &self.snapshot()["server"];
        let state = server["state"].as_str().unwrap_or("starting");
        let running = state == "running";
        let tone = match state {
            "running" => Tone::Positive,
            "error" => Tone::Error,
            _ => Tone::Warning,
        };
        let url = server["url"].as_str().unwrap_or_default();
        let public = self.snapshot()["publicUrl"].as_str().unwrap_or_default();
        let (public, public_tone) = if public.is_empty() {
            (self.own(Own::OnlyHere), Tone::Muted)
        } else {
            (public.to_string(), Tone::Positive)
        };
        let folder = self.snapshot()["dataDir"].as_str().unwrap_or_default();
        let state_text = self.t(&format!("status.{state}"));
        // The three things one looks for first, then where the data lives.
        blocks.push(Block::Stats(vec![
            (state_text, self.t("status.label"), tone),
            (url.into(), self.t("url.label"), Tone::Foreground),
            (public, self.own(Own::PublicAddress), public_tone),
        ]));
        blocks.push(Block::Fact(
            self.t("data.folder"),
            folder.into(),
            Tone::Foreground,
        ));
        if let Some(port) = server["suggestedPort"].as_u64() {
            let used = json!({ "port": server["port"] });
            blocks.push(Block::Note(self.with("port.in_use", used), Tone::Error));
            let text = self.with("button.use_port", json!({ "port": port }));
            let press = Press::new("server.port", text).primary();
            blocks.push(Block::Buttons(String::new(), vec![press]));
        }
        let presses = vec![
            Press::new(format!("open|{url}"), self.own(Own::OpenWeb))
                .primary()
                .enabled(running),
            Press::new("server.start", self.t("button.start"))
                .enabled(matches!(state, "stopped" | "error")),
            Press::new("server.stop", self.t("button.stop")).enabled(running),
            Press::new("folder|data", self.t("button.open_data")),
        ];
        blocks.push(Block::Buttons(String::new(), presses));
        blocks.push(Block::Heading(self.t("log.recent")));
        let lines: Vec<&str> = strings(&self.get("logs")["lines"]).collect();
        let recent = &lines[lines.len().saturating_sub(RECENT)..];
        blocks.extend(recent.iter().map(|line| Block::Line(line.to_string())));
    }

    pub(super) fn server_press(&mut self, name: &str) -> Vec<Effect> {
        let mut effects = match name {
            "server.start" => ask("server_start", json!({})),
            "server.stop" => ask("server_stop", json!({})),
            "server.port" => {
                let port = self.snapshot()["server"]["suggestedPort"].clone();
                ask("server_use_port", json!({ "port": port }))
            }
            _ => return Vec::new(),
        };
        effects.extend(ask("snapshot", json!({})));
        effects
    }
}
