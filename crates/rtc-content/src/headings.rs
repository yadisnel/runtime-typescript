//! What a text says of itself without its HTML: its headings, and how many words it has.

use std::collections::HashMap;

use crate::{Event, Tag, slug};

/// The scripts that write no space between two words, by the first and the last character of each block.
const WITHOUT_SPACES: [(char, char); 8] = [
    ('\u{0E00}', '\u{0EFF}'),
    ('\u{1000}', '\u{109F}'),
    ('\u{1780}', '\u{17FF}'),
    ('\u{3040}', '\u{30FF}'),
    ('\u{3400}', '\u{4DBF}'),
    ('\u{4E00}', '\u{9FFF}'),
    ('\u{F900}', '\u{FAFF}'),
    ('\u{20000}', '\u{3FFFF}'),
];

/// A heading of a text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heading {
    /// From 1 to 6.
    pub depth: u8,
    /// Its text, without tags.
    pub text: String,
    /// Its `id` in the page.
    pub id: String,
}

/// How many numbers the `id` of each heading of a text has been given with, so that no two have the same one.
#[derive(Clone, Debug, Default)]
pub(crate) struct Ids(HashMap<String, usize>);

impl Ids {
    /// The `id` of the next heading, whose text is `text`.
    pub(crate) fn next(&mut self, text: &str) -> String {
        let slug = slug(text);
        let mut id = slug.clone();
        let mut times = self.0.get(&slug).copied().unwrap_or(0);
        while self.0.contains_key(&id) {
            times += 1;
            id = format!("{slug}-{times}");
        }
        self.0.insert(slug, times);
        self.0.entry(id.clone()).or_default();
        id
    }
}

/// The text of some events, without their tags.
pub(crate) fn plain(events: &[Event]) -> String {
    let text = events.iter().map(|event| match event {
        Event::Text(text) | Event::Code(text) => text.as_str(),
        Event::SoftBreak | Event::HardBreak => " ",
        _ => "",
    });
    text.collect()
}

/// The events of the heading that starts at `at`.
pub(crate) fn heading_at(events: &[Event], at: usize) -> &[Event] {
    let rest = &events[at..];
    let end = rest.iter().position(|event| matches!(event, Event::End(Tag::Heading(_)))).unwrap_or(rest.len());
    &rest[..end]
}

/// The headings of a text, in its order, with the `id` that its HTML gives them.
///
/// ```
/// use rtc_content::{Options, headings, parse};
///
/// let found = headings(&parse("# One\n## One *more*\n# One\n", Options::default()));
/// let ids: Vec<&str> = found.iter().map(|heading| heading.id.as_str()).collect();
/// assert_eq!(ids, ["one", "one-more", "one-1"]);
/// assert_eq!((found[1].depth, found[1].text.as_str()), (2, "One more"));
/// ```
#[must_use]
pub fn headings(events: &[Event]) -> Vec<Heading> {
    let mut ids = Ids::default();
    let starts = events.iter().enumerate();
    let found = starts.filter_map(|(at, event)| {
        let Event::Start(Tag::Heading(depth)) = event else { return None };
        let text = plain(heading_at(events, at));
        Some(Heading { depth: *depth, id: ids.next(&text), text: text.trim().to_owned() })
    });
    found.collect()
}

/// How many words a text has. In the scripts without spaces between words, each character counts as one.
///
/// ```
/// use rtc_content::{Options, parse, words};
///
/// assert_eq!(words(&parse("# Two words\n\nand **th**ree more.\n", Options::default())), 5);
/// assert_eq!(words(&parse("你好 rt", Options::default())), 3);
/// ```
#[must_use]
pub fn words(events: &[Event]) -> usize {
    let is_whole = |c: char| WITHOUT_SPACES.iter().any(|(first, last)| (*first..=*last).contains(&c));
    let mut text = String::new();
    for event in events {
        match event {
            Event::Text(part) | Event::Code(part) => text.push_str(part),
            Event::Start(tag) | Event::End(tag) if is_inline(tag) => {}
            _ => text.push(' '),
        }
    }
    let count = |word: &str| word.chars().filter(|c| is_whole(*c)).count() + usize::from(!word.chars().all(is_whole));
    text.split_whitespace().map(count).sum()
}

/// Whether a tag may be inside a word.
fn is_inline(tag: &Tag) -> bool {
    matches!(tag, Tag::Emphasis | Tag::Strong | Tag::Strikethrough | Tag::Link { .. })
}
