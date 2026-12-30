//! A text with parts of it changed, that knows where each byte was.

use std::collections::BTreeMap;

/// The text of a module after a rewrite.
#[derive(Clone, Debug, Default)]
pub struct Rewritten {
    /// The new text.
    pub text: String,
    /// Where each part of it starts, where that was in the text that was written, and whether it is the same text.
    parts: Vec<Part>,
    /// The members that have the code of others, with the names that those have in the text that was written.
    names: BTreeMap<String, String>,
}

#[derive(Clone, Copy, Debug)]
struct Part {
    start: u32,
    before: u32,
    is_kept: bool,
}

impl Rewritten {
    /// The offset in the text that was written of the byte at `offset` of the new one. Text that nobody wrote is where
    /// the code that asked for it is.
    #[must_use]
    pub fn before(&self, offset: u32) -> u32 {
        let next = self.parts.partition_point(|part| part.start <= offset);
        let Some(part) = next.checked_sub(1).map(|index| self.parts[index]) else { return offset };
        if part.is_kept { part.before + (offset - part.start) } else { part.before }
    }

    /// Whether somebody wrote the byte at `offset` of the new text.
    #[must_use]
    pub fn is_written(&self, offset: u32) -> bool {
        let next = self.parts.partition_point(|part| part.start <= offset);
        next.checked_sub(1).is_none_or(|index| self.parts[index].is_kept)
    }

    /// The name that the member `name` has in the text that was written.
    #[must_use]
    pub fn written_name<'n>(&'n self, name: &'n str) -> &'n str {
        self.names.get(name).map_or(name, String::as_str)
    }

    /// The offset in the new text of the byte that was at `offset`, if it is still there.
    #[must_use]
    pub fn after(&self, offset: u32) -> Option<u32> {
        let ends = self.parts.iter().skip(1).map(|part| part.start).chain([u32::try_from(self.text.len()).ok()?]);
        let mut kept = self.parts.iter().zip(ends).filter(|(part, _)| part.is_kept);
        let (part, _) = kept.find(|(part, end)| (part.before..part.before + (end - part.start)).contains(&offset))?;
        Some(part.start + (offset - part.before))
    }
}

/// A change: the bytes from `start` to `end` become `text`, which stands for what is at `of`.
struct Edit {
    start: u32,
    end: u32,
    of: u32,
    text: String,
}

/// The changes of a text.
pub(super) struct Edits<'a> {
    text: &'a str,
    changes: Vec<Edit>,
    names: BTreeMap<String, String>,
}

impl<'a> Edits<'a> {
    pub fn new(text: &'a str) -> Self {
        Self { text, changes: Vec::new(), names: BTreeMap::new() }
    }

    /// Writes `text` at `at`, after what other calls have written there, for the code at `of`.
    pub fn insert(&mut self, at: u32, text: &str, of: u32) {
        self.replace((at, at), text, of);
    }

    /// Writes `text` at `at`, before what any other call writes there.
    pub fn insert_first(&mut self, at: u32, text: &str, of: u32) {
        self.changes.insert(0, Edit { start: at, end: at, of, text: text.to_owned() });
    }

    /// Takes away the bytes from `start` to `end`.
    pub fn remove(&mut self, (start, end): (u32, u32)) {
        self.replace((start, end), "", start);
    }

    pub fn replace(&mut self, (start, end): (u32, u32), text: &str, of: u32) {
        self.changes.push(Edit { start, end, of, text: text.to_owned() });
    }

    /// The member `name` has the code of the one that was written as `written`.
    pub fn named(&mut self, name: String, written: String) {
        self.names.insert(name, written);
    }

    /// Writes `text` after everything else.
    pub fn append(&mut self, text: &str) {
        let end = u32::try_from(self.text.len()).unwrap_or(u32::MAX);
        self.insert(end, &format!("\n{text}"), end);
    }

    /// The text with the changes, which do not overlap.
    pub fn finish(mut self) -> Rewritten {
        self.changes.sort_by_key(|edit| (edit.start, edit.end));
        let mut out = Rewritten { names: self.names, ..Rewritten::default() };
        let mut at = 0;
        for edit in &self.changes {
            out.push(&self.text[at as usize..edit.start as usize], at, true);
            out.push(&edit.text, edit.of, false);
            at = edit.end;
        }
        out.push(&self.text[at as usize..], at, true);
        out
    }
}

impl Rewritten {
    fn push(&mut self, text: &str, before: u32, is_kept: bool) {
        if text.is_empty() {
            return;
        }
        let start = u32::try_from(self.text.len()).unwrap_or(u32::MAX);
        self.parts.push(Part { start, before, is_kept });
        self.text.push_str(text);
    }
}

#[cfg(test)]
mod tests {
    use super::Edits;

    #[test]
    fn each_byte_knows_where_it_was() {
        let mut edits = Edits::new("abcdef");
        edits.replace((2, 3), "XYZ", 1);
        edits.insert(4, "-", 0);
        edits.insert(4, "+", 5);
        edits.remove((5, 6));
        edits.named("#$o1".to_owned(), "sell".to_owned());
        let out = edits.finish();
        assert_eq!(out.text, "abXYZd-+e");
        let before: Vec<u32> = (0..9).map(|at| out.before(at)).collect();
        assert_eq!(before, [0, 1, 1, 1, 1, 3, 0, 5, 4]);
        let after: Vec<Option<u32>> = (0..6).map(|at| out.after(at)).collect();
        assert_eq!(after, [Some(0), Some(1), None, Some(5), Some(8), None]);
        let written: Vec<u32> = (0..9).filter(|at| out.is_written(*at)).collect();
        assert_eq!(written, [0, 1, 5, 8]);
        assert_eq!((out.written_name("#$o1"), out.written_name("buy")), ("sell", "buy"));
    }
}
