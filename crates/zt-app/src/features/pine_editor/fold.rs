//! Foldable blocks of a Pine source, found by indentation: a line opens a
//! block when the next line with code is indented deeper, and the block runs
//! until a line with code comes back to the opener's indentation.

/// A foldable block: its opening line and its last line, 0-based.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Block {
    pub head: usize,
    pub last: usize,
}

impl Block {
    /// The lines that fold away (everything after the opener).
    pub fn body(&self) -> Vec<usize> {
        (self.head + 1..=self.last).collect()
    }
}

/// The indentation of a line with code, or `None` for a blank or
/// comment-only line (those never open or close a block).
fn indent(line: &str) -> Option<usize> {
    let code = line.trim_start();
    if code.is_empty() || code.starts_with("//") {
        return None;
    }
    Some(
        line[..line.len() - code.len()]
            .chars()
            .map(|c| if c == '\t' { 4 } else { 1 })
            .sum(),
    )
}

/// Every foldable block, sorted by opening line.
pub fn blocks(source: &str) -> Vec<Block> {
    let indents: Vec<Option<usize>> = source.split('\n').map(indent).collect();
    let mut found = Vec::new();
    for (head, depth) in indents.iter().enumerate() {
        let Some(depth) = *depth else {
            continue;
        };
        let deeper = indents[head + 1..]
            .iter()
            .flatten()
            .next()
            .is_some_and(|next| *next > depth);
        if !deeper {
            continue;
        }
        let mut last = head;
        for (at, other) in indents.iter().enumerate().skip(head + 1) {
            match other {
                Some(other) if *other <= depth => break,
                Some(_) => last = at,
                None => {}
            }
        }
        found.push(Block { head, last });
    }
    found
}

/// The innermost block holding `line` (as its opener or in its body).
pub fn around(blocks: &[Block], line: usize) -> Option<Block> {
    blocks
        .iter()
        .filter(|block| block.head <= line && line <= block.last)
        .min_by_key(|block| block.last - block.head)
        .copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_blocks_skip_blank_and_comment_lines() {
        let source = "//@version=6\nindicator(\"x\")\nif close > open\n    a = 1\n\n    // note\n    for i = 0 to 3\n        a += i\nplot(close)\n";
        assert_eq!(
            blocks(source),
            vec![Block { head: 2, last: 7 }, Block { head: 6, last: 7 }]
        );
        assert_eq!(around(&blocks(source), 7), Some(Block { head: 6, last: 7 }));
        assert_eq!(around(&blocks(source), 3), Some(Block { head: 2, last: 7 }));
        assert_eq!(around(&blocks(source), 8), None);
    }

    #[test]
    fn a_wrapped_call_folds_and_flat_code_does_not() {
        let source = "x = input.int(5, \"Length\",\n     minval = 1)\ny = 2\n";
        assert_eq!(blocks(source), vec![Block { head: 0, last: 1 }]);
        assert!(blocks("a = 1\nb = 2\n").is_empty());
    }
}
