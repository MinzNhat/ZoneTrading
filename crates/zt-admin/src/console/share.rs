//! How others reach this host: a temporary link, or the owner's domain.
use super::{ask, png_of, Console, Effect, Step};
use crate::text::Own;
use serde_json::json;
use zt_ui::components::{Block, Press, Tone};

impl Console {
    pub(super) fn share(&self, blocks: &mut Vec<Block>) {
        self.quick_link(blocks);
        self.domain(blocks);
    }

    fn quick_link(&self, blocks: &mut Vec<Block>) {
        let share = self.get("share");
        let state = share["state"].as_str().unwrap_or("stopped");
        let url = share["url"].as_str().unwrap_or_default();
        let active = matches!(state, "online" | "starting");
        let tone = match state {
            "online" => Tone::Positive,
            "error" => Tone::Error,
            "starting" => Tone::Warning,
            _ => Tone::Muted,
        };
        let label = self.t(&format!("share.state.{state}"));
        blocks.push(Block::Heading(self.own(Own::QuickTitle)));
        blocks.push(Block::Fact(self.t("share.status"), label, tone));
        if let Some(text) = self.message(&share["detail"]) {
            blocks.push(Block::Note(text, Tone::Error));
        }
        if let Some(issue) = share["diagnostic"].as_str().filter(|s| !s.is_empty()) {
            if active {
                blocks.push(Block::Note(self.own(Own::TunnelRetrying), Tone::Warning));
            }
            blocks.push(Block::Fact(
                self.own(Own::TunnelDiagnostic),
                issue.into(),
                Tone::Warning,
            ));
        }
        let mut presses = vec![if active {
            Press::new("share.off", self.t("share.disable"))
        } else {
            Press::new("share.on", self.t("share.enable")).primary()
        }];
        if !url.is_empty() {
            let label = self.t("share.url");
            blocks.push(Block::Fact(label, url.into(), Tone::Foreground));
            presses.push(Press::new(format!("copy|{url}"), self.t("share.copy")));
            presses.push(Press::new(format!("open|{url}"), self.t("share.open")));
        }
        blocks.push(Block::Buttons(String::new(), presses));
        if let (false, Some(picture)) = (url.is_empty(), self.get("share_qr").as_str()) {
            blocks.push(Block::Picture(png_of(picture), self.t("share.qr")));
        }
        if let Some(key) = share["guest"].as_str().filter(|_| active) {
            blocks.push(Block::Note(self.t(key), Tone::Warning));
        }
        for (key, name) in [
            ("autoStart", "share.auto_start"),
            ("disableGuest", "share.disable_guest"),
            ("keepRunning", "share.keep_running"),
        ] {
            blocks.push(Block::Switch {
                key: format!("share.{key}"),
                label: self.t(name),
                on: share[key].as_bool().unwrap_or(false),
            });
        }
    }

    fn domain(&self, blocks: &mut Vec<Block>) {
        let domain = self.get("domain");
        let (label, tone) = match domain["state"].as_str() {
            Some("online") => (Own::StateOn, Tone::Positive),
            Some("starting") => (Own::StateStarting, Tone::Warning),
            Some("error") => (Own::StateError, Tone::Error),
            _ => (Own::StateOff, Tone::Muted),
        };
        blocks.push(Block::Heading(self.own(Own::DomainTitle)));
        let label = self.own(label);
        blocks.push(Block::Fact(self.t("share.status"), label, tone));
        if let Some(key) = domain["detail"].as_str().filter(|key| !key.is_empty()) {
            blocks.push(Block::Note(self.t(key), Tone::Error));
        }
        let address = domain["address"].as_str().unwrap_or_default();
        if !address.is_empty() {
            let label = self.own(Own::DomainName);
            blocks.push(Block::Fact(label, address.into(), Tone::Foreground));
        }
        let on = matches!(domain["state"].as_str(), Some("online" | "starting"));
        let mut presses = vec![Press::new("domain.open", self.own(Own::DomainSetUp)).primary()];
        if on {
            presses.push(Press::new("domain.off", self.own(Own::TurnOff)));
        }
        blocks.push(Block::Buttons(String::new(), presses));
    }

    pub(super) fn domain_edit(&self, blocks: &mut Vec<Block>) {
        let domain = self.get("domain");
        blocks.push(Block::Heading(self.own(Own::DomainSetUp)));
        let ways = vec![
            ("cloudflare".into(), self.own(Own::DomainCloudflare)),
            ("direct".into(), self.own(Own::DomainDirect)),
        ];
        blocks.push(self.choice("domain.mode", self.own(Own::DomainWay), ways));
        let cloudflare = self.typed("domain.mode") != "direct";
        let (name, example) = (self.own(Own::DomainName), "chart.example.com".into());
        blocks.push(self.field_with("domain.address", name, example, false));
        if cloudflare {
            let kept = domain["tokenStored"].as_bool().unwrap_or(false);
            let hint = if kept {
                self.own(Own::DomainTokenKept)
            } else {
                String::new()
            };
            let label = self.own(Own::DomainToken);
            blocks.push(self.field_with("domain.token", label, hint, true));
        }
        blocks.push(self.switch("domain.autoStart", self.own(Own::DomainAuto)));
        let save = Press::new("domain.save", self.own(Own::SaveOn)).primary();
        blocks.push(Block::Buttons(String::new(), vec![save]));
    }

    pub(super) fn share_press(&mut self, name: &str) -> Vec<Effect> {
        match name {
            "share.on" => ask("share_enable", json!({})),
            "share.off" => ask("share_disable", json!({})),
            "domain.open" => {
                let saved = self.get("domain").clone();
                for name in ["mode", "address", "autoStart"] {
                    self.set(&format!("domain.{name}"), saved[name].clone());
                }
                self.go(Step::Domain);
                Vec::new()
            }
            "domain.off" => ask("domain_stop", json!({})),
            "domain.save" => {
                let params = json!({
                    "mode": self.typed("domain.mode"),
                    "address": self.typed("domain.address"),
                    "token": self.typed("domain.token"),
                    "autoStart": self.on("domain.autoStart"),
                });
                self.forget("domain.token");
                ask("domain_save", params)
            }
            _ => Vec::new(),
        }
    }
}
