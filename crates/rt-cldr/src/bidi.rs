//! The order of the letters on a line with text from right to left: the bidirectional algorithm of UAX #9.

use std::collections::BTreeMap;
use std::ops::Range;

use crate::bidi_sequence::Sequence;
use crate::lines::kind;

/// The deepest level (BD2).
const MOST_DEPTH: u8 = 125;

/// `Bidi_Class`, by its short names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[rustfmt::skip]
pub(crate) enum Class {
    Al, An, B, Bn, Cs, En, Es, Et, Fsi, L, Lre, Lri, Lro, Nsm, On, Pdf, Pdi, R, Rle, Rli, Rlo, S, Ws,
}

impl Class {
    fn opens_an_isolate(self) -> bool {
        matches!(self, Self::Fsi | Self::Lri | Self::Rli)
    }

    /// Whether rule X9 takes it out of the text.
    fn is_removed(self) -> bool {
        matches!(self, Self::Bn | Self::Lre | Self::Lro | Self::Pdf | Self::Rle | Self::Rlo)
    }

    /// `B`, `S`, `WS`, `ON` and what opens or closes an isolate.
    pub(crate) fn is_neutral(self) -> bool {
        matches!(self, Self::B | Self::S | Self::Ws | Self::On | Self::Pdi) || self.opens_an_isolate()
    }

    /// The direction of a level.
    pub(crate) fn of_level(level: u8) -> Self {
        if level.is_multiple_of(2) { Self::L } else { Self::R }
    }
}

/// The direction of a paragraph.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Direction {
    /// That of its first letter with one, and from left to right without any.
    #[default]
    Auto,
    /// From left to right.
    LeftToRight,
    /// From right to left.
    RightToLeft,
}

/// The levels of the characters of a paragraph: the ones with an odd level go from right to left.
#[derive(Clone, Debug)]
pub struct Levels {
    base: u8,
    classes: Vec<Class>,
    of_characters: Vec<u8>,
}

/// Characters that go in one direction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirectionRun {
    /// Their places among the characters of the paragraph.
    pub characters: Range<usize>,
    /// Whether the first one is on the right.
    pub is_right_to_left: bool,
}

/// An entry of the stack of rule X1.
#[derive(Clone, Copy, Debug)]
struct Status {
    level: u8,
    forced: Option<Class>,
    is_isolate: bool,
}

impl Levels {
    /// The levels of `text`, which is one paragraph.
    #[must_use]
    pub fn new(text: &str, direction: Direction) -> Self {
        let classes: Vec<Class> = text.chars().map(|c| kind(c).bidi).collect();
        let ends = isolate_ends(&classes);
        let base = match direction {
            Direction::Auto => first_level(&classes, &ends, 0..classes.len()).unwrap_or(0),
            Direction::LeftToRight => 0,
            Direction::RightToLeft => 1,
        };
        let mut paragraph = Explicit::new(&classes, &ends, base);
        paragraph.read();
        let Explicit { mut levels, forced, .. } = paragraph;
        let characters: Vec<char> = text.chars().collect();
        for sequence in sequences(&classes, &ends, &levels, base) {
            sequence.resolve(&characters, &classes, &forced, &mut levels);
        }
        let mut last = base;
        for (level, class) in levels.iter_mut().zip(&classes) {
            if class.is_removed() {
                *level = last;
            }
            last = *level;
        }
        Self { base, classes, of_characters: levels }
    }

    /// Whether the paragraph goes from right to left.
    #[must_use]
    pub fn is_right_to_left(&self) -> bool {
        self.base == 1
    }

    /// The level of each character of a line of the paragraph: the spaces at its end have that of the paragraph (L1).
    #[must_use]
    pub fn of_line(&self, line: Range<usize>) -> Vec<u8> {
        let mut levels = self.of_characters[line.clone()].to_vec();
        let mut is_at_end = true;
        for (level, class) in levels.iter_mut().zip(&self.classes[line]).rev() {
            let is_space = *class == Class::Ws || *class == Class::Pdi || class.opens_an_isolate();
            is_at_end = matches!(class, Class::S | Class::B) || is_at_end && (is_space || class.is_removed());
            if is_at_end {
                *level = self.base;
            }
        }
        levels
    }

    /// The parts of a line of the paragraph, from the left one to the right one (L2).
    #[must_use]
    pub fn runs(&self, line: Range<usize>) -> Vec<DirectionRun> {
        let levels = self.of_line(line.clone());
        let mut runs: Vec<(u8, Range<usize>)> = Vec::new();
        for (at, level) in line.zip(levels) {
            match runs.last_mut() {
                Some((last, run)) if *last == level => run.end = at + 1,
                _ => runs.push((level, at..at + 1)),
            }
        }
        let highest = runs.iter().map(|run| run.0).max().unwrap_or(0);
        for level in (1..=highest).rev() {
            runs.chunk_by_mut(|a, b| (a.0 >= level) == (b.0 >= level))
                .filter(|chunk| chunk[0].0 >= level)
                .for_each(<[_]>::reverse);
        }
        let run = |(level, characters): (u8, _)| DirectionRun { characters, is_right_to_left: level % 2 == 1 };
        runs.into_iter().map(run).collect()
    }
}

/// Where the isolate that starts at each place ends, for those that end (BD9).
fn isolate_ends(classes: &[Class]) -> BTreeMap<usize, usize> {
    let (mut open, mut ends) = (Vec::new(), BTreeMap::new());
    for (at, class) in classes.iter().enumerate() {
        if class.opens_an_isolate() {
            open.push(at);
        } else if *class == Class::Pdi
            && let Some(start) = open.pop()
        {
            ends.insert(start, at);
        }
    }
    ends
}

/// The level of the first letter with a direction outside isolates (P2 and P3).
fn first_level(classes: &[Class], ends: &BTreeMap<usize, usize>, range: Range<usize>) -> Option<u8> {
    let mut at = range.start;
    while at < range.end {
        match classes[at] {
            Class::L => return Some(0),
            Class::R | Class::Al => return Some(1),
            class if class.opens_an_isolate() => at = *ends.get(&at)?,
            _ => {}
        }
        at += 1;
    }
    None
}

/// The rules of the explicit levels, X1 to X8.
struct Explicit<'a> {
    classes: &'a [Class],
    ends: &'a BTreeMap<usize, usize>,
    base: u8,
    stack: Vec<Status>,
    isolates_too_deep: usize,
    embeddings_too_deep: usize,
    isolates: usize,
    levels: Vec<u8>,
    /// The class of each character after the overrides.
    forced: Vec<Class>,
}

impl<'a> Explicit<'a> {
    fn new(classes: &'a [Class], ends: &'a BTreeMap<usize, usize>, base: u8) -> Self {
        Self {
            classes,
            ends,
            base,
            stack: vec![Status { level: base, forced: None, is_isolate: false }],
            isolates_too_deep: 0,
            embeddings_too_deep: 0,
            isolates: 0,
            levels: Vec::with_capacity(classes.len()),
            forced: Vec::with_capacity(classes.len()),
        }
    }

    fn top(&self) -> Status {
        self.stack.last().copied().unwrap_or(Status { level: self.base, forced: None, is_isolate: false })
    }

    fn read(&mut self) {
        for (at, class) in self.classes.iter().copied().enumerate() {
            if class == Class::Pdi {
                self.close_isolate();
            }
            let Status { level, forced, .. } = self.top();
            let is_kept = class.is_removed() || class == Class::B;
            self.levels.push(if class == Class::B { self.base } else { level });
            self.forced.push(if is_kept { class } else { forced.unwrap_or(class) });
            match class {
                Class::Lre => self.open(false, None, false),
                Class::Rle => self.open(true, None, false),
                Class::Lro => self.open(false, Some(Class::L), false),
                Class::Rlo => self.open(true, Some(Class::R), false),
                Class::Lri => self.open(false, None, true),
                Class::Rli => self.open(true, None, true),
                Class::Fsi => {
                    let end = self.ends.get(&at).copied().unwrap_or(self.classes.len());
                    let level = first_level(self.classes, self.ends, at + 1..end);
                    self.open(level == Some(1), None, true);
                }
                Class::Pdf => self.close_embedding(),
                _ => {}
            }
        }
    }

    fn open(&mut self, is_right_to_left: bool, forced: Option<Class>, is_isolate: bool) {
        let level = self.top().level;
        let next = if is_right_to_left { (level + 1) | 1 } else { (level + 2) & !1 };
        if next <= MOST_DEPTH && self.isolates_too_deep == 0 && self.embeddings_too_deep == 0 {
            self.isolates += usize::from(is_isolate);
            self.stack.push(Status { level: next, forced, is_isolate });
        } else if is_isolate {
            self.isolates_too_deep += 1;
        } else if self.isolates_too_deep == 0 {
            self.embeddings_too_deep += 1;
        }
    }

    fn close_isolate(&mut self) {
        if self.isolates_too_deep > 0 {
            self.isolates_too_deep -= 1;
        } else if self.isolates > 0 {
            self.embeddings_too_deep = 0;
            while self.stack.pop().is_some_and(|status| !status.is_isolate) {}
            self.isolates -= 1;
        }
    }

    fn close_embedding(&mut self) {
        if self.isolates_too_deep > 0 {
            return;
        }
        if self.embeddings_too_deep > 0 {
            self.embeddings_too_deep -= 1;
        } else if !self.top().is_isolate && self.stack.len() > 1 {
            self.stack.pop();
        }
    }
}

/// The isolating run sequences (BD13) with the directions at their ends (X10).
fn sequences(classes: &[Class], ends: &BTreeMap<usize, usize>, levels: &[u8], base: u8) -> Vec<Sequence> {
    let kept: Vec<usize> = (0..classes.len()).filter(|at| !classes[*at].is_removed()).collect();
    let mut sequences: Vec<(Vec<usize>, usize, usize)> = Vec::new();
    // The sequence that goes on at the end of each isolate.
    let mut pending: BTreeMap<usize, usize> = BTreeMap::new();
    let mut start = 0;
    for run in kept.chunk_by(|a, b| levels[*a] == levels[*b]) {
        let end = start + run.len();
        let which = pending.remove(&run[0]).unwrap_or_else(|| {
            sequences.push((Vec::new(), start, end));
            sequences.len() - 1
        });
        let sequence = &mut sequences[which];
        sequence.0.extend(run);
        sequence.2 = end;
        if let Some(end) = run.last().and_then(|last| ends.get(last)) {
            pending.insert(*end, which);
        }
        start = end;
    }
    let level_at = |place: Option<usize>| place.and_then(|n| kept.get(n)).map_or(base, |at| levels[*at]);
    let sequence = |(characters, start, end): (Vec<usize>, usize, usize)| {
        let level = levels[characters[0]];
        let is_open = characters.last().is_some_and(|last| classes[*last].opens_an_isolate());
        let after = if is_open { base } else { level_at(Some(end)) };
        Sequence {
            level,
            before: Class::of_level(level.max(level_at(start.checked_sub(1)))),
            after: Class::of_level(level.max(after)),
            characters,
        }
    };
    sequences.into_iter().map(sequence).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runs(text: &str, direction: Direction) -> Vec<(Range<usize>, bool)> {
        let runs = Levels::new(text, direction).runs(0..text.chars().count());
        runs.into_iter().map(|run| (run.characters, run.is_right_to_left)).collect()
    }

    #[test]
    fn a_word_from_right_to_left_is_a_run_of_its_own() {
        assert_eq!(runs("a אב c", Direction::Auto), [(0..2, false), (2..4, true), (4..6, false)]);
        assert_eq!(runs("אב 12 a", Direction::Auto), [(6..7, false), (5..6, true), (3..5, false), (0..3, true)]);
        assert!(Levels::new("אב", Direction::Auto).is_right_to_left());
        assert!(!Levels::new("אב", Direction::LeftToRight).is_right_to_left());
        assert!(runs("", Direction::RightToLeft).is_empty());
    }

    #[test]
    fn the_spaces_at_the_end_of_a_line_go_with_the_paragraph() {
        let levels = Levels::new("a אב גד", Direction::Auto);
        assert_eq!(levels.of_line(0..5), [0, 0, 1, 1, 0]);
        assert_eq!(levels.of_line(0..7), [0, 0, 1, 1, 1, 1, 1]);
    }

    #[test]
    fn levels_have_an_end() {
        let deep: String = (0..200).flat_map(|_| ['\u{202B}', '\u{2067}']).chain(['a']).collect();
        let levels = Levels::new(&deep, Direction::LeftToRight);
        assert!(levels.of_characters.iter().all(|level| *level <= MOST_DEPTH + 1));
    }
}
