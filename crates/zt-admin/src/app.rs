//! The window: a bar, the list of pages and the open page.
use crate::{
    console::{Console, Effect, Page, Panel, GUIDE_BUTTON},
    host::{Host, HostState},
    product::{installed_language, leave_code, take_code, Product, CODE_ENV, LANGUAGE_ENV},
    text::{fill, Language, Own},
    tray::{Tray, TrayEvent},
    updates::{Progress, Updates},
};
use makepad_widgets::{file_dialogs::*, *};
use serde_json::json;
use std::time::Instant;
use zt_ui::{
    components::{
        self, Block, GuideAction, Icon, MenuEntry, MenuItem, Notice, NoticeTone, SheetAction, Tone,
        Trailing, ZtButtonWidgetRefExt, ZtDialogWidgetRefExt, ZtGuideWidgetRefExt,
        ZtLabelWidgetRefExt, ZtLoaderWidgetRefExt, ZtMenuWidgetRefExt, ZtNoticesWidgetRefExt,
        ZtSheetWidgetRefExt,
    },
    tokens::{Theme, NAVBAR_HEIGHT},
};

/// How often Core is asked how it is.
const LOOK_EVERY: f64 = 1.0;
/// The open page is asked again every so many looks.
const PAGE_LOOKS: u32 = 2;
/// How often running work is asked about.
const JOB_EVERY: f64 = 0.35;
/// Core does not say how far it is: the loading screen nears 90 % at this pace, in seconds.
const START_PACE: f64 = 3.0;
/// The title of a panel with the room around its content, the line of its buttons, and how high
/// a panel may become before it scrolls.
const FORM_FRAME: f64 = 46.0 + 24.0;
const FORM_FOOT: f64 = 58.0;
const FORM_TALLEST: f64 = 780.0;
/// Beside the data: the journal has introduced itself.
const SEEN_FILE: &str = "journal-seen";
/// Ids for the update progress card and failure card in `ZtNotices`.
const UPDATE_NOTICE: u64 = u64::MAX - 1;
const UPDATE_ERROR_NOTICE: u64 = u64::MAX - 2;

#[rustfmt::skip]
script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    let Tool = ZtIconButton{ tone: Tone.Muted icon_stroke: 1.7 }
    let WindowButton = ZtIconButton{ width: 46 height: Fill radius: 0 tone: Tone.Foreground icon_stroke: 1.5 }

    startup() do #(App::script_component(vm)) {
        ui: Root {
            main_window := Window {
                window.title: "ZoneTrading Admin"
                window.inner_size: vec2(1120, 760)
                chrome: WindowChrome.Custom
                body +: {
                    flow: Overlay
                    ZtPanel {
                        width: Fill height: Fill
                        flow: Down
                        surface: Surface.Page
                        ground: true
                        bar := ZtPanel {
                            width: Fill height: #(NAVBAR_HEIGHT)
                            flow: Right spacing: 8
                            padding: Inset{left: 10}
                            align: Align{x: 0.0 y: 0.5}
                            surface: Surface.Bar
                            edges: Inset{bottom: 1}
                            logo_dark := Image{ width: 26 height: 26 fit: ImageFit.Stretch src: crate_resource("self:resources/logo-dark.png") }
                            logo_light := Image{ visible: false width: 26 height: 26 fit: ImageFit.Stretch src: crate_resource("self:resources/logo-light.png") }
                            name := ZtLabel{ text: "ZoneTrading Admin" size: 12 weight: Weight.Semibold }
                            state := ZtLabel{ width: Fill size: 11 tone: Tone.Muted }
                            tools := View {
                                width: Fit height: Fill
                                flow: Right spacing: 2
                                align: Align{x: 0.0 y: 0.5}
                                update_box := View {
                                    visible: false
                                    width: Fit height: Fit
                                    flow: Overlay
                                    update := Tool{ icon: IconName.Download tone: Tone.AccentText }
                                    View {
                                        width: Fill height: Fill
                                        align: Align{x: 1.0 y: 0.0}
                                        ZtPanel {
                                            width: 12 height: 12
                                            radius: 6
                                            surface: Surface.Accent
                                            align: Align{x: 0.5 y: 0.5}
                                            ZtLabel{ text: "1" size: 8 weight: Weight.Semibold tone: Tone.OnAccent }
                                        }
                                    }
                                }
                                language := ZtButton{ padding_x: 8 tone: Tone.Muted }
                                theme := Tool{ icon: IconName.Moon }
                                View{ width: 6 height: 1 }
                                minimize := WindowButton{ icon: IconName.Minimize }
                                maximize := WindowButton{ icon: IconName.Maximize icon_size: 12 }
                                shut := WindowButton{ icon: IconName.Close variant: ButtonVariant.Close }
                            }
                        }
                        View {
                            width: Fill height: Fill
                            flow: Overlay
                            waiting := View {
                                width: Fill height: Fill
                                flow: Down spacing: 14
                                align: Align{x: 0.5 y: 0.45}
                                waiting_text := ZtLabel{ size: 13 tone: Tone.Muted }
                                again := ZtButton{ visible: false height: 32 padding_x: 16 variant: ButtonVariant.Primary }
                            }
                            work := View {
                                visible: false
                                width: Fill height: Fill
                                flow: Right
                                ZtPanel {
                                    width: 206 height: Fill
                                    padding: Inset{top: 10 left: 8 right: 8}
                                    surface: Surface.Bar
                                    edges: Inset{right: 1}
                                    pages := ZtMenu{ row_height: 36 row_gap: 6 size: 12 }
                                }
                                View {
                                    width: Fill height: Fill
                                    flow: Down
                                    padding: Inset{top: 16 left: 24 right: 24}
                                    View {
                                        width: Fill height: 32
                                        flow: Right spacing: 8
                                        align: Align{x: 0.0 y: 0.5}
                                        title := ZtLabel{ width: Fill size: 18 weight: Weight.Semibold }
                                        guide := ZtIconButton{ width: 30 height: 30 radius: 6 icon: IconName.Help icon_size: 17 tone: Tone.Muted }
                                    }
                                    View{ width: Fill height: 8 }
                                    notice := ZtPanel {
                                        visible: false
                                        width: Fill height: Fit
                                        flow: Down spacing: 8
                                        margin: Inset{bottom: 10}
                                        padding: Inset{top: 10 bottom: 10 left: 14 right: 14}
                                        surface: Surface.Card
                                        edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                                        radius: 6
                                        notice_text := ZtLabel{ width: Fill wrap: true }
                                        page_progress := ZtPanel {
                                            visible: false
                                            width: Fill height: 4
                                            surface: Surface.Page
                                            radius: 2
                                            page_progress_fill := ZtPanel {
                                                width: 48 height: Fill
                                                surface: Surface.Accent
                                                radius: 2
                                            }
                                        }
                                    }
                                    sheet := ZtSheet{}
                                }
                            }
                            loader := ZtLoader {}
                        }
                    }
                    form := ZtModal {
                        // What is being typed is not lost to a press beside the panel.
                        can_dismiss: false
                        bg_view.draw_bg.color: #00000080
                        content := ZtDialog {
                            flow: Down
                            ZtPanel {
                                width: Fill height: 46
                                flow: Right
                                padding: Inset{left: 20 right: 10}
                                align: Align{x: 0.0 y: 0.5}
                                edges: Inset{bottom: 1}
                                form_title := ZtLabel{ width: Fill size: 13 weight: Weight.Semibold }
                                form_close := ZtIconButton{ width: 28 height: 28 icon: IconName.Close radius: 6 tone: Tone.Muted }
                            }
                            View {
                                width: Fill height: Fill
                                flow: Down
                                form_notice_box := ZtPanel {
                                    visible: false
                                    width: Fill height: Fit
                                    flow: Down spacing: 8
                                    margin: Inset{top: 12 bottom: 8 left: 24 right: 24}
                                    padding: Inset{top: 10 bottom: 10 left: 14 right: 14}
                                    surface: Surface.Card
                                    edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                                    radius: 6
                                    form_notice := ZtLabel{ width: Fill wrap: true }
                                    form_progress := ZtPanel {
                                        visible: false
                                        width: Fill height: 4
                                        surface: Surface.Page
                                        radius: 2
                                        form_progress_fill := ZtPanel {
                                            width: 48 height: Fill
                                            surface: Surface.Accent
                                            radius: 2
                                        }
                                    }
                                }
                                // The bar for scrolling stays beside the fields, not on them.
                                form_body := ZtSheet{ list.padding: Inset{left: 24 right: 24} }
                            }
                            form_end := ZtPanel {
                                width: Fill height: 58
                                padding: Inset{top: 10 bottom: 10 left: 24 right: 24}
                                edges: Inset{top: 1}
                                form_foot := ZtSheet{}
                            }
                        }
                    }
                    asking := Modal {
                        bg_view.draw_bg.color: #00000080
                        content := ZtPanel {
                            width: 460 height: Fit
                            flow: Down spacing: 18
                            padding: 20
                            surface: Surface.Card
                            edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                            radius: 10
                            question := ZtLabel{ width: Fill size: 12 wrap: true }
                            View {
                                width: Fill height: 32
                                flow: Right spacing: 8
                                align: Align{x: 1.0 y: 0.5}
                                no := ZtButton{ height: 32 padding_x: 14 variant: ButtonVariant.Outline }
                                to_tray := ZtButton{ visible: false height: 32 padding_x: 14 variant: ButtonVariant.Primary }
                                yes := ZtButton{ height: 32 padding_x: 14 variant: ButtonVariant.Primary }
                            }
                        }
                    }
                    journal := ZtGuide{}
                    View {
                        width: Fill height: Fill
                        padding: 12
                        align: Align{x: 1.0 y: 1.0}
                        notices := ZtNotices {}
                    }
                    TipLayer {}
                }
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
enum Question {
    #[default]
    None,
    /// Pressed on the page when the answer is yes.
    Press(String),
    Quit,
}

#[derive(Script, ScriptHook)]
pub struct App {
    #[live]
    ui: WidgetRef,
    #[rust]
    host: Host,
    #[rust]
    console: Console,
    #[rust]
    theme: Theme,
    #[rust]
    question: Question,
    /// The form field that waits for a file or folder.
    #[rust]
    picking: Option<String>,
    #[rust]
    look: Timer,
    #[rust]
    started: Option<Instant>,
    #[rust]
    looks: u32,
    #[rust]
    job: Timer,
    #[rust]
    leaving: bool,
    /// Whether the journal had its chance to open by itself.
    #[rust]
    greeted: bool,
    #[rust]
    tray: Tray,
    #[rust]
    updates: Updates,
}

fn icon(page: Page) -> Icon {
    match page {
        Page::Account => Icon::User,
        Page::Server => Icon::Server,
        Page::Mt5 => Icon::Activity,
        Page::Sources => Icon::Database,
        Page::Users => Icon::Users,
        Page::Share => Icon::Share,
        Page::Apps => Icon::Phone,
        Page::Data => Icon::Database,
        Page::Settings => Icon::Settings,
        Page::Logs => Icon::List,
    }
}

fn page_id(index: usize) -> LiveId {
    LiveId(index as u64 + 1)
}

impl App {
    fn own(&self, text: Own) -> String {
        self.console.own(text)
    }

    fn run(&mut self, cx: &mut Cx, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::Ask(method, params) => self.host.ask(method, params),
                Effect::Copy(text) => cx.copy_to_clipboard(&text),
                Effect::Open(url) => self.host.ask("open_url", json!({ "url": url })),
                Effect::Confirm { text, button, yes } => {
                    self.ask_person(cx, &text, &button, Question::Press(yes));
                }
                Effect::PickFile(key, kind) => {
                    self.picking = Some(key);
                    let dialog = FileDialog::new().add_filter(kind.into(), vec![kind.into()]);
                    cx.open_select_file_dialog(dialog);
                }
                Effect::PickFolder(key) => {
                    self.picking = Some(key);
                    cx.open_select_folder_dialog(FileDialog::new());
                }
            }
        }
        self.refresh(cx);
    }

    fn ask_person(&mut self, cx: &mut Cx, text: &str, button: &str, question: Question) {
        let is_quit = question == Question::Quit;
        self.question = question;
        self.ui.widget(cx, ids!(question)).set_text(cx, text);
        self.ui.widget(cx, ids!(yes)).set_text(cx, button);
        let no = self.console.t("button.cancel");
        self.ui.widget(cx, ids!(no)).set_text(cx, &no);
        let tray_btn = self.ui.widget(cx, ids!(to_tray));
        tray_btn.set_visible(cx, is_quit);
        if is_quit {
            let label = self.own(Own::MinimizeToTray);
            tray_btn.set_text(cx, &label);
        }
        self.ui.modal(cx, ids!(asking)).open(cx);
    }

    fn ask_quit(&mut self, cx: &mut Cx) {
        if self.host.state() != HostState::Ready || self.leaving {
            return self.quit(cx);
        }
        let (text, button) = match self.console.product {
            Product::Admin => (Own::QuitText, Own::Quit),
            Product::Connector => (Own::QuitMember, Own::QuitMemberGo),
        };
        let (text, button) = (self.own(text), self.own(button));
        self.ask_person(cx, &text, &button, Question::Quit);
    }

    /// Core notices that this app is gone and then ends by itself, tunnels and all.
    fn quit(&mut self, cx: &mut Cx) {
        self.leaving = true;
        cx.quit();
    }

    fn refresh(&mut self, cx: &mut Cx) {
        let state = self.host.state();
        let working = state == HostState::Ready && self.console.ready();
        self.ui.widget(cx, ids!(work)).set_visible(cx, working);
        self.ui.widget(cx, ids!(waiting)).set_visible(cx, !working);
        let text = match state {
            HostState::Starting | HostState::Ready => Own::Starting,
            HostState::Taken if self.console.product == Product::Connector => Own::TakenMember,
            HostState::Taken => Own::Taken,
            HostState::Missing => Own::Missing,
            HostState::Ended => Own::Ended,
        };
        let text = self.own(text);
        self.ui.widget(cx, ids!(waiting_text)).set_text(cx, &text);
        let again = self.own(Own::Again);
        self.ui.widget(cx, ids!(again)).set_text(cx, &again);
        self.ui
            .widget(cx, ids!(again))
            .set_visible(cx, state != HostState::Starting && !working);
        let loader = self.ui.zt_loader(cx, ids!(loader));
        match state {
            _ if working => loader.set_progress(1.0),
            HostState::Starting | HostState::Ready => {}
            _ => loader.stop(cx),
        }
        self.show_bar(cx, working);
        if working {
            self.show_page(cx);
        }
        self.ui.redraw(cx);
    }

    fn show_bar(&mut self, cx: &mut Cx, working: bool) {
        let dark = self.theme == Theme::Dark;
        self.ui.widget(cx, ids!(logo_dark)).set_visible(cx, dark);
        self.ui.widget(cx, ids!(logo_light)).set_visible(cx, !dark);
        let update_shown = self.console.product == Product::Admin && self.updates.available();
        self.ui
            .widget(cx, ids!(update_box))
            .set_visible(cx, update_shown);
        if update_shown {
            let tip = if self.updates.installing() {
                self.console.t("update.tip_installing")
            } else {
                let version = self.updates.available_version().unwrap_or_default();
                fill(
                    &self.console.t("update.tip"),
                    &json!({ "version": version }),
                )
            };
            self.ui.zt_button(cx, ids!(update)).set_tooltip(cx, &tip);
        }
        let code = match self.console.language {
            Language::Vi => "VI",
            Language::En => "EN",
        };
        self.ui.widget(cx, ids!(language)).set_text(cx, code);
        for (id, text) in [
            (ids!(theme), Own::ThemeTip),
            (ids!(minimize), Own::Minimize),
            (ids!(maximize), Own::Maximize),
            (ids!(shut), Own::Close),
        ] {
            let text = self.own(text);
            self.ui.zt_button(cx, id).set_tooltip(cx, &text);
        }
        let label = self.ui.zt_label(cx, ids!(state));
        self.tray.set_labels(
            self.console.product.name(),
            &self.own(Own::TrayOpen),
            &self.own(Own::TrayQuit),
        );
        if !working {
            return label.set_text(cx, "");
        }
        let server = self.console.snapshot()["server"].clone();
        let state = server["state"].as_str().unwrap_or("starting");
        let text = self.console.t(&format!("status.{state}"));
        let url = server["url"].as_str().unwrap_or_default();
        let public = self.console.snapshot()["publicUrl"].as_str();
        let place = public.filter(|url| !url.is_empty()).unwrap_or(url);
        label.set_text(cx, &format!("{text} · {place}"));
        label.set_tone(
            cx,
            match state {
                "running" => Tone::Positive,
                "error" => Tone::Error,
                _ => Tone::Warning,
            },
        );
    }

    fn show_page(&mut self, cx: &mut Cx) {
        let open = self.console.page();
        let rows = Page::of(self.console.product).iter().copied().enumerate();
        let rows = rows.map(|(index, page)| {
            let mut item = MenuItem::new(page_id(index), icon(page), self.console.title(page));
            item.active = page == open;
            MenuEntry::Row(item.trailing(if page == open {
                Trailing::Bar
            } else {
                Trailing::None
            }))
        });
        let rows = rows.collect();
        self.ui.zt_menu(cx, ids!(pages)).set_entries(cx, rows);
        let title = self.console.title(open);
        self.ui.widget(cx, ids!(title)).set_text(cx, &title);
        let tip = self.own(Own::Guide);
        self.ui.zt_button(cx, ids!(guide)).set_tooltip(cx, &tip);
        let panel = self.console.panel();
        let notice = self.console.notice().cloned();
        let (notice, problem) = match panel {
            Some(_) => (None, notice),
            None => (notice, None),
        };
        self.ui
            .widget(cx, ids!(notice))
            .set_visible(cx, notice.is_some());
        if let Some((ref text, tone)) = notice {
            let label = self.ui.zt_label(cx, ids!(notice_text));
            label.set_text(cx, text);
            label.set_tone(cx, tone);
        }
        let job_progress = self.console.job_progress();
        self.ui
            .widget(cx, ids!(page_progress))
            .set_visible(cx, notice.is_some() && job_progress.is_some());
        self.show_form(cx, panel, problem, job_progress);
        let blocks = self.console.blocks();
        self.ui.zt_sheet(cx, ids!(sheet)).show(cx, blocks);
        self.greet(cx);
    }

    /// The panel over the page, with what went wrong or what is running in it.
    fn show_form(
        &mut self,
        cx: &mut Cx,
        panel: Option<Panel>,
        notice: Option<(String, Tone)>,
        job_progress: Option<Option<f64>>,
    ) {
        let modal = self.ui.modal(cx, ids!(form));
        let Some(panel) = panel else {
            return modal.close(cx);
        };
        let notice_box = self.ui.widget(cx, ids!(form_notice_box));
        notice_box.set_visible(cx, notice.is_some());
        self.ui
            .widget(cx, ids!(form_progress))
            .set_visible(cx, notice.is_some() && job_progress.is_some());
        let label = self.ui.zt_label(cx, ids!(form_notice));
        let mut tall = FORM_FRAME + panel.body.iter().map(Block::height).sum::<f64>();
        if let Some((text, tone)) = notice {
            let extra = if job_progress.is_some() { 16.0 } else { 0.0 };
            tall += 44.0 + extra + Block::Note(text.clone(), tone).height();
            label.set_text(cx, &text);
            label.set_tone(cx, tone);
        }
        if !panel.foot.is_empty() {
            tall += FORM_FOOT;
        }
        let foot = self.ui.widget(cx, ids!(form_end));
        foot.set_visible(cx, !panel.foot.is_empty());
        let dialog = self.ui.zt_dialog(cx, ids!(form.content));
        dialog.set_natural(panel.wide, tall.min(FORM_TALLEST));
        self.ui
            .widget(cx, ids!(form_title))
            .set_text(cx, &panel.title);
        let close = self.own(Own::Close);
        let button = self.ui.zt_button(cx, ids!(form_close));
        button.set_tooltip(cx, &close);
        self.ui.zt_sheet(cx, ids!(form_body)).show(cx, panel.body);
        self.ui.zt_sheet(cx, ids!(form_foot)).show(cx, panel.foot);
        if !modal.is_open() {
            dialog.reset();
            modal.open(cx);
        }
    }

    /// The journal opens by itself once: on the first start, or on the first MT5 page of the
    /// connector, which is shown when it is linked.
    fn greet(&mut self, cx: &mut Cx) {
        let first = match self.console.product {
            Product::Admin => Page::Server,
            Product::Connector => Page::Mt5,
        };
        if self.greeted || self.console.page() != first || self.question != Question::None {
            return;
        }
        self.greeted = true;
        let seen = Host::data_dir().join(SEEN_FILE);
        if !seen.exists() && std::fs::write(seen, "1").is_ok() {
            self.open_journal(cx);
        }
    }

    fn open_journal(&mut self, cx: &mut Cx) {
        let (steps, words) = (self.console.guide(), self.console.guide_words());
        self.ui.zt_guide(cx, ids!(journal)).open(cx, steps, words);
    }

    fn handle_journal(&mut self, cx: &mut Cx, action: GuideAction) {
        let sheet = self.ui.zt_sheet(cx, ids!(sheet));
        match action {
            GuideAction::Entered(step) => sheet.reveal(cx, self.console.guide_target(step)),
            GuideAction::Look(step) => {
                let key = self.console.guide_target(step);
                let place = match key.strip_prefix("goto|") {
                    _ if key == GUIDE_BUTTON => {
                        Some(self.ui.widget(cx, ids!(guide)).area().rect(cx))
                    }
                    Some(name) => {
                        let pages = Page::of(self.console.product);
                        let index = pages.iter().position(|page| *page == Page::named(name));
                        let menu = self.ui.zt_menu(cx, ids!(pages));
                        index.and_then(|index| menu.place_of(cx, page_id(index)))
                    }
                    None => sheet.place_of(cx, key),
                };
                self.ui.zt_guide(cx, ids!(journal)).point(cx, place);
            }
            GuideAction::Act(step) => self.press(cx, self.console.guide_target(step)),
            GuideAction::Closed | GuideAction::None => {}
        }
    }

    fn press(&mut self, cx: &mut Cx, key: &str) {
        let before = self.console.step();
        let effects = self.console.press(key);
        if self.console.step() != before {
            self.ui.zt_sheet(cx, ids!(form_body)).scroll_to_top(cx);
        }
        self.run(cx, effects);
    }

    fn picked(&mut self, cx: &mut Cx, path: &std::path::Path) {
        if let Some(key) = self.picking.take() {
            let path = path.to_string_lossy().to_string();
            let effects = self.console.typed_in(&key, json!(path));
            self.run(cx, effects);
            self.press(cx, &key);
        }
    }

    fn become_connector(&mut self, cx: &mut Cx) {
        self.console.open(Page::Account);
        let name = self.console.product.name();
        self.ui.widget(cx, ids!(name)).set_text(cx, name);
        let window = self.ui.window(cx, ids!(main_window));
        window.set_title(cx, name);
        if std::env::var(LANGUAGE_ENV).is_ok_and(|code| code == "en") {
            self.console.language = Language::En;
        }
        if let Ok(code) = std::env::var(CODE_ENV) {
            leave_code(&Host::data_dir(), &code);
        }
    }

    fn start(&mut self, cx: &mut Cx) {
        self.host.start();
        // One window is enough: the one that is open comes to the front.
        let taken = self.host.state() == HostState::Taken;
        let running = Host::running().filter(|_| taken);
        // Makepad brings another process to the front on Windows and macOS only.
        #[cfg(not(target_os = "linux"))]
        let raised = running.is_some_and(|process| cx.activate_process(process));
        #[cfg(target_os = "linux")]
        let raised = running.is_some_and(|_| false);
        if raised {
            return self.quit(cx);
        }
        self.looks = 0;
        self.started = Some(Instant::now());
        self.ui.zt_loader(cx, ids!(loader)).start(cx);
        self.refresh(cx);
    }

    /// Once a second: how Core is, and now and then what the page shows.
    fn look(&mut self, cx: &mut Cx) {
        let before = self.host.state();
        self.host.check();
        match self.host.state() {
            HostState::Starting if !self.console.ready() => {
                let language = self.console.language.code();
                self.host
                    .ask("set_language", json!({ "language": language }));
            }
            HostState::Starting | HostState::Ready => {
                self.host.ask("snapshot", json!({}));
                let linking = self.console.product == Product::Connector && self.console.ready();
                let code = linking.then(|| take_code(&Host::data_dir())).flatten();
                if let Some(code) = code {
                    let mut effects = self.console.open(Page::Account);
                    effects.extend(self.console.use_code(&code));
                    return self.run(cx, effects);
                }
                self.looks += 1;
                if self.looks.is_multiple_of(PAGE_LOOKS) {
                    let effects = self.console.load();
                    return self.run(cx, effects);
                }
            }
            _ => {}
        }
        if self.host.state() != before {
            self.refresh(cx);
        }
    }

    fn take_answers(&mut self, cx: &mut Cx) {
        let first = !self.console.ready();
        let answers = self.host.answers();
        if answers.is_empty() {
            return;
        }
        let mut effects = Vec::new();
        for answer in answers {
            effects.extend(self.console.answer(answer));
        }
        if first && self.console.ready() {
            effects.push(Effect::Ask("snapshot", json!({})));
            effects.extend(self.console.load());
        }
        self.run(cx, effects);
    }

    fn sync_window(&mut self, cx: &mut Cx) {
        let window = self.ui.window(cx, ids!(main_window));
        let bar = self.ui.widget(cx, ids!(bar));
        let tools = self.ui.widget(cx, ids!(tools));
        window.set_drag_region(cx, Some((bar, vec![tools])));
        let icon = if window.is_maximized(cx) {
            Icon::Restore
        } else {
            Icon::Maximize
        };
        self.ui
            .zt_button(cx, ids!(maximize))
            .update(cx, |button| button.icon = icon);
    }

    /// Shows the update download progress, installing state, or error card.
    fn show_update_progress(&mut self, cx: &mut Cx) {
        let Some(progress) = self.updates.progress().cloned() else {
            return;
        };
        let megabytes = |bytes: u64| bytes as f64 / 1_048_576.0;
        let (title_key, body, done) = match progress {
            Progress::Downloading(done, total) if total > 0 => (
                "update.downloading",
                format!(
                    "{:.1} / {:.1} MB · {:.0}%",
                    megabytes(done),
                    megabytes(total),
                    done as f64 / total as f64 * 100.0
                ),
                (done as f32 / total as f32).clamp(0.0, 1.0),
            ),
            Progress::Downloading(done, _) => (
                "update.downloading",
                format!("{:.1} MB", megabytes(done)),
                0.0,
            ),
            Progress::Installing => ("update.installing", String::new(), 1.0),
            Progress::Failed(why) => {
                self.ui
                    .zt_notices(cx, ids!(notices))
                    .remove(cx, UPDATE_NOTICE);
                let base = self.console.t("update.failed_body");
                let body = if why.is_empty() {
                    base
                } else {
                    format!("{base}\n{why}")
                };
                let notice = Notice {
                    id: UPDATE_ERROR_NOTICE,
                    tone: NoticeTone::Danger,
                    title: self.console.t("update.failed"),
                    body,
                    time: String::new(),
                    progress: None,
                };
                self.ui.zt_notices(cx, ids!(notices)).set(cx, notice);
                return;
            }
        };
        let notice = Notice {
            id: UPDATE_NOTICE,
            tone: NoticeTone::Info,
            title: self.console.t(title_key),
            body,
            time: String::new(),
            progress: Some(done),
        };
        self.ui.zt_notices(cx, ids!(notices)).set(cx, notice);
    }
}

impl MatchEvent for App {
    fn handle_startup(&mut self, cx: &mut Cx) {
        self.theme.set_current(cx);
        self.console.product = Product::current();
        if let Some(code) = installed_language() {
            self.console.language = match code {
                "en" => Language::En,
                _ => Language::Vi,
            };
        }
        if self.console.product == Product::Connector {
            self.become_connector(cx);
        }
        self.look = cx.start_interval(LOOK_EVERY);
        self.job = cx.start_interval(JOB_EVERY);
        // For looking at one page while working on it.
        if let Some(page) = std::env::var("ZT_ADMIN_PAGE")
            .ok()
            .and_then(|n| n.parse().ok())
        {
            if let Some(page) = Page::of(self.console.product).get::<usize>(page) {
                self.console.open(*page);
            }
        }
        self.start(cx);
        if self.console.product == Product::Admin {
            self.updates.start(cx);
            self.refresh(cx);
        }
    }

    fn handle_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        let window = self.ui.window(cx, ids!(main_window));
        let pressed = |cx: &mut Cx, id| self.ui.zt_button(cx, id).clicked(actions);
        if pressed(cx, ids!(minimize)) && !self.tray.hide_to_tray() {
            window.minimize(cx);
        }
        if pressed(cx, ids!(maximize)) {
            if window.is_maximized(cx) {
                window.restore(cx);
            } else {
                window.maximize(cx);
            }
        }
        let guide = pressed(cx, ids!(guide));
        let form_close = pressed(cx, ids!(form_close));
        let (close, again) = (pressed(cx, ids!(shut)), pressed(cx, ids!(again)));
        let (yes, no, to_tray) = (
            pressed(cx, ids!(yes)),
            pressed(cx, ids!(no)),
            pressed(cx, ids!(to_tray)),
        );
        let (theme, language, update) = (
            pressed(cx, ids!(theme)),
            pressed(cx, ids!(language)),
            pressed(cx, ids!(update)),
        );
        if update && self.console.product == Product::Admin {
            self.updates.begin_install(cx);
            let working = self.host.state() == HostState::Ready && self.console.ready();
            self.show_bar(cx, working);
            self.show_update_progress(cx);
            self.ui.redraw(cx);
        }
        if guide {
            self.open_journal(cx);
        }
        if close {
            self.ask_quit(cx);
        }
        if again {
            self.start(cx);
        }
        if self.ui.modal(cx, ids!(asking)).dismissed(actions) {
            self.question = Question::None;
        }
        if yes || no || to_tray {
            self.ui.modal(cx, ids!(asking)).close(cx);
            if to_tray {
                self.question = Question::None;
                if !self.tray.hide_to_tray() {
                    window.minimize(cx);
                }
            } else {
                match std::mem::take(&mut self.question) {
                    Question::Press(key) if yes => self.press(cx, &key),
                    Question::Quit if yes => return self.quit(cx),
                    _ => {}
                }
            }
        }
        if theme {
            self.theme = match self.theme {
                Theme::Dark => Theme::Light,
                Theme::Light => Theme::Dark,
            };
            self.theme.set_current(cx);
            self.refresh(cx);
        }
        if language {
            self.console.language = match self.console.language {
                Language::Vi => Language::En,
                Language::En => Language::Vi,
            };
            let code = self.console.language.code();
            self.host.ask("set_language", json!({ "language": code }));
            self.refresh(cx);
            self.show_update_progress(cx);
        }
        if let Some(id) = self.ui.zt_menu(cx, ids!(pages)).selected(actions) {
            let pages = Page::of(self.console.product);
            let page = (0..pages.len()).find(|index| page_id(*index) == id);
            if let Some(page) = page {
                let effects = self.console.open(pages[page]);
                self.ui.zt_sheet(cx, ids!(sheet)).scroll_to_top(cx);
                self.run(cx, effects);
            }
        }
        for action in self.ui.zt_guide(cx, ids!(journal)).actions(actions) {
            self.handle_journal(cx, action);
        }
        if form_close {
            self.press(cx, "back");
        }
        let sheets = [ids!(sheet), ids!(form_body), ids!(form_foot)];
        let told = sheets.map(|id| self.ui.zt_sheet(cx, id).actions(actions));
        for action in told.into_iter().flatten() {
            match action {
                SheetAction::Pressed(key) => self.press(cx, &key),
                SheetAction::Typed(key, text) => {
                    let effects = self.console.typed_in(&key, json!(text));
                    self.run(cx, effects);
                }
                SheetAction::Switched(key, on) => {
                    let effects = self.console.typed_in(&key, json!(on));
                    self.run(cx, effects);
                }
                SheetAction::None => {}
            }
        }
        for action in actions {
            match action.downcast_ref::<FileDialogAction>() {
                Some(FileDialogAction::FileSelected { paths, .. }) => {
                    if let Some(path) = paths.first() {
                        self.picked(cx, path);
                    }
                }
                Some(FileDialogAction::FolderSelected(path)) => self.picked(cx, path),
                Some(
                    FileDialogAction::FileCancelled { .. } | FileDialogAction::FolderCancelled,
                ) => self.picking = None,
                _ => {}
            }
        }
    }
}

impl AppMain for App {
    fn script_mod(vm: &mut ScriptVm) -> ScriptValue {
        makepad_widgets::script_mod(vm);
        components::script_mod(vm);
        self::script_mod(vm)
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event) {
        for tray_event in self.tray.poll() {
            match tray_event {
                TrayEvent::Show => self.tray.show_window(),
                TrayEvent::Quit => return self.quit(cx),
            }
        }
        if let Event::WindowCloseRequested(request) = event {
            if self.host.state() == HostState::Ready && !self.leaving {
                request.accept_close.set(false);
                self.ask_quit(cx);
            }
        }
        if let Event::KeyUp(key) = event {
            let open = self.console.step().is_some() && self.question == Question::None;
            if key.key_code == KeyCode::Escape && open {
                self.press(cx, "back");
            }
        }
        if self.look.is_event(event).is_some() {
            self.look(cx);
        }
        if self.job.is_event(event).is_some() {
            if let Some(started) = self.started.filter(|_| !self.console.ready()) {
                let passed = started.elapsed().as_secs_f64();
                let progress = 0.9 * (1.0 - (-passed / START_PACE).exp());
                self.ui.zt_loader(cx, ids!(loader)).set_progress(progress);
            }
            if let Some(Effect::Ask(method, params)) = self.console.poll() {
                self.host.ask(method, params);
            }
        }
        if let Event::Signal = event {
            self.take_answers(cx);
        }
        if self.console.product == Product::Admin && self.updates.handle_event(cx, event) {
            if let Some(installer) = self.updates.take_ready_installer() {
                self.show_update_progress(cx);
                self.host.stop();
                let _ = self.updates.launch_installer(&installer);
            }
            let working = self.host.state() == HostState::Ready && self.console.ready();
            self.show_bar(cx, working);
            self.show_update_progress(cx);
            self.ui.redraw(cx);
        }
        self.match_event(cx, event);
        self.ui.handle_event(cx, event, &mut Scope::empty());
        if matches!(event, Event::LiveEdit | Event::ScriptReapply) {
            self.theme.set_current(cx);
            self.refresh(cx);
        }
        if matches!(
            event,
            Event::Startup | Event::Actions(_) | Event::WindowGeomChange(_)
        ) {
            self.sync_window(cx);
        }
    }
}
