//! What is printed, before its line breaks are chosen: Wadler's documents, with groups that break as a whole.

use std::rc::Rc;

/// A piece of the output. Copies are cheap: the parts are shared.
#[derive(Clone, Debug)]
pub enum Doc<'a> {
    /// Nothing.
    Nil,
    /// Text of the source, or of the printer, without line breaks.
    Text(&'a str),
    /// Text made by the printer, without line breaks.
    Owned(Rc<str>),
    /// The start of a template, whose text no line break before it makes shorter.
    Template,
    /// Text whose line breaks are part of the program: nothing is indented after them.
    Verbatim(Rc<str>),
    /// A space, or a line break when its group breaks.
    Line,
    /// Nothing, or a line break when its group breaks.
    Soft,
    /// A line break.
    Hard,
    /// A line break and an empty line.
    Blank,
    /// A comment that waits for the end of the line.
    Suffix(Rc<str>),
    /// The first text when the group breaks, and the second when it does not.
    Either(&'static str, &'static str),
    /// Its group breaks.
    Break,
    /// One after another, and whether a group around them breaks.
    Cat(Rc<[Self]>, bool),
    /// On one line when it fits, and whether it breaks in any case.
    Group(Rc<Self>, bool),
    /// Two columns to the right after each line break. In a group on one line it does so only when it starts with a line
    /// break: a function that takes several lines at the end of that line is as deep as the line.
    Indent(Rc<Self>),
    /// A list whose last item may stay open on the line where the list starts.
    Hug(Rc<Hug<'a>>),
}

/// The ways of printing a list whose last item is a function, an object or an array.
#[derive(Debug)]
pub struct Hug<'a> {
    /// The other items on one line and the last one open.
    pub open: Doc<'a>,
    /// One line for each item, or one for all when it fits.
    pub apart: Doc<'a>,
}

impl Doc<'_> {
    /// Whether a group around it breaks.
    #[must_use]
    pub fn breaks(&self) -> bool {
        match self {
            Self::Hard | Self::Blank | Self::Break => true,
            Self::Cat(_, breaks) | Self::Group(_, breaks) => *breaks,
            Self::Indent(inner) => inner.breaks(),
            _ => false,
        }
    }

    /// Whether it prints nothing.
    #[must_use]
    pub const fn is_nil(&self) -> bool {
        matches!(self, Self::Nil)
    }

    /// Whether it starts with a line break that no group chooses.
    #[must_use]
    pub fn starts_line(&self) -> bool {
        match self {
            Self::Hard | Self::Blank => true,
            Self::Cat(parts, _) => parts.first().is_some_and(Self::starts_line),
            _ => false,
        }
    }

    /// The same, open: it breaks as if it did not fit.
    #[must_use]
    pub fn opened(&self) -> Self {
        match self {
            Self::Group(inner, _) => Self::Group(Rc::clone(inner), true),
            Self::Cat(parts, breaks) => {
                let Some(at) = parts.iter().rposition(|part| !matches!(part, Self::Text(_))) else {
                    return self.clone();
                };
                let mut parts = parts.to_vec();
                parts[at] = parts[at].opened();
                Self::Cat(parts.into(), *breaks)
            }
            other => other.clone(),
        }
    }
}

/// The documents one after another.
#[must_use]
pub fn cat(parts: Vec<Doc<'_>>) -> Doc<'_> {
    let mut parts: Vec<Doc<'_>> = parts.into_iter().filter(|p| !p.is_nil()).collect();
    match parts.len() {
        0 => Doc::Nil,
        1 => parts.remove(0),
        _ => {
            let breaks = parts.iter().any(Doc::breaks);
            Doc::Cat(parts.into(), breaks)
        }
    }
}

/// The document on one line when it fits.
#[must_use]
pub fn group(doc: Doc<'_>) -> Doc<'_> {
    let breaks = doc.breaks();
    Doc::Group(Rc::new(doc), breaks)
}

/// The document two columns to the right.
#[must_use]
pub fn indent(doc: Doc<'_>) -> Doc<'_> {
    if doc.is_nil() { doc } else { Doc::Indent(Rc::new(doc)) }
}

/// The documents with a separator between them.
#[must_use]
pub fn join<'a>(docs: Vec<Doc<'a>>, separator: &Doc<'a>) -> Doc<'a> {
    let mut parts = Vec::with_capacity(docs.len() * 2);
    for doc in docs {
        if !parts.is_empty() {
            parts.push(separator.clone());
        }
        parts.push(doc);
    }
    cat(parts)
}
