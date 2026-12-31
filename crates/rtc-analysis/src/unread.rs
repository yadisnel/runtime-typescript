//! The variables of a module that the program only writes to: no code that runs reads them, so an assignment to one keeps
//! nothing, and the lowering makes no code for it, since a pointer to an arena would stay in the variable after its
//! request. So a module may note something for functions that most programs do not call.

use std::collections::BTreeSet;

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
    let read: BTreeSet<SymbolId> = functions.chain(initializers.map(|(_, uses)| uses)).flat_map(read_by).collect();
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
            && !read.contains(symbol)
            && !exported.contains(symbol)
    };
    model.assigned.iter().copied().filter(is_unread).collect()
}

fn read_by<'u>(uses: &'u Uses<'_>) -> impl Iterator<Item = SymbolId> + 'u {
    let names = uses.names.iter().filter(|(_, how)| *how != NameUse::Written).map(|(symbol, _)| *symbol);
    names.chain(uses.components.iter().copied())
}
