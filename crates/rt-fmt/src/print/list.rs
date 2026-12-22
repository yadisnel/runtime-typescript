//! Lists between brackets.

use std::rc::Rc;

use crate::doc::{Doc, Hug, cat, group, indent};
use crate::print::Printer;

/// How a list is printed.
#[derive(Clone, Copy)]
pub struct Brackets {
    open: &'static str,
    close: &'static str,
    /// A space inside the brackets of a list on one line.
    padded: bool,
    separator: &'static str,
    /// The separator after the last item of a list with a line for each.
    last: &'static str,
    /// As many items on each line as fit.
    filled: bool,
}

pub const PARENS: Brackets =
    Brackets { open: "(", close: ")", padded: false, separator: ",", last: ",", filled: false };
pub const SQUARE: Brackets = Brackets { open: "[", close: "]", ..PARENS };
pub const ANGLE: Brackets = Brackets { open: "<", close: ">", ..PARENS };
pub const BRACES: Brackets = Brackets { open: "{", close: "}", padded: true, ..PARENS };
pub const MEMBERS: Brackets = Brackets { separator: ";", last: ";", ..BRACES };

impl Brackets {
    /// The same without a separator after the last item, where the grammar has none.
    pub const fn unended(self) -> Self {
        Self { last: "", ..self }
    }

    /// The same with as many items on each line as fit.
    pub const fn filled(self) -> Self {
        Self { filled: true, ..self }
    }
}

/// An item of a list with its comments.
pub struct Item<'a> {
    pub doc: Doc<'a>,
    /// The comments that end its line.
    pub trail: Doc<'a>,
    /// An empty line comes before it.
    pub blank: bool,
}

/// The items of a list and the comments after them.
pub struct Items<'a> {
    pub items: Vec<Item<'a>>,
    pub dangling: Vec<(Doc<'a>, bool)>,
}

impl<'a> Printer<'a> {
    /// The items of a list that closes at `close`.
    pub fn items<T: Copy>(
        &mut self,
        items: impl IntoIterator<Item = T>,
        close: usize,
        place: impl Fn(T) -> (usize, usize),
        print: impl Fn(&mut Self, T) -> Doc<'a>,
    ) -> Items<'a> {
        let items: Vec<T> = items.into_iter().collect();
        let mut printed = Vec::with_capacity(items.len());
        for (at, &item) in items.iter().enumerate() {
            let (start, end) = place(item);
            let first = self.pending(start).map_or(start, |c| c.start as usize);
            let blank = at > 0 && self.source.blank_before(first);
            let lead = self.lead(start);
            let doc = cat(vec![lead, print(self, item)]);
            let next = items.get(at + 1).map(|&next| place(next).0);
            let trail = self.trail(end, next.unwrap_or(close), next.is_none());
            printed.push(Item { doc, trail, blank });
        }
        Items { items: printed, dangling: self.dangling(close) }
    }

    /// A list on one line, or with a line for each item.
    pub fn list<T: Copy>(
        &mut self,
        brackets: Brackets,
        items: impl IntoIterator<Item = T>,
        close: usize,
        place: impl Fn(T) -> (usize, usize),
        print: impl Fn(&mut Self, T) -> Doc<'a>,
    ) -> Doc<'a> {
        let items = self.items(items, close, place, print);
        listed(brackets, items)
    }
}

/// The document of a list.
pub fn listed(brackets: Brackets, list: Items<'_>) -> Doc<'_> {
    let Brackets { open: before, close, padded, separator, last, filled } = brackets;
    let Items { items, dangling } = list;
    if items.is_empty() {
        return empty(brackets, dangling);
    }
    let gap = if padded { Doc::Line } else { Doc::Soft };
    let mut parts = vec![gap.clone()];
    let count = items.len();
    for (at, item) in items.into_iter().enumerate() {
        if at > 0 {
            parts.push(if filled { group(Doc::Line) } else { Doc::Line });
        }
        let ending = if at + 1 < count { Doc::Text(separator) } else { Doc::Either(last, "") };
        parts.extend([item.doc, ending, item.trail]);
    }
    for (comment, blank) in dangling {
        parts.extend([if blank { Doc::Blank } else { Doc::Hard }, comment]);
    }
    group(cat(vec![Doc::Text(before), indent(cat(parts)), gap, Doc::Text(close)]))
}

/// Brackets with nothing but comments.
fn empty(brackets: Brackets, dangling: Vec<(Doc<'_>, bool)>) -> Doc<'_> {
    if dangling.is_empty() {
        return cat(vec![Doc::Text(brackets.open), Doc::Text(brackets.close)]);
    }
    let mut parts = Vec::new();
    for (comment, _) in dangling {
        parts.extend([Doc::Hard, comment]);
    }
    cat(vec![Doc::Text(brackets.open), indent(cat(parts)), Doc::Hard, Doc::Text(brackets.close)])
}

/// The arguments of a call whose last one stays open on the line of the call when the others fit there.
pub fn hugged(args: Items<'_>) -> Doc<'_> {
    let quiet = args.dangling.is_empty() && args.items.iter().all(|item| item.trail.is_nil());
    let Some((last, before)) = args.items.split_last() else { return listed(PARENS, args) };
    if !quiet
        || before.iter().any(|item| item.doc.breaks())
        || matches!(last.doc, Doc::Cat(..)) && lead_breaks(&last.doc)
    {
        return listed(PARENS, args);
    }
    let mut open = vec![Doc::Text("(")];
    for item in before {
        open.extend([item.doc.clone(), Doc::Text(", ")]);
    }
    open.extend([last.doc.opened(), Doc::Text(")")]);
    let open = cat(open);
    let apart = listed(PARENS, args);
    Doc::Hug(Rc::new(Hug { open, apart }))
}

/// Whether a document starts with a comment that ends its line.
fn lead_breaks(doc: &Doc<'_>) -> bool {
    match doc {
        Doc::Cat(parts, _) => match parts.first() {
            Some(first @ Doc::Cat(..)) => lead_breaks(first),
            Some(Doc::Text(text)) => text.starts_with("//") || text.starts_with("/*"),
            _ => false,
        },
        _ => false,
    }
}
