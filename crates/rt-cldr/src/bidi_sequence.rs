//! The rules of UAX #9 for the characters of one level that follow each other: the weak types (W1 to W7), the brackets
//! (N0), the neutral ones (N1 and N2) and the levels that they get (I1 and I2).

use crate::bidi::Class;
use crate::layout_tables::BRACKETS;

/// The most brackets that may be open at once (BD16).
const MOST_OPEN: usize = 63;

/// An isolating run sequence.
#[derive(Clone, Debug)]
pub(crate) struct Sequence {
    pub level: u8,
    /// The direction before its first character.
    pub before: Class,
    /// The one after its last character.
    pub after: Class,
    /// The places of its characters in the text.
    pub characters: Vec<usize>,
}

impl Sequence {
    /// Writes the levels of its characters. `original` has their classes and `forced` those after the overrides.
    pub(crate) fn resolve(&self, text: &[char], original: &[Class], forced: &[Class], levels: &mut [u8]) {
        let mut classes: Vec<Class> = self.characters.iter().map(|at| forced[*at]).collect();
        self.marks(original, &mut classes);
        self.numbers(&mut classes);
        separators(&mut classes);
        self.numbers_after_latin(&mut classes);
        self.brackets(text, original, &mut classes);
        self.neutrals(&mut classes);
        for (at, class) in self.characters.iter().zip(classes) {
            levels[*at] = self.level
                + match (self.level % 2, class) {
                    (0, Class::R) | (1, Class::L | Class::En | Class::An) => 1,
                    (0, Class::En | Class::An) => 2,
                    _ => 0,
                };
        }
    }

    /// W1: a mark has the class of the character before.
    fn marks(&self, original: &[Class], classes: &mut [Class]) {
        let mut last = self.before;
        for (class, at) in classes.iter_mut().zip(&self.characters) {
            if *class == Class::Nsm {
                *class = last;
            }
            let is_isolate = matches!(original[*at], Class::Fsi | Class::Lri | Class::Rli | Class::Pdi);
            last = if is_isolate { Class::On } else { *class };
        }
    }

    /// W2 and W3: a number after an Arabic letter is an Arabic number, and then the letter is any from right to left.
    fn numbers(&self, classes: &mut [Class]) {
        let mut strong = self.before;
        for class in classes {
            match *class {
                Class::L | Class::R => strong = *class,
                Class::Al => {
                    strong = Class::Al;
                    *class = Class::R;
                }
                Class::En if strong == Class::Al => *class = Class::An,
                _ => {}
            }
        }
    }

    /// W7: a number after a letter from left to right goes as the letter.
    fn numbers_after_latin(&self, classes: &mut [Class]) {
        let mut strong = self.before;
        for class in classes {
            match *class {
                Class::L | Class::R => strong = *class,
                Class::En if strong == Class::L => *class = Class::L,
                _ => {}
            }
        }
    }

    /// N0: the two brackets of a pair go in the direction of what they have inside.
    fn brackets(&self, text: &[char], original: &[Class], classes: &mut [Class]) {
        let own = Class::of_level(self.level);
        for (open, close) in self.pairs(text, classes) {
            let inside: Vec<Class> = classes[open + 1..close].iter().filter_map(|class| strong(*class)).collect();
            if inside.is_empty() {
                continue;
            }
            let context = || classes[..open].iter().rev().find_map(|class| strong(*class)).unwrap_or(self.before);
            let direction = if inside.contains(&own) { own } else { context() };
            for bracket in [open, close] {
                classes[bracket] = direction;
                let marks = self.characters[bracket + 1..].iter().take_while(|at| original[**at] == Class::Nsm).count();
                classes[bracket + 1..=bracket + marks].fill(direction);
            }
        }
    }

    /// The places of the pairs of brackets, by the first one (BD16).
    fn pairs(&self, text: &[char], classes: &[Class]) -> Vec<(usize, usize)> {
        let (mut open, mut pairs): (Vec<(u32, usize)>, _) = (Vec::new(), Vec::new());
        for (n, at) in self.characters.iter().enumerate().filter(|(n, _)| classes[*n] == Class::On) {
            let Some((other, opens)) = bracket(text[*at]) else { continue };
            if opens {
                if open.len() == MOST_OPEN {
                    return Vec::new();
                }
                open.push((other, n));
            } else if let Some(found) = open.iter().rposition(|(end, _)| *end == canonical(text[*at])) {
                pairs.push((open[found].1, n));
                open.truncate(found);
            }
        }
        pairs.sort_unstable();
        pairs
    }

    /// N1 and N2: between two characters of one direction the neutral ones have it, and otherwise that of the level.
    fn neutrals(&self, classes: &mut [Class]) {
        let mut start = 0;
        let mut before = self.before;
        while start < classes.len() {
            let length = classes[start..].iter().take_while(|class| class.is_neutral()).count();
            let end = start + length;
            let after = classes.get(end).map_or(self.after, |class| strong(*class).unwrap_or(self.after));
            let direction = if before == after { before } else { Class::of_level(self.level) };
            classes[start..end].fill(direction);
            before = after;
            start = end + 1;
        }
    }
}

/// W4 to W6: the signs inside and beside a number are part of it, and the others are neutral.
fn separators(classes: &mut [Class]) {
    for n in 1..classes.len().saturating_sub(1) {
        let (before, after) = (classes[n - 1], classes[n + 1]);
        match (classes[n], before) {
            (Class::Es | Class::Cs, Class::En) | (Class::Cs, Class::An) if before == after => classes[n] = before,
            _ => {}
        }
    }
    let mut start = 0;
    while start < classes.len() {
        let length = classes[start..].iter().take_while(|class| **class == Class::Et).count();
        let end = start + length;
        let is_beside = start > 0 && classes[start - 1] == Class::En || classes.get(end) == Some(&Class::En);
        classes[start..end].fill(if is_beside { Class::En } else { Class::On });
        start = end + 1;
    }
    for class in classes.iter_mut().filter(|class| matches!(class, Class::Es | Class::Cs)) {
        *class = Class::On;
    }
}

/// The direction of a character, where a number goes from right to left.
fn strong(class: Class) -> Option<Class> {
    match class {
        Class::L => Some(Class::L),
        Class::R | Class::En | Class::An => Some(Class::R),
        _ => None,
    }
}

/// The other bracket of the pair of `c`, and whether `c` opens it.
fn bracket(c: char) -> Option<(u32, bool)> {
    let at = BRACKETS.binary_search_by_key(&u32::from(c), |bracket| bracket.0).ok()?;
    let (_, other, opens) = BRACKETS[at];
    Some((char::from_u32(other).map_or(other, canonical), opens))
}

/// The two angle brackets that normalization changes are the same as the others.
fn canonical(c: char) -> u32 {
    match c {
        '\u{2329}' => 0x3008,
        '\u{232A}' => 0x3009,
        _ => u32::from(c),
    }
}
