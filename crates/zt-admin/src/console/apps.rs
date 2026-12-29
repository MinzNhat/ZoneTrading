//! The apps to hand out, already set to this host.
use super::{ask, png_of, Console, Effect};
use crate::text::Own;
use serde_json::json;
use zt_ui::components::{Block, Press, Tone};

const PLACE: &str = "app.place";

impl Console {
    /// Where the apps will be used; until chosen, whatever works now.
    fn place(&self) -> String {
        let chosen = self.typed(PLACE);
        if !chosen.is_empty() {
            return chosen;
        }
        let public = self.get("apps")["address"].as_str().unwrap_or_default();
        if public.is_empty() { "lan" } else { "public" }.into()
    }

    fn app_address(&self) -> &str {
        let name = match self.place().as_str() {
            "lan" => "lan",
            "here" => "local",
            _ => "address",
        };
        self.get("apps")[name].as_str().unwrap_or_default()
    }

    /// Other devices reach this address now.
    fn reachable(&self) -> bool {
        let lan_on = self.get("apps")["lanOn"] == json!(true);
        !self.app_address().is_empty() && (self.place() != "lan" || lan_on)
    }

    pub(super) fn apps(&self, blocks: &mut Vec<Block>) {
        let (place, address) = (self.place(), self.app_address().to_string());
        let places = [
            ("public", Own::PlacePublic),
            ("lan", Own::PlaceLan),
            ("here", Own::PlaceHere),
        ];
        let places = places.map(|(id, text)| {
            let press = Press::new(format!("pick|{PLACE}|{id}"), self.own(text));
            press.active(id == place)
        });
        blocks.push(Block::Buttons(self.own(Own::AppsPlace), places.into()));
        let (shown, tone) = if address.is_empty() {
            (self.own(Own::AppsNoAddress), Tone::Warning)
        } else {
            (address.clone(), Tone::Positive)
        };
        blocks.push(Block::Fact(self.own(Own::AppsAddress), shown, tone));
        if place == "public" && address.contains(".trycloudflare.com") {
            blocks.push(Block::Note(self.own(Own::AppsTemporary), Tone::Warning));
        }
        let (free, known) = (!self.busy(), !address.is_empty());
        let mut presses = Vec::new();
        if place != "here" {
            let both = Press::new("app.make|all", self.own(Own::MakeBoth)).primary();
            presses.push(both.enabled(free && known));
        }
        if place == "public" && !known {
            presses.push(Press::new("goto|share", self.t("tab.share")));
        }
        presses.push(Press::new("folder|apps", self.own(Own::OpenAppsFolder)));
        blocks.push(Block::Buttons(String::new(), presses));

        self.app(blocks, "windows", Own::AppWindows);
        if place != "here" {
            self.app(blocks, "android", Own::AppAndroid);
        }
        let local = self.get("apps")["local"].as_str().unwrap_or_default();
        let web = if self.reachable() { &address } else { local };
        let presses = vec![
            Press::new(format!("open|{web}"), self.t("share.open")),
            Press::new(format!("copy|{web}"), self.t("share.copy")),
        ];
        blocks.push(Block::Heading(self.own(Own::AppWeb)));
        blocks.push(Block::Buttons(String::new(), presses));
    }

    fn app(&self, blocks: &mut Vec<Block>, platform: &str, title: Own) {
        let address = self.app_address();
        blocks.push(Block::Heading(self.own(title)));
        if self.get("apps")["apps"][platform].is_null() {
            let text = self.own(Own::AppNotIncluded);
            return blocks.push(Block::Note(text, Tone::Muted));
        }
        let make = Press::new(format!("app.make|{platform}"), self.own(Own::MakeApp));
        let mut presses = vec![make.enabled(!self.busy() && !address.is_empty())];
        if self.reachable() {
            let link = format!("copy|{address}/api/apps/{platform}");
            presses.push(Press::new(link, self.own(Own::CopyDownload)));
        }
        blocks.push(Block::Buttons(String::new(), presses));
        let picture = self.get("app_qr").as_str().unwrap_or_default();
        if platform == "android" && self.reachable() && !picture.is_empty() {
            let text = self.own(Own::PhoneScan);
            blocks.push(Block::Picture(png_of(picture), text));
        }
    }

    /// The phone's download link as a picture, for the address that is chosen now.
    pub(super) fn app_picture(&mut self) -> Vec<Effect> {
        let offered = !self.get("apps")["apps"]["android"].is_null();
        if !offered || !self.reachable() || self.place() == "here" {
            return Vec::new();
        }
        let link = format!("{}/api/apps/android", self.app_address());
        self.qr_of("app_qr_for", link)
    }

    pub(super) fn app_press(&mut self, name: &str, platform: &str) -> Vec<Effect> {
        let params = json!({ "platform": platform, "place": self.place() });
        match name {
            "app.make" if self.place() == "lan" && !self.reachable() => vec![Effect::Confirm {
                text: self.own(Own::AppsLanAsk),
                button: self.own(Own::AppsLanGo),
                yes: format!("app.lan|{platform}"),
            }],
            "app.make" => ask("app_make", params),
            "app.lan" => {
                let mut effects = ask("lan_enable", json!({}));
                effects.extend(ask("app_make", params));
                effects
            }
            _ => Vec::new(),
        }
    }
}
