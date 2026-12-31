//! The variables that are live at the start of each block of a body.

use std::collections::HashMap;

use crate::body::{Body, Draft, Item};

/// Some variables of a body, a bit each.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Vars(Vec<u64>);

const BITS: usize = u64::BITS as usize;

impl Vars {
    fn none_of(count: usize) -> Self {
        Self(vec![0; count.div_ceil(BITS)])
    }

    fn insert(&mut self, var: usize) {
        self.0[var / BITS] |= 1 << (var % BITS);
    }

    fn has(&self, var: usize) -> bool {
        self.0[var / BITS] & (1 << (var % BITS)) != 0
    }

    /// The variables, the lowest first.
    pub fn iter(&self) -> impl Iterator<Item = usize> {
        self.0.iter().enumerate().flat_map(|(at, word)| {
            let left = std::iter::successors(Some(*word), |word| Some(word & word.wrapping_sub(1)));
            left.take_while(|word| *word != 0).map(move |word| at * BITS + word.trailing_zeros() as usize)
        })
    }
}

/// What a block does with the variables.
struct Uses {
    /// Those that it reads before it gives them a value.
    read: Vars,
    /// The variables that it gives a value, in the order of the code.
    set: Vec<usize>,
    /// The blocks it goes to, each with how many of `set` are before the first edge there. A later edge asks for less.
    to: Vec<(usize, usize)>,
}

impl Uses {
    fn of(draft: &Draft, vars: usize) -> Self {
        let mut uses = Self { read: Vars::none_of(vars), set: Vec::new(), to: Vec::new() };
        let mut given = Vars::none_of(vars);
        let mut first: HashMap<usize, usize> = HashMap::new();
        for item in &draft.items {
            match item {
                Item::Get { var, .. } if !given.has(var.0) => uses.read.insert(var.0),
                Item::Get { .. } => {}
                Item::Set { var, .. } => {
                    given.insert(var.0);
                    uses.set.push(var.0);
                }
                Item::Inst(inst) => {
                    for edge in inst.all_edges() {
                        first.entry(edge.block.0 as usize).or_insert(uses.set.len());
                    }
                }
            }
        }
        uses.to = first.into_iter().collect();
        uses
    }

    /// Adds to `now` what the block lets the ones it goes to read, which `live` has for each block.
    fn pass(&self, live: &[Vars], now: &mut Vars) {
        for (to, before) in &self.to {
            let mut passed = live[*to].clone();
            for var in &self.set[..*before] {
                passed.0[var / BITS] &= !(1 << (var % BITS));
            }
            for (word, passed) in now.0.iter_mut().zip(passed.0) {
                *word |= passed;
            }
        }
    }
}

/// The variables each block reads, or lets a later block read, before it gives them a value. `order` has the blocks, each
/// after those that dominate it.
pub(super) fn live_at_start(body: &Body, order: &[usize]) -> Vec<Vars> {
    let vars = body.vars.len();
    let uses: Vec<Uses> = body.blocks.iter().map(|draft| Uses::of(draft, vars)).collect();
    let mut live: Vec<Vars> = uses.iter().map(|uses| uses.read.clone()).collect();
    let mut changed = true;
    while changed {
        changed = false;
        for &block in order.iter().rev() {
            let mut now = live[block].clone();
            uses[block].pass(&live, &mut now);
            if now != live[block] {
                live[block] = now;
                changed = true;
            }
        }
    }
    live
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_variables_are_given_from_the_lowest() {
        let mut vars = Vars::none_of(200);
        for var in [130, 0, 63, 64, 199] {
            vars.insert(var);
        }
        assert_eq!(vars.iter().collect::<Vec<_>>(), [0, 63, 64, 130, 199]);
        assert!(vars.has(64) && !vars.has(65));
    }
}
