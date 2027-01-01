//! The app's notifications, as the old app's: cards with a coloured edge, an icon in a tinted
//! square, a title, a message and a close button. As a stack in the corner they leave after a
//! few seconds; as a list (the bell's history) they stay until removed.
use super::{icon_set::Icon, paint::Painter, rect, DrawBox, Weight};
use crate::tokens::{alpha, Palette, Rgba, Theme};
use makepad_widgets::makepad_draw::event::TouchState;
use makepad_widgets::*;

const PAD: f64 = 10.0;
const MARK: f64 = 26.0;
const GAP: f64 = 9.0;
const CLOSE: f64 = 22.0;
const TITLE: f64 = 16.0;
const LINE: f64 = 16.0;
const SPACING: f64 = 8.0;
const ENTER: f64 = 0.14;
const LEAVE: f64 = 0.18;
/// At most this many cards in the corner; older ones leave first.
const STACKED: usize = 4;
/// The progress bar of a card that follows a task (a download), and the room above it.
const BAR: f64 = 4.0;
const BAR_GAP: f64 = 8.0;

script_mod! {
    use mod.prelude.widgets_internal.*
    use mod.widgets.*

    mod.widgets.ZtNoticesBase = #(ZtNotices::register_widget(vm))
    mod.widgets.ZtNotices = set_type_default() do mod.widgets.ZtNoticesBase{
        width: 340 height: Fit
    }
}

/// What kind of notice it is; it picks the icon, the colour and how long the card stays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NoticeTone {
    /// Something to know.
    #[default]
    Info,
    /// Something went well.
    Success,
    /// Something may need care.
    Warning,
    /// Something went wrong.
    Danger,
}

impl NoticeTone {
    fn icon(self) -> Icon {
        match self {
            Self::Info => Icon::Info,
            Self::Success => Icon::CircleCheck,
            Self::Warning => Icon::TriangleAlert,
            Self::Danger => Icon::CircleAlert,
        }
    }

    fn ink(self, look: &Palette) -> Rgba {
        match self {
            Self::Info => look.accent,
            Self::Success => look.up,
            Self::Warning => look.warning,
            Self::Danger => look.error,
        }
    }

    /// Seconds a card stays in the corner: problems longer, so they can be read.
    fn seconds(self) -> f64 {
        match self {
            Self::Info | Self::Success => 4.5,
            Self::Warning | Self::Danger => 8.0,
        }
    }
}

/// One notice of the app.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Notice {
    /// Id, to close it.
    pub id: u64,
    /// What kind it is.
    pub tone: NoticeTone,
    /// Its heading.
    pub title: String,
    /// Its text.
    pub body: String,
    /// When it came, as `HH:MM`; shown in the history only.
    pub time: String,
    /// A task's share done, 0 to 1, as a bar under the words; such a card stays until it is
    /// replaced (`ZtNoticesRef::set`) or closed.
    pub progress: Option<f32>,
}

#[derive(Clone, Debug, Default)]
pub enum NoticesAction {
    /// The close button of a card.
    Closed(u64),
    #[default]
    None,
}

struct Card {
    notice: Notice,
    born: Option<f64>,
    /// When it started to leave.
    leaving: Option<f64>,
    expires: f64,
}

#[derive(Script, ScriptHook, Widget)]
pub struct ZtNotices {
    #[uid]
    uid: WidgetUid,
    #[source]
    source: ScriptObjectRef,
    #[walk]
    walk: Walk,
    #[layout]
    layout: Layout,
    #[redraw]
    #[live]
    draw_area: DrawBox,
    #[live]
    paint: Painter,
    /// The bell's history: no leaving, the time beside each title, newest first.
    #[live]
    list: bool,
    #[rust]
    cards: Vec<Card>,
    #[rust]
    draw_origin: DVec2,
    #[rust]
    closes: Vec<(Rect, u64)>,
    #[rust]
    copies: Vec<(Rect, u64)>,
    #[rust]
    hovered: Option<u64>,
    #[rust]
    hovered_copy: Option<u64>,
    #[rust]
    copied: Option<(u64, f64)>,
    #[rust]
    next: NextFrame,
    #[rust]
    animating: bool,
    #[rust]
    paused: bool,
    #[rust]
    empty: String,
}

/// A card's title and message, wrapped to its width.
struct Words {
    title: Vec<String>,
    body: Vec<String>,
}

impl ZtNotices {
    fn now() -> f64 {
        Cx::time_now()
    }

    /// The title and the message, each wrapped to the card: a long title takes more lines
    /// rather than being cut.
    fn words(&mut self, cx: &mut Cx2d<'_, '_>, notice: &Notice, width: f64) -> Words {
        let extra_copy = if matches!(notice.tone, NoticeTone::Danger | NoticeTone::Warning) {
            CLOSE + 2.0
        } else {
            0.0
        };
        let room = width - PAD * 2.0 - MARK - GAP - CLOSE - extra_copy;
        let mut title_room = room - 2.0;
        if self.list && !notice.time.is_empty() {
            title_room -= self
                .paint
                .measure(cx, &notice.time, 10.0, Weight::Regular)
                .x
                + 8.0;
        }
        let mut title = self
            .paint
            .wrap(cx, &notice.title, title_room, 11.0, Weight::Semibold);
        if title.is_empty() {
            title.push(String::new());
        }
        let body = if notice.body.trim().is_empty() {
            Vec::new()
        } else {
            notice
                .body
                .lines()
                .flat_map(|line| self.paint.wrap(cx, line, room, 11.0, Weight::Regular))
                .collect()
        };
        Words { title, body }
    }

    fn card_height(words: &Words, progress: bool) -> f64 {
        let lines = words.body.len();
        let words = TITLE * words.title.len() as f64
            + if lines > 0 {
                3.0 + lines as f64 * LINE
            } else {
                0.0
            };
        let bar = if progress { BAR_GAP + BAR } else { 0.0 };
        PAD * 2.0 + words.max(MARK) + bar
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_card(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        at: Rect,
        notice: &Notice,
        words: &Words,
        look: &Palette,
        shown: f32,
        list: bool,
    ) {
        let tone = notice.tone.ink(look);
        let fade = |colour: Rgba| alpha(colour, colour[3] * shown);
        self.paint
            .outlined(cx, at, fade(look.surface), 6.0, fade(look.border));
        // The coloured edge, inside the rounded corner.
        self.paint.face(
            cx,
            rect(at.pos.x, at.pos.y + 4.0, 2.0, at.size.y - 8.0),
            fade(tone),
            1.0,
        );
        let mark = rect(at.pos.x + PAD, at.pos.y + PAD, MARK, MARK);
        self.paint.face(cx, mark, fade(alpha(tone, 0.1)), 5.0);
        let glyph = rect(mark.pos.x + 5.5, mark.pos.y + 5.5, 15.0, 15.0);
        self.paint
            .icon(cx, notice.tone.icon(), glyph, 1.8, fade(tone));
        let left = mark.pos.x + MARK + GAP;
        let lines = &words.body;
        let titles = words.title.len() as f64;
        // A one-line title alone sits on the middle of its icon, as does its close.
        let single = lines.is_empty() && words.title.len() == 1;
        let head = at.pos.y + PAD + if single { (MARK - TITLE) / 2.0 } else { 0.0 };
        let close_y = if single {
            at.pos.y + PAD + (MARK - CLOSE) / 2.0
        } else {
            at.pos.y + PAD - 2.0
        };
        let close = rect(
            at.pos.x + at.size.x - PAD - CLOSE + 2.0,
            close_y,
            CLOSE,
            CLOSE,
        );
        let has_copy = matches!(notice.tone, NoticeTone::Danger | NoticeTone::Warning);
        let copy_rect = rect(close.pos.x - CLOSE - 2.0, close_y, CLOSE, CLOSE);
        let right_edge = if has_copy {
            copy_rect.pos.x
        } else {
            close.pos.x
        };
        let room = right_edge - left - 4.0;
        let mut title_room = room;
        if list && !notice.time.is_empty() {
            let width = self
                .paint
                .measure(cx, &notice.time, 10.0, Weight::Regular)
                .x;
            let time_at = rect(right_edge - 4.0 - width, head, width, TITLE);
            self.paint.text(
                cx,
                &notice.time,
                time_at,
                1.0,
                (10.0, Weight::Regular, fade(look.muted)),
            );
            title_room -= width + 8.0;
        }
        for (index, line) in words.title.iter().enumerate() {
            let title_at = rect(left, head + index as f64 * TITLE, title_room, TITLE);
            self.paint.text(
                cx,
                line,
                title_at,
                0.0,
                (11.0, Weight::Semibold, fade(look.foreground)),
            );
        }
        for (index, line) in lines.iter().enumerate() {
            let line_at = rect(
                left,
                at.pos.y + PAD + TITLE * titles + 3.0 + index as f64 * LINE,
                room,
                LINE,
            );
            self.paint.text(
                cx,
                line,
                line_at,
                0.0,
                (11.0, Weight::Regular, fade(look.muted)),
            );
        }
        if let Some(done) = notice.progress {
            let tall = TITLE * titles
                + if lines.is_empty() {
                    0.0
                } else {
                    3.0 + lines.len() as f64 * LINE
                };
            let top = at.pos.y + PAD + tall.max(MARK) + BAR_GAP;
            let track = rect(left, top, at.pos.x + at.size.x - PAD - left, BAR);
            self.paint
                .face(cx, track, fade(alpha(look.foreground, 0.08)), BAR / 2.0);
            let filled = track.size.x * f64::from(done.clamp(0.0, 1.0));
            if filled > 0.5 {
                let part = rect(track.pos.x, track.pos.y, filled.max(BAR), BAR);
                self.paint.face(cx, part, fade(tone), BAR / 2.0);
            }
        }
        if self.hovered == Some(notice.id) {
            self.paint
                .face(cx, close, fade(alpha(look.foreground, 0.06)), 4.0);
        }
        let x = rect(close.pos.x + 4.0, close.pos.y + 4.0, 14.0, 14.0);
        let ink = if self.hovered == Some(notice.id) {
            look.foreground
        } else {
            look.muted
        };
        self.paint.icon(cx, Icon::Close, x, 1.7, fade(ink));
        let origin = self.draw_origin;
        if has_copy {
            let is_copied = self
                .copied
                .is_some_and(|(id, since)| id == notice.id && Self::now() - since < 1.5);
            if self.hovered_copy == Some(notice.id) {
                self.paint
                    .face(cx, copy_rect, fade(alpha(look.foreground, 0.06)), 4.0);
            }
            let cglyph = rect(copy_rect.pos.x + 4.0, copy_rect.pos.y + 4.0, 14.0, 14.0);
            let (cicon, cink) = if is_copied {
                (Icon::Check, look.up)
            } else if self.hovered_copy == Some(notice.id) {
                (Icon::Copy, look.foreground)
            } else {
                (Icon::Copy, look.muted)
            };
            self.paint.icon(cx, cicon, cglyph, 1.7, fade(cink));
            self.copies.push((
                Rect {
                    pos: copy_rect.pos - origin,
                    size: copy_rect.size,
                },
                notice.id,
            ));
        }
        self.closes.push((
            Rect {
                pos: close.pos - origin,
                size: close.size,
            },
            notice.id,
        ));
    }

    fn copy_at(&self, cx: &Cx, at: DVec2, slack: f64) -> Option<u64> {
        let origin = self.draw_area.area().rect(cx).pos;
        self.copies
            .iter()
            .find(|(button, _)| {
                let grown = Rect {
                    pos: origin + button.pos - dvec2(slack, slack),
                    size: button.size + dvec2(slack, slack) * 2.0,
                };
                grown.contains(at)
            })
            .map(|one| one.1)
    }

    fn copy_notice(&mut self, cx: &mut Cx, id: u64) {
        let Some(card) = self.cards.iter().find(|c| c.notice.id == id) else {
            return;
        };
        let text = if card.notice.body.trim().is_empty() {
            card.notice.title.clone()
        } else if card.notice.title.trim().is_empty() {
            card.notice.body.clone()
        } else {
            format!("{}: {}", card.notice.title, card.notice.body)
        };
        cx.copy_to_clipboard(&text);
        self.copied = Some((id, Self::now()));
        self.redraw(cx);
    }

    /// The card whose close button is at `at`, give or take `slack` around it.
    fn close_at(&self, cx: &Cx, at: DVec2, slack: f64) -> Option<u64> {
        let origin = self.draw_area.area().rect(cx).pos;
        self.closes
            .iter()
            .find(|(button, _)| {
                let grown = Rect {
                    pos: origin + button.pos - dvec2(slack, slack),
                    size: button.size + dvec2(slack, slack) * 2.0,
                };
                grown.contains(at)
            })
            .map(|one| one.1)
    }

    fn close(&mut self, cx: &mut Cx, id: u64) {
        if self.list {
            self.cards.retain(|card| card.notice.id != id);
        } else if let Some(card) = self.cards.iter_mut().find(|card| card.notice.id == id) {
            card.leaving.get_or_insert(Self::now());
            self.animating = true;
            self.next = cx.new_next_frame();
        }
        cx.widget_action(self.uid, NoticesAction::Closed(id));
        self.redraw(cx);
    }
}

impl Widget for ZtNotices {
    fn handle_event(&mut self, cx: &mut Cx, event: &Event, _scope: &mut Scope<'_, '_>) {
        if self.next.is_event(event).is_some() {
            let now = Self::now();
            if !self.list {
                for card in &mut self.cards {
                    // A card under the pointer waits.
                    if !self.paused && card.leaving.is_none() && now >= card.expires {
                        card.leaving = Some(now);
                    }
                }
                self.cards
                    .retain(|card| card.leaving.is_none_or(|since| now - since < LEAVE));
            }
            self.redraw(cx);
            if !self.cards.is_empty() && !self.list {
                self.next = cx.new_next_frame();
            }
        }
        // The close works on the press itself, read from the raw event: the chart below may
        // take the press first (a tablet's mouse comes as a touch there), and then no hit or
        // release ever reaches the cards. A finger is wide, so its button reaches further.
        let pressed = match event {
            Event::MouseDown(down) => Some((down.abs, 3.0)),
            Event::TouchUpdate(update) => update
                .touches
                .iter()
                .find(|one| one.state == TouchState::Start)
                .map(|one| (one.abs, 8.0)),
            _ => None,
        };
        if let Some(id) = pressed.and_then(|(at, slack)| self.copy_at(cx, at, slack)) {
            self.copy_notice(cx, id);
            return;
        }
        if let Some(id) = pressed.and_then(|(at, slack)| self.close_at(cx, at, slack)) {
            self.close(cx, id);
            return;
        }
        match event.hits(cx, self.draw_area.area()) {
            Hit::FingerHoverIn(hover) | Hit::FingerHoverOver(hover) => {
                let over = self.close_at(cx, hover.abs, 0.0);
                let over_copy = self.copy_at(cx, hover.abs, 0.0);
                cx.set_cursor(if over.is_some() || over_copy.is_some() {
                    MouseCursor::Hand
                } else {
                    MouseCursor::Default
                });
                // Over a card at all keeps the stack from leaving.
                self.paused = true;
                if over != self.hovered || over_copy != self.hovered_copy {
                    self.hovered = over;
                    self.hovered_copy = over_copy;
                    self.redraw(cx);
                }
            }
            Hit::FingerHoverOut(_) => {
                self.hovered = None;
                self.hovered_copy = None;
                self.paused = false;
                let now = Self::now();
                for card in &mut self.cards {
                    // Hovering paused them: a little time to move away.
                    card.expires = card.expires.max(now + 1.5);
                }
                self.redraw(cx);
            }
            _ => {}
        }
    }

    fn draw_walk(
        &mut self,
        cx: &mut Cx2d<'_, '_>,
        _scope: &mut Scope<'_, '_>,
        walk: Walk,
    ) -> DrawStep {
        let look = Theme::current(cx).palette();
        let width = match walk.width {
            Size::Fixed(width) => width,
            _ => cx.turtle().max_width(walk).unwrap_or(340.0),
        };
        let width = width.min(cx.current_pass_size().x - 24.0).max(200.0);
        let now = Self::now();
        let notices: Vec<Notice> = self.cards.iter().map(|card| card.notice.clone()).collect();
        let lines: Vec<Words> = notices
            .iter()
            .map(|notice| self.words(cx, notice, width))
            .collect();
        let heights: Vec<f64> = lines
            .iter()
            .zip(&notices)
            .map(|(one, notice)| Self::card_height(one, notice.progress.is_some()))
            .collect();
        let shown: Vec<f64> = self
            .cards
            .iter()
            .map(|card| {
                let born = card.born.unwrap_or(now);
                let enter = ((now - born) / ENTER).clamp(0.0, 1.0);
                let leave = card
                    .leaving
                    .map_or(1.0, |since| 1.0 - ((now - since) / LEAVE).clamp(0.0, 1.0));
                enter.min(leave)
            })
            .collect();
        let empty = self.list && self.cards.is_empty();
        let total = if empty {
            56.0
        } else {
            heights.iter().sum::<f64>() + SPACING * heights.len().saturating_sub(1) as f64
        };
        let at = cx.walk_turtle(Walk {
            width: Size::Fixed(width),
            height: Size::Fixed(total),
            ..walk
        });
        self.draw_area.color = vec4(0.0, 0.0, 0.0, 0.0);
        self.draw_area.draw_abs(cx, at);
        self.draw_origin = at.pos;
        self.closes.clear();
        self.copies.clear();
        if empty {
            let text = self.empty.clone();
            self.paint
                .text(cx, &text, at, 0.5, (11.0, Weight::Regular, look.muted));
            return DrawStep::done();
        }
        // Above everything drawn before in this list: otherwise a card's ground could join an
        // earlier draw call and the texts of a panel under it would show through.
        self.paint.layer(cx);
        let mut y = at.pos.y;
        let list = self.list;
        for index in 0..notices.len() {
            let part = shown[index];
            // Coming in from a little lower, as the old app's cards.
            let lift = (1.0 - part) * 5.0;
            let card = rect(at.pos.x, y + lift, width, heights[index]);
            self.draw_card(
                cx,
                card,
                &notices[index],
                &lines[index],
                &look,
                part as f32,
                list,
            );
            y += heights[index] + SPACING;
        }
        for card in &mut self.cards {
            card.born.get_or_insert(now);
        }
        DrawStep::done()
    }
}

impl ZtNoticesRef {
    /// A new card in the corner, below the others.
    pub fn push(&self, cx: &mut Cx, notice: Notice) {
        let Some(mut notices) = self.borrow_mut() else {
            return;
        };
        let now = ZtNotices::now();
        // The same words again only refresh the card that shows them.
        if let Some(card) = notices.cards.iter_mut().find(|card| {
            card.leaving.is_none()
                && card.notice.title == notice.title
                && card.notice.body == notice.body
        }) {
            card.expires = now + notice.tone.seconds();
            return;
        }
        let expires = now + notice.tone.seconds();
        notices.cards.push(Card {
            notice,
            born: None,
            leaving: None,
            expires,
        });
        let live = notices
            .cards
            .iter()
            .filter(|card| card.leaving.is_none())
            .count();
        if live > STACKED {
            if let Some(oldest) = notices.cards.iter_mut().find(|card| card.leaving.is_none()) {
                oldest.leaving = Some(now);
            }
        }
        notices.next = cx.new_next_frame();
        notices.redraw(cx);
    }

    /// Shows `notice` in the card with its id, or as a new card: a task's progress card
    /// changes in place and stays while it has a bar.
    pub fn set(&self, cx: &mut Cx, notice: Notice) {
        let Some(mut notices) = self.borrow_mut() else {
            return;
        };
        let now = ZtNotices::now();
        let expires = if notice.progress.is_some() {
            f64::MAX
        } else {
            now + notice.tone.seconds()
        };
        if let Some(card) = notices
            .cards
            .iter_mut()
            .find(|card| card.notice.id == notice.id && card.leaving.is_none())
        {
            card.notice = notice;
            card.expires = expires;
        } else {
            notices.cards.push(Card {
                notice,
                born: None,
                leaving: None,
                expires,
            });
        }
        notices.next = cx.new_next_frame();
        notices.redraw(cx);
    }

    /// The card with this id leaves, as if its close were pressed (without telling anyone).
    pub fn remove(&self, cx: &mut Cx, id: u64) {
        let Some(mut notices) = self.borrow_mut() else {
            return;
        };
        if let Some(card) = notices.cards.iter_mut().find(|card| card.notice.id == id) {
            card.leaving.get_or_insert(ZtNotices::now());
        }
        notices.next = cx.new_next_frame();
        notices.redraw(cx);
    }

    /// The whole list, for the bell's history.
    pub fn set_list(&self, cx: &mut Cx, items: Vec<Notice>, empty: &str) {
        let Some(mut notices) = self.borrow_mut() else {
            return;
        };
        let same = notices.cards.len() == items.len()
            && notices
                .cards
                .iter()
                .zip(&items)
                .all(|(card, one)| card.notice == *one)
            && notices.empty == empty;
        if same {
            return;
        }
        notices.empty = empty.to_string();
        notices.cards = items
            .into_iter()
            .map(|notice| Card {
                notice,
                born: Some(0.0),
                leaving: None,
                expires: f64::MAX,
            })
            .collect();
        notices.redraw(cx);
    }

    /// Every card in the corner leaves, as when the account changes.
    pub fn clear(&self, cx: &mut Cx) {
        if let Some(mut notices) = self.borrow_mut() {
            notices.cards.clear();
            notices.redraw(cx);
        }
    }

    pub fn closed(&self, actions: &Actions) -> Option<u64> {
        actions
            .filter_widget_actions_cast::<NoticesAction>(self.widget_uid())
            .find_map(|action| match action {
                NoticesAction::Closed(id) => Some(id),
                NoticesAction::None => None,
            })
    }
}
