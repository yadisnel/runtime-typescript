//! Whether a pattern can take an exponential time (056 FR-009): a loop that reads some text in two ways, before a place
//! where the match can still fail, makes the engine try every mix of both.
//!
//! The pattern becomes an automaton with a state for each character it reads, and each edge counts the ways of the
//! engine from one character to the next. A loop has two ways when two different paths leave a state with the same text
//! and come back together, or when one of its edges has two ways. A state from which the match has already succeeded
//! is out of the search, because the engine never goes back to it.

use crate::api::{Error, Flags};
use crate::codepointset::{CODE_POINT_MAX, CodePointSet, Interval};
use crate::ir::{AnchorType, Node, Quantifier};
use crate::optimizer;
use crate::parse;
use crate::types::BracketContents;
use crate::unicode::add_icase_code_points;

/// The most characters of a pattern, with its counted loops written out, that the analysis reads.
const MAX_STATES: usize = 512;
/// The most pairs of characters it compares.
const MAX_PAIRS: usize = 4_000_000;
/// The count from which a loop takes long enough to be read as one without a limit.
const LONG_LOOP: usize = 16;

/// The conditions of a path that reads nothing: it goes on only where each one holds.
type Conditions = u8;
/// `^` and `$` at the ends of the text, which never hold between two characters.
const TEXT_END: Conditions = 1;
const LINE_START: Conditions = 1 << 1;
const LINE_END: Conditions = 1 << 2;
const WORD_BOUNDARY: Conditions = 1 << 3;
const NO_WORD_BOUNDARY: Conditions = 1 << 4;
/// A lookaround or a reference to a group: it may hold or not.
const UNKNOWN: Conditions = 1 << 5;

/// Whether the engine can take an exponential time to fail on some text with `pattern`. A pattern over the size of the
/// analysis gives `false`.
///
/// ```rust
/// use rt_regex::{Flags, backtracks_exponentially};
/// let exponential = |p: &str| backtracks_exponentially(p.chars().map(u32::from), Flags::default()).unwrap();
/// assert!(exponential(r"^(a+)+$"));
/// assert!(!exponential(r"^a+$"));
/// ```
pub fn backtracks_exponentially<I, F>(pattern: I, flags: F) -> Result<bool, Error>
where
    I: Iterator<Item = u32> + Clone,
    F: Into<Flags>,
{
    let mut regex = parse::try_parse(pattern, flags.into())?;
    // The engine runs the optimized pattern, which may have fewer ways.
    optimizer::optimize(&mut regex);
    let mut bodies = vec![Body {
        node: &regex.node,
        backwards: false,
    }];
    while let Some(body) = bodies.pop() {
        let whole = Automaton::of(&body, None);
        let long_loops = whole.long_loops.iter();
        if whole.is_exponential()
            || long_loops
                .map(|open| Automaton::of(&body, Some(open)))
                .any(|automaton| automaton.is_exponential())
        {
            return Ok(true);
        }
        bodies.extend(whole.bodies);
    }
    Ok(false)
}

/// Whether a pattern has a lookaround or a reference to a group, which an automaton without memory cannot match.
pub fn needs_backtracking<I, F>(pattern: I, flags: F) -> Result<bool, Error>
where
    I: Iterator<Item = u32> + Clone,
    F: Into<Flags>,
{
    let regex = parse::try_parse(pattern, flags.into())?;
    let mut left = vec![&regex.node];
    while let Some(node) = left.pop() {
        match node {
            Node::BackRef { .. } | Node::LookaroundAssertion { .. } => return Ok(true),
            Node::Cat(nodes) => left.extend(nodes),
            Node::Alt(one, other) => left.extend([&**one, &**other]),
            Node::CaptureGroup { contents, .. } => left.push(contents),
            Node::Loop { loopee, .. } | Node::Loop1CharBody { loopee, .. } => left.push(loopee),
            _ => {}
        }
    }
    Ok(false)
}

/// The pattern, or the inside of a lookaround, which the engine matches on its own.
struct Body<'n> {
    node: &'n Node,
    backwards: bool,
}

/// A path that reads nothing, or one end of a path that reads something.
#[derive(Clone, Copy)]
struct Way {
    /// The first or the last state of the path; 0 in a path that reads nothing.
    state: usize,
    conditions: Conditions,
    /// Whether the engine has more than one path like this.
    many: bool,
}

/// Adds a way to a list, where two equal ones are one with many paths.
fn add(ways: &mut Vec<Way>, new: Way) {
    let same = ways
        .iter_mut()
        .find(|way| way.state == new.state && way.conditions == new.conditions);
    match same {
        Some(way) => way.many = true,
        None => ways.push(new),
    }
}

/// Adds to `out` each way of `ways` followed by each path of `empty`, with the state of the way.
fn through(ways: &[Way], empty: &[Way], out: &mut Vec<Way>) {
    for way in ways {
        for path in empty {
            let longer = Way {
                state: way.state,
                conditions: way.conditions | path.conditions,
                many: way.many || path.many,
            };
            add(out, longer);
        }
    }
}

/// What a part of the pattern is in the automaton.
#[derive(Default)]
struct Piece {
    first: Vec<Way>,
    last: Vec<Way>,
    empty: Vec<Way>,
}

impl Piece {
    /// A piece that reads nothing.
    fn nothing(conditions: Conditions) -> Self {
        let way = Way {
            state: 0,
            conditions,
            many: false,
        };
        Self {
            empty: vec![way],
            ..Self::default()
        }
    }
}

struct Automaton<'n> {
    /// What each state reads.
    sets: Vec<CodePointSet>,
    /// The states after each one, and whether the engine has many ways to them.
    edges: Vec<Vec<(usize, bool)>>,
    backwards: bool,
    /// The long loop that is read as one without a limit.
    open: Option<&'n Node>,
    long_loops: Vec<&'n Node>,
    bodies: Vec<Body<'n>>,
    words: CodePointSet,
    others: CodePointSet,
    lines: CodePointSet,
    too_large: bool,
}

impl<'n> Automaton<'n> {
    fn of(body: &Body<'n>, open: Option<&'n Node>) -> Self {
        let words = set(&[(0x30, 0x39), (0x41, 0x5A), (0x5F, 0x5F), (0x61, 0x7A)]);
        let mut automaton = Self {
            sets: Vec::new(),
            edges: Vec::new(),
            backwards: body.backwards,
            open,
            long_loops: Vec::new(),
            bodies: Vec::new(),
            others: words.inverted(),
            words,
            lines: set(&[(0x0A, 0x0A), (0x0D, 0x0D), (0x2028, 0x2029)]),
            too_large: false,
        };
        let whole = automaton.piece(body.node);
        // The engine does not go back to a state where the match has succeeded.
        for way in whole.last.iter().filter(|way| way.conditions == 0) {
            automaton.sets[way.state] = CodePointSet::new();
        }
        automaton
    }

    fn piece(&mut self, node: &'n Node) -> Piece {
        match node {
            Node::Cat(nodes) => nodes.iter().fold(Piece::nothing(0), |before, node| {
                let after = self.piece(node);
                self.cat(before, after)
            }),
            Node::Alt(left, right) => {
                let left = self.piece(left);
                either(left, self.piece(right))
            }
            Node::CaptureGroup { contents, .. } => self.piece(contents),
            Node::Loop { loopee, quant, .. } | Node::Loop1CharBody { loopee, quant } => {
                self.repeat(node, loopee, *quant)
            }
            Node::StringSet {
                alternatives,
                icase,
            } => self.strings(alternatives, *icase),
            Node::LookaroundAssertion {
                contents,
                backwards,
                ..
            } => {
                let node: &Node = contents;
                if !self.bodies.iter().any(|body| std::ptr::eq(body.node, node)) {
                    self.bodies.push(Body {
                        node,
                        backwards: *backwards,
                    });
                }
                Piece::nothing(UNKNOWN)
            }
            _ => match self.read(node) {
                Some(read) => self.state(read),
                None => Piece::nothing(conditions(node)),
            },
        }
    }

    /// The characters a node reads one of; none when it reads nothing.
    fn read(&self, node: &Node) -> Option<CodePointSet> {
        match node {
            Node::Char { c } => Some(set(&[(*c, *c)])),
            Node::CharSet(chars) => {
                let mut read = CodePointSet::new();
                chars.iter().for_each(|c| read.add_one(*c));
                Some(read)
            }
            Node::Bracket(contents) => Some(bracket(contents)),
            Node::MatchAny => Some(set(&[(0, CODE_POINT_MAX)])),
            Node::MatchAnyExceptLineTerminator => Some(self.lines.inverted()),
            _ => None,
        }
    }

    /// A new state that reads a character of `read`.
    fn state(&mut self, read: CodePointSet) -> Piece {
        if self.sets.len() == MAX_STATES {
            self.too_large = true;
            return Piece::default();
        }
        self.sets.push(read);
        self.edges.push(Vec::new());
        let way = Way {
            state: self.sets.len() - 1,
            conditions: 0,
            many: false,
        };
        Piece {
            first: vec![way],
            last: vec![way],
            empty: Vec::new(),
        }
    }

    fn strings(&mut self, alternatives: &[Box<[u32]>], icase: bool) -> Piece {
        let mut all = Piece::default();
        for text in alternatives {
            if self.too_large {
                break;
            }
            let mut string = Piece::nothing(0);
            for c in text {
                let one = set(&[(*c, *c)]);
                // Only the `v` flag has sets of strings, and it folds as Unicode does.
                let read = if icase {
                    add_icase_code_points(one, true)
                } else {
                    one
                };
                let after = self.state(read);
                string = self.cat(string, after);
            }
            all = either(all, string);
        }
        all
    }

    fn cat(&mut self, before: Piece, after: Piece) -> Piece {
        self.join(&before.last, &after.first, false);
        let mut piece = Piece {
            first: before.first,
            last: after.last,
            empty: Vec::new(),
        };
        through(&after.first, &before.empty, &mut piece.first);
        through(&before.last, &after.empty, &mut piece.last);
        through(&before.empty, &after.empty, &mut piece.empty);
        piece
    }

    /// The edges from the ends of a piece to the starts of the next one.
    fn join(&mut self, last: &[Way], first: &[Way], many: bool) {
        for from in last {
            for to in first {
                if !self.can_hold(from.conditions | to.conditions, from.state, to.state) {
                    continue;
                }
                let many = many || from.many || to.many;
                let edges = &mut self.edges[from.state];
                match edges.iter_mut().find(|edge| edge.0 == to.state) {
                    Some(edge) => edge.1 = true,
                    None => edges.push((to.state, many)),
                }
            }
        }
    }

    /// Whether the conditions can hold between the characters of two states.
    fn can_hold(&self, conditions: Conditions, from: usize, to: usize) -> bool {
        let (left, right) = if self.backwards {
            (to, from)
        } else {
            (from, to)
        };
        let (left, right) = (&self.sets[left], &self.sets[right]);
        let (words, others) = (&self.words, &self.others);
        let has = |condition| conditions & condition != 0;
        let both = |a, b| meet(left, a) && meet(right, b);
        !has(TEXT_END)
            && (!has(LINE_START) || meet(left, &self.lines))
            && (!has(LINE_END) || meet(right, &self.lines))
            && (!has(WORD_BOUNDARY) || both(words, others) || both(others, words))
            && (!has(NO_WORD_BOUNDARY) || both(words, words) || both(others, others))
    }

    /// A loop: its body as many times as its minimum, and then the turns it can leave out.
    fn repeat(&mut self, node: &'n Node, body: &'n Node, quant: Quantifier) -> Piece {
        if self.open.is_some_and(|open| std::ptr::eq(open, node)) {
            return self.long_loop(body, quant);
        }
        let is_long = quant.max.is_some_and(|max| max >= LONG_LOOP);
        if is_long
            && !self
                .long_loops
                .iter()
                .any(|other| std::ptr::eq(*other, node))
        {
            self.long_loops.push(node);
        }
        let mut whole = Piece::nothing(0);
        for _ in 0..quant.min {
            if self.too_large {
                return Piece::default();
            }
            let turn = self.piece(body);
            let reads = !turn.first.is_empty();
            whole = self.cat(whole, turn);
            // More turns of a body without characters are the same place of the text.
            if !reads {
                break;
            }
        }
        let rest = match quant.max {
            Some(max) => self.optional_turns(body, max.saturating_sub(quant.min)),
            None => self.endless(body, false),
        };
        self.cat(whole, rest)
    }

    /// Up to `turns` turns of a loop, each one only after the one before.
    fn optional_turns(&mut self, body: &'n Node, turns: usize) -> Piece {
        let mut pieces = Vec::new();
        for _ in 0..turns {
            if self.too_large {
                return Piece::default();
            }
            let turn = self.turn(body);
            if turn.first.is_empty() {
                break;
            }
            pieces.push(turn);
        }
        let mut whole = Piece::nothing(0);
        for turn in pieces.into_iter().rev() {
            whole = either(self.cat(turn, whole), Piece::nothing(0));
        }
        whole
    }

    /// A turn that the loop may leave out: the engine refuses one that reads nothing.
    fn turn(&mut self, body: &'n Node) -> Piece {
        Piece {
            empty: Vec::new(),
            ..self.piece(body)
        }
    }

    /// A loop without a limit.
    fn endless(&mut self, body: &'n Node, many: bool) -> Piece {
        let turn = self.turn(body);
        self.join(&turn.last, &turn.first, many);
        either(turn, Piece::nothing(0))
    }

    /// A long loop as one without a limit. The turns of its minimum may read nothing, and then the engine chooses which
    /// of them do; and they have to be there, so the match can fail after any of them.
    fn long_loop(&mut self, body: &'n Node, quant: Quantifier) -> Piece {
        let has_minimum = quant.min >= LONG_LOOP;
        let turns = self.endless(body, has_minimum && may_read_nothing(body));
        self.cat(turns, Piece::nothing(if has_minimum { UNKNOWN } else { 0 }))
    }

    fn is_exponential(&self) -> bool {
        if self.too_large {
            return false;
        }
        let mut budget = MAX_PAIRS;
        let mut seen = vec![false; self.sets.len()];
        for state in 0..self.sets.len() {
            if seen[state] {
                continue;
            }
            let cycle = self.cycle(state);
            if cycle[state] && self.has_two_ways(&cycle, &mut budget) {
                return true;
            }
            for (seen, inside) in seen.iter_mut().zip(cycle) {
                *seen |= inside;
            }
        }
        false
    }

    /// The states that `state` reaches and that reach it.
    fn cycle(&self, state: usize) -> Vec<bool> {
        let mut before = vec![Vec::new(); self.sets.len()];
        for (from, edges) in self.edges.iter().enumerate() {
            edges.iter().for_each(|(to, _)| before[*to].push(from));
        }
        let after = self.reached(state, |from| {
            self.edges[from].iter().map(|edge| edge.0).collect()
        });
        let before = self.reached(state, |to| before[to].clone());
        after.iter().zip(before).map(|(a, b)| *a && b).collect()
    }

    /// The states that read some character and that `next` leads to from `state`.
    fn reached(&self, state: usize, next: impl Fn(usize) -> Vec<usize>) -> Vec<bool> {
        let mut reached = vec![false; self.sets.len()];
        let mut left = vec![state];
        while let Some(from) = left.pop() {
            for to in next(from) {
                if !reached[to] && !self.sets[to].is_empty() {
                    reached[to] = true;
                    left.push(to);
                }
            }
        }
        reached
    }

    /// Whether a text goes from a state of a cycle back to it by two paths.
    fn has_two_ways(&self, cycle: &[bool], budget: &mut usize) -> bool {
        let next = |state: usize| self.edges[state].iter().filter(|edge| cycle[edge.0]);
        let states = || (0..cycle.len()).filter(|state| cycle[*state]);
        if states().any(|state| next(state).any(|edge| edge.1)) {
            return true;
        }
        let mut seen = vec![false; cycle.len() * cycle.len()];
        let mut left: Vec<(usize, usize)> = states().map(|state| (state, state)).collect();
        while let Some((a, b)) = left.pop() {
            for (x, _) in next(a) {
                for (y, _) in next(b) {
                    if *budget == 0 {
                        return false;
                    }
                    *budget -= 1;
                    if a != b && x == y {
                        return true;
                    }
                    let pair = (*x.min(y), *x.max(y));
                    let place = pair.0 * cycle.len() + pair.1;
                    if x != y && !seen[place] && meet(&self.sets[*x], &self.sets[*y]) {
                        seen[place] = true;
                        left.push(pair);
                    }
                }
            }
        }
        false
    }
}

/// The conditions of a node that reads nothing.
fn conditions(node: &Node) -> Conditions {
    match node {
        Node::Anchor {
            multiline: false, ..
        } => TEXT_END,
        Node::Anchor {
            anchor_type: AnchorType::StartOfLine,
            ..
        } => LINE_START,
        Node::Anchor {
            anchor_type: AnchorType::EndOfLine,
            ..
        } => LINE_END,
        Node::WordBoundary { invert: false, .. } => WORD_BOUNDARY,
        Node::WordBoundary { invert: true, .. } => NO_WORD_BOUNDARY,
        Node::BackRef { .. } => UNKNOWN,
        _ => 0,
    }
}

/// Whether a part of a pattern can match without reading a character.
fn may_read_nothing(node: &Node) -> bool {
    match node {
        Node::Cat(nodes) => nodes.iter().all(may_read_nothing),
        Node::Alt(left, right) => may_read_nothing(left) || may_read_nothing(right),
        Node::CaptureGroup { contents, .. } => may_read_nothing(contents),
        Node::Loop { loopee, quant, .. } | Node::Loop1CharBody { loopee, quant } => {
            quant.min == 0 || may_read_nothing(loopee)
        }
        Node::StringSet { alternatives, .. } => alternatives.iter().any(|text| text.is_empty()),
        Node::Char { .. }
        | Node::CharSet(_)
        | Node::Bracket(_)
        | Node::MatchAny
        | Node::MatchAnyExceptLineTerminator => false,
        Node::Empty
        | Node::Goal
        | Node::Anchor { .. }
        | Node::WordBoundary { .. }
        | Node::BackRef { .. }
        | Node::LookaroundAssertion { .. } => true,
    }
}

/// One piece or the other.
fn either(mut left: Piece, right: Piece) -> Piece {
    for way in right.first {
        add(&mut left.first, way);
    }
    for way in right.last {
        add(&mut left.last, way);
    }
    for way in right.empty {
        add(&mut left.empty, way);
    }
    left
}

fn set(ranges: &[(u32, u32)]) -> CodePointSet {
    let intervals = ranges
        .iter()
        .map(|(first, last)| Interval::new(*first, *last))
        .collect();
    CodePointSet::from_sorted_disjoint_intervals(intervals)
}

fn bracket(contents: &BracketContents) -> CodePointSet {
    if contents.invert {
        contents.cps.inverted()
    } else {
        contents.cps.clone()
    }
}

/// Whether two sets have a character in common.
fn meet(a: &CodePointSet, b: &CodePointSet) -> bool {
    let (mut a, mut b) = (a.intervals(), b.intervals());
    while let (Some(x), Some(y)) = (a.first(), b.first()) {
        if x.overlaps(*y) {
            return true;
        }
        if x.last < y.last {
            a = &a[1..];
        } else {
            b = &b[1..];
        }
    }
    false
}
