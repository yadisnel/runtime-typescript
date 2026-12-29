//! The text of a paragraph, of a heading or of a cell as events.

use std::collections::HashMap;

use crate::brackets::Bracket;
use crate::characters::{address, is_unsafe, reference};
use crate::emphasis::{Run, join};
use crate::references::Definitions;
use crate::scan::{self, Stop};
use crate::tags::Missing;
use crate::{Event, Options, Tag, Tags, autolinks};

/// The most tildes of a strikethrough.
const MAX_TILDES: usize = 2;
/// The longest scheme of an address, and the shortest.
const MAX_SCHEME: usize = 32;
const MIN_SCHEME: usize = 2;
/// The longest part of the name of a machine.
const MAX_LABEL: usize = 63;

/// What the texts of a document share.
pub(crate) struct Context<'d> {
    pub definitions: &'d Definitions,
    /// Whether the document has a footnote with a label.
    pub has_note: &'d dyn Fn(&str) -> bool,
    pub options: Options,
}

/// A part of a text, whose runs of signs wait for the rest.
#[derive(Debug)]
pub(crate) enum Piece {
    Is(Event),
    Run(usize),
}

/// The reader of a text.
pub(crate) struct Inlines<'d, 't> {
    pub context: &'d Context<'d>,
    pub text: &'t str,
    pub at: usize,
    /// The line of the document where the text starts.
    line: usize,
    pub pieces: Vec<Piece>,
    pub runs: Vec<Run>,
    pub brackets: Vec<Bracket>,
    /// The brackets before this one are inside a link that is closed, and open no other one.
    pub closed: usize,
    /// Where the runs of accents of each length are.
    accents: HashMap<usize, Vec<usize>>,
    missing: Missing,
}

/// The event of the code that `text`, at a line, starts with, and its bytes.
pub(crate) fn code(text: &str, line: usize) -> (Event, usize) {
    match scan::piece(text) {
        Ok((piece, length)) => {
            let text = text[..length].to_owned();
            let event = match piece {
                scan::Piece::Expression => Event::Expression { text, line },
                scan::Piece::Tag(name, tag) => Event::Jsx { text, name, tag, line },
            };
            (event, length)
        }
        Err(Stop::Open(end)) => {
            (Event::Wrong { message: format!("the code that starts here ends without {end}"), line }, text.len())
        }
        Err(Stop::Wrong(message)) => (Event::Wrong { message, line }, text.len()),
    }
}

/// The events of `text`, which starts at a line of the document.
pub(crate) fn events(text: &str, line: usize, context: &Context<'_>) -> Vec<Event> {
    let mut reader = Inlines {
        context,
        text,
        at: 0,
        line,
        pieces: Vec::new(),
        runs: Vec::new(),
        brackets: Vec::new(),
        closed: 0,
        accents: accents(text),
        missing: Missing::default(),
    };
    while let Some(byte) = text.as_bytes().get(reader.at) {
        reader.read(*byte);
    }
    reader.join(0);
    let mut runs: Vec<Option<Run>> = reader.runs.into_iter().map(Some).collect();
    let mut events = Vec::with_capacity(reader.pieces.len());
    for piece in reader.pieces {
        match piece {
            Piece::Is(event) => events.push(event),
            Piece::Run(id) => events.extend(runs[id].take().into_iter().flat_map(Run::events)),
        }
    }
    let events = joined(events);
    if context.options.github { autolinks::linked(events) } else { events }
}

/// The places of the runs of accents, by their length.
fn accents(text: &str) -> HashMap<usize, Vec<usize>> {
    let mut found: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut at = 0;
    while let Some(next) = text[at..].find('`') {
        let start = at + next;
        let length = count(&text[start..], b'`');
        found.entry(length).or_default().push(start);
        at = start + length;
    }
    found
}

fn count(text: &str, sign: u8) -> usize {
    text.bytes().take_while(|byte| *byte == sign).count()
}

/// The events with the texts that go together in one.
fn joined(events: Vec<Event>) -> Vec<Event> {
    let mut out: Vec<Event> = Vec::with_capacity(events.len());
    for event in events {
        match (out.last_mut(), event) {
            (_, Event::Text(text)) if text.is_empty() => {}
            (Some(Event::Text(before)), Event::Text(text)) => before.push_str(&text),
            (_, event) => out.push(event),
        }
    }
    out
}

impl Inlines<'_, '_> {
    pub fn push(&mut self, event: Event) {
        self.pieces.push(Piece::Is(event));
    }

    pub fn say(&mut self, text: &str) {
        // The text of a bracket is alone, since a link takes its place.
        let is_after_bracket = self.brackets.last().is_some_and(|bracket| bracket.piece + 1 == self.pieces.len());
        if let (false, Some(Piece::Is(Event::Text(before)))) = (is_after_bracket, self.pieces.last_mut()) {
            before.push_str(text);
        } else {
            self.push(Event::Text(text.to_owned()));
        }
    }

    /// Says the next `length` bytes as they are.
    fn keep(&mut self, length: usize) {
        let text = self.text;
        self.say(&text[self.at..self.at + length]);
        self.at += length;
    }

    fn read(&mut self, byte: u8) {
        let github = self.context.options.github;
        match byte {
            b'\n' => self.end_line(),
            b'\\' => self.escape(),
            b'`' => self.code(),
            b'*' | b'_' => self.run(byte),
            b'~' if github => self.run(byte),
            b'[' => self.open_bracket(false),
            b'!' if self.text[self.at + 1..].starts_with('[') => self.open_bracket(true),
            b']' => self.close_bracket(),
            b'{' | b'<' if self.context.options.tags == Tags::Mdx => self.mdx(),
            b'<' => self.angle(),
            b'&' => self.character(),
            _ => {
                let rest = &self.text[self.at..];
                let first = rest.chars().next().map_or(1, char::len_utf8);
                let next = rest[first..].find(['\n', '\\', '`', '*', '_', '~', '[', '!', ']', '<', '{', '&']);
                self.keep(next.map_or(rest.len(), |next| first + next));
            }
        }
    }

    fn end_line(&mut self) {
        let mut spaces = 0;
        if let Some(Piece::Is(Event::Text(before))) = self.pieces.last_mut() {
            let kept = before.trim_end_matches(' ').len();
            spaces = before.len() - kept;
            before.truncate(kept);
        }
        self.push(if spaces >= 2 { Event::HardBreak } else { Event::SoftBreak });
        self.at += 1 + self.text[self.at + 1..].bytes().take_while(|byte| matches!(byte, b' ' | b'\t')).count();
    }

    fn escape(&mut self) {
        let next = self.text[self.at + 1..].chars().next();
        self.at += 1;
        match next {
            Some('\n') => {
                self.push(Event::HardBreak);
                self.at += 1 + self.text[self.at + 1..].bytes().take_while(|byte| matches!(byte, b' ' | b'\t')).count();
            }
            Some(sign) if sign.is_ascii_punctuation() => self.keep(1),
            _ => self.say("\\"),
        }
    }

    fn code(&mut self) {
        let length = count(&self.text[self.at..], b'`');
        let start = self.at + length;
        let places = self.accents.get(&length).map_or(&[][..], Vec::as_slice);
        let Some(end) = places.get(places.partition_point(|place| *place < start)).copied() else {
            self.keep(length);
            return;
        };
        let code = self.text[start..end].replace('\n', " ");
        let inside = code.strip_prefix(' ').and_then(|code| code.strip_suffix(' '));
        let inside = inside.filter(|_| code.contains(|c| c != ' ')).unwrap_or(&code).to_owned();
        self.push(Event::Code(inside));
        self.at = end + length;
    }

    fn run(&mut self, sign: u8) {
        let length = count(&self.text[self.at..], sign);
        if sign == b'~' && length > MAX_TILDES {
            self.keep(length);
            return;
        }
        let (before, after) = (&self.text[..self.at], &self.text[self.at + length..]);
        let run = Run::new(sign, length, before.chars().next_back(), after.chars().next());
        self.pieces.push(Piece::Run(self.runs.len()));
        self.runs.push(run);
        self.at += length;
    }

    /// Joins the runs from the one numbered `first`.
    pub fn join(&mut self, first: usize) {
        join(&mut self.runs[first..]);
    }

    fn character(&mut self) {
        match reference(&self.text[self.at + 1..]) {
            Some((character, length)) => {
                self.say(&character);
                self.at += 1 + length;
            }
            None => self.keep(1),
        }
    }

    fn mdx(&mut self) {
        let rest = &self.text[self.at..];
        if !scan::is_piece(rest) {
            self.keep(1);
            return;
        }
        let (event, length) = code(rest, self.line + self.text[..self.at].matches('\n').count());
        self.push(event);
        self.at += length;
    }

    fn angle(&mut self) {
        let rest = &self.text[self.at..];
        if let Some((prefix, link)) = between(rest) {
            let href = address(&format!("{prefix}{link}"));
            self.link(href, link);
            self.at += link.len() + 2;
        } else if let Some(length) = self.missing.tag(rest) {
            self.push(Event::Html(rest[..length].to_owned()));
            self.at += length;
        } else {
            self.keep(1);
        }
    }

    fn link(&mut self, href: String, text: &str) {
        let href = if self.context.options.tags != Tags::Html && is_unsafe(&href) { String::new() } else { href };
        let tag = Tag::Link { href, title: None };
        self.push(Event::Start(tag.clone()));
        self.push(Event::Text(text.to_owned()));
        self.push(Event::End(tag));
    }
}

/// The address or the mail between `<` and `>`, with what goes before it in the link.
fn between(text: &str) -> Option<(&'static str, &str)> {
    let (inside, _) = text.strip_prefix('<')?.split_once('>')?;
    if inside.contains(|c: char| c == '<' || c == ' ' || c.is_ascii_control()) {
        return None;
    }
    let is_scheme = |scheme: &str| {
        (MIN_SCHEME..=MAX_SCHEME).contains(&scheme.len())
            && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"+.-".contains(&byte))
    };
    if inside.split_once(':').is_some_and(|(scheme, _)| is_scheme(scheme)) {
        return Some(("", inside));
    }
    is_mail(inside).then_some(("mailto:", inside))
}

fn is_mail(text: &str) -> bool {
    let Some((name, machine)) = text.split_once('@') else { return false };
    let is_of_name = |byte: u8| byte.is_ascii_alphanumeric() || b".!#$%&'*+/=?^_`{|}~-".contains(&byte);
    let is_label = |label: &str| {
        (1..=MAX_LABEL).contains(&label.len())
            && label.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
            && !label.starts_with('-')
            && !label.ends_with('-')
    };
    !name.is_empty() && name.bytes().all(is_of_name) && machine.split('.').all(is_label)
}
