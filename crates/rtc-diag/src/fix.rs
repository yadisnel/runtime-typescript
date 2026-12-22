//! Applying the changes of a rewrite to a text (016 FR-009).

use std::ops::Range;

use crate::diagnostic::Edit;

/// A text with its changes made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rewritten {
    /// The new text.
    pub text: String,
    /// Where each change is in the new text, in order.
    pub changed: Vec<Range<usize>>,
}

/// `text` with `edits`, which are of one file, made. `None` when one falls outside the text or inside a character, or
/// when two overlap: their order would decide the result.
#[must_use]
pub fn apply(text: &str, edits: &[Edit]) -> Option<Rewritten> {
    let mut edits: Vec<&Edit> = edits.iter().collect();
    edits.sort_by_key(|e| (e.span.start, e.span.end));
    let mut out = String::with_capacity(text.len());
    let mut changed = Vec::with_capacity(edits.len());
    let mut done = 0;
    for edit in edits {
        let (start, end) = (usize::try_from(edit.span.start).ok()?, usize::try_from(edit.span.end).ok()?);
        if start < done || end < start {
            return None;
        }
        out.push_str(text.get(done..start)?);
        text.get(start..end)?;
        let from = out.len();
        out.push_str(&edit.text);
        changed.push(from..out.len());
        done = end;
    }
    out.push_str(text.get(done..)?);
    Some(Rewritten { text: out, changed })
}

impl Rewritten {
    /// The lines the changes touch, in the new text, once each, to show the rewrite as code.
    #[must_use]
    pub fn lines(&self) -> Vec<&str> {
        let mut out = Vec::new();
        let mut shown = 0;
        for change in &self.changed {
            let from = self.text[..change.start].rfind('\n').map_or(0, |i| i + 1).max(shown);
            // A change that ends with a line break touches no more than its own lines.
            let last = if self.text[..change.end].ends_with('\n') { change.end - 1 } else { change.end };
            let to = self.text[last..].find('\n').map_or(self.text.len(), |i| last + i);
            if from <= to {
                out.extend(self.text[from..to].lines());
            }
            shown = shown.max(to + 1);
        }
        out
    }
}
