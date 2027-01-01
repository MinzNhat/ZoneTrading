//! The bar replay controls of the old chart: the clock, the step and the speed, step back,
//! play or pause, step forward and leave; then a random start
//! within some years, a start date, choosing a bar and going back to the first. The charts
//! keep the candles after the cursor; this row only says what to do and keeps time.
use crate::i18n::{Locale, Message};
use makepad_widgets::{popover::PopoverWidgetExt, *};
use zt_core::market::UtcSeconds;
use zt_core::time::clock::CivilTime;
use zt_core::trading::replay_steps::ReplayStep;
use zt_ui::components::{
    Icon, MenuEntry, MenuItem, Trailing, ZtButtonWidgetExt, ZtDateTimeAction,
    ZtDateTimeWidgetRefExt, ZtLabelWidgetExt, ZtMenuWidgetExt, ZtPanel,
};

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        let Caption = ZtLabel{ width: Fit size: 10 tone: Tone.Muted margin: Inset{left: 6 right: 3} }
        let Pick = ZtSelect{
            content +: { width: 150 }
            trigger_button +: { width: Fit height: 24 radius: 4 padding_x: 7 size: 11 variant: ButtonVariant.Ghost tone: Tone.Foreground }
        }
        let Tool = ZtIconButton{ width: 28 height: 24 icon_size: 14 icon_stroke: 1.7 radius: 4 tone: Tone.Muted }
        let Split = ZtPanel{ width: 1 height: 16 margin: Inset{left: 5 right: 5} edges: Inset{left: 1} }

        mod.widgets.ReplayBarBase = #(ReplayBar::register_widget(vm))
        mod.widgets.ReplayBar = set_type_default() do mod.widgets.ReplayBarBase{
            show_bg: true
            draw_bg: mod.widgets.PanelGround{}
            visible: false
            width: Fill height: 38
            flow: Right spacing: 2
            padding: Inset{left: 8 right: 8 bottom: 1}
            align: Align{x: 0.0 y: 0.5}
            surface: Surface.Card
            // The tab row above already draws the line between them.
            edges: Inset{}
            // Two groups: playing, then where to start. One row on a wide window; on a narrow
            // one each takes a row of its own, its last buttons at the right end.
            row_play := View{
                width: Fit height: 24
                flow: Right spacing: 2
                align: Align{x: 0.0 y: 0.5}
                clock := ZtLabel{ width: Fit size: 11 weight: Weight.Medium }
                state := ZtLabel{ width: Fit size: 10 tone: Tone.Muted margin: Inset{left: 6 right: 2} }
                clock_split := Split{}
                step_caption := Caption{}
                step := Pick{}
                speed_caption := Caption{}
                speed := Pick{}
                play_split := Split{}
                play_gap := View{ visible: false width: Fill height: 1 }
                back := Tool{ icon: IconName.ChevronLeft icon_size: 15 }
                play := Tool{ icon: IconName.Play icon_size: 13 }
                next := Tool{ icon: IconName.ChevronRight icon_size: 15 }
                exit := Tool{ icon: IconName.Square icon_size: 12 }
            }
            gap := View{ width: Fill height: 1 }
            note := ZtLabel{ width: Fit size: 10 tone: Tone.Error margin: Inset{right: 6} }
            row_start := View{
                width: Fit height: 24
                flow: Right spacing: 2
                align: Align{x: 0.0 y: 0.5}
                random := ZtButton{ height: 24 radius: 4 padding_x: 7 size: 11 gap: 5 icon: IconName.Shuffle icon_size: 13 icon_stroke: 1.7 tone: Tone.Muted }
                years := Pick{}
                Split{}
                start_caption := Caption{}
                start := ZtPopover{
                    placement: TopEnd
                    start_button := ZtButton{ height: 24 radius: 4 padding_x: 8 size: 11 weight: Weight.Regular icon: IconName.CalendarDays icon_size: 12 variant: ButtonVariant.Outline }
                    content := ZtPanel{
                        width: 276
                        padding: 10
                        surface: Surface.Card
                        edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                        radius: 8
                        start_picker := ZtDateTime{}
                    }
                }
                start_split := Split{}
                start_gap := View{ visible: false width: Fill height: 1 }
                pick := Tool{ icon: IconName.MousePointer }
                reset := Tool{ icon: IconName.RotateCcw icon_size: 13 }
            }
        }
    }
}
use dsl::script_mod as bar_script_mod;

pub fn script_mod(vm: &mut ScriptVm) {
    bar_script_mod(vm);
}

/// Seconds between two steps while playing, slowest first.
const SPEEDS: [(&str, f64); 5] = [
    ("0.5x", 2.0),
    ("1x", 1.0),
    ("2x", 0.5),
    ("5x", 0.2),
    ("10x", 0.1),
];
/// How far back a random start may go, as the old menu offered.
const YEARS: [i64; 4] = [1, 3, 5, 10];

#[derive(Clone, Debug, Default, PartialEq)]
pub enum ReplayAction {
    Pick,
    /// A random start within this many years.
    Random(i64),
    Back,
    /// One step forward, by a press or while playing.
    Next,
    /// Back to the first loaded candle.
    Reset,
    Exit,
    Step(ReplayStep),
    /// A start typed as a date.
    Start(i64),
    #[default]
    None,
}

#[derive(Script, ScriptHook, Widget)]
pub struct ReplayBar {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: ZtPanel,
    #[rust]
    playing: bool,
    #[rust(1)]
    speed: usize,
    #[rust]
    step: ReplayStep,
    #[rust]
    years: usize,
    #[rust]
    timer: Timer,
    #[rust]
    locale: Locale,
    #[rust]
    replaying: bool,
    #[rust]
    picking: bool,
    #[rust]
    wrong_start: bool,
    /// The start last chosen in the calendar, UTC.
    #[rust]
    start_at: Option<i64>,
    #[rust]
    narrow: bool,
}

/// Below this window width the bar wraps.
const NARROW: f64 = 900.0;

fn step_id(at: usize) -> LiveId {
    LiveId(0x0057_e900 + at as u64)
}

fn speed_id(at: usize) -> LiveId {
    LiveId(0x0057_ee00 + at as u64)
}

fn years_id(at: usize) -> LiveId {
    LiveId(0x0057_ea00 + at as u64)
}

impl ReplayBar {
    fn tell(&self, cx: &mut Cx, action: ReplayAction) {
        cx.widget_action(self.widget_uid(), action);
    }

    fn step_label(&self, step: ReplayStep) -> String {
        match step {
            ReplayStep::Chart => self.locale.text(Message::ReplayStepChart).to_string(),
            ReplayStep::Tick => self.locale.text(Message::ReplayStepTick).to_string(),
            other => other.label(),
        }
    }

    fn show(&mut self, cx: &mut Cx) {
        let locale = self.locale;
        let text = |message| locale.text(message);
        let tips = [
            (ids!(pick), Message::ReplayPick),
            (ids!(random), Message::ReplayRandom),
            (ids!(back), Message::ReplayBack),
            (ids!(next), Message::ReplayNext),
            (ids!(exit), Message::ReplayExit),
            (ids!(reset), Message::ReplayReset),
        ];
        for (id, message) in tips {
            self.view.zt_button(cx, id).set_tooltip(cx, text(message));
        }
        for (id, message) in [
            (ids!(step_caption), Message::ReplayStepCaption),
            (ids!(speed_caption), Message::ReplaySpeedCaption),
            (ids!(start_caption), Message::ReplayStartCaption),
        ] {
            self.view.zt_label(cx, id).set_text(cx, text(message));
        }
        let play = self.view.zt_button(cx, ids!(play));
        let (icon, tip) = match self.playing {
            true => (Icon::Pause, Message::ReplayPause),
            false => (Icon::Play, Message::ReplayPlay),
        };
        play.update(cx, |button| button.icon = icon);
        play.set_tooltip(cx, text(tip));
        let choice = |id, label: &str, active| {
            MenuEntry::Row(MenuItem {
                active,
                ..MenuItem::new(id, Icon::None, label).trailing(Trailing::Check)
            })
        };
        let steps = ReplayStep::ALL
            .iter()
            .enumerate()
            .map(|(at, one)| choice(step_id(at), &self.step_label(*one), *one == self.step))
            .collect();
        self.view
            .zt_menu(cx, ids!(step.menu))
            .set_entries(cx, steps);
        let label = self.step_label(self.step);
        self.view
            .zt_button(cx, ids!(step.trigger_button))
            .set_text(cx, &label);
        let speeds = SPEEDS
            .iter()
            .enumerate()
            .map(|(at, (name, _))| choice(speed_id(at), name, at == self.speed))
            .collect();
        self.view
            .zt_menu(cx, ids!(speed.menu))
            .set_entries(cx, speeds);
        self.view
            .zt_button(cx, ids!(speed.trigger_button))
            .set_text(cx, SPEEDS[self.speed].0);
        let years = YEARS
            .iter()
            .enumerate()
            .map(|(at, one)| choice(years_id(at), &format!("{one}y"), at == self.years))
            .collect();
        self.view
            .zt_menu(cx, ids!(years.menu))
            .set_entries(cx, years);
        let shown = format!("{}y", YEARS[self.years]);
        let trigger = self.view.zt_button(cx, ids!(years.trigger_button));
        trigger.set_text(cx, &shown);
        trigger.set_tooltip(cx, text(Message::ReplayYears));
        self.view
            .zt_button(cx, ids!(random))
            .set_text(cx, text(Message::ReplayRandomShort));
        self.view
            .zt_button(cx, ids!(pick))
            .set_active(cx, self.picking);
        let start = match self.start_at {
            Some(at) => start_text(at),
            None => text(Message::ReplayStartHint).to_string(),
        };
        self.view
            .zt_button(cx, ids!(start_button))
            .set_text(cx, &start);
        let note = if self.wrong_start {
            text(Message::ReplayStartWrong)
        } else {
            ""
        };
        let note_label = self.view.zt_label(cx, ids!(note));
        note_label.set_text(cx, note);
        // An empty note takes no room: on a narrow bar it would be a blank row.
        self.view
            .widget(cx, ids!(note))
            .set_visible(cx, !note.is_empty());
        let state = match (self.picking, self.replaying, self.playing) {
            (true, _, _) => Message::ReplaySelecting,
            (_, false, _) => Message::Replay,
            (_, true, true) => Message::ReplayPlaying,
            (_, true, false) => Message::ReplayPaused,
        };
        self.view
            .zt_label(cx, ids!(state))
            .set_text(cx, text(state));
        self.view.redraw(cx);
    }

    fn set_playing(&mut self, cx: &mut Cx, playing: bool) {
        self.playing = playing;
        cx.stop_timer(self.timer);
        if playing {
            self.timer = cx.start_interval(SPEEDS[self.speed].1);
        }
        self.show(cx);
    }

    /// The start date and time from the calendar, as the history filter picks them.
    fn handle_start(&mut self, cx: &mut Cx, actions: &Actions) {
        let pop = self.view.popover(cx, ids!(start));
        let picker = pop.content().zt_date_time(cx, ids!(start_picker));
        let now = Cx::time_now() as i64;
        if pop.opened(actions) {
            let (days, buttons) = match self.locale {
                Locale::Vi => (
                    ["T2", "T3", "T4", "T5", "T6", "T7", "CN"],
                    ["Bây giờ", "Xoá", "Áp dụng"],
                ),
                Locale::En => (
                    ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"],
                    ["Now", "Clear", "Apply"],
                ),
            };
            picker.set_words(days.map(String::from), buttons.map(String::from));
            picker.show(cx, self.start_at, now.div_euclid(86_400));
        }
        let Some(picked) = picker.picked(actions) else {
            return;
        };
        pop.close(cx);
        match picked {
            ZtDateTimeAction::Picked(at) if at < now - 60 => {
                self.start_at = Some(at);
                self.wrong_start = false;
                self.set_playing(cx, false);
                self.tell(cx, ReplayAction::Start(at));
            }
            ZtDateTimeAction::Picked(_) => self.wrong_start = true,
            _ => {
                self.start_at = None;
                self.wrong_start = false;
            }
        }
        self.show(cx);
    }

    fn close_menus(&self, cx: &mut Cx) {
        for id in [ids!(step), ids!(speed), ids!(years)] {
            self.view.popover(cx, id).close(cx);
        }
    }
}

impl Widget for ReplayBar {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        self.view.handle_event(cx, event, scope);
        if self.timer.is_event(event).is_some() {
            self.tell(cx, ReplayAction::Next);
        }
        let Event::Actions(actions) = event else {
            return;
        };
        if self.view.zt_button(cx, ids!(play)).clicked(actions) {
            let playing = !self.playing;
            self.set_playing(cx, playing);
        }
        if let Some(id) = self.view.zt_menu(cx, ids!(speed.menu)).selected(actions) {
            if let Some(at) = (0..SPEEDS.len()).find(|at| speed_id(*at) == id) {
                self.speed = at;
            }
            self.close_menus(cx);
            let playing = self.playing;
            self.set_playing(cx, playing);
        }
        if let Some(id) = self.view.zt_menu(cx, ids!(step.menu)).selected(actions) {
            if let Some(at) = (0..ReplayStep::ALL.len()).find(|at| step_id(*at) == id) {
                self.step = ReplayStep::ALL[at];
                self.tell(cx, ReplayAction::Step(self.step));
            }
            self.close_menus(cx);
            self.show(cx);
        }
        if let Some(id) = self.view.zt_menu(cx, ids!(years.menu)).selected(actions) {
            if let Some(at) = (0..YEARS.len()).find(|at| years_id(*at) == id) {
                self.years = at;
            }
            self.close_menus(cx);
            self.show(cx);
        }
        self.handle_start(cx, actions);
        let plain = [
            (ids!(pick), ReplayAction::Pick),
            (ids!(random), ReplayAction::Random(YEARS[self.years])),
            (ids!(back), ReplayAction::Back),
            (ids!(next), ReplayAction::Next),
            (ids!(reset), ReplayAction::Reset),
            (ids!(exit), ReplayAction::Exit),
        ];
        for (id, action) in plain {
            if self.view.zt_button(cx, id).clicked(actions) {
                if action != ReplayAction::Next {
                    self.set_playing(cx, false);
                }
                self.tell(cx, action);
            }
        }
    }

    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, mut walk: Walk) -> DrawStep {
        // A narrow window wraps the controls onto more rows and drops their captions.
        let narrow = cx.current_pass_size().x < NARROW;
        if narrow != self.narrow {
            self.narrow = narrow;
            for id in [
                ids!(state),
                ids!(step_caption),
                ids!(speed_caption),
                ids!(start_caption),
                ids!(gap),
                ids!(clock_split),
                ids!(play_split),
                ids!(start_split),
            ] {
                self.view.widget(cx, id).set_visible(cx, !narrow);
            }
            for id in [ids!(play_gap), ids!(start_gap)] {
                self.view.widget(cx, id).set_visible(cx, narrow);
            }
            for id in [ids!(row_play), ids!(row_start)] {
                if let Some(mut row) = self.view.view(cx, id).borrow_mut() {
                    row.walk.width = if narrow { Size::fill() } else { Size::fit() };
                }
            }
            self.view.layout.flow = if narrow { Flow::Down } else { Flow::right() };
            self.view.layout.spacing = if narrow { 6.0 } else { 2.0 };
            self.view.layout.padding.top = if narrow { 7.0 } else { 0.0 };
            self.view.layout.padding.bottom = if narrow { 7.0 } else { 1.0 };
        }
        if narrow {
            walk.height = Size::fit();
        }
        self.view.draw_walk(cx, scope, walk)
    }
}

impl ReplayBarRef {
    pub fn actions(&self, actions: &Actions) -> Vec<ReplayAction> {
        actions
            .filter_widget_actions_cast::<ReplayAction>(self.widget_uid())
            .filter(|one| *one != ReplayAction::None)
            .collect()
    }

    /// Shown while the bottom panel is open, with the replay's time.
    pub fn show(&self, cx: &mut Cx, on: bool, until: Option<i64>, picking: bool, locale: Locale) {
        let Some(mut bar) = self.borrow_mut() else {
            return;
        };
        bar.locale = locale;
        bar.replaying = until.is_some();
        bar.picking = picking;
        bar.view.set_visible(cx, on);
        let clock = match until.and_then(UtcSeconds::new) {
            Some(time) => {
                let civil = CivilTime::from_utc(time);
                format!(
                    "{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC",
                    civil.year, civil.month, civil.day, civil.hour, civil.minute, civil.second
                )
            }
            None => "—".to_string(),
        };
        bar.view.zt_label(cx, ids!(clock)).set_text(cx, &clock);
        bar.show(cx);
    }

    /// Hardware Space shares the toolbar play/pause timer and availability checks.
    pub fn toggle_playing(&self, cx: &mut Cx) {
        if let Some(mut bar) = self.borrow_mut() {
            if bar.replaying && !bar.picking {
                let playing = !bar.playing;
                bar.set_playing(cx, playing);
            }
        }
    }

    /// Nothing more to show: playing stops.
    pub fn stop_playing(&self, cx: &mut Cx) {
        if let Some(mut bar) = self.borrow_mut() {
            bar.set_playing(cx, false);
        }
    }

    pub fn step(&self) -> ReplayStep {
        self.borrow().map_or(ReplayStep::Chart, |bar| bar.step)
    }
}

/// `YYYY-MM-DD HH:MM` in UTC.
fn start_text(at: i64) -> String {
    let (year, month, day) = zt_ui::components::civil_from_days(at.div_euclid(86_400));
    let rest = at.rem_euclid(86_400);
    format!(
        "{year}-{month:02}-{day:02} {:02}:{:02}",
        rest / 3_600,
        rest % 3_600 / 60
    )
}
