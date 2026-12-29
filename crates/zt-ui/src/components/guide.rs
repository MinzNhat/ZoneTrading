//! A step-by-step guide with Zoni, as in the old app: the window goes dark except for the control
//! a step is about, and the card beside it can press that control ("Do it now"). The guide does
//! not know the screen; whoever opened it says where the control is.
use super::{rect, Mood, Painter, ZtButtonWidgetExt, ZtZoniWidgetExt};
use crate::tokens::{alpha, rgb, Theme, CLEAR};
use makepad_widgets::{modal::ModalWidgetExt, *};

const CARD_WIDTH: f64 = 400.0;
/// Between the control and the card, and between the card and the window's edge.
const GAP: f64 = 12.0;
const EDGE: f64 = 12.0;
/// Room around the control inside the light part.
const HALO: f64 = 4.0;
/// How often Zoni moves, and every how many moves the control's place is asked for.
const MOVE_EVERY: f64 = 0.05;
const LOOK_MOVES: u32 = 4;

#[rustfmt::skip]
mod dsl {
    use super::*;
    script_mod! {
        use mod.prelude.widgets_internal.*
        use mod.widgets.*

        mod.widgets.ZtGuideStageBase = #(ZtGuideStage::register_widget(vm))
        mod.widgets.ZtGuideStage = set_type_default() do mod.widgets.ZtGuideStageBase{
            width: Fill height: Fill
            flow: Overlay
            card := ZtPanel{
                width: 400 height: Fit
                flow: Down spacing: 12
                padding: Inset{top: 14 right: 16 bottom: 12 left: 16}
                surface: Surface.Card
                edges: Inset{top: 1 right: 1 bottom: 1 left: 1}
                radius: 8
                View{
                    width: Fill height: Fit
                    flow: Right spacing: 14
                    zoni := ZtZoni{}
                    View{
                        width: Fill height: Fit
                        flow: Down spacing: 6
                        count := ZtLabel{ width: Fill size: 10 tone: Tone.AccentText weight: Weight.Semibold }
                        title := ZtLabel{ width: Fill size: 14 weight: Weight.Semibold wrap: true }
                        text := ZtLabel{ width: Fill size: 12 tone: Tone.Muted wrap: true }
                    }
                }
                View{
                    width: Fill height: 30
                    flow: Right spacing: 6
                    align: Align{x: 0.0 y: 0.5}
                    skip := ZtButton{ height: 28 padding_x: 10 tone: Tone.Muted }
                    View{ width: Fill height: 1 }
                    back := ZtButton{ height: 28 padding_x: 12 variant: ButtonVariant.Outline }
                    act := ZtButton{ height: 28 padding_x: 12 variant: ButtonVariant.Outline }
                    next := ZtButton{ height: 28 padding_x: 14 variant: ButtonVariant.Primary }
                }
            }
        }

        mod.widgets.ZtGuideBase = #(ZtGuide::register_widget(vm))
        mod.widgets.ZtGuide = set_type_default() do mod.widgets.ZtGuideBase{
            width: Fit height: Fit
            modal := ZtModal{
                bg_view.visible: false
                content := ZtGuideStage{}
            }
        }
    }
}
use dsl::script_mod as guide_script_mod;

pub fn script_mod(vm: &mut ScriptVm<'_>) {
    guide_script_mod(vm);
}

/// One step of a guide.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GuideStep {
    /// Title of the step.
    pub title: String,
    /// What Zoni says.
    pub text: String,
    /// How Zoni looks.
    pub mood: Mood,
    /// Offers "Do it now" while the control is on screen.
    pub action: bool,
}

/// The words of the guide's buttons, in the person's language.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GuideWords {
    /// `{n}` and `{total}` stand for the step and their number.
    pub count: String,
    /// Skips the guide.
    pub skip: String,
    /// Goes back a step.
    pub back: String,
    /// Goes on to the next step.
    pub next: String,
    /// Ends the guide on its last step.
    pub done: String,
    /// Does what the step shows ("Do it now").
    pub act: String,
}

/// What a guide reports.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum GuideAction {
    /// This step opened: bring its control into view.
    Entered(usize),
    /// Say where the control of this step is (`point`).
    Look(usize),
    /// "Do it now" was pressed and the guide is closed.
    Act(usize),
    /// The guide was closed.
    Closed,
    /// Nothing happened.
    #[default]
    None,
}

/// The darkness around the control, and the card.
#[derive(Script, ScriptHook, Widget)]
pub struct ZtGuideStage {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    #[live]
    paint: Painter,
    #[rust]
    target: Option<Rect>,
    /// The card's height, known once it was drawn.
    #[rust]
    tall: f64,
}

fn higher(a: Vec2d, b: Vec2d) -> Vec2d {
    dvec2(a.x.max(b.x), a.y.max(b.y))
}

fn lower(a: Vec2d, b: Vec2d) -> Vec2d {
    dvec2(a.x.min(b.x), a.y.min(b.y))
}

/// Below the control, else above it, else beside or over it; without a control in the middle.
fn place_card(room: Vec2d, card: Vec2d, target: Option<Rect>) -> Vec2d {
    let first = dvec2(EDGE, EDGE);
    let last = higher(room - card - first, first);
    let within = |at: Vec2d| lower(higher(at, first), last);
    let Some(target) = target else {
        return within((room - card) * 0.5);
    };
    let end = target.pos + target.size;
    let across = target.pos.x + (target.size.x - card.x) * 0.5;
    let down = target.pos.y + (target.size.y - card.y) * 0.5;
    if end.y + GAP + card.y + EDGE <= room.y {
        within(dvec2(across, end.y + GAP))
    } else if target.pos.y - GAP - card.y >= EDGE {
        within(dvec2(across, target.pos.y - GAP - card.y))
    } else if end.x + GAP + card.x + EDGE <= room.x {
        within(dvec2(end.x + GAP, down))
    } else if target.pos.x - GAP - card.x >= EDGE {
        within(dvec2(target.pos.x - GAP - card.x, down))
    } else {
        within(dvec2(across, room.y))
    }
}

impl Widget for ZtGuideStage {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope<'_, '_>) {
        self.view.handle_event(cx, event, scope);
    }

    fn draw_walk(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        scope: &mut Scope<'_, '_>,
        walk: Walk,
    ) -> DrawStep {
        let room = cx.current_pass_size();
        let dark = alpha(rgb(0), 0.62);
        let hole = self.target.map(|target| {
            let from = higher(target.pos - dvec2(HALO, HALO), dvec2(0.0, 0.0));
            let to = lower(target.pos + target.size + dvec2(HALO, HALO), room);
            (from, to)
        });
        match hole {
            None => self
                .paint
                .face(cx, rect(0.0, 0.0, room.x, room.y), dark, 0.0),
            Some((from, to)) => {
                for side in [
                    rect(0.0, 0.0, room.x, from.y),
                    rect(0.0, to.y, room.x, room.y - to.y),
                    rect(0.0, from.y, from.x, to.y - from.y),
                    rect(to.x, from.y, room.x - to.x, to.y - from.y),
                ] {
                    self.paint.face(cx, side, dark, 0.0);
                }
                let accent = Theme::current(cx).palette().accent;
                for out in [1.0, 2.0] {
                    let size = to - from + dvec2(out, out) * 2.0;
                    let ring = rect(from.x - out, from.y - out, size.x, size.y);
                    self.paint.outlined(cx, ring, CLEAR, 4.0, accent);
                }
            }
        }
        let wide = CARD_WIDTH.min(room.x - EDGE * 2.0);
        let at = place_card(room, dvec2(wide, self.tall), self.target);
        let card = self.view.widget(cx, ids!(card));
        if let Some(mut card) = card.borrow_mut::<super::ZtPanel>() {
            card.set_width(wide);
            card.put_at(at);
        }
        self.view.draw_walk_all(cx, scope, walk);
        let tall = card.area().rect(cx).size.y;
        if (tall - self.tall).abs() > 0.5 {
            self.tall = tall;
            cx.redraw_all();
        }
        DrawStep::done()
    }
}

#[derive(Script, ScriptHook, Widget)]
pub struct ZtGuide {
    #[source]
    source: ScriptObjectRef,
    #[deref]
    view: View,
    #[rust]
    steps: Vec<GuideStep>,
    #[rust]
    words: GuideWords,
    #[rust]
    at: usize,
    #[rust]
    open: bool,
    #[rust]
    timer: Timer,
    #[rust]
    moves: u32,
}

impl ZtGuide {
    fn report(&self, cx: &mut Cx, action: GuideAction) {
        cx.widget_action(self.widget_uid(), action);
    }

    fn aim(&self, cx: &mut Cx, target: Option<Rect>) -> bool {
        let stage = self.view.widget(cx, ids!(modal.content));
        let Some(mut stage) = stage.borrow_mut::<ZtGuideStage>() else {
            return false;
        };
        let changed = stage.target != target;
        stage.target = target;
        changed
    }

    fn has_target(&self, cx: &mut Cx) -> bool {
        let stage = self.view.widget(cx, ids!(modal.content));
        let found = stage.borrow::<ZtGuideStage>();
        found.is_some_and(|stage| stage.target.is_some())
    }

    fn enter(&mut self, cx: &mut Cx, index: usize) {
        self.at = index;
        self.moves = 0;
        self.aim(cx, None);
        self.show(cx);
        self.report(cx, GuideAction::Entered(index));
        self.report(cx, GuideAction::Look(index));
    }

    fn show(&mut self, cx: &mut Cx) {
        let Some(step) = self.steps.get(self.at).cloned() else {
            return;
        };
        let last = self.at + 1 == self.steps.len();
        let count = self.words.count.replace("{n}", &(self.at + 1).to_string());
        let count = count.replace("{total}", &self.steps.len().to_string());
        let next = if last {
            &self.words.done
        } else {
            &self.words.next
        };
        let texts: [(&[LiveId], &str); 7] = [
            (ids!(count), &count),
            (ids!(title), &step.title),
            (ids!(text), &step.text),
            (ids!(skip), &self.words.skip),
            (ids!(back), &self.words.back),
            (ids!(act), &self.words.act),
            (ids!(next), next),
        ];
        for (id, text) in texts {
            self.view.widget(cx, id).set_text(cx, text);
        }
        let act = step.action && self.has_target(cx);
        for (id, shown) in [
            (ids!(skip), !last),
            (ids!(back), self.at > 0),
            (ids!(act), act),
        ] {
            self.view.widget(cx, id).set_visible(cx, shown);
        }
        self.move_zoni(cx);
    }

    fn move_zoni(&self, cx: &mut Cx) {
        let mood = self.steps.get(self.at).map_or(Mood::Wave, |step| step.mood);
        let time = f64::from(self.moves) * MOVE_EVERY;
        self.view.zt_zoni(cx, ids!(zoni)).show(mood, time);
        self.view.widget(cx, ids!(modal.content)).redraw(cx);
    }

    fn close(&mut self, cx: &mut Cx) {
        self.open = false;
        cx.stop_timer(self.timer);
        self.view.modal(cx, ids!(modal)).close(cx);
        self.report(cx, GuideAction::Closed);
    }
}

impl Widget for ZtGuide {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope<'_, '_>) {
        // Also while closed: the modal fades out after the guide is done.
        self.view.handle_event(cx, event, scope);
        if !self.open {
            return;
        }
        if self.timer.is_event(event).is_some() {
            self.moves += 1;
            self.move_zoni(cx);
            if self.moves.is_multiple_of(LOOK_MOVES) {
                self.report(cx, GuideAction::Look(self.at));
            }
        }
        let (mut forward, mut back) = (false, false);
        if let Event::KeyDown(key) = event {
            forward = key.key_code == KeyCode::ArrowRight && self.at + 1 < self.steps.len();
            back = key.key_code == KeyCode::ArrowLeft;
        }
        if let Event::Actions(actions) = event {
            let pressed = |cx: &mut Cx, id| self.view.zt_button(cx, id).clicked(actions);
            let dismissed = self.view.modal(cx, ids!(modal)).dismissed(actions);
            if dismissed || pressed(cx, ids!(skip)) {
                return self.close(cx);
            }
            if pressed(cx, ids!(act)) {
                self.close(cx);
                return self.report(cx, GuideAction::Act(self.at));
            }
            forward |= pressed(cx, ids!(next));
            back |= pressed(cx, ids!(back));
        }
        if forward && self.at + 1 >= self.steps.len() {
            self.close(cx);
        } else if forward {
            self.enter(cx, self.at + 1);
        } else if back && self.at > 0 {
            self.enter(cx, self.at - 1);
        }
    }

    fn draw_walk(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        scope: &mut Scope<'_, '_>,
        walk: Walk,
    ) -> DrawStep {
        self.view.draw_walk_all(cx, scope, walk);
        DrawStep::done()
    }
}

impl ZtGuideRef {
    pub fn open(&self, cx: &mut Cx, steps: Vec<GuideStep>, words: GuideWords) {
        if let Some(mut guide) = self.borrow_mut().filter(|_| !steps.is_empty()) {
            cx.stop_timer(guide.timer);
            guide.timer = cx.start_interval(MOVE_EVERY);
            guide.steps = steps;
            guide.words = words;
            guide.open = true;
            guide.view.modal(cx, ids!(modal)).open(cx);
            guide.enter(cx, 0);
        }
    }

    pub fn is_open(&self) -> bool {
        self.borrow().is_some_and(|guide| guide.open)
    }

    /// The window it explains is gone.
    pub fn close(&self, cx: &mut Cx) {
        if let Some(mut guide) = self.borrow_mut().filter(|guide| guide.open) {
            guide.close(cx);
        }
    }

    /// Where the control of the step is in the window; `None` puts the card in the middle.
    pub fn point(&self, cx: &mut Cx, target: Option<Rect>) {
        if let Some(mut guide) = self.borrow_mut() {
            if guide.open && guide.aim(cx, target) {
                guide.show(cx);
            }
        }
    }

    pub fn actions(&self, actions: &Actions) -> Vec<GuideAction> {
        actions
            .filter_widget_actions_cast::<GuideAction>(self.widget_uid())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_stays_beside_the_control_and_inside_the_window() {
        let (room, card) = (dvec2(1000.0, 700.0), dvec2(400.0, 200.0));
        let at = |x, y, w, h| place_card(room, card, Some(rect(x, y, w, h)));
        assert_eq!(place_card(room, card, None), dvec2(300.0, 250.0));
        assert_eq!(at(400.0, 100.0, 100.0, 30.0), dvec2(250.0, 142.0));
        assert_eq!(at(0.0, 100.0, 100.0, 30.0), dvec2(EDGE, 142.0));
        assert_eq!(at(400.0, 600.0, 100.0, 30.0), dvec2(250.0, 388.0));
        // Too high for above and below: beside it.
        assert_eq!(at(0.0, 100.0, 200.0, 500.0), dvec2(212.0, 250.0));
    }
}
