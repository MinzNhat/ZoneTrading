//! A small backtracking regular expression matcher for `str.match`: literals, `.`,
//! classes such as `[a-z]` and `\d`, anchors, groups, alternation and the usual
//! quantifiers. It gives up on patterns that would take too long instead of hanging.

/// The first part of `text` the pattern matches, or `None`.
pub fn find(pattern: &str, text: &str) -> Option<String> {
    let mut parser = Parser {
        chars: pattern.chars().collect(),
        at: 0,
    };
    let root = parser.alternation()?;
    if parser.at != parser.chars.len() {
        return None;
    }
    let chars: Vec<char> = text.chars().collect();
    let matcher = Matcher {
        text: &chars,
        steps: std::cell::Cell::new(0),
    };
    for start in 0..=chars.len() {
        let mut end = None;
        if matcher.alt(&root, start, &mut |at| {
            end = Some(at);
            true
        }) {
            return end.map(|end| chars[start..end].iter().collect());
        }
        if matcher.steps.get() > STEP_LIMIT {
            return None;
        }
    }
    None
}

const STEP_LIMIT: u32 = 200_000;

type Alt = Vec<Vec<Piece>>;

struct Piece {
    node: Node,
    min: usize,
    max: usize,
}

enum Node {
    Char(char),
    Any,
    /// Ranges of characters, and whether the class is negated.
    Class(Vec<(char, char)>, bool),
    Start,
    End,
    Group(Alt),
}

struct Parser {
    chars: Vec<char>,
    at: usize,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn next(&mut self) -> Option<char> {
        let found = self.peek();
        self.at += 1;
        found
    }

    fn alternation(&mut self) -> Option<Alt> {
        let mut all = vec![self.sequence()?];
        while self.peek() == Some('|') {
            self.at += 1;
            all.push(self.sequence()?);
        }
        Some(all)
    }

    fn sequence(&mut self) -> Option<Vec<Piece>> {
        let mut pieces = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            let node = self.atom()?;
            let (min, max) = self.quantifier()?;
            pieces.push(Piece { node, min, max });
        }
        Some(pieces)
    }

    fn atom(&mut self) -> Option<Node> {
        Some(match self.next()? {
            '.' => Node::Any,
            '^' => Node::Start,
            '$' => Node::End,
            '(' => {
                if self.peek() == Some('?') {
                    self.at += 1;
                    if self.next()? != ':' {
                        return None;
                    }
                }
                let inner = self.alternation()?;
                if self.next()? != ')' {
                    return None;
                }
                Node::Group(inner)
            }
            '[' => self.class()?,
            '\\' => escape(self.next()?),
            c => Node::Char(c),
        })
    }

    fn class(&mut self) -> Option<Node> {
        let negated = self.peek() == Some('^');
        if negated {
            self.at += 1;
        }
        let mut ranges = Vec::new();
        let mut first = true;
        loop {
            let c = self.next()?;
            if c == ']' && !first {
                break;
            }
            first = false;
            let low = if c == '\\' {
                match escape(self.next()?) {
                    Node::Char(one) => one,
                    Node::Class(more, false) => {
                        ranges.extend(more);
                        continue;
                    }
                    _ => return None,
                }
            } else {
                c
            };
            if self.peek() == Some('-') && self.chars.get(self.at + 1).is_some_and(|c| *c != ']') {
                self.at += 1;
                let high = self.next()?;
                ranges.push((low, high));
            } else {
                ranges.push((low, low));
            }
        }
        Some(Node::Class(ranges, negated))
    }

    fn quantifier(&mut self) -> Option<(usize, usize)> {
        let found = match self.peek() {
            Some('*') => (0, usize::MAX),
            Some('+') => (1, usize::MAX),
            Some('?') => (0, 1),
            Some('{') => {
                let close = self.chars[self.at..].iter().position(|c| *c == '}')?;
                let inside: String = self.chars[self.at + 1..self.at + close].iter().collect();
                let (low, high) = match inside.split_once(',') {
                    Some((low, "")) => (low.trim().parse().ok()?, usize::MAX),
                    Some((low, high)) => (low.trim().parse().ok()?, high.trim().parse().ok()?),
                    None => {
                        let n = inside.trim().parse().ok()?;
                        (n, n)
                    }
                };
                self.at += close;
                (low, high)
            }
            _ => return Some((1, 1)),
        };
        self.at += 1;
        // A lazy `?` after a quantifier is accepted; matching stays greedy.
        if self.peek() == Some('?') {
            self.at += 1;
        }
        Some(found)
    }
}

fn escape(c: char) -> Node {
    let digit = vec![('0', '9')];
    let word = vec![('a', 'z'), ('A', 'Z'), ('0', '9'), ('_', '_')];
    let space = vec![
        (' ', ' '),
        ('\t', '\t'),
        ('\n', '\n'),
        ('\r', '\r'),
        ('\x0c', '\x0c'),
    ];
    match c {
        'd' => Node::Class(digit, false),
        'D' => Node::Class(digit, true),
        'w' => Node::Class(word, false),
        'W' => Node::Class(word, true),
        's' => Node::Class(space, false),
        'S' => Node::Class(space, true),
        'n' => Node::Char('\n'),
        't' => Node::Char('\t'),
        'r' => Node::Char('\r'),
        other => Node::Char(other),
    }
}

struct Matcher<'a> {
    text: &'a [char],
    steps: std::cell::Cell<u32>,
}

impl Matcher<'_> {
    fn tired(&self) -> bool {
        let steps = self.steps.get() + 1;
        self.steps.set(steps);
        steps > STEP_LIMIT
    }

    fn alt(&self, alt: &Alt, at: usize, done: &mut dyn FnMut(usize) -> bool) -> bool {
        alt.iter().any(|seq| self.seq(seq, 0, at, done))
    }

    fn seq(&self, seq: &[Piece], i: usize, at: usize, done: &mut dyn FnMut(usize) -> bool) -> bool {
        let Some(piece) = seq.get(i) else {
            return done(at);
        };
        self.repeat(piece, 0, at, &mut |next| self.seq(seq, i + 1, next, done))
    }

    /// Greedy repetition: as many as fit, then fewer until the rest matches.
    fn repeat(
        &self,
        piece: &Piece,
        count: usize,
        at: usize,
        done: &mut dyn FnMut(usize) -> bool,
    ) -> bool {
        if self.tired() {
            return false;
        }
        if count < piece.max
            && self.one(&piece.node, at, &mut |next| {
                (next != at || count < piece.min) && self.repeat(piece, count + 1, next, done)
            })
        {
            return true;
        }
        count >= piece.min && done(at)
    }

    fn one(&self, node: &Node, at: usize, done: &mut dyn FnMut(usize) -> bool) -> bool {
        let here = self.text.get(at).copied();
        match node {
            Node::Char(c) => here == Some(*c) && done(at + 1),
            Node::Any => here.is_some_and(|c| c != '\n') && done(at + 1),
            Node::Class(ranges, negated) => {
                here.is_some_and(|c| {
                    ranges.iter().any(|(low, high)| (*low..=*high).contains(&c)) != *negated
                }) && done(at + 1)
            }
            Node::Start => at == 0 && done(at),
            Node::End => at == self.text.len() && done(at),
            Node::Group(alt) => self.alt(alt, at, done),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::find;

    #[test]
    fn finds_the_first_match() {
        assert_eq!(find(r"\d+", "abc 123 45").as_deref(), Some("123"));
        assert_eq!(find(r"^[A-Z]{3}", "EURUSD").as_deref(), Some("EUR"));
        assert_eq!(find(r"(USD|EUR)T?$", "BTCUSDT").as_deref(), Some("USDT"));
        assert_eq!(find(r"a.c", "xxabcx").as_deref(), Some("abc"));
        assert_eq!(find(r"[^0-9]+", "12ab3").as_deref(), Some("ab"));
        assert_eq!(find(r"x", "abc"), None);
        assert_eq!(find(r"(a*)*b", &"a".repeat(40)), None);
    }
}
