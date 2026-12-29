//! The pages as data: what Core said and what was typed go in, blocks to draw and things to do
//! come out. Nothing here knows about windows or processes, so it can be tested alone.
mod account;
mod apps;
mod data;
mod guide;
mod installs;
mod logs;
mod mt5;
mod server;
mod settings;
mod share;
#[cfg(test)]
mod tests;
mod users;

use crate::{
    host::{Answer, Problem},
    product::Product,
    text::{dictionary, fill, Language, Own},
};
pub use guide::GUIDE_BUTTON;
use serde_json::{json, Value};
use std::collections::HashMap;
use zt_ui::components::{Block, Press, Tone};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Page {
    /// The connector's own: the ZoneTrading account this PC works for.
    Account,
    #[default]
    Server,
    Mt5,
    /// Built-in public market data sources managed by the user's Connector (e.g. VN Stocks).
    Sources,
    Users,
    Share,
    Apps,
    Data,
    Settings,
    Logs,
}

impl Page {
    pub fn of(product: Product) -> &'static [Self] {
        match product {
            Product::Admin => &Self::ADMIN,
            Product::Connector => &[Self::Account, Self::Mt5, Self::Sources, Self::Logs],
        }
    }

    /// The page that `goto|<name>` means.
    pub fn named(name: &str) -> Self {
        match name {
            "account" => Self::Account,
            "mt5" => Self::Mt5,
            "sources" => Self::Sources,
            "users" => Self::Users,
            "share" => Self::Share,
            _ => Self::Apps,
        }
    }

    const ADMIN: [Self; 8] = [
        Self::Server,
        Self::Mt5,
        Self::Users,
        Self::Share,
        Self::Apps,
        Self::Data,
        Self::Settings,
        Self::Logs,
    ];
}

/// A panel over a page, such as editing one account.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Mt5Edit,
    Mt5Password,
    Mt5Install,
    Mt5Mapping,
    Mt5Journal,
    Mt5Installs,
    UserEdit,
    UserPassword,
    Policy,
    SignIn,
    Code,
    Domain,
    Schedule,
    Export,
    Settings,
}

/// Above and below what a panel holds.
const PANEL_ROOM: f64 = 18.0;

/// The panel over the page: a title, what it holds, and the buttons below that.
#[derive(Debug, PartialEq)]
pub struct Panel {
    pub title: String,
    pub body: Vec<Block>,
    pub foot: Vec<Block>,
    pub wide: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    Ask(&'static str, Value),
    /// Asks the person; `yes` is pressed for them when they agree.
    Confirm {
        text: String,
        button: String,
        yes: String,
    },
    Copy(String),
    /// The chosen file goes into the form under this key, which is then pressed.
    PickFile(String, &'static str),
    PickFolder(String),
    Open(String),
}

/// Something Core does in the background, asked about until it is done.
struct Job {
    id: String,
    method: &'static str,
    progress: Option<f64>,
}

#[derive(Default)]
pub struct Console {
    pub language: Language,
    pub product: Product,
    strings: HashMap<String, String>,
    data: HashMap<&'static str, Value>,
    form: HashMap<String, Value>,
    page: Page,
    step: Option<Step>,
    /// The marked row of each page.
    marked: HashMap<Page, String>,
    notice: Option<(String, Tone)>,
    job: Option<Job>,
}

fn ask(method: &'static str, params: Value) -> Vec<Effect> {
    vec![Effect::Ask(method, params)]
}

fn strings(value: &Value) -> impl Iterator<Item = &str> {
    let items = value.as_array().into_iter().flatten();
    items.filter_map(Value::as_str)
}

impl Console {
    // -- texts ---------------------------------------------------------------
    pub fn t(&self, key: &str) -> String {
        let text = self.strings.get(key).map(String::as_str);
        text.unwrap_or(key).to_string()
    }

    fn with(&self, key: &str, values: Value) -> String {
        fill(&self.t(key), &values)
    }

    pub fn own(&self, text: Own) -> String {
        self.language.own(text).to_string()
    }

    pub fn title(&self, page: Page) -> String {
        match page {
            Page::Account => self.own(Own::LinkPage),
            Page::Server => self.t("tab.server"),
            Page::Mt5 => self.t("tab.mt5"),
            Page::Sources => self.own(Own::LinkSources),
            Page::Users => self.t("tab.users"),
            Page::Share => self.t("tab.share"),
            Page::Apps => self.own(Own::Apps),
            Page::Data => self.t("tab.data"),
            Page::Settings => self.t("tab.settings"),
            Page::Logs => self.t("tab.logs"),
        }
    }

    fn problem_text(&self, problem: &Problem) -> String {
        match problem.values["text"].as_str() {
            Some(text) if problem.key == "host.text" => text.to_string(),
            _ if problem.key.starts_with("member.") && !self.strings.contains_key(&problem.key) => {
                self.t("member.refused")
            }
            _ => self.with(&problem.key, problem.values.clone()),
        }
    }

    /// A `{key, values}` message or a `{text}` result.
    fn message(&self, value: &Value) -> Option<String> {
        if let Some(text) = value["text"].as_str().or(value["values"]["text"].as_str()) {
            return Some(text.to_string());
        }
        let key = value["key"].as_str()?;
        Some(self.with(key, value["values"].clone()))
    }

    // -- what is shown -------------------------------------------------------
    pub fn page(&self) -> Page {
        self.page
    }

    pub fn step(&self) -> Option<Step> {
        self.step
    }

    /// Core's texts are here, so pages can be shown.
    pub fn ready(&self) -> bool {
        !self.strings.is_empty()
    }

    pub fn notice(&self) -> Option<&(String, Tone)> {
        self.notice.as_ref()
    }

    pub fn job_method(&self) -> Option<&'static str> {
        self.job.as_ref().map(|job| job.method)
    }

    /// `None` when idle; `Some(None)` while running without a percentage; `Some(Some(0..=100))` with progress.
    pub fn job_progress(&self) -> Option<Option<f64>> {
        self.job.as_ref().map(|job| job.progress)
    }

    pub fn snapshot(&self) -> &Value {
        self.get("snapshot")
    }

    fn get(&self, method: &str) -> &Value {
        self.data.get(method).unwrap_or(&Value::Null)
    }

    pub fn blocks(&self) -> Vec<Block> {
        let mut blocks = Vec::new();
        match self.page {
            Page::Account => self.link(&mut blocks),
            Page::Server => self.server(&mut blocks),
            Page::Mt5 => self.mt5(&mut blocks),
            Page::Sources => self.member_sources(&mut blocks),
            Page::Users => self.users(&mut blocks),
            Page::Share => self.share(&mut blocks),
            Page::Apps => self.apps(&mut blocks),
            Page::Data => self.backups(&mut blocks),
            Page::Settings => self.settings(&mut blocks),
            Page::Logs => self.logs(&mut blocks),
        }
        blocks
    }

    /// The open form. Each begins with its title and most end with their buttons.
    pub fn panel(&self) -> Option<Panel> {
        let mut body = Vec::new();
        let step = self.step?;
        match step {
            Step::Mt5Edit => self.mt5_edit(&mut body),
            Step::Mt5Password => self.mt5_password(&mut body),
            Step::Mt5Install => self.install(&mut body),
            Step::Mt5Mapping => self.mapping(&mut body),
            Step::Mt5Journal => self.journal(&mut body),
            Step::Mt5Installs => self.installs(&mut body),
            Step::UserEdit => self.user_edit(&mut body),
            Step::UserPassword => self.user_password(&mut body),
            Step::Policy => self.policy(&mut body),
            Step::SignIn => self.sign_in(&mut body),
            Step::Code => self.code(&mut body),
            Step::Domain => self.domain_edit(&mut body),
            Step::Schedule => self.schedule(&mut body),
            Step::Export => self.export(&mut body),
            Step::Settings => self.settings_edit(&mut body),
        }
        let title = match body.first() {
            Some(Block::Heading(text)) => text.clone(),
            _ => String::new(),
        };
        body.drain(..usize::from(!title.is_empty()));
        let buttons =
            |block: &mut Block| matches!(block, Block::Buttons(text, _) if text.is_empty());
        let foot = body.pop_if(buttons).into_iter().collect();
        // A heading brings its own room.
        if !matches!(body.first(), Some(Block::Heading(_))) {
            body.insert(0, Block::Space(PANEL_ROOM));
        }
        body.push(Block::Space(PANEL_ROOM));
        let wide = match step {
            Step::Mt5Installs => 920.0,
            Step::Mt5Journal => 740.0,
            _ => 640.0,
        };
        Some(Panel {
            title,
            body,
            foot,
            wide,
        })
    }

    // -- the form ------------------------------------------------------------
    fn typed(&self, key: &str) -> String {
        match self.form.get(key) {
            Some(Value::String(text)) => text.clone(),
            Some(Value::Null) | None => String::new(),
            Some(value) => value.to_string(),
        }
    }

    fn on(&self, key: &str) -> bool {
        self.form.get(key).and_then(Value::as_bool).unwrap_or(false)
    }

    fn set(&mut self, key: &str, value: Value) {
        self.form.insert(key.to_string(), value);
    }

    /// Empties a part of the form, such as everything with `mt5.`.
    fn forget(&mut self, prefix: &str) {
        self.form.retain(|key, _| !key.starts_with(prefix));
    }

    fn field(&self, key: &str, label: String) -> Block {
        self.field_with(key, label, String::new(), false)
    }

    fn field_with(&self, key: &str, label: String, hint: String, secret: bool) -> Block {
        Block::Field {
            key: key.to_string(),
            label,
            value: self.typed(key),
            hint,
            secret,
            side: None,
        }
    }

    /// With a button beside it that finds the value.
    fn field_and(&self, key: &str, label: String, press: Press) -> Block {
        let mut field = self.field(key, label);
        if let Block::Field { side, .. } = &mut field {
            *side = Some(press);
        }
        field
    }

    fn switch(&self, key: &str, label: String) -> Block {
        Block::Switch {
            key: key.to_string(),
            label,
            on: self.on(key),
        }
    }

    /// One of several, as buttons: pressing one puts its value into the form.
    /// The search box, the filter chips and the page's own buttons above a list.
    fn list_tools(
        &self,
        blocks: &mut Vec<Block>,
        name: &str,
        filters: Vec<(String, String)>,
        actions: Vec<Press>,
    ) {
        let key = format!("{name}.filter");
        let now = self.typed(&key);
        let mut all = vec![(String::new(), self.own(Own::ListAll))];
        all.extend(filters);
        let filters = all
            .into_iter()
            .map(|(id, label)| {
                let mut press = Press::new(format!("pick|{key}|{id}"), label);
                press.active = id == now;
                press
            })
            .collect();
        blocks.push(Block::Toolbar {
            query_key: format!("{name}.query"),
            query: self.typed(&format!("{name}.query")),
            hint: self.own(Own::ListSearchHint),
            filters,
            actions,
        });
    }

    /// Whether a row with these words and these kinds passes the list's search and filter.
    fn list_keeps(&self, name: &str, words: &[&str], kinds: &[&str]) -> bool {
        let query = self.typed(&format!("{name}.query")).trim().to_lowercase();
        let filter = self.typed(&format!("{name}.filter"));
        let found = query.is_empty()
            || words
                .iter()
                .any(|word| word.to_lowercase().contains(&query));
        found && (filter.is_empty() || kinds.contains(&filter.as_str()))
    }

    /// Under a list: an empty state, or "Showing 3 of 10" with a way back to all of it.
    fn list_count(
        &self,
        blocks: &mut Vec<Block>,
        name: &str,
        shown: usize,
        total: usize,
        empty: String,
    ) {
        if total == 0 {
            return blocks.push(Block::Empty(empty));
        }
        if shown == 0 {
            blocks.push(Block::Empty(self.own(Own::ListNothing)));
        }
        if shown == total {
            return;
        }
        let text = self
            .own(Own::ListShown)
            .replace("{shown}", &shown.to_string())
            .replace("{total}", &total.to_string());
        let clear = Press::new(format!("listclear|{name}"), self.own(Own::ListClear));
        blocks.push(Block::Buttons(text, vec![clear]));
    }

    fn choice(&self, key: &str, label: String, options: Vec<(String, String)>) -> Block {
        let now = self.typed(key);
        let presses = options
            .into_iter()
            .map(|(id, label)| Press::new(format!("pick|{key}|{id}"), label).active(id == now))
            .collect();
        Block::Buttons(label, presses)
    }

    // -- moving around -------------------------------------------------------
    pub fn open(&mut self, page: Page) -> Vec<Effect> {
        self.page = page;
        self.step = None;
        self.notice = None;
        self.forget("member.");
        self.load()
    }

    fn go(&mut self, step: Step) {
        self.step = Some(step);
        self.notice = None;
    }

    /// What the open page needs; asked again now and then while it is open.
    pub fn load(&self) -> Vec<Effect> {
        let methods: &[&'static str] = match (self.step, self.page) {
            (Some(Step::Mt5Journal), _) => &["mt5_python_journal"],
            (Some(Step::SignIn | Step::Code), _) => &["member"],
            (Some(_), _) => &[],
            (None, Page::Server | Page::Logs) => &["logs"],
            (None, Page::Account | Page::Sources) => &["member"],
            (None, Page::Mt5) if self.product == Product::Connector => &["mt5_list", "member"],
            (None, Page::Mt5) => &["mt5_list"],
            (None, Page::Users) => &["users"],
            (None, Page::Share) => &["share", "domain"],
            (None, Page::Apps) => &["apps"],
            (None, Page::Data) => &["data"],
            (None, Page::Settings) => &["settings"],
        };
        let params = match self.page {
            Page::Logs => self.log_filter(),
            _ => json!({}),
        };
        methods
            .iter()
            .map(|method| Effect::Ask(method, params.clone()))
            .collect()
    }

    /// The question to repeat while something runs in the background.
    pub fn poll(&self) -> Option<Effect> {
        let job = self.job.as_ref()?;
        Some(Effect::Ask("job", json!({ "id": job.id })))
    }

    /// Whether work is under way that a second press would disturb.
    fn busy(&self) -> bool {
        self.job.is_some()
    }

    fn say(&mut self, text: String, tone: Tone) {
        self.notice = Some((text, tone));
    }

    pub fn typed_in(&mut self, key: &str, value: Value) -> Vec<Effect> {
        if let Some(name) = key.strip_prefix("share.") {
            return ask("share_preferences", json!({ name: value }));
        }
        self.set(key, value);
        match key {
            "mt5.terminalPath" => {
                self.set("mt5.pick", json!(self.typed(key)));
                Vec::new()
            }
            "log.query" => self.load(),
            "mt5.brokerQuery" => self.broker_request(),
            _ => Vec::new(),
        }
    }

    pub fn press(&mut self, key: &str) -> Vec<Effect> {
        let mut words = key.splitn(3, '|');
        let mut word = || words.next().unwrap_or_default();
        let (name, one, two) = (word(), word(), word());
        match name {
            "back" => {
                self.step = None;
                self.notice = None;
                return self.load();
            }
            "pick" => {
                self.set(one, json!(two));
                return match one {
                    "mt5.pick" => self.mt5_press(one, two),
                    "log.level" => self.load(),
                    "app.place" => self.app_picture(),
                    _ => Vec::new(),
                };
            }
            "mark" => {
                self.marked.insert(self.page, one.to_string());
                return Vec::new();
            }
            "listclear" => {
                self.set(&format!("{one}.query"), json!(""));
                self.set(&format!("{one}.filter"), json!(""));
                return Vec::new();
            }
            "copy" => {
                self.say(self.t("share.copied"), Tone::Positive);
                return vec![Effect::Copy(one.to_string())];
            }
            "goto" => {
                return self.open(Page::named(one));
            }
            "open" => return vec![Effect::Open(one.to_string())],
            "folder" => return ask("open_folder", json!({ "kind": one })),
            _ => {}
        }
        match name.split('.').next().unwrap_or_default() {
            "server" => self.server_press(name),
            "mt5" => self.mt5_press(name, one),
            "member" => self.member_press(name, one),
            "install" | "installs" => self.install_press(name, one),
            "user" => self.user_press(name, one),
            "share" | "domain" => self.share_press(name),
            "app" => self.app_press(name, one),
            "data" => self.data_press(name, one),
            "set" => self.settings_press(name),
            _ => Vec::new(),
        }
    }

    // -- answers -------------------------------------------------------------
    pub fn answer(&mut self, answer: Answer) -> Vec<Effect> {
        let method = answer.method;
        if method == "job" {
            return self.job_answer(&answer);
        }
        let value = match answer.reply {
            Ok(value) => value,
            Err(problem) => {
                // Questions nobody pressed for fail quietly; the window says when Core is away.
                let quiet = matches!(
                    method,
                    "snapshot" | "member" | "logs" | "share_qr" | "brokers"
                );
                if !quiet && problem.key != "host.error.unavailable" {
                    self.say(self.problem_text(&problem), Tone::Error);
                }
                return Vec::new();
            }
        };
        if let Some(id) = value["job"].as_str() {
            self.job = Some(Job {
                id: id.to_string(),
                method,
                progress: None,
            });
            let label = match method {
                "mt5_test" => Own::TestingMt5,
                "install_start" => Own::InstallingMt5,
                _ => Own::Working,
            };
            self.say(self.own(label), Tone::AccentText);
            return Vec::new();
        }
        self.arrived(method, &answer.params, value)
    }

    fn job_answer(&mut self, answer: &Answer) -> Vec<Effect> {
        let (Some(job), Ok(value)) = (&mut self.job, &answer.reply) else {
            return Vec::new();
        };
        if answer.params["id"] != json!(job.id) {
            return Vec::new();
        }
        let method = job.method;
        match value["state"].as_str() {
            Some("running") => {
                let part = value["progress"].as_f64().map(|p| p.clamp(0.0, 100.0));
                job.progress = part;
                if let Some(text) = self.message(&value["status"]) {
                    let suffix = part.map_or(String::new(), |p| format!(" ({p:.0}%)"));
                    self.say(format!("{text}{suffix}"), Tone::AccentText);
                }
                Vec::new()
            }
            Some("done") => {
                self.job = None;
                self.notice = None;
                let result = value["result"].clone();
                let text = self.message(&result);
                let good = result["ok"].as_bool().unwrap_or(true);
                let effects = self.arrived(method, &Value::Null, result);
                if let Some(text) = text {
                    let tone = if good { Tone::Positive } else { Tone::Error };
                    self.say(text, tone);
                }
                effects
            }
            _ => {
                self.job = None;
                let text = self.message(&value["error"]).unwrap_or_default();
                self.say(text, Tone::Error);
                if self.step.is_none() {
                    return self.load();
                }
                Vec::new()
            }
        }
    }

    fn arrived(&mut self, method: &'static str, params: &Value, value: Value) -> Vec<Effect> {
        if method == "brokers" {
            if self.step != Some(Step::Mt5Edit)
                || params["query"].as_str().unwrap_or_default() != self.typed("mt5.brokerQuery")
                || params["broker"].as_str().unwrap_or_default() != self.typed("mt5.broker")
            {
                return Vec::new();
            }
            if self.typed("mt5.broker").is_empty() {
                if let Some(broker) = value["broker"].as_str() {
                    self.set("mt5.broker", json!(broker));
                }
            }
        }
        let mut effects = self.after(method, params, &value);
        let place = match (method, params["url"].as_str()) {
            ("share_qr", Some(url)) if url.contains("/api/apps/") => "app_qr",
            _ => method,
        };
        self.data.insert(place, value);
        if method == "installations" {
            self.terminal_choices_arrived();
        }
        if method == "apps" {
            effects.extend(self.app_picture());
        }
        effects
    }

    /// The QR code of a link, asked for once: it only changes with the link.
    fn qr_of(&mut self, place: &'static str, link: String) -> Vec<Effect> {
        let known = self.get(place).as_str().unwrap_or_default();
        if link == known {
            return Vec::new();
        }
        self.data.insert(place, json!(link));
        ask("share_qr", json!({ "url": link }))
    }

    fn after(&mut self, method: &str, params: &Value, value: &Value) -> Vec<Effect> {
        match method {
            "i18n" | "set_language" => {
                let texts = value["strings"].as_object().into_iter().flatten();
                let text = |(key, text): (&String, &Value)| {
                    Some((key.clone(), text.as_str()?.to_string()))
                };
                let sent: HashMap<String, String> = texts.filter_map(text).collect();
                // A server from before the words moved here still sends them; otherwise use ours.
                self.strings = if sent.is_empty() {
                    dictionary(self.language)
                } else {
                    sent
                };
                Vec::new()
            }
            "member" => {
                self.member_arrived(value);
                Vec::new()
            }
            "mt5_new" => self.account_arrived(value),
            "mt5_mapping" => {
                self.mapping_arrived(value);
                Vec::new()
            }
            "install_defaults" => {
                self.set("install.target", value["target"].clone());
                Vec::new()
            }
            "settings_save" => self.settings_saved(value),
            "install_start" => self.installed(value),
            "installation_plan" => self.plan_arrived(params, value),
            "import_preview" => self.import_ready(value),
            "export_name" => self.export_named(value),
            // Linked: what comes next is adding the MT5 accounts.
            "member_code" | "member_sign_in" => self.open(Page::Mt5),
            "lan_enable" | "member_sign_out" | "member_share" => self.load(),
            "share" => match value["url"].as_str() {
                Some(url) if !url.is_empty() => self.qr_of("qr_for", url.to_string()),
                _ => Vec::new(),
            },
            "domain_save" => {
                self.step = None;
                let mut effects = ask("domain_start", json!({}));
                effects.extend(self.load());
                effects
            }
            "mt5_save" | "user_create" | "user_update" | "user_password" => {
                self.step = None;
                // No password stays in memory once it is saved.
                self.forget("mt5.");
                self.forget("user.");
                self.say(self.own(Own::Saved), Tone::Positive);
                self.load()
            }
            "export" => {
                self.step = None;
                Vec::new()
            }
            "users_policy" | "backup_schedule" | "mt5_mapping_save" => {
                self.step = None;
                self.say(self.own(Own::Saved), Tone::Positive);
                self.load()
            }
            "mt5_algo_startup" => {
                if let Some(text) = self.message(&value["message"]) {
                    self.say(text, Tone::Positive);
                }
                Vec::new()
            }
            "restore_preview" => vec![Effect::Confirm {
                text: self.message(value).unwrap_or_default(),
                button: self.t("data.restore.title"),
                yes: "data.restore".into(),
            }],
            "installation_delete"
            | "installation_uninstall"
            | "installation_clean_registry"
            | "installation_remove_app"
            | "installation_close" => ask("installations", json!({})),
            "mt5_start" | "mt5_stop" | "mt5_remove" | "mt5_python_trading" | "mt5_algo_toggle"
            | "user_lock" | "user_delete" | "host_account" | "share_enable" | "share_disable"
            | "share_preferences" | "domain_start" | "domain_stop" => self.load(),
            _ => Vec::new(),
        }
    }
}

/// The picture in `data:image/png;base64,…`.
fn png_of(url: &str) -> Vec<u8> {
    let Some((_, text)) = url.split_once("base64,") else {
        return Vec::new();
    };
    let mut bytes = Vec::with_capacity(text.len() * 3 / 4);
    let (mut held, mut count) = (0u32, 0);
    for letter in text.bytes() {
        let part = match letter {
            b'A'..=b'Z' => letter - b'A',
            b'a'..=b'z' => letter - b'a' + 26,
            b'0'..=b'9' => letter - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        held = (held << 6) | u32::from(part);
        count += 6;
        if count >= 8 {
            count -= 8;
            bytes.push((held >> count) as u8);
        }
    }
    bytes
}
