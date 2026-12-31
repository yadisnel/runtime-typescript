//! What tells apart the calls of the function values that one object holds. A function gives an error to one of them and an
//! output to another; when no value may be both, the call of the first never runs the second, though the graph has one
//! node for all that the object holds.

use std::collections::{BTreeMap, BTreeSet};

use rtc_swc::ast::Pat;
use rtc_types::intern::TypeId;

use crate::compat::is_plain_object;
use crate::escape::facts::Facts;
use crate::escape::ops::{Flow, Op};
use crate::model::{FunctionId, Model, Param};

/// The type of the first argument of a call, when it tells which functions the call never runs. None for any other call.
pub type Form = Option<TypeId>;

/// The functions that the calls of each form never run.
#[derive(Clone, Debug, Default)]
pub struct Forms {
    others: BTreeMap<TypeId, BTreeSet<FunctionId>>,
}

impl Forms {
    /// The forms of the calls of `flows`, where each call gets the first type that leaves out the same functions as its
    /// own: a function has the places of each form that it calls with, so there are as few as possible.
    pub fn new(model: &Model<'_>, facts: &Facts, flows: &mut [Flow]) -> Self {
        let asked: BTreeSet<TypeId> = flows.iter().flat_map(forms_in).collect();
        let asked = asked.into_iter().filter(|ty| is_plain_object(&model.program.types, *ty));
        let taken = taken_by_values(model, flows);
        let mut first: BTreeMap<BTreeSet<FunctionId>, TypeId> = BTreeMap::new();
        let mut told: BTreeMap<TypeId, TypeId> = BTreeMap::new();
        for given in asked {
            let others = taken.iter().filter(|(ty, _)| facts.are_apart(model, given, **ty));
            let others: BTreeSet<FunctionId> = others.flat_map(|(_, functions)| functions).copied().collect();
            if !others.is_empty() {
                told.insert(given, *first.entry(others).or_insert(given));
            }
        }
        for op in flows.iter_mut().flat_map(|flow| &mut flow.ops) {
            if let Op::Call(call) = op {
                call.form = call.form.and_then(|ty| told.get(&ty).copied());
            }
        }
        Self { others: first.into_iter().map(|(others, ty)| (ty, others)).collect() }
    }

    /// Whether a call of `form` may run `function`.
    pub fn may_run(&self, form: Form, function: FunctionId) -> bool {
        form.and_then(|ty| self.others.get(&ty)).is_none_or(|others| !others.contains(&function))
    }
}

fn forms_in(flow: &Flow) -> impl Iterator<Item = TypeId> + '_ {
    flow.ops.iter().filter_map(|op| if let Op::Call(call) = op { call.form } else { None })
}

/// The functions that are values, by the type of their first parameter, when that is a type of objects.
fn taken_by_values(model: &Model<'_>, flows: &[Flow]) -> BTreeMap<TypeId, BTreeSet<FunctionId>> {
    let mut taken: BTreeMap<TypeId, BTreeSet<FunctionId>> = BTreeMap::new();
    for op in flows.iter().flat_map(|flow| &flow.ops) {
        if let Op::Function(_, id) = op
            && let Some(ty) = first_parameter(model, *id)
            && is_plain_object(&model.program.types, ty)
        {
            taken.entry(ty).or_default().insert(*id);
        }
    }
    taken
}

/// The type of the first parameter of `id`, when it is a name without a default.
fn first_parameter(model: &Model<'_>, id: FunctionId) -> Option<TypeId> {
    let info = &model.functions[id];
    let Some(Param::Pattern(Pat::Ident(name))) = info.params.first() else { return None };
    let symbol = model.declared(info.node.file, &name.id)?;
    Some(model.program.symbols[symbol].ty)
}
