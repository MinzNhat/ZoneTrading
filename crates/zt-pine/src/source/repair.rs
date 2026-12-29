//! Repairs for Pine text that comes through a chat model or a clipboard. Every repair keeps
//! the lines of its input, so problems keep the author's line numbers; the only exception
//! is a source with no real line break but literal `\n` escapes, which is unescaped first.
//! The saved source never changes: these run only in front of the compiler.
use crate::Note;

const OPEN_DOUBLE: [char; 6] = [
    '\u{201c}', '\u{201d}', '\u{201e}', '\u{201f}', '\u{ab}', '\u{bb}',
];
const OPEN_SINGLE: [char; 4] = ['\u{2018}', '\u{2019}', '\u{201a}', '\u{201b}'];

/// Spaces word processors and chat pages put where ASCII spaces were.
fn space_like(c: char) -> bool {
    matches!(
        c,
        '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{202f}' | '\u{205f}' | '\u{3000}'
    )
}

fn invisible(c: char) -> bool {
    matches!(c, '\u{200b}'..='\u{200d}' | '\u{2060}' | '\u{feff}')
}

/// A Markdown fence: ``` or ~~~ with an optional language.
fn fence(line: &str) -> bool {
    let line = line.trim();
    let rest = line
        .strip_prefix("```")
        .or_else(|| line.strip_prefix("~~~"));
    rest.is_some_and(|rest| {
        rest.chars()
            .all(|c| c.is_ascii_alphanumeric() || "_+#.-".contains(c))
    })
}

/// A model sometimes sends its source escaped twice: one line with literal `\n`s.
fn unescape_single_line(source: &str) -> Option<String> {
    let body = source.trim_end();
    if body.contains('\n') || !body.contains("\\n") {
        return None;
    }
    let mut out = String::new();
    let mut chars = body.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' || chars.peek().is_none() {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => {}
            Some(next @ ('"' | '\\')) => out.push(next),
            Some(next) => {
                out.push('\\');
                out.push(next);
            }
            None => {}
        }
    }
    Some(out)
}

/// Blanks everything outside the first fenced block, and the fences themselves.
fn strip_fences(lines: &mut [String]) -> bool {
    let Some(open) = lines.iter().position(|line| fence(line)) else {
        return false;
    };
    let close = (open + 1..lines.len()).find(|at| fence(&lines[*at]));
    let end = close.unwrap_or(lines.len());
    for (at, line) in lines.iter_mut().enumerate() {
        if at <= open || at >= end {
            line.clear();
        }
    }
    true
}

/// Typographic quotes around strings become ASCII ones and odd spaces ASCII spaces, outside
/// strings and comments.
fn normalize_line(line: &str, notes: &mut Vec<Note>) -> String {
    let chars: Vec<char> = line.chars().collect();
    let mut out = String::new();
    let mut quote: Option<char> = None;
    let mut curly = false;
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        if let Some(open) = quote {
            if c == '\\' && at + 1 < chars.len() {
                out.push(c);
                out.push(chars[at + 1]);
                at += 2;
                continue;
            }
            let closes_curly = curly
                && match open {
                    '"' => OPEN_DOUBLE.contains(&c),
                    _ => OPEN_SINGLE.contains(&c),
                };
            if c == open || closes_curly {
                out.push(open);
                (quote, curly) = (None, false);
            } else {
                out.push(c);
            }
            at += 1;
            continue;
        }
        if c == '/' && chars.get(at + 1) == Some(&'/') {
            out.extend(&chars[at..]);
            return out;
        }
        if c == '"' || c == '\'' {
            quote = Some(c);
            out.push(c);
        } else if OPEN_DOUBLE.contains(&c) || OPEN_SINGLE.contains(&c) {
            let ascii = if OPEN_DOUBLE.contains(&c) { '"' } else { '\'' };
            (quote, curly) = (Some(ascii), true);
            note(notes, Note::SmartQuotes);
            out.push(ascii);
        } else if space_like(c) {
            note(notes, Note::UnicodeSpaces);
            out.push(' ');
        } else if invisible(c) {
            note(notes, Note::UnicodeSpaces);
        } else {
            out.push(c);
        }
        at += 1;
    }
    out
}

fn note(notes: &mut Vec<Note>, text: Note) {
    if !notes.contains(&text) {
        notes.push(text);
    }
}

/// Cleans what chat pages and clipboards leave in a script; the notes say what changed.
pub fn transport(source: &str) -> (String, Vec<Note>) {
    let mut notes = Vec::new();
    let mut text = source.to_string();
    if let Some(unescaped) = unescape_single_line(&text) {
        text = unescaped;
        note(&mut notes, Note::EscapedNewlines);
    }
    if text.contains('\r') {
        text = text.replace("\r\n", "\n").replace('\r', "\n");
    }
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    if strip_fences(&mut lines) {
        note(&mut notes, Note::Fences);
    }
    let lines: Vec<String> = lines
        .iter()
        .map(|line| normalize_line(line, &mut notes))
        .collect();
    (lines.join("\n"), notes)
}

/// Two-space blocks doubled to Pine's four, when every indent is even and some is 2 mod 4.
pub fn double_two_space_indent(source: &str) -> Option<String> {
    let lines: Vec<&str> = source.split('\n').collect();
    let indent = |line: &str| line.len() - line.trim_start_matches(' ').len();
    let code = lines
        .iter()
        .filter(|line| !line.trim().is_empty() && !line.trim_start().starts_with("//"));
    let widths: Vec<usize> = code.map(|line| indent(line)).collect();
    let tabbed = lines
        .iter()
        .any(|line| line.trim_start_matches(' ').starts_with('\t'));
    if tabbed || !widths.iter().any(|w| w % 4 == 2) || widths.iter().any(|w| w % 2 == 1) {
        return None;
    }
    let doubled = lines.iter().map(|line| {
        let spaces = indent(line);
        format!("{}{}", " ".repeat(spaces * 2), &line[spaces..])
    });
    Some(doubled.collect::<Vec<_>>().join("\n"))
}

/// C and Python forms chat models put in Pine: `&&`, `||` and `!` become `and`, `or` and
/// `not`; `/* */` comments are blanked; a `;` that ends a statement goes; `null`, `None`,
/// `True` and `False` become `na`, `true` and `false`, and a leading `elif` `else if`.
/// Strings and `//` comments stay as they are. `None` when nothing changed.
pub fn c_style(source: &str) -> Option<(String, Vec<Note>)> {
    let chars: Vec<char> = source.chars().collect();
    let mut notes = Vec::new();
    let mut out = String::new();
    let mut quote: Option<char> = None;
    let (mut line_comment, mut block_comment) = (false, false);
    let mut blanked = std::collections::BTreeSet::new();
    let mut line = 0usize;
    let space = |c: Option<char>| c.is_none_or(char::is_whitespace);
    let ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        let next = chars.get(at + 1).copied();
        if c == '\n' {
            line += 1;
            (line_comment, quote) = (false, None);
            out.push(c);
            at += 1;
            continue;
        }
        if block_comment {
            if c == '*' && next == Some('/') {
                block_comment = false;
                out.push_str("  ");
                at += 2;
            } else {
                out.push(' ');
                at += 1;
            }
            blanked.insert(line);
            continue;
        }
        if line_comment {
            out.push(c);
            at += 1;
            continue;
        }
        if let Some(open) = quote {
            if c == '\\' && next.is_some_and(|n| n != '\n') {
                out.push(c);
                out.push(chars[at + 1]);
                at += 2;
                continue;
            }
            if c == open {
                quote = None;
            }
            out.push(c);
            at += 1;
            continue;
        }
        let word = |out: &String, text: &str, length: usize| {
            let before = if space(out.chars().last()) { "" } else { " " };
            let after = if space(chars.get(at + length).copied()) {
                ""
            } else {
                " "
            };
            format!("{before}{text}{after}")
        };
        match c {
            '"' | '\'' => {
                quote = Some(c);
                out.push(c);
            }
            '/' if next == Some('/') => {
                line_comment = true;
                out.push(c);
            }
            '/' if next == Some('*') => {
                block_comment = true;
                note(&mut notes, Note::BlockComments);
                blanked.insert(line);
                out.push_str("  ");
                at += 2;
                continue;
            }
            '&' | '|' if next == Some(c) => {
                note(&mut notes, Note::COperators);
                let text = if c == '&' { "and" } else { "or" };
                let made = word(&out, text, 2);
                out.push_str(&made);
                at += 2;
                continue;
            }
            '!' if next != Some('=') => {
                note(&mut notes, Note::COperators);
                let made = word(&out, "not", 1);
                out.push_str(&made);
            }
            ';' if ends_statement(&chars[at + 1..]) => {
                note(&mut notes, Note::Semicolons);
            }
            c if (c.is_ascii_alphabetic() || c == '_')
                && !out.chars().last().is_some_and(ident) =>
            {
                let end = (at..chars.len())
                    .find(|i| !ident(chars[*i]))
                    .unwrap_or(chars.len());
                let name: String = chars[at..end].iter().collect();
                let member = out.ends_with('.') || chars.get(end) == Some(&'.');
                let line_start = out.rsplit('\n').next().is_some_and(|l| l.trim().is_empty());
                let replaced = match name.as_str() {
                    "elif" if line_start => Some("else if"),
                    "null" | "None" if !member => Some("na"),
                    "True" if !member => Some("true"),
                    "False" if !member => Some("false"),
                    _ => None,
                };
                if replaced.is_some() {
                    note(&mut notes, Note::ForeignWords);
                }
                out.push_str(replaced.unwrap_or(&name));
                at = end;
                continue;
            }
            _ => out.push(c),
        }
        at += 1;
    }
    if notes.is_empty() {
        return None;
    }
    let lines = out
        .split('\n')
        .enumerate()
        .map(|(at, text)| match blanked.contains(&at) {
            true if text.trim().is_empty() => "",
            _ => text,
        });
    Some((lines.collect::<Vec<_>>().join("\n"), notes))
}

/// Whether only spaces or a comment follow on the line.
fn ends_statement(rest: &[char]) -> bool {
    let line: String = rest.iter().take_while(|c| **c != '\n').collect();
    let line = line.trim_start();
    line.is_empty() || line.starts_with("//")
}
