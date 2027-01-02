//! Drawings on charts: keeping an account's, the tools on the bar, and what shows beside the
//! chosen one. Drawing itself belongs to the chart (see `docs/drawings.md`).
mod bar;
mod controller;
mod looks;
mod notice;
mod rail;
mod stickers;
mod templates;
mod tools;
mod tree;
mod words;

pub use bar::{BarAction, DrawingBarWidgetExt};
pub use controller::DrawingsController;
pub use looks::LooksController;
pub use notice::{DrawingNoticeWidgetRefExt, NoticeAction};
pub use rail::{DrawingRailWidgetRefExt, ToolSpot};
pub use templates::{preset_colour, DrawingTemplatesWidgetExt, KeptLooks, TemplateAction};
pub use tools::{DrawingToolsWidgetRefExt, Hand, ToolsAction};
pub use tree::{DrawingTreeWidgetExt, TreeAction, TreeState};
pub use words::{WordsAction, WordsEditorWidgetExt};

use crate::i18n::{Locale, Message};
use makepad_widgets::*;
use zt_core::drawings::{alerts::can_alert, Drawing};
use zt_ui::components::{Icon, MenuEntry, MenuItem};

pub fn script_mod(vm: &mut ScriptVm) {
    tools::script_mod(vm);
    stickers::script_mod(vm);
    rail::script_mod(vm);
    tree::script_mod(vm);
    templates::script_mod(vm);
    bar::script_mod(vm);
    words::script_mod(vm);
    notice::script_mod(vm);
}

/// The menu of the right mouse button on a drawing.
pub fn drawing_entries(chosen: &[&Drawing], locale: Locale) -> Vec<MenuEntry> {
    let locked = chosen.iter().all(|one| one.is_locked());
    let row = |id, icon, message| MenuItem::new(id, icon, locale.text(message));
    let (icon, lock) = if locked {
        (Icon::LockOpen, Message::Unlock)
    } else {
        (Icon::Lock, Message::Lock)
    };
    let mut entries: Vec<MenuEntry> = [
        row(
            live_id!(drawing_settings),
            Icon::Sliders,
            Message::DrawingSettings,
        ),
        row(live_id!(duplicate), Icon::Copy, Message::Duplicate),
        row(live_id!(front), Icon::ChevronsUp, Message::BringToFront),
        row(live_id!(back), Icon::ChevronsDown, Message::SendToBack),
        row(live_id!(lock), icon, lock),
    ]
    .map(MenuEntry::Row)
    .into();
    if chosen.iter().any(|one| can_alert(one)) {
        let told = chosen.iter().all(|one| one.flag("alertEnabled", false));
        let name = if told {
            Message::RemoveAlert
        } else {
            Message::AddAlert
        };
        entries.push(MenuEntry::Row(row(live_id!(alert), Icon::Bell, name)));
    }
    let mut delete = row(live_id!(delete), Icon::Trash, Message::Delete);
    delete.danger = true;
    entries.push(MenuEntry::Separator);
    entries.push(MenuEntry::Row(delete));
    entries
}
