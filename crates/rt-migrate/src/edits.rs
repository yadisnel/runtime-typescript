//! The changes of a text, by the places of its syntax tree.

use std::ops::Range;

use rtc_diag::fix::apply;
use rtc_diag::{Edit, Span};
use rtc_swc::common::Spanned;

/// The position of the first byte of a file in the syntax tree.
const FIRST: u32 = 1;

/// The bytes of a node in its file.
pub fn range(node: &impl Spanned) -> Range<usize> {
    let span = node.span();
    let offset = |at: u32| usize::try_from(at.saturating_sub(FIRST)).unwrap_or(usize::MAX);
    offset(span.lo.0)..offset(span.hi.0)
}

/// The text of a node.
pub fn text_of<'t>(text: &'t str, node: &impl Spanned) -> &'t str {
    text.get(range(node)).unwrap_or_default()
}

/// Changes of one text that do not overlap.
#[derive(Debug, Default)]
pub struct Edits(Vec<Edit>);

impl Edits {
    /// Puts `text` in the place of `at`.
    pub fn replace(&mut self, at: Range<usize>, text: impl Into<String>) {
        let offset = |at: usize| u32::try_from(at).unwrap_or(u32::MAX);
        self.0.push(Edit { span: Span { file: 0, start: offset(at.start), end: offset(at.end) }, text: text.into() });
    }

    /// Adds the changes of another part of the same text.
    pub fn join(&mut self, other: Self) {
        self.0.extend(other.0);
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Takes out `at`, with its lines when nothing else is in them.
    pub fn remove(&mut self, whole: &str, at: Range<usize>) {
        let (before, rest) = (whole.get(..at.start).unwrap_or_default(), whole.get(at.end..).unwrap_or_default());
        let start = before.rfind('\n').map_or(0, |end| end + 1);
        let line = rest.find('\n').map_or(rest.len(), |end| end + 1);
        let is_alone = before[start..].trim().is_empty() && rest[..line].trim().is_empty();
        self.replace(if is_alone { start..at.end + line } else { at }, "");
    }

    /// The part `at` of `whole` with the changes in it made; nothing when two of them overlap.
    pub fn made(&self, whole: &str, at: Range<usize>) -> Option<String> {
        let offset = u32::try_from(at.start).ok()?;
        let part = whole.get(at)?;
        let edits = self.0.iter().map(|edit| {
            let Span { file, start, end } = edit.span;
            let span = Span { file, start: start.checked_sub(offset)?, end: end.checked_sub(offset)? };
            Some(Edit { span, text: edit.text.clone() })
        });
        apply(part, &edits.collect::<Option<Vec<_>>>()?).map(|rewritten| rewritten.text)
    }
}
