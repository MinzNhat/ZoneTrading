//! The text the compiler reads: cleaned, upgraded, and the repaired versions to try when it
//! does not compile as written.
use super::{legacy, repair};
use crate::Note;

/// The script cleaned of chat and clipboard leftovers, with v1–v4 words and `transp` and
/// `when =` brought to v5, and notes on what changed.
pub fn prepare(source: &str) -> (String, Vec<Note>) {
    let (clean, mut notes) = repair::transport(source);
    let version = legacy::legacy_version(&clean);
    let (upgraded, renamed) = legacy::upgrade(&clean, true);
    if let Some(version) = version {
        notes.push(Note::Upgraded(version));
    } else if !renamed.is_empty() {
        notes.push(Note::Renamed(renamed));
    } else if upgraded != clean {
        notes.push(Note::RemovedArguments);
    }
    (upgraded, notes)
}

/// The script as written first, then its repaired versions, each with its notes.
pub fn candidates(source: &str) -> Vec<(String, Vec<Note>)> {
    let mut out = vec![(source.to_string(), Vec::new())];
    let c_style = repair::c_style(source);
    if let Some((text, notes)) = &c_style {
        out.push((text.clone(), notes.clone()));
    }
    if let Some(text) = repair::double_two_space_indent(source) {
        out.push((text, vec![Note::Reindented]));
    }
    if let Some((text, mut notes)) = c_style {
        if let Some(both) = repair::double_two_space_indent(&text) {
            notes.push(Note::Reindented);
            out.push((both, notes));
        }
    }
    // A repair may uncover names the upgrade could not see past a syntax error.
    for at in 1..out.len() {
        let (text, mut notes) = out[at].clone();
        let (upgraded, renamed) = legacy::upgrade(&text, true);
        if upgraded != text {
            if !renamed.is_empty() {
                notes.push(Note::Renamed(renamed));
            }
            out.push((upgraded, notes));
        }
    }
    out
}
