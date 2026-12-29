//! The menu a right click opens on the code: undo, the clipboard, select all and format.
//! Zoni uses the same menu when it puts a script in the editor.
use crate::i18n::Locale;
use makepad_widgets::*;
use zt_ui::components::{Icon, MenuEntry, MenuItem};

pub const UNDO: LiveId = live_id!(code_undo);
pub const REDO: LiveId = live_id!(code_redo);
pub const CUT: LiveId = live_id!(code_cut);
pub const COPY: LiveId = live_id!(code_copy);
pub const PASTE: LiveId = live_id!(code_paste);
pub const SELECT_ALL: LiveId = live_id!(code_select_all);
pub const FORMAT: LiveId = live_id!(code_format);

/// The rows, with the keys that do the same at the right. Cut and copy wait for a selection.
pub fn entries(locale: Locale, selected: bool) -> Vec<MenuEntry> {
    let vi = locale == Locale::Vi;
    let say = |en: &str, vi_text: &str| if vi { vi_text } else { en }.to_string();
    let row = |id: LiveId, icon: Icon, label: String, keys: &str, faint: bool| {
        MenuEntry::Row(MenuItem {
            hint: keys.to_string(),
            faint,
            ..MenuItem::new(id, icon, label)
        })
    };
    vec![
        row(UNDO, Icon::Undo, say("Undo", "Hoàn tác"), "Ctrl+Z", false),
        row(REDO, Icon::Redo, say("Redo", "Làm lại"), "Ctrl+Y", false),
        MenuEntry::Separator,
        row(CUT, Icon::Scissors, say("Cut", "Cắt"), "Ctrl+X", !selected),
        row(
            COPY,
            Icon::Copy,
            say("Copy", "Sao chép"),
            "Ctrl+C",
            !selected,
        ),
        row(
            PASTE,
            Icon::ClipboardPaste,
            say("Paste", "Dán"),
            "Ctrl+V",
            false,
        ),
        MenuEntry::Separator,
        row(
            SELECT_ALL,
            Icon::TextSelect,
            say("Select all", "Chọn tất cả"),
            "Ctrl+A",
            false,
        ),
        row(
            FORMAT,
            Icon::AlignLeft,
            say("Format", "Định dạng"),
            "Shift+Alt+F",
            false,
        ),
    ]
}
