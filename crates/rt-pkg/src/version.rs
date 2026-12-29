//! A version (Semantic Versioning 2.0.0) and its order.

use std::cmp::Ordering;
use std::fmt;

/// A part of a pre-release label: a number comes before a word.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Part {
    Number(u64),
    Word(String),
}

/// A version. Two that differ only in what follows `+` are the same.
#[derive(Clone, Debug)]
pub struct Version {
    /// The major, minor and patch numbers.
    pub numbers: [u64; 3],
    pre: Vec<Part>,
    build: String,
}

/// Whether a label has only what a version admits: `a-1.b`.
fn is_label(text: &str) -> bool {
    let is_part = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    text.split('.').all(is_part)
}

/// A number without zeros before it.
pub(crate) fn number(text: &str) -> Option<u64> {
    let is_plain =
        !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit()) && (text == "0" || !text.starts_with('0'));
    if is_plain { text.parse().ok() } else { None }
}

/// The parts of a pre-release label.
fn parts(text: &str) -> Option<Vec<Part>> {
    let part = |part: &str| {
        let is_number = !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
        if is_number { number(part).map(Part::Number) } else { is_label(part).then(|| Part::Word(part.to_owned())) }
    };
    text.split('.').map(part).collect()
}

impl Version {
    /// The version of a text: `1.2.3`, with `-pre` and `+build` or without them.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let (rest, build) = text.split_once('+').map_or((text, None), |(rest, build)| (rest, Some(build)));
        let (core, pre) = rest.split_once('-').map_or((rest, None), |(core, pre)| (core, Some(pre)));
        let mut numbers = core.split('.').map(number);
        let version = [numbers.next()??, numbers.next()??, numbers.next()??];
        if numbers.next().is_some() || !build.is_none_or(is_label) {
            return None;
        }
        let pre = pre.map_or(Some(Vec::new()), parts)?;
        Some(Self { numbers: version, pre, build: build.unwrap_or_default().to_owned() })
    }

    /// A version without labels.
    #[must_use]
    pub const fn new(numbers: [u64; 3]) -> Self {
        Self { numbers, pre: Vec::new(), build: String::new() }
    }

    /// The first version with these numbers: before every other pre-release of theirs.
    pub(crate) fn first(numbers: [u64; 3]) -> Self {
        Self { pre: vec![Part::Number(0)], ..Self::new(numbers) }
    }

    /// Whether it has a pre-release label.
    #[must_use]
    pub const fn is_pre(&self) -> bool {
        !self.pre.is_empty()
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        // A version without a label comes after those with one.
        let pre = match (self.pre.is_empty(), other.pre.is_empty()) {
            (false, false) => self.pre.cmp(&other.pre),
            (mine, theirs) => mine.cmp(&theirs),
        };
        self.numbers.cmp(&other.numbers).then(pre)
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Version {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Version {}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [major, minor, patch] = self.numbers;
        write!(f, "{major}.{minor}.{patch}")?;
        for (place, part) in self.pre.iter().enumerate() {
            f.write_str(if place == 0 { "-" } else { "." })?;
            match part {
                Part::Number(number) => write!(f, "{number}")?,
                Part::Word(word) => f.write_str(word)?,
            }
        }
        if self.build.is_empty() { Ok(()) } else { write!(f, "+{}", self.build) }
    }
}
