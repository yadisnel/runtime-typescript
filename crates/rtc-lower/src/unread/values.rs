//! What is known of each value of a function, by its number.

use rtc_ir::{Function, Value};

/// One `T` for each value of a function.
pub(super) struct Values<T>(Vec<T>);

impl<T: Clone + Default> Values<T> {
    /// The default for each value of `function`.
    pub fn new(function: &Function) -> Self {
        let params = function.params.iter().chain(function.blocks.iter().flat_map(|block| &block.params));
        let results = function.blocks.iter().flat_map(|block| &block.insts).filter_map(|inst| inst.result);
        let last = params.map(|param| param.value.0).chain(results.map(|value| value.0)).max();
        Self(vec![T::default(); last.map_or(0, |last| last as usize + 1)])
    }

    pub fn of(&self, value: Value) -> &T {
        &self.0[value.0 as usize]
    }

    pub fn of_mut(&mut self, value: Value) -> &mut T {
        &mut self.0[value.0 as usize]
    }

    /// What is known of `one`, to read, and of `other`, to change; none when they are the same value.
    pub fn both(&mut self, one: Value, other: Value) -> Option<(&T, &mut T)> {
        let [one, other] = self.0.get_disjoint_mut([one.0 as usize, other.0 as usize]).ok()?;
        Some((one, other))
    }
}
