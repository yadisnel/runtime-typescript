//! Where a text breaks into graphemes, words and sentences, by the rules of UAX #29.

use crate::graphemes::Graphemes;
use crate::sentences::Sentences;
use crate::words::Words;

/// What a text breaks into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Granularity {
    /// Extended grapheme clusters, what a person reads as one character.
    Grapheme,
    /// Words, and what is between them.
    Word,
    /// Sentences.
    Sentence,
}

#[derive(Clone, Debug)]
enum Rules {
    Graphemes(Graphemes),
    Words(Words),
    Sentences(Sentences),
}

/// Where each segment of a text ends.
#[derive(Clone, Debug)]
pub struct Breaks<I> {
    text: I,
    end: Option<usize>,
    rules: Rules,
}

/// Where each segment of `text` ends. `text` has each code point with its place, in any unit, and `end` is the place
/// after the last one.
pub fn breaks<I: Iterator<Item = (usize, u32)> + Clone>(granularity: Granularity, text: I, end: usize) -> Breaks<I> {
    let rules = match granularity {
        Granularity::Grapheme => Rules::Graphemes(Graphemes::default()),
        Granularity::Word => Rules::Words(Words::default()),
        Granularity::Sentence => Rules::Sentences(Sentences::default()),
    };
    let end = text.clone().next().map(|_| end);
    Breaks { text, end, rules }
}

impl<I: Iterator<Item = (usize, u32)> + Clone> Iterator for Breaks<I> {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        while let Some((at, cp)) = self.text.next() {
            let after = || self.text.clone().map(|(_, cp)| cp);
            let breaks = match &mut self.rules {
                Rules::Graphemes(rules) => rules.breaks_before(cp),
                Rules::Words(rules) => rules.breaks_before(cp, after),
                Rules::Sentences(rules) => rules.breaks_before(cp, after),
            };
            if breaks {
                return Some(at);
            }
        }
        self.end.take()
    }
}
