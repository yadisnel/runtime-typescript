//! The values that a function still reads at each place.

use std::collections::BTreeSet;

use rtc_ir::{Function, Value};

use super::names::Place;
use crate::async_sm::{entering, live_values};

/// The values that each block of a function needs.
#[derive(Debug)]
pub(super) struct Life(Vec<BTreeSet<Value>>);

impl Life {
    pub fn new(function: &Function) -> Self {
        Self(live_values(function))
    }

    /// The values that the instruction at `place`, or one after it, reads and that are defined before it.
    pub fn before(&self, function: &Function, (block, position): Place) -> BTreeSet<Value> {
        let mut now = BTreeSet::new();
        for inst in function.blocks[block].insts[position..].iter().rev() {
            if let Some(value) = inst.result {
                now.remove(&value);
            }
            now.extend(inst.op.operands());
            now.extend(inst.all_edges().into_iter().flat_map(|edge| entering(&self.0, edge)));
        }
        now
    }
}
