//! Choosing the line breaks of a document.

use std::rc::Rc;

use crate::doc::Doc;

/// The columns of a level of indentation.
const STEP: usize = 2;

/// What a template starts with.
const TICK: &str = "`";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Flat,
    Broken,
}

/// A document to print, with the indentation and the mode of the group around it.
#[derive(Clone)]
struct Pending<'a> {
    indent: usize,
    mode: Mode,
    doc: Doc<'a>,
}

/// The text of a document in lines of at most `width` columns where it can be broken.
#[must_use]
pub fn render(doc: &Doc<'_>, width: usize) -> String {
    let mut out = Renderer { width, ..Renderer::default() };
    out.stack.push(Pending { indent: 0, mode: Mode::Broken, doc: doc.clone() });
    while let Some(next) = out.stack.pop() {
        out.print(next);
    }
    out.comments(0);
    out.text
}

#[derive(Default)]
struct Renderer<'a> {
    text: String,
    column: usize,
    width: usize,
    stack: Vec<Pending<'a>>,
    /// The comments that wait for the end of the line.
    suffixes: Vec<Rc<str>>,
    /// A line break came inside a group on one line: the groups after it are measured again.
    measure: bool,
}

impl<'a> Renderer<'a> {
    fn print(&mut self, Pending { indent, mode, doc }: Pending<'a>) {
        match doc {
            Doc::Nil | Doc::Break => {}
            Doc::Text(text) => self.write(text),
            Doc::Owned(text) => self.write(&text),
            Doc::Template => self.write(TICK),
            Doc::Verbatim(text) => self.verbatim(&text),
            Doc::Line if mode == Mode::Flat => self.write(" "),
            Doc::Soft if mode == Mode::Flat => {}
            Doc::Line | Doc::Soft => self.newline(indent, false),
            Doc::Hard | Doc::Blank => {
                self.measure |= mode == Mode::Flat;
                self.newline(indent, matches!(doc, Doc::Blank));
            }
            Doc::Suffix(text) => self.suffixes.push(text),
            Doc::Either(broken, flat) => self.write(if mode == Mode::Broken { broken } else { flat }),
            Doc::Cat(parts, _) => {
                self.stack.extend(parts.iter().rev().map(|doc| Pending { indent, mode, doc: doc.clone() }));
            }
            Doc::Indent(inner) => {
                let step = if mode == Mode::Broken || inner.starts_line() { STEP } else { 0 };
                self.stack.push(Pending { indent: indent + step, mode, doc: inner.as_ref().clone() });
            }
            Doc::Group(inner, breaks) => {
                let flat = Pending { indent, mode: Mode::Flat, doc: inner.as_ref().clone() };
                let fits = !breaks && ((mode == Mode::Flat && !self.measure) || self.fits(&flat));
                self.stack.push(if fits { flat } else { Pending { mode: Mode::Broken, ..flat } });
            }
            Doc::Hug(hug) => {
                let apart = Pending { indent, mode: Mode::Flat, doc: hug.apart.clone() };
                if !hug.apart.breaks() && self.fits(&apart) {
                    self.stack.push(apart);
                    return;
                }
                let open = Pending { indent, mode: Mode::Broken, doc: hug.open.clone() };
                let fits = self.fits(&open);
                self.stack.push(if fits { open } else { Pending { mode: Mode::Broken, ..apart } });
            }
        }
    }

    fn write(&mut self, text: &str) {
        self.text.push_str(text);
        self.column += columns(text);
    }

    fn verbatim(&mut self, text: &str) {
        self.text.push_str(text);
        match text.rfind('\n') {
            Some(at) => self.column = columns(&text[at + 1..]),
            None => self.column += columns(text),
        }
    }

    fn newline(&mut self, indent: usize, blank: bool) {
        self.comments(indent);
        self.end_line();
        if blank {
            self.text.push('\n');
        }
        self.text.extend(std::iter::repeat_n(' ', indent));
        self.column = indent;
    }

    fn end_line(&mut self) {
        while self.text.ends_with(' ') {
            self.text.pop();
        }
        self.text.push('\n');
    }

    /// Writes the comments that waited, each after the first on a line of its own.
    fn comments(&mut self, indent: usize) {
        for (at, comment) in std::mem::take(&mut self.suffixes).into_iter().enumerate() {
            if at > 0 {
                self.end_line();
                self.text.extend(std::iter::repeat_n(' ', indent));
            } else if !self.text.ends_with([' ', '\n']) && !self.text.is_empty() {
                self.text.push(' ');
            }
            self.text.push_str(&comment);
        }
    }

    /// Whether a document, with what follows it, reaches the next line break inside the width.
    fn fits(&mut self, doc: &Pending<'a>) -> bool {
        self.measure = false;
        let Some(mut left) = self.width.checked_sub(self.column) else { return false };
        let mut rest = self.stack.len();
        let mut stack = vec![(doc.mode, doc.doc.clone())];
        loop {
            let Some((mode, doc)) = stack.pop() else {
                if rest == 0 {
                    return true;
                }
                rest -= 1;
                stack.push((self.stack[rest].mode, self.stack[rest].doc.clone()));
                continue;
            };
            let text = match &doc {
                Doc::Text(text) => text,
                Doc::Owned(text) => text.as_ref(),
                Doc::Verbatim(text) => match text.find('\n') {
                    Some(at) => return columns(&text[..at]) <= left,
                    None => text.as_ref(),
                },
                // What comes before a template is measured without it.
                Doc::Template if rest < self.stack.len() => return true,
                Doc::Template => TICK,
                Doc::Line | Doc::Soft if mode == Mode::Broken => return true,
                Doc::Hard | Doc::Blank => return true,
                Doc::Line => " ",
                Doc::Either(broken, _) if mode == Mode::Broken => broken,
                Doc::Either(_, flat) => flat,
                nested => {
                    // A group after the document may break; one inside it is on the line, unless it breaks anyway.
                    let inner = if rest == self.stack.len() { Mode::Flat } else { mode };
                    unfold(nested, mode, inner, &mut stack);
                    ""
                }
            };
            match left.checked_sub(columns(text)) {
                Some(after) => left = after,
                None => return false,
            }
        }
    }
}

/// Puts the parts of a document on the stack of a measure.
fn unfold<'a>(doc: &Doc<'a>, mode: Mode, group: Mode, stack: &mut Vec<(Mode, Doc<'a>)>) {
    match doc {
        Doc::Cat(parts, _) => stack.extend(parts.iter().rev().map(|part| (mode, part.clone()))),
        Doc::Indent(inner) => stack.push((mode, inner.as_ref().clone())),
        Doc::Group(inner, breaks) => stack.push((if *breaks { Mode::Broken } else { group }, inner.as_ref().clone())),
        Doc::Hug(hug) if hug.apart.breaks() => stack.push((Mode::Broken, hug.open.clone())),
        Doc::Hug(hug) => stack.push((group, hug.apart.clone())),
        _ => {}
    }
}

/// The columns of a text: one for each character.
fn columns(text: &str) -> usize {
    if text.is_ascii() { text.len() } else { text.chars().count() }
}

#[cfg(test)]
mod tests {
    use super::render;
    use crate::doc::{Doc, cat, group, indent, join};

    fn list(items: &[&'static str]) -> Doc<'static> {
        let items = items.iter().map(|i| Doc::Text(i)).collect();
        let inner = cat(vec![Doc::Soft, join(items, &cat(vec![Doc::Text(","), Doc::Line])), Doc::Either(",", "")]);
        group(cat(vec![Doc::Text("["), indent(inner), Doc::Soft, Doc::Text("]")]))
    }

    #[test]
    fn a_group_breaks_as_a_whole_when_it_does_not_fit() {
        assert_eq!(render(&list(&["one", "two"]), 10), "[one, two]");
        assert_eq!(render(&list(&["one", "two"]), 9), "[\n  one,\n  two,\n]");
    }

    #[test]
    fn what_follows_a_group_counts_up_to_the_next_line_break() {
        let doc = cat(vec![list(&["one", "two"]), Doc::Text(";"), Doc::Hard, Doc::Text("longer than that")]);
        assert_eq!(render(&doc, 11), "[one, two];\nlonger than that");
        assert_eq!(render(&doc, 10), "[\n  one,\n  two,\n];\nlonger than that");
    }

    #[test]
    fn comments_wait_for_the_end_of_the_line() {
        let doc = cat(vec![Doc::Text("a"), Doc::Suffix("// b".into()), Doc::Suffix("// c".into()), Doc::Text(";")]);
        assert_eq!(render(&doc, 80), "a; // b\n// c");
    }

    #[test]
    fn the_width_counts_characters() {
        assert_eq!(render(&list(&["áéí", "ñññ"]), 10), "[áéí, ñññ]");
    }
}
