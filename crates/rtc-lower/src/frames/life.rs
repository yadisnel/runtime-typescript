//! The values that a function still reads at each place.

use std::collections::BTreeSet;

use rtc_ir::{Function, Inst, Value};

use super::names::Place;
use crate::async_sm::{entering, live_values};

/// The values that each block of a function needs.
#[derive(Debug)]
pub(super) struct Life(Vec<BTreeSet<Value>>);

impl Life {
    pub fn new(function: &Function) -> Self {
        Self(live_values(function))
    }

    /// Gives `look` each place of `block`, from the last one to the first one, with the values that its instruction, or one
    /// after it, reads and that are defined before it.
    pub fn backwards(&self, function: &Function, block: usize, mut look: impl FnMut(Place, &Inst, &BTreeSet<Value>)) {
        let mut now = BTreeSet::new();
        for (position, inst) in function.blocks[block].insts.iter().enumerate().rev() {
            if let Some(value) = inst.result {
                now.remove(&value);
            }
            now.extend(inst.op.operands());
            now.extend(inst.all_edges().into_iter().flat_map(|edge| entering(&self.0, edge)));
            look((block, position), inst, &now);
        }
    }
}
