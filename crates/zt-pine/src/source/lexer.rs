//! Pine source to tokens. Blocks are made of indentation (four spaces or a tab a level); a line
//! indented by something else continues the line above, and inside brackets lines run on.
use crate::Problem;

#[derive(Clone, Debug, PartialEq)]
pub enum Token {
    Number(f64),
    Text(String),
    /// `#rrggbb` or `#rrggbbaa`.
    Colour(u32),
    Name(String),
    /// Operators and punctuation.
    Mark(&'static str),
    Newline,
    Indent,
    Dedent,
    End,
}

#[derive(Clone, Debug)]
pub struct Lexed {
    pub token: Token,
    pub line: usize,
}

const MARKS: [&str; 30] = [
    "=>", ":=", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "+", "-", "*", "/", "%", "<",
    ">", "=", "?", ":", ",", "(", ")", "[", "]", ".", "{", "}", "@",
];

pub fn lex(source: &str) -> Result<Vec<Lexed>, Problem> {
    let mut out: Vec<Lexed> = Vec::new();
    let mut levels = vec![0usize];
    let mut depth = 0i32;
    let mut started = false;
    for (number, raw) in source.lines().enumerate() {
        let line = number + 1;
        let text = strip_comment(raw);
        if text.trim().is_empty() {
            continue;
        }
        let mut indent = 0usize;
        for c in text.chars() {
            match c {
                ' ' | '\u{00a0}' => indent += 1,
                '\t' => indent = (indent / 4 + 1) * 4,
                _ => break,
            }
        }
        let top = *levels.last().unwrap_or(&0);
        let opens = opens_block(&out);
        let continues = depth > 0
            || ends_open(&out)
            || (started && indent > top && !opens && !indent.is_multiple_of(4));
        if !continues {
            if started {
                out.push(Lexed {
                    token: Token::Newline,
                    line,
                });
            }
            if indent > top {
                levels.push(indent);
                out.push(Lexed {
                    token: Token::Indent,
                    line,
                });
            } else {
                while levels.len() > 1 && indent < *levels.last().unwrap_or(&0) {
                    levels.pop();
                    out.push(Lexed {
                        token: Token::Dedent,
                        line,
                    });
                }
            }
        }
        started = true;
        scan(text.trim_start(), line, &mut out, &mut depth)?;
    }
    // The closing tokens belong to the last line, so a problem there names it.
    let last = out.last().map_or(0, |one| one.line);
    out.push(Lexed {
        token: Token::Newline,
        line: last,
    });
    while levels.len() > 1 {
        levels.pop();
        out.push(Lexed {
            token: Token::Dedent,
            line: last,
        });
    }
    out.push(Lexed {
        token: Token::End,
        line: last,
    });
    Ok(out)
}

/// True when the current physical line starts a block (`=>`, `if`, `else`, `for`, `while`, `switch`).
fn opens_block(out: &[Lexed]) -> bool {
    if matches!(out.last().map(|one| &one.token), Some(Token::Mark("=>"))) {
        return true;
    }
    let start = out
        .iter()
        .rposition(|one| matches!(one.token, Token::Newline | Token::Indent | Token::Dedent))
        .map_or(0, |at| at + 1);
    matches!(
        out.get(start).map(|one| &one.token),
        Some(Token::Name(word))
            if matches!(word.as_str(), "if" | "else" | "for" | "while" | "switch")
    )
}

/// A line ending in an operator or a comma goes on.
fn ends_open(out: &[Lexed]) -> bool {
    matches!(
        out.last().map(|one| &one.token),
        Some(Token::Mark(
            "+" | "-"
                | "*"
                | "/"
                | "%"
                | ","
                | "?"
                | ":"
                | "="
                | ":="
                | "=="
                | "!="
                | "<"
                | ">"
                | "<="
                | ">="
                | "and"
                | "or"
        ))
    ) || matches!(out.last().map(|one| &one.token), Some(Token::Name(word)) if word == "and" || word == "or")
}

fn strip_comment(line: &str) -> &str {
    let mut quote: Option<char> = None;
    let bytes: Vec<(usize, char)> = line.char_indices().collect();
    let mut at = 0;
    while at < bytes.len() {
        let (index, c) = bytes[at];
        match quote {
            Some(_) if c == '\\' => at += 1,
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == '/' && bytes.get(at + 1).map(|one| one.1) == Some('/') => {
                return &line[..index];
            }
            None => {}
        }
        at += 1;
    }
    line
}

fn scan(text: &str, line: usize, out: &mut Vec<Lexed>, depth: &mut i32) -> Result<(), Problem> {
    let chars: Vec<char> = text.chars().collect();
    let mut at = 0;
    let fail = |message: String| Problem { line, message };
    while at < chars.len() {
        let c = chars[at];
        if c.is_whitespace() {
            at += 1;
            continue;
        }
        let push = |out: &mut Vec<Lexed>, token| out.push(Lexed { token, line });
        if c.is_ascii_digit() || (c == '.' && chars.get(at + 1).is_some_and(char::is_ascii_digit)) {
            let start = at;
            while at < chars.len() && (chars[at].is_ascii_digit() || chars[at] == '.') {
                at += 1;
            }
            if at < chars.len() && (chars[at] == 'e' || chars[at] == 'E') {
                at += 1;
                if at < chars.len() && (chars[at] == '-' || chars[at] == '+') {
                    at += 1;
                }
                while at < chars.len() && chars[at].is_ascii_digit() {
                    at += 1;
                }
            }
            let word: String = chars[start..at].iter().collect();
            let value = word
                .parse()
                .map_err(|_| fail(format!("Bad number {word}")))?;
            push(out, Token::Number(value));
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            let start = at;
            while at < chars.len() && (chars[at].is_alphanumeric() || chars[at] == '_') {
                at += 1;
            }
            push(out, Token::Name(chars[start..at].iter().collect()));
            continue;
        }
        if c == '"' || c == '\'' {
            at += 1;
            let mut word = String::new();
            while at < chars.len() && chars[at] != c {
                if chars[at] == '\\' && at + 1 < chars.len() {
                    at += 1;
                    word.push(match chars[at] {
                        'n' => '\n',
                        't' => '\t',
                        other => other,
                    });
                } else {
                    word.push(chars[at]);
                }
                at += 1;
            }
            if at >= chars.len() {
                return Err(fail("Unclosed text".into()));
            }
            at += 1;
            push(out, Token::Text(word));
            continue;
        }
        if c == '#' {
            let start = at + 1;
            at += 1;
            while at < chars.len() && chars[at].is_ascii_hexdigit() {
                at += 1;
            }
            let hex: String = chars[start..at].iter().collect();
            let value = match hex.len() {
                6 => u32::from_str_radix(&hex, 16).map(|v| (v << 8) | 0xff),
                8 => u32::from_str_radix(&hex, 16),
                _ => return Err(fail(format!("Bad colour #{hex}"))),
            }
            .map_err(|_| fail(format!("Bad colour #{hex}")))?;
            push(out, Token::Colour(value));
            continue;
        }
        let rest: String = chars[at..chars.len().min(at + 2)].iter().collect();
        let Some(mark) = MARKS.iter().find(|mark| rest.starts_with(**mark)) else {
            return Err(fail(format!("Unexpected '{c}'")));
        };
        match *mark {
            "(" | "[" | "{" => *depth += 1,
            ")" | "]" | "}" => *depth -= 1,
            _ => {}
        }
        at += mark.chars().count();
        push(out, Token::Mark(mark));
    }
    Ok(())
}
