//! Printing the comments: each one before the node it comes before, or at the end of the line it ends.

use std::rc::Rc;

use rtc_syntax::parse::Comment;

use crate::doc::{Doc, cat};
use crate::print::Printer;
use crate::source::is_space;

impl<'a> Printer<'a> {
    /// The next comment, when it starts before `limit`.
    pub fn pending(&self, limit: usize) -> Option<&'a Comment> {
        self.source.comments.get(self.next).filter(|c| (c.start as usize) < limit)
    }

    /// Whether a comment is left before `limit`.
    pub fn commented(&self, limit: usize) -> bool {
        self.pending(limit).is_some()
    }

    /// The comments left before `limit`, where a node starts, with what separates them from it.
    pub fn lead(&mut self, limit: usize) -> Doc<'a> {
        let mut parts = Vec::new();
        while let Some(comment) = self.pending(limit) {
            self.next += 1;
            parts.push(text(self.source.text, comment));
            let end = comment.end as usize;
            let next = self.pending(limit).map_or(limit, |c| c.start as usize);
            parts.push(match self.source.breaks(end, next) {
                0 if comment.block => Doc::Text(" "),
                n if n > 1 && self.source.blank_before(next) => Doc::Blank,
                _ => Doc::Hard,
            });
        }
        cat(parts)
    }

    /// The comments after a node that ends at `from`, on its line, when nothing but `limit` or a line break follows.
    pub fn trail(&mut self, from: usize, limit: usize, last: bool) -> Doc<'a> {
        let mut parts = Vec::new();
        let mut from = from;
        let saved = self.next;
        while let Some(comment) = self.pending(limit) {
            let start = comment.start as usize;
            if self.source.breaks(from, start) > 0 {
                return cat(parts);
            }
            self.next += 1;
            parts.push(self.ending(comment));
            from = comment.end as usize;
            if !comment.block {
                return cat(parts);
            }
        }
        if last || self.source.breaks(from, limit) > 0 {
            return cat(parts);
        }
        self.next = saved;
        Doc::Nil
    }

    /// The comments left before `limit`, where a node ends, after what is printed.
    pub fn tail(&mut self, limit: usize) -> Doc<'a> {
        let mut parts = Vec::new();
        while let Some(comment) = self.pending(limit) {
            self.next += 1;
            parts.push(self.ending(comment));
        }
        cat(parts)
    }

    /// The comments left before `limit`, where a bracket closes, each with whether an empty line comes before it.
    pub fn dangling(&mut self, limit: usize) -> Vec<(Doc<'a>, bool)> {
        let mut lines = Vec::new();
        while let Some(comment) = self.pending(limit) {
            self.next += 1;
            lines.push((text(self.source.text, comment), self.source.blank_before(comment.start as usize)));
        }
        lines
    }

    fn ending(&self, comment: &Comment) -> Doc<'a> {
        let shown = text(self.source.text, comment);
        if comment.block {
            return cat(vec![Doc::Text(" "), shown]);
        }
        let line = &self.source.text[comment.start as usize..comment.end as usize];
        cat(vec![Doc::Suffix(Rc::from(line.trim_end())), Doc::Break])
    }
}

/// A comment as it is printed: the lines of a block that start with a star are aligned.
fn text<'a>(source: &'a str, comment: &Comment) -> Doc<'a> {
    let text = source[comment.start as usize..comment.end as usize].trim_end();
    if !text.contains('\n') {
        return Doc::Text(text);
    }
    if !text.lines().skip(1).all(|line| line.trim_start().starts_with('*')) {
        return Doc::Verbatim(text.into());
    }
    let mut parts = Vec::new();
    for line in text.lines() {
        if !parts.is_empty() {
            parts.extend([Doc::Hard, Doc::Text(" ")]);
        }
        parts.push(Doc::Text(line.trim_matches(is_space)));
    }
    cat(parts)
}
