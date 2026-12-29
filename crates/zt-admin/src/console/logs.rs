use super::{strings, Console};
use serde_json::{json, Value};
use zt_ui::components::{Block, Press};

const SHOWN: usize = 600;

impl Console {
    pub(super) fn log_filter(&self) -> Value {
        let level = self.typed("log.level");
        json!({ "level": level, "query": self.typed("log.query") })
    }

    pub(super) fn logs(&self, blocks: &mut Vec<Block>) {
        let levels = ["", "INFO", "WARNING", "ERROR"].map(|level| {
            let label = match level {
                "" => self.t("logs.all"),
                level => level.to_string(),
            };
            (level.to_string(), label)
        });
        let file = Press::new("folder|logs", self.t("logs.open_file"));
        blocks.push(self.choice("log.level", self.t("logs.level"), levels.into()));
        blocks.push(self.field("log.query", self.t("logs.search")));
        blocks.push(Block::Buttons(String::new(), vec![file]));
        // The newest first: that is what one looks for.
        let lines: Vec<&str> = strings(&self.get("logs")["lines"]).collect();
        let newest = lines.iter().rev().take(SHOWN);
        blocks.extend(newest.map(|line| Block::Line(line.to_string())));
    }
}
