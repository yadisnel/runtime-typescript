//! Dead code (008 FR-010): what is left of the program once every call is resolved. A method only a call of another
//! class's method named the same way kept is gone, and so are the functions, classes, bindings and string literals
//! only it used.

use std::collections::BTreeSet;

use rtc_types::ir::SymbolId;

use crate::devirt::Targets;
use crate::model::{ClassId, FunctionId, Model};
use crate::reach::{Reach, Receivers, reach_resolved};

/// The parts of the program that go into the executable.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Live {
    /// The functions, methods and constructors.
    pub functions: BTreeSet<FunctionId>,
    /// The classes; one of `instantiated` has instances, the rest only statics or subclasses.
    pub classes: BTreeSet<ClassId>,
    /// The classes with instances of their own.
    pub instantiated: BTreeSet<ClassId>,
    /// The module bindings, functions and classes included.
    pub bindings: BTreeSet<SymbolId>,
    /// The text of the string literals.
    pub strings: BTreeSet<String>,
    /// Whether it reads properties by names that only the running program knows.
    pub reads_by_name: bool,
}

/// What the program of `model` needs, with the calls resolved as in `targets`. `exports` are names other code
/// calls, each a file and an exported name.
#[must_use]
pub fn live(model: &Model<'_>, exports: &[(usize, String)], targets: &Targets) -> Live {
    let Reach { functions, classes, instantiated, bindings, reads_by_name } =
        reach_resolved(model, exports, Receivers::Types, Some(&targets.members));
    let initializers = model.binding_uses.iter().filter(|(symbol, _)| bindings.contains(symbol)).map(|(_, u)| u);
    let uses = functions.iter().map(|id| &model.uses[*id]).chain(initializers);
    let strings = uses.flat_map(|u| u.strings.iter().map(|(_, text)| text.clone())).collect();
    let bindings = bindings.into_iter().filter(|symbol| model.is_global(*symbol)).collect();
    Live { functions, classes, instantiated, bindings, strings, reads_by_name }
}
