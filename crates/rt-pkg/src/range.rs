//! Sets of versions, and the requirements that `rt.toml` writes (059 `contracts/api-dependencies.md`).

use std::fmt;

use crate::version::{Version, number};

/// Where a span of versions ends on one side.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Edge {
    /// It does not end.
    Open,
    /// Just before the version.
    Before(Version),
    /// Just after the version.
    After(Version),
}

impl Edge {
    /// The place of the edge: its version, and whether it is after it.
    const fn place(&self) -> Option<(&Version, bool)> {
        match self {
            Self::Open => None,
            Self::Before(version) => Some((version, false)),
            Self::After(version) => Some((version, true)),
        }
    }
}

/// A set of versions: spans in order that do not touch each other, so equal sets are equal values.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Range(Vec<(Edge, Edge)>);

/// The later of two lower edges.
fn later(a: &Edge, b: &Edge) -> Edge {
    // `None`, no edge, is before every place.
    if a.place() >= b.place() { a.clone() } else { b.clone() }
}

/// The earlier of two upper edges.
fn earlier(a: &Edge, b: &Edge) -> Edge {
    match (a.place(), b.place()) {
        (None, _) => b.clone(),
        (Some(first), Some(second)) if first > second => b.clone(),
        _ => a.clone(),
    }
}

/// Whether there is something between a lower and an upper edge.
fn is_span(from: &Edge, to: &Edge) -> bool {
    match (from.place(), to.place()) {
        (Some(from), Some(to)) => from < to,
        _ => true,
    }
}

impl Range {
    /// Every version.
    #[must_use]
    pub fn all() -> Self {
        Self(vec![(Edge::Open, Edge::Open)])
    }

    /// One version.
    #[must_use]
    pub fn exactly(version: &Version) -> Self {
        Self(vec![(Edge::Before(version.clone()), Edge::After(version.clone()))])
    }

    /// The versions from the first one with the numbers `from` that has no label up to those with the numbers `to`.
    fn between(from: Version, to: Option<[u64; 3]>) -> Self {
        Self(vec![(Edge::Before(from), to.map_or(Edge::Open, |to| Edge::Before(Version::first(to))))])
    }

    /// Whether it has no version.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether a version is in it.
    #[must_use]
    pub fn contains(&self, version: &Version) -> bool {
        let from = |edge: &Edge| edge.place().is_none_or(|place| place <= (version, false));
        let to = |edge: &Edge| edge.place().is_none_or(|place| place >= (version, true));
        self.0.iter().any(|(first, last)| from(first) && to(last))
    }

    /// What is in both.
    #[must_use]
    pub fn and(&self, other: &Self) -> Self {
        let pairs = self.0.iter().flat_map(|a| other.0.iter().map(move |b| (later(&a.0, &b.0), earlier(&a.1, &b.1))));
        // Spans in order against spans in order give spans in order.
        Self(pairs.filter(|(from, to)| is_span(from, to)).collect())
    }

    /// What is not in it.
    #[must_use]
    pub fn not(&self) -> Self {
        let mut out = Vec::new();
        let mut from = Some(Edge::Open);
        for (first, last) in &self.0 {
            if let Some(from) = from.filter(|_| *first != Edge::Open) {
                out.push((from, first.clone()));
            }
            from = (*last != Edge::Open).then(|| last.clone());
        }
        out.extend(from.map(|from| (from, Edge::Open)));
        Self(out)
    }

    /// What is in either.
    #[must_use]
    pub fn or(&self, other: &Self) -> Self {
        self.not().and(&other.not()).not()
    }
}

/// What `rt.toml` asks of the version of a package: the text and the versions it takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Requirement {
    /// As it is written.
    pub text: String,
    /// The versions.
    pub range: Range,
}

impl fmt::Display for Requirement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

/// The operators, the longer ones first.
const OPERATORS: [&str; 7] = [">=", "<=", ">", "<", "=", "^", "~"];

impl Requirement {
    /// The requirement of a text.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut range = Range::default();
        for list in text.split("||") {
            range = range.or(&all_of(list)?);
        }
        Some(Self { text: text.trim().to_owned(), range })
    }

    /// Every version.
    #[must_use]
    pub fn any() -> Self {
        Self { text: "*".to_owned(), range: Range::all() }
    }

    /// One version.
    #[must_use]
    pub fn exactly(version: &Version) -> Self {
        Self { text: format!("={version}"), range: Range::exactly(version) }
    }

    /// What `rt add` writes for a version: the ones that keep its interface.
    #[must_use]
    pub fn compatible(version: &Version) -> Self {
        Self {
            text: format!("^{version}"),
            range: Range::between(version.clone(), Some(next_breaking(version.numbers, 3))),
        }
    }
}

/// The versions that fit comparisons separated by spaces. An operator may have spaces after it.
fn all_of(list: &str) -> Option<Range> {
    let mut range = None;
    let mut rest = list.trim();
    while !rest.is_empty() {
        let operator = OPERATORS.into_iter().find(|operator| rest.starts_with(operator)).unwrap_or_default();
        rest = rest[operator.len()..].trim_start();
        let (version, next) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
        let one = comparison(operator, version)?;
        range = Some(range.map_or_else(|| one.clone(), |range: Range| range.and(&one)));
        rest = next.trim_start();
    }
    range
}

/// The numbers of a version that may leave out the last ones, and how many it gives.
fn partial(text: &str) -> Option<([u64; 3], usize)> {
    let mut numbers = [0; 3];
    let mut given = 0;
    let mut is_open = false;
    for (place, part) in text.split('.').enumerate() {
        let is_wild = matches!(part, "x" | "X" | "*");
        if place == numbers.len() || (is_open && !is_wild) {
            return None;
        }
        is_open |= is_wild;
        if !is_wild {
            numbers[place] = number(part)?;
            given = place + 1;
        }
    }
    Some((numbers, given))
}

/// The first numbers after those that start like `numbers` in their first `given`; none after everything.
fn next(numbers: [u64; 3], given: usize) -> Option<[u64; 3]> {
    let last = given.checked_sub(1)?;
    let mut out = [0; 3];
    out[..given].copy_from_slice(&numbers[..given]);
    out[last] = out[last].saturating_add(1);
    Some(out)
}

/// The first numbers that change the first one that is not 0 among the `given`.
fn next_breaking(numbers: [u64; 3], given: usize) -> [u64; 3] {
    let place = numbers[..given].iter().position(|number| *number > 0).unwrap_or(given - 1);
    next(numbers, place + 1).unwrap_or(numbers)
}

/// The versions that a comparison takes.
fn comparison(operator: &str, text: &str) -> Option<Range> {
    if let Some(version) = Version::parse(text) {
        return Some(whole(operator, version));
    }
    let (numbers, given) = partial(text)?;
    if given == 0 {
        // `*` takes everything, and nothing is after or before everything.
        return Some(if matches!(operator, ">" | "<") { Range::default() } else { Range::all() });
    }
    let (first, after) = (Version::new(numbers), next(numbers, given));
    let minor = next(numbers, given.min(2));
    Some(match operator {
        "^" => Range::between(first, Some(next_breaking(numbers, given))),
        "~" => Range::between(first, minor),
        ">=" => Range::between(first, None),
        ">" => Range(vec![(Edge::Before(Version::new(after?)), Edge::Open)]),
        "<" => Range(vec![(Edge::Open, Edge::Before(Version::first(numbers)))]),
        "<=" => Range(vec![(Edge::Open, Edge::Before(Version::first(after?)))]),
        _ => Range::between(first, after),
    })
}

/// The versions that a comparison with a whole version takes.
fn whole(operator: &str, version: Version) -> Range {
    let numbers = version.numbers;
    match operator {
        "^" => Range::between(version, Some(next_breaking(numbers, 3))),
        "~" => Range::between(version, next(numbers, 2)),
        ">=" => Range::between(version, None),
        ">" => Range(vec![(Edge::After(version), Edge::Open)]),
        // The pre-releases of a version are not before it for whoever leaves it out.
        "<" if !version.is_pre() => Range(vec![(Edge::Open, Edge::Before(Version::first(numbers)))]),
        "<" => Range(vec![(Edge::Open, Edge::Before(version))]),
        "<=" => Range(vec![(Edge::Open, Edge::After(version))]),
        _ => Range::exactly(&version),
    }
}
