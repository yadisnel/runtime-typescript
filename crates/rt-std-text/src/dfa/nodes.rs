//! A pattern as nodes, each one with those after it in the order in which the engine of `RegExp` tries them.

use std::collections::HashSet;
use std::ops::RangeInclusive;

use rt_std_lang::regexp::{Assertion, Shape};

use super::classes::{Kind, holds};

/// The most nodes of a pattern, with its counted loops written out.
const MAX_NODES: usize = 1 << 13;

/// The loops whose turn has not read anything yet, by their depth.
type Turns = u64;

enum Node<'s> {
    /// Reads a character of a set.
    Read(&'s [RangeInclusive<u32>], usize),
    Split(usize, usize),
    /// Begins a turn of a loop that may read nothing.
    Enter(Turns, usize),
    /// Ends the turn, which is refused when it has read nothing.
    Leave(Turns, usize),
    Check(Assertion, usize),
    Match,
}

pub struct Nodes<'s> {
    all: Vec<Node<'s>>,
    pub first: usize,
    is_backward: bool,
}

/// What is reached without reading a character.
#[derive(Default)]
pub struct Reached<'s> {
    /// The sets that read the next character, each one with the node after it.
    pub reads: Vec<(&'s [RangeInclusive<u32>], usize)>,
    pub matches: bool,
}

impl<'s> Nodes<'s> {
    /// The nodes of a pattern, or of its text read from the end; none when they are too many.
    pub fn of(shape: &'s Shape, is_backward: bool) -> Option<Self> {
        let mut nodes = Self { all: vec![Node::Match], first: 0, is_backward };
        nodes.first = nodes.shape(shape, 0, 0)?;
        Some(nodes)
    }

    fn add(&mut self, node: Node<'s>) -> Option<usize> {
        self.all.push(node);
        (self.all.len() <= MAX_NODES).then(|| self.all.len() - 1)
    }

    /// Adds a part of the pattern before the node `next`, inside `depth` loops, and gives its first node.
    fn shape(&mut self, shape: &'s Shape, next: usize, depth: u32) -> Option<usize> {
        match shape {
            Shape::Chars(set) => self.add(Node::Read(set, next)),
            Shape::Assertion(assertion) => self.add(Node::Check(*assertion, next)),
            Shape::Cat(parts) if self.is_backward => {
                parts.iter().try_fold(next, |next, part| self.shape(part, next, depth))
            }
            Shape::Cat(parts) => parts.iter().rev().try_fold(next, |next, part| self.shape(part, next, depth)),
            Shape::Alt(parts) => {
                let (last, others) = parts.split_last()?;
                let last = self.shape(last, next, depth)?;
                others.iter().rev().try_fold(last, |other, part| {
                    let part = self.shape(part, next, depth)?;
                    self.add(Node::Split(part, other))
                })
            }
            Shape::Repeat { body, min, max, greedy } => {
                let rest = match max {
                    None => self.endless(body, *greedy, next, depth)?,
                    Some(max) => self.optional(body, max.saturating_sub(*min), *greedy, next, depth)?,
                };
                self.times(body, *min, rest, depth)
            }
        }
    }

    /// The turns that a loop has to have.
    fn times(&mut self, body: &'s Shape, turns: usize, next: usize, depth: u32) -> Option<usize> {
        let mut first = next;
        for _ in 0..turns {
            let turn = self.shape(body, first, depth)?;
            // The body is the empty text.
            if turn == first {
                break;
            }
            first = turn;
        }
        Some(first)
    }

    /// Up to some turns, each one only after the one before.
    fn optional(&mut self, body: &'s Shape, turns: usize, greedy: bool, next: usize, depth: u32) -> Option<usize> {
        (0..turns).try_fold(next, |after, _| {
            let turn = self.turn(body, after, depth)?;
            self.add(split(turn, next, greedy))
        })
    }

    fn endless(&mut self, body: &'s Shape, greedy: bool, next: usize, depth: u32) -> Option<usize> {
        let head = self.add(Node::Match)?;
        let turn = self.turn(body, head, depth)?;
        self.all[head] = split(turn, next, greedy);
        Some(head)
    }

    /// A turn over the minimum.
    fn turn(&mut self, body: &'s Shape, next: usize, depth: u32) -> Option<usize> {
        if !may_be_empty(body) {
            return self.shape(body, next, depth);
        }
        let turns = (depth < Turns::BITS).then(|| 1 << depth)?;
        let leave = self.add(Node::Leave(turns, next))?;
        let body = self.shape(body, leave, depth + 1)?;
        self.add(Node::Enter(turns, body))
    }

    /// What `nodes` reach between two characters, in order. With `first_only` the nodes after a match are left out, as
    /// the engine never tries them. None when it takes more than `budget` steps.
    pub fn reach(
        &self,
        nodes: impl Iterator<Item = usize>,
        (before, after): (Kind, Kind),
        first_only: bool,
        budget: &mut usize,
    ) -> Option<Reached<'s>> {
        let (left, right) = if self.is_backward { (after, before) } else { (before, after) };
        let mut reached = Reached::default();
        let (mut seen, mut read) = (HashSet::new(), HashSet::new());
        for node in nodes {
            let mut to_visit: Vec<(usize, Turns)> = vec![(node, 0)];
            while let Some((node, turns)) = to_visit.pop() {
                *budget = budget.checked_sub(1)?;
                if !seen.insert((node, turns)) {
                    continue;
                }
                match self.all[node] {
                    Node::Read(set, next) => {
                        if read.insert(node) {
                            reached.reads.push((set, next));
                        }
                    }
                    Node::Split(one, other) => to_visit.extend([(other, turns), (one, turns)]),
                    Node::Enter(turn, next) => to_visit.push((next, turns | turn)),
                    Node::Leave(turn, next) => to_visit.extend((turns & turn == 0).then_some((next, turns))),
                    Node::Check(assertion, next) => {
                        to_visit.extend(holds(assertion, left, right).then_some((next, turns)));
                    }
                    Node::Match => {
                        reached.matches = true;
                        if first_only {
                            return Some(reached);
                        }
                    }
                }
            }
        }
        Some(reached)
    }
}

const fn split(turn: usize, next: usize, greedy: bool) -> Node<'static> {
    if greedy { Node::Split(turn, next) } else { Node::Split(next, turn) }
}

/// Whether a part can match without reading a character.
fn may_be_empty(shape: &Shape) -> bool {
    match shape {
        Shape::Chars(_) => false,
        Shape::Assertion(_) => true,
        Shape::Cat(parts) => parts.iter().all(may_be_empty),
        Shape::Alt(parts) => parts.iter().any(may_be_empty),
        Shape::Repeat { body, min, .. } => *min == 0 || may_be_empty(body),
    }
}
