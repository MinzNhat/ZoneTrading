//! What Zoni says in the "Accounts & MT5" dialog, for each kind of device.
use super::CAN_ADD;
use crate::i18n::Message;
use makepad_widgets::*;
use zt_ui::components::Mood;

#[derive(Clone, Copy)]
pub struct Line {
    pub title: Message,
    pub text: Message,
    pub mood: Mood,
    /// The part of the dialog it is about; empty for none.
    pub target: &'static [LiveId],
    /// Whether the guide offers to press it.
    pub action: bool,
}

fn line(title: Message, text: Message, mood: Mood, target: &'static [LiveId]) -> Line {
    Line {
        title,
        text,
        mood,
        target,
        action: false,
    }
}

fn button(title: Message, text: Message, mood: Mood, target: &'static [LiveId]) -> Line {
    Line {
        action: true,
        ..line(title, text, mood, target)
    }
}

#[rustfmt::skip]
pub fn lines(program_here: bool, signed_in: bool) -> Vec<Line> {
    use Message as M;
    let hello = match (CAN_ADD, program_here) {
        (false, _) => M::JournalHelloPhone,
        (true, true) => M::JournalHelloHere,
        (true, false) => M::JournalHelloWeb,
    };
    let mut lines = vec![line(M::JournalHello, hello, Mood::Wave, &[])];
    if !signed_in {
        let (title, text) = (M::JournalSignIn, M::JournalSignInText);
        lines.push(button(title, text, Mood::Point, ids!(sign_in)));
    }
    match (CAN_ADD, program_here) {
        (false, _) => {}
        (true, true) => lines.push(button(M::JournalManage, M::JournalManageText, Mood::Excited, ids!(manage))),
        (true, false) => lines.extend([
            button(M::JournalGet, M::JournalGetText, Mood::Point, ids!(step_get.go)),
            line(M::JournalAdd, M::JournalAddText, Mood::Focused, ids!(step_add)),
            line(M::JournalLink, M::JournalLinkText, Mood::Excited, ids!(step_link)),
        ]),
    }
    lines.extend([
        line(M::JournalRoles, M::JournalRolesText, Mood::Thinking, ids!(roles)),
        line(M::JournalMany, M::JournalManyText, Mood::Proud, ids!(own_part)),
        line(M::JournalPython, M::JournalPythonText, Mood::Focused, &[]),
        line(M::JournalShared, M::JournalSharedText, Mood::Curious, ids!(shared_part)),
        line(M::JournalKeep, M::JournalKeepText, Mood::Celebrate, ids!(guide)),
    ]);
    lines
}
