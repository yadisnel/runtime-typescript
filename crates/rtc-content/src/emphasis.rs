//! The runs of `*`, `_` and `~`: which of them open and close what.

use crate::characters::{is_punctuation, is_space};
use crate::{Event, Tag};

/// A run of signs, with what each of them turned out to be.
#[derive(Debug)]
pub(crate) struct Run {
    sign: u8,
    /// The signs that are still text.
    left: usize,
    /// How many it had.
    length: usize,
    can_open: bool,
    can_close: bool,
    /// What it closes, from the inside to the outside.
    closes: Vec<Tag>,
    /// What it opens, from the inside to the outside.
    opens: Vec<Tag>,
}

impl Run {
    /// The run of `length` signs between two characters; none is the end of the text.
    pub fn new(sign: u8, length: usize, before: Option<char>, after: Option<char>) -> Self {
        let is_blank = |c: Option<char>| c.is_none_or(is_space);
        let is_sign = |c: Option<char>| c.is_some_and(is_punctuation);
        let is_left = !is_blank(after) && (!is_sign(after) || is_blank(before) || is_sign(before));
        let is_right = !is_blank(before) && (!is_sign(before) || is_blank(after) || is_sign(after));
        let is_word = sign == b'_';
        Self {
            sign,
            left: length,
            length,
            can_open: is_left && (!is_word || !is_right || is_sign(before)),
            can_close: is_right && (!is_word || !is_left || is_sign(after)),
            closes: Vec::new(),
            opens: Vec::new(),
        }
    }

    /// Whether this run and `closer` go together.
    fn fits(&self, closer: &Self) -> bool {
        if self.sign != closer.sign || !self.can_open {
            return false;
        }
        if self.sign == b'~' {
            return self.length == closer.length;
        }
        let is_double = closer.can_open || self.can_close;
        !(is_double && !closer.length.is_multiple_of(3) && (self.length + closer.length).is_multiple_of(3))
    }

    /// The place, among those that keep how far back a search went, of the runs that find the same openers.
    fn class(&self) -> usize {
        let sign = match self.sign {
            b'*' => 0,
            b'_' => 1,
            _ => 2,
        };
        sign * 6 + usize::from(self.can_open) * 3 + self.length % 3
    }

    /// Says that the run is inside a link that is closed, and joins with no other one.
    pub fn finish(&mut self) {
        self.can_open = false;
        self.can_close = false;
    }

    /// The run as the events of its line.
    pub fn events(self) -> impl Iterator<Item = Event> {
        let text = char::from(self.sign).to_string().repeat(self.left);
        let closes = self.closes.into_iter().map(Event::End);
        closes.chain([Event::Text(text)]).chain(self.opens.into_iter().rev().map(Event::Start))
    }
}

/// How many classes of [`Run::class`] there are.
const CLASSES: usize = 18;

/// Joins the runs of a part of a text that open something with those that close it.
pub(crate) fn join(runs: &mut [Run]) {
    // The runs that may still open something, and those of each class that no closer goes past.
    let mut open: Vec<usize> = Vec::new();
    let mut searched: [Option<usize>; CLASSES] = [None; CLASSES];
    for at in 0..runs.len() {
        let class = runs[at].class();
        while runs[at].can_close && runs[at].left > 0 {
            let is_new = |one: &&usize| searched[class].is_none_or(|last| **one > last);
            let found = open.iter().rev().take_while(is_new).position(|one| runs[*one].fits(&runs[at]));
            let Some(back) = found else {
                searched[class] = open.last().copied().or(searched[class]);
                break;
            };
            open.truncate(open.len() - back);
            if let Some(opener) = open.last().copied() {
                pair(runs, opener, at);
                if runs[opener].left == 0 {
                    open.pop();
                }
            }
        }
        if runs[at].can_open && runs[at].left > 0 {
            open.push(at);
        }
    }
}

fn pair(runs: &mut [Run], opener: usize, closer: usize) {
    let is_double = runs[opener].left >= 2 && runs[closer].left >= 2;
    let (tag, taken) = match (runs[opener].sign, is_double) {
        (b'~', _) => (Tag::Strikethrough, runs[closer].left),
        (_, true) => (Tag::Strong, 2),
        (_, false) => (Tag::Emphasis, 1),
    };
    runs[opener].left -= taken;
    runs[opener].opens.push(tag.clone());
    runs[closer].left -= taken;
    runs[closer].closes.push(tag);
}
