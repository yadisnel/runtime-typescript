//! The order in which modules run.

use std::collections::HashSet;

/// Modules in the order of ECMAScript: each one after those it imports, in the order in which it imports them. In a
/// circle, the module that something reaches first runs last.
#[derive(Clone, Debug, Default)]
pub struct Order {
    seen: HashSet<usize>,
    modules: Vec<usize>,
}

impl Order {
    /// Adds the module `from`, after those that it leads to and are not there. `imports` gives those that one imports, in
    /// the order of its text.
    pub fn add(&mut self, from: usize, imports: &dyn Fn(usize) -> Vec<usize>) {
        if !self.seen.insert(from) {
            return;
        }
        let mut open = vec![(from, imports(from).into_iter())];
        while let Some((module, rest)) = open.last_mut() {
            if let Some(next) = rest.find(|next| self.seen.insert(*next)) {
                open.push((next, imports(next).into_iter()));
            } else {
                self.modules.push(*module);
                open.pop();
            }
        }
    }

    /// The modules added so far, the first one to run first.
    #[must_use]
    pub fn modules(&self) -> &[usize] {
        &self.modules
    }
}
