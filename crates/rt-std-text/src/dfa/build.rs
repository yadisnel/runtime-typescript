//! The tables of the automata of a pattern: each state is the list of the places of the pattern where the engine of
//! `RegExp` would be after some text, in the order in which it would try them.

use std::collections::HashMap;

use rt_std_lang::regexp::{Flags, Invalid, Shape, shape};

use super::classes::{Classes, Kind};
use super::nodes::Nodes;
use super::{MATCH, MATCH_FIRST, MATCH_SECOND, POINTS, STICKY};

/// The most cells of an automaton: 256 KiB.
const MAX_CELLS: usize = 1 << 16;
/// The most cells of the pairs of bytes: 64 KiB.
const MAX_PAIR_CELLS: usize = 1 << 14;
/// The most steps to build an automaton.
const MAX_STEPS: usize = 1 << 22;

/// The tables of the automata of `new RegExp(source, flags)`. None when the pattern needs the engine that goes back: it
/// has a lookaround or a reference to a group, or its automata would be too large.
///
/// # Errors
///
/// [`Invalid`] when `flags` or `source` is not valid.
pub fn compile(source: &[u8], flags: &[u8]) -> Result<Option<Vec<u8>>, Invalid> {
    let (flags, shape) = shape(source, flags)?;
    Ok(shape.and_then(|shape| tables(&shape, flags)))
}

fn tables(shape: &Shape, flags: Flags) -> Option<Vec<u8>> {
    let is_sticky = flags.has(Flags::STICKY);
    let classes = Classes::of(shape)?;
    let forward = Automaton::of(&Nodes::of(shape, false)?, &classes, Search { first_only: true, seeks: !is_sticky })?;
    let backward = if is_sticky {
        Automaton::none(&classes)
    } else {
        Automaton::of(&Nodes::of(shape, true)?, &classes, Search { first_only: false, seeks: false })?
    };
    let points = if flags.by_code_points() { POINTS } else { 0 };
    let pairs = forward.pairs(classes.kinds.len())?;
    let sizes = [classes.kinds.len(), classes.ranges.len(), forward.cells.len(), backward.cells.len(), pairs.len()];
    let sizes = sizes.iter().map(|size| u32::try_from(*size)).collect::<Result<Vec<_>, _>>().ok()?;
    let header = [points | if is_sticky { STICKY } else { 0 }].into_iter().chain(sizes);
    let edge = u8::try_from(classes.kinds.len() - 1).ok()?;
    let bytes = (0..=u8::MAX).map(|byte| if byte.is_ascii() { classes.class(byte.into()) } else { edge });
    let ranges = classes.ranges.iter().flat_map(|(first, class)| [*first, u32::from(*class)]);
    let words = forward.starts.iter().chain(&backward.starts).copied().chain(ranges);
    let words = words.chain(forward.cells.iter().chain(&backward.cells).chain(&pairs).copied());
    Some(header.flat_map(u32::to_le_bytes).chain(bytes).chain(words.flat_map(u32::to_le_bytes)).collect())
}

#[derive(Clone, Copy)]
struct Search {
    /// The match is the first one that the engine would try, not the longest one.
    first_only: bool,
    /// The match may begin later in the text.
    seeks: bool,
}

#[derive(Clone, PartialEq, Eq, Hash, Default)]
struct State {
    nodes: Vec<usize>,
    /// The kind of the character before.
    before: Kind,
    /// Whether a match may still begin.
    seeks: bool,
}

#[derive(Default)]
struct States {
    all: Vec<State>,
    known: HashMap<State, usize>,
}

impl States {
    fn place(&mut self, mut state: State) -> usize {
        // From no node, nothing matches.
        if state.nodes.is_empty() && !state.seeks {
            state.before = 0;
        }
        *self.known.entry(state).or_insert_with_key(|state| {
            self.all.push(state.clone());
            self.all.len() - 1
        })
    }
}

struct Automaton {
    /// The first state after a character of each class.
    starts: Vec<u32>,
    cells: Vec<u32>,
}

impl Automaton {
    /// An automaton that nobody runs.
    fn none(classes: &Classes<'_>) -> Self {
        Self { starts: vec![0; classes.kinds.len()], cells: Vec::new() }
    }

    fn of(nodes: &Nodes<'_>, classes: &Classes<'_>, search: Search) -> Option<Self> {
        let width = classes.kinds.len();
        let cell = |state: usize| u32::try_from(state * width).ok();
        let mut states = States::default();
        states.place(State::default());
        let starts = classes.kinds.iter().map(|kind| {
            let first = if search.seeks { Vec::new() } else { vec![nodes.first] };
            cell(states.place(State { nodes: first, before: *kind, seeks: search.seeks }))
        });
        let starts = starts.collect::<Option<_>>()?;
        let mut cells = Vec::new();
        let mut budget = MAX_STEPS;
        while let Some(state) = states.all.get(cells.len() / width).cloned() {
            if cells.len() + width > MAX_CELLS {
                return None;
            }
            for (matches, next) in after(nodes, classes, &state, search.first_only, &mut budget)? {
                let next = states.place(next);
                cells.push(cell(next)? << 1 | if matches { MATCH } else { 0 });
            }
        }
        Some(Self { starts, cells })
    }

    /// The cells by pairs of characters; empty when they are too many. A row of them is `width` times as long as one of
    /// `cells`, and so is the place of a state.
    fn pairs(&self, width: usize) -> Option<Vec<u32>> {
        if self.cells.len() * width > MAX_PAIR_CELLS {
            return Some(Vec::new());
        }
        let row = |cell: u32| self.cells.get((cell >> 1) as usize..)?.get(..width);
        let mut pairs = Vec::with_capacity(self.cells.len() * width);
        for first in &self.cells {
            let before_first = if first & MATCH == 0 { 0 } else { MATCH_FIRST };
            for second in row(*first)? {
                let before_second = if second & MATCH == 0 { 0 } else { MATCH_SECOND };
                let next = (second >> 1) * u32::try_from(width).ok()?;
                pairs.push(before_first | before_second | next);
            }
        }
        Some(pairs)
    }
}

/// For each class of the next character, whether the text matches before it and the state after it.
fn after(
    nodes: &Nodes<'_>,
    classes: &Classes<'_>,
    state: &State,
    first_only: bool,
    budget: &mut usize,
) -> Option<Vec<(bool, State)>> {
    let mut by_kind = HashMap::new();
    let edge = classes.kinds.len() - 1;
    let row = classes.kinds.iter().enumerate().map(|(class, kind)| {
        if !by_kind.contains_key(kind) {
            let starts = state.nodes.iter().copied().chain(state.seeks.then_some(nodes.first));
            by_kind.insert(*kind, nodes.reach(starts, (state.before, *kind), first_only, budget)?);
        }
        let reached = &by_kind[kind];
        if class == edge {
            return Some((reached.matches, State::default()));
        }
        let mut next = Vec::new();
        for (set, node) in &reached.reads {
            *budget = budget.checked_sub(1)?;
            if classes.has(set, class) {
                next.push(*node);
            }
        }
        if first_only {
            let mut seen = std::collections::HashSet::new();
            next.retain(|node| seen.insert(*node));
        } else {
            next.sort_unstable();
            next.dedup();
        }
        Some((reached.matches, State { nodes: next, before: *kind, seeks: state.seeks && !reached.matches }))
    });
    row.collect()
}
