//! The variables of a module that the program only writes to: no code that runs reads them, so an assignment to one keeps
//! nothing, and the lowering makes no code for it, since a pointer to an arena would stay in the variable after its
//! request. So a module may note something for functions that most programs do not call, and give the variable its old
//! value back when they are done: a value that is read only to be written back is not read.

use std::collections::{BTreeMap, BTreeSet};

use rt_names::STD_MODULE_PREFIX;
use rtc_types::ir::SymbolId;

use crate::model::Model;
use crate::reach::Reach;
use crate::uses::{NameUse, Uses};

/// The bindings of the modules that something assigns and no code that `reach` runs reads. One that its module exports is
/// not here, since others read it by other names, and with a `debugger` only those of the library are.
#[must_use]
pub fn find(model: &Model<'_>, reach: &Reach, debugger: bool) -> BTreeSet<SymbolId> {
    let functions = reach.functions.iter().map(|id| &model.uses[*id]);
    let initializers = model.binding_uses.iter().filter(|(symbol, _)| reach.bindings.contains(symbol));
    let reads = Reads::of(functions.chain(initializers.map(|(_, uses)| uses)));
    let modules = &model.program.modules;
    let exported: BTreeSet<SymbolId> =
        modules.iter().flat_map(|module| module.export_symbols.iter().map(|(_, symbol)| *symbol)).collect();
    let is_of_library = |symbol: &SymbolId| {
        let module = model.program.module(model.program.symbols[*symbol].file);
        module.is_some_and(|module| module.name.starts_with(STD_MODULE_PREFIX))
    };
    let is_unread = |symbol: &SymbolId| {
        model.is_global(*symbol)
            && (!debugger || is_of_library(symbol))
            && !model.updated.contains(symbol)
            && !reads.is_read(model, *symbol)
            && !exported.contains(symbol)
    };
    model.assigned.iter().copied().filter(is_unread).collect()
}

/// What reads each binding.
#[derive(Default)]
struct Reads {
    /// How many times each one is read.
    all: BTreeMap<SymbolId, usize>,
    /// The bindings that each one is copied to, once for each copy.
    copies: BTreeMap<SymbolId, Vec<SymbolId>>,
}

impl Reads {
    fn of<'u, 'p: 'u>(all: impl Iterator<Item = &'u Uses<'p>>) -> Self {
        let mut reads = Self::default();
        for uses in all {
            let names = uses.names.iter().filter(|(_, how)| *how != NameUse::Written).map(|(symbol, _)| *symbol);
            for symbol in names.chain(uses.components.iter().copied()) {
                *reads.all.entry(symbol).or_default() += 1;
            }
            for (from, to) in &uses.copies {
                reads.copies.entry(*from).or_default().push(*to);
            }
        }
        reads
    }

    /// Whether something reads `symbol` for more than to give it its value back.
    fn is_read(&self, model: &Model<'_>, symbol: SymbolId) -> bool {
        let kept = self.copied(symbol).filter(|to| self.only_gives_back(model, *to, symbol)).count();
        self.times(symbol) > kept
    }

    /// Whether `old` is a constant of a function that is only read to assign it to `symbol`.
    fn only_gives_back(&self, model: &Model<'_>, old: SymbolId, symbol: SymbolId) -> bool {
        let given_back = self.copied(old).filter(|to| *to == symbol).count();
        !model.is_global(old) && !model.is_assigned(old) && self.times(old) == given_back
    }

    fn times(&self, symbol: SymbolId) -> usize {
        self.all.get(&symbol).copied().unwrap_or_default()
    }

    fn copied(&self, symbol: SymbolId) -> impl Iterator<Item = SymbolId> {
        self.copies.get(&symbol).into_iter().flatten().copied()
    }
}
