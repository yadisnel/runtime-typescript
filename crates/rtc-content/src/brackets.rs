//! The links, the images and the references to footnotes, whose brackets close what is before.

use crate::characters::is_unsafe;
use crate::inlines::{Inlines, Piece};
use crate::references::{Target, destination, label_length, spaces, title};
use crate::{Event, Tag, Tags};

/// A bracket that may open a link.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bracket {
    /// Its place among the pieces.
    pub piece: usize,
    /// The byte after it.
    start: usize,
    /// The runs of signs before it.
    runs: usize,
    is_image: bool,
    /// Another one is after it.
    has_other: bool,
}

impl Inlines<'_, '_> {
    pub(crate) fn open_bracket(&mut self, is_image: bool) {
        let sign = if is_image { "![" } else { "[" };
        // A note has no image: the `!` before it is text.
        if self.note(&sign[..sign.len() - 1]) {
            return;
        }
        if let Some(last) = self.brackets.last_mut() {
            last.has_other = true;
        }
        self.at += sign.len();
        let (piece, runs) = (self.pieces.len(), self.runs.len());
        self.brackets.push(Bracket { piece, start: self.at, runs, is_image, has_other: false });
        self.push(Event::Text(sign.to_owned()));
    }

    /// Reads a reference to a footnote that the document has, after the text `before`.
    fn note(&mut self, before: &str) -> bool {
        let rest = &self.text[self.at + before.len()..];
        let Some(length) = label_length(rest).filter(|_| self.context.options.github) else { return false };
        let Some(label) = rest[..length].strip_prefix("[^").and_then(|label| label.strip_suffix(']')) else {
            return false;
        };
        if rest[length..].starts_with('(') || !(self.context.has_note)(label) {
            return false;
        }
        if !before.is_empty() {
            self.say(before);
        }
        self.push(Event::Reference { number: 0, label: label.to_owned(), nth: 0 });
        self.at += before.len() + length;
        true
    }

    pub(crate) fn close_bracket(&mut self) {
        let place = self.at;
        self.at += 1;
        let Some(bracket) = self.brackets.pop() else {
            self.say("]");
            return;
        };
        let is_closed = self.brackets.len() < self.closed && !bracket.is_image;
        let target = if is_closed { None } else { self.target(&bracket, place) };
        self.closed = self.closed.min(self.brackets.len());
        let Some((target, end)) = target else {
            self.say("]");
            return;
        };
        self.at = end;
        self.join(bracket.runs);
        for run in &mut self.runs[bracket.runs..] {
            run.finish();
        }
        let tag = self.tag(target, bracket.is_image);
        self.pieces[bracket.piece] = Piece::Is(Event::Start(tag.clone()));
        self.push(Event::End(tag));
        if !bracket.is_image {
            self.closed = self.brackets.len();
        }
    }

    fn tag(&self, target: Target, is_image: bool) -> Tag {
        let Target { href, title } = target;
        let href = if self.context.options.tags != Tags::Html && is_unsafe(&href) { String::new() } else { href };
        if is_image { Tag::Image { src: href, title } } else { Tag::Link { href, title } }
    }

    /// What the link whose text ends at `place` goes to, and the byte after all of it.
    fn target(&self, bracket: &Bracket, place: usize) -> Option<(Target, usize)> {
        let after = place + 1;
        if let Some((target, length)) = inline(&self.text[after..]) {
            return Some((target, after + length));
        }
        let length = label_length(&self.text[after..]).unwrap_or(0);
        let label = if length > "[]".len() {
            &self.text[after..after + length]
        } else if bracket.has_other {
            return None;
        } else {
            &self.text[bracket.start..place]
        };
        Some((self.context.definitions.get(label)?.clone(), after + length))
    }
}

/// The target between parentheses that `text` starts with, and its bytes.
fn inline(text: &str) -> Option<(Target, usize)> {
    let inside = text.strip_prefix('(')?;
    let start = spaces(inside);
    let (href, length) = destination(&inside[start..])?;
    let end = start + length;
    let gap = spaces(&inside[end..]);
    let titled = if gap > 0 { title(&inside[end + gap..]) } else { None };
    let (title, end) = titled.map_or((None, end + gap), |(title, length)| (Some(title), end + gap + length));
    let end = end + spaces(&inside[end..]);
    inside[end..].starts_with(')').then_some((Target { href, title }, end + 2))
}
