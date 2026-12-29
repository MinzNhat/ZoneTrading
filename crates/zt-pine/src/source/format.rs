//! The editor's Format: a pasted script laid out as Pine wants it. Chat and clipboard leftovers
//! and C forms are cleaned (as the compiler does), tabs become spaces, every block is indented
//! by four spaces whatever width it came with, wrapped lines keep an indent that is not a
//! multiple of four (so they stay wrapped lines), a space follows each comma, trailing spaces
//! go and runs of blank lines become one.
use super::repair;

/// Columns of one block level.
const LEVEL: usize = 4;
/// Extra columns of a wrapped line, past its statement's level.
const WRAP: usize = 5;

/// Words that open a block when a deeper line follows.
const OPENERS: [&str; 8] = [
    "if", "else", "for", "while", "switch", "type", "method", "export",
];

/// The script re-indented and spaced the way the editor's Format button writes it.
pub fn format(source: &str) -> String {
    let (clean, _) = repair::transport(source);
    let clean = repair::c_style(&clean).map_or(clean, |(text, _)| text);
    let lines: Vec<String> = clean.split('\n').map(expand_tabs).collect();
    let shaped = reindent(&lines);
    let mut out: Vec<String> = Vec::with_capacity(shaped.len());
    for line in shaped {
        let line = space_commas(line.trim_end());
        let blank = line.is_empty();
        if blank && out.last().is_none_or(|last| last.is_empty()) {
            continue;
        }
        out.push(line);
    }
    while out.last().is_some_and(|last| last.is_empty()) {
        out.pop();
    }
    let mut text = out.join("\n");
    text.push('\n');
    text
}

fn expand_tabs(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut leading = true;
    for c in line.chars() {
        if leading && c == '\t' {
            let to = LEVEL - out.len() % LEVEL;
            out.push_str(&" ".repeat(to));
        } else {
            leading &= c == ' ';
            out.push(c);
        }
    }
    out
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// The code of a line without its `//` comment, outside strings.
fn code_part(line: &str) -> &str {
    let mut quote = None;
    let bytes = line.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        let c = bytes[at];
        match quote {
            Some(_) if c == b'\\' => at += 1,
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == b'"' || c == b'\'' => quote = Some(c),
            None if c == b'/' && bytes.get(at + 1) == Some(&b'/') => return &line[..at],
            None => {}
        }
        at += 1;
    }
    line
}

/// A statement's first line that can open a block: a block word, an `if`/`switch`/loop on
/// the right of an assignment, or a line ending in `=>` (a function or a switch case).
fn opens_block(line: &str) -> bool {
    let code = code_part(line).trim();
    if code.ends_with("=>") {
        return true;
    }
    let first = code
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .next()
        .unwrap_or("");
    if OPENERS.contains(&first) {
        return true;
    }
    ["if", "switch", "for", "while"]
        .iter()
        .any(|word| code.contains(&format!("= {word} ")) || code.ends_with(&format!("= {word}")))
}

/// A line that stops mid-expression: after an operator, a comma or an open bracket.
fn unfinished(line: &str) -> bool {
    let code = code_part(line).trim_end();
    if code.ends_with("=>") {
        return false;
    }
    let last = code.chars().last();
    if last.is_some_and(|c| ",([{+-*/%=<>?:".contains(c)) {
        return true;
    }
    [" and", " or", " not"]
        .iter()
        .any(|word| code.ends_with(word))
}

/// Lines with their indents recomputed from the block structure.
fn reindent(lines: &[String]) -> Vec<String> {
    // Widths, as written, of the open blocks; the first is the script's own level.
    let mut blocks: Vec<usize> = vec![0];
    // The current statement may open a block, and the columns its wrapped lines use.
    let mut header = false;
    let mut statement_width = 0;
    // The last code line stops mid-expression, so a deeper line goes on with it.
    let mut continues = false;
    let mut out = vec![String::new(); lines.len()];
    let mut waiting: Vec<usize> = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let text = line.trim_start_matches(' ');
        if text.is_empty() || text.starts_with("//") {
            waiting.push(at);
            continue;
        }
        let width = indent_of(line);
        let top = *blocks.last().unwrap_or(&0);
        let (level, wrapped) = if width > top && header && !continues {
            blocks.push(width);
            (blocks.len() - 1, false)
        } else if width > statement_width.max(top) && at > 0 {
            (blocks.len() - 1, true)
        } else {
            while blocks.len() > 1 && width < *blocks.last().unwrap_or(&0) {
                blocks.pop();
            }
            (blocks.len() - 1, false)
        };
        let columns = if wrapped {
            level * LEVEL + WRAP
        } else {
            level * LEVEL
        };
        for comment in waiting.drain(..) {
            let own = lines[comment].trim_start_matches(' ');
            let keep = if own.is_empty() || indent_of(&lines[comment]) == 0 {
                0
            } else {
                level * LEVEL
            };
            out[comment] = format!("{}{own}", " ".repeat(keep));
        }
        out[at] = format!("{}{text}", " ".repeat(columns));
        if wrapped {
            header |= code_part(text).trim_end().ends_with("=>");
        } else {
            header = opens_block(text);
            statement_width = width;
        }
        continues = unfinished(text);
    }
    for comment in waiting {
        let own = lines[comment].trim_start_matches(' ');
        out[comment] = own.to_string();
    }
    out
}

/// One space after each comma and none before it, outside strings and comments.
fn space_commas(line: &str) -> String {
    let indent = indent_of(line);
    let (head, body) = line.split_at(indent);
    let code_len = code_part(body).len();
    let (code, comment) = body.split_at(code_len);
    let mut out = String::with_capacity(line.len() + 8);
    out.push_str(head);
    let mut quote = None;
    let mut escaped = false;
    let chars: Vec<char> = code.chars().collect();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        if let Some(q) = quote {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == q {
                quote = None;
            }
            at += 1;
            continue;
        }
        match c {
            '"' | '\'' => {
                quote = Some(c);
                out.push(c);
            }
            ',' => {
                while out.ends_with(' ') && out.len() > head.len() {
                    out.pop();
                }
                out.push(',');
                while chars.get(at + 1) == Some(&' ') {
                    at += 1;
                }
                if at + 1 < chars.len() {
                    out.push(' ');
                }
            }
            _ => out.push(c),
        }
        at += 1;
    }
    out.push_str(comment);
    out
}

#[cfg(test)]
mod tests {
    use super::format;
    use crate::{compile, editor::samples::STRESS};

    #[test]
    fn two_space_and_tab_blocks_become_four() {
        let source = "//@version=6\nindicator(\"t\")\nf(x) =>\n  y = x * 2\n  y\nif close > open\n\tplot(f(close))\nelse\n\tplot(open)\n";
        let want = "//@version=6\nindicator(\"t\")\nf(x) =>\n    y = x * 2\n    y\nif close > open\n    plot(f(close))\nelse\n    plot(open)\n";
        assert_eq!(format(source), want);
    }

    #[test]
    fn nested_blocks_wraps_and_comments() {
        let source = "//@version=6\nindicator(\"t\",overlay=true , max_lines_count=50)\nfor i = 0 to 3\n   if i > 1\n         // deep note\n         a = ta.sma(close,\n           i + 2)\n         plot(a)\n// done\n\n\n\nx = close\n";
        let want = "//@version=6\nindicator(\"t\", overlay=true, max_lines_count=50)\nfor i = 0 to 3\n    if i > 1\n        // deep note\n        a = ta.sma(close,\n             i + 2)\n        plot(a)\n// done\n\nx = close\n";
        assert_eq!(format(source), want);
    }

    #[test]
    fn a_wrapped_condition_is_not_its_body() {
        let source =
            "//@version=6\nindicator(\"t\")\nif close > open and\n  high > low\n  plot(close)\n";
        let want = "//@version=6\nindicator(\"t\")\nif close > open and\n     high > low\n    plot(close)\n";
        assert_eq!(format(source), want);
    }

    #[test]
    fn strings_comments_and_switch_stay_intact() {
        let source = "//@version=6\nindicator(\"a,b\")\ns = \"x ,y\" // c,d\nv = switch\n  close > open => 1\n  => 0\nplot(v)\n";
        let want = "//@version=6\nindicator(\"a,b\")\ns = \"x ,y\" // c,d\nv = switch\n    close > open => 1\n    => 0\nplot(v)\n";
        assert_eq!(format(source), want);
    }

    #[test]
    fn formatting_twice_changes_nothing_and_every_sample_still_compiles() {
        for (title, source) in STRESS {
            let once = format(source);
            assert_eq!(format(&once), once, "{title}");
            assert!(compile(&once).is_ok(), "{title}");
        }
    }
}
