//! The text of the file: its comments, and the tokens the tree does not place.

use rtc_swc::common::{BytePos, Span, Spanned};
use rtc_syntax::parse::{Comment, FIRST};

/// The text of a file with its comments in order.
#[derive(Clone, Copy)]
pub struct Source<'a> {
    pub text: &'a str,
    pub comments: &'a [Comment],
    /// Whether it may have elements.
    pub tsx: bool,
}

/// The offset of a position of the tree.
pub const fn at(position: BytePos) -> usize {
    position.0.saturating_sub(FIRST) as usize
}

/// The offset where a node starts.
pub fn start(node: &impl Spanned) -> usize {
    at(node.span().lo)
}

/// The offset where a node ends.
pub fn end(node: &impl Spanned) -> usize {
    at(node.span().hi)
}

impl<'a> Source<'a> {
    /// The text of a span.
    pub fn slice(&self, span: Span) -> &'a str {
        &self.text[at(span.lo)..at(span.hi)]
    }

    /// The first byte from `from` that is neither space nor part of a comment.
    pub fn token(&self, from: usize) -> usize {
        let mut next = self.comments.partition_point(|c| (c.end as usize) <= from);
        let mut from = from;
        loop {
            from = self.text.len() - self.text[from..].trim_start_matches(is_space).len();
            match self.comments.get(next) {
                Some(comment) if comment.start as usize == from => from = comment.end as usize,
                _ => return from,
            }
            next += 1;
        }
    }

    /// The first `wanted` from `from` outside comments, among tokens that are words and punctuation.
    pub fn seek(&self, from: usize, wanted: u8) -> usize {
        let mut from = self.token(from);
        while let Some(found) = self.text[from..].chars().next() {
            if found == char::from(wanted) {
                break;
            }
            from = self.token(from + found.len_utf8());
        }
        from
    }

    /// The bracket that closes a list whose last item ends at `from`.
    pub fn closing(&self, from: usize) -> usize {
        self.token(self.after_comma(from))
    }

    /// The offset after the comma that follows `from`, or of what there is instead of one.
    pub fn after_comma(&self, from: usize) -> usize {
        let next = self.token(from);
        next + usize::from(self.text[next..].starts_with(','))
    }

    /// The line breaks between two offsets.
    pub fn breaks(&self, from: usize, to: usize) -> usize {
        self.text.get(from..to).map_or(0, |text| text.matches('\n').count())
    }

    /// Whether an empty line ends at the spaces before `to`.
    pub fn blank_before(&self, to: usize) -> bool {
        let before = &self.text[..to];
        let kept = before.trim_end_matches(is_space).len();
        kept > 0 && before[kept..].matches('\n').count() > 1
    }
}

/// The spaces and line breaks of ECMAScript.
pub fn is_space(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}
