//! What tells apart the calls of the function values that one object holds. A function gives an error to one of them and an
//! output to another; when no value may be both, the call of the first never runs the second, though the graph has one
//! node for all that the object holds.

use std::collections::{BTreeMap, BTreeSet};

use rtc_swc::ast::Pat;
use rtc_types::intern::{Interner, TypeId};

use crate::escape::facts::Facts;
use crate::escape::ops::{Flow, Op};
use crate::model::{FunctionId, Model, Param};
use crate::mono::Mono;
use crate::subst::{Env, apply, parameters};

/// What tells which functions a call of a value never runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Form {
    /// Nothing: it may run any of them.
    #[default]
    Any,
    /// The type of its first argument, which [`Forms::new`] reads.
    Taking(TypeId),
    /// The functions of a set, by its position in [`Forms`].
    Never(usize),
}

/// The functions that the calls of each form never run.
#[derive(Clone, Debug, Default)]
pub struct Forms {
    others: Vec<BTreeSet<FunctionId>>,
}

impl Forms {
    /// The forms of the calls of `flows`. Those that never run the same functions have one: a function has the places of
    /// each form that it calls with, so there are as few as possible.
    pub fn new((model, mono): (&Model<'_>, &Mono), facts: &Facts, flows: &mut [Flow]) -> Self {
        let mut given = GivenTypes::new(mono);
        let taken = taken_by_values(model, &mut given, flows);
        let mut apart: BTreeMap<TypeId, BTreeSet<FunctionId>> = BTreeMap::new();
        let mut sets: BTreeMap<BTreeSet<FunctionId>, usize> = BTreeMap::new();
        for (id, flow) in flows.iter_mut().enumerate() {
            for op in &mut flow.ops {
                let Op::Call(call) = op else { continue };
                let Form::Taking(ty) = call.form else { continue };
                let mut others: Option<BTreeSet<FunctionId>> = None;
                for ty in given.of(id, ty) {
                    let types = &given.types;
                    let own = apart.entry(ty).or_insert_with(|| {
                        let is_apart = |taken: &TypeId| facts.are_apart((model, types), ty, *taken);
                        let apart = taken.iter().filter(|(taken, _)| taken.iter().all(is_apart));
                        apart.flat_map(|(_, functions)| functions).copied().collect()
                    });
                    others = Some(others.map_or_else(|| own.clone(), |others| &others & own));
                }
                let next = sets.len();
                let others = others.filter(|others| !others.is_empty());
                call.form = others.map_or(Form::Any, |others| Form::Never(*sets.entry(others).or_insert(next)));
            }
        }
        let mut others = vec![BTreeSet::new(); sets.len()];
        for (set, at) in sets {
            others[at] = set;
        }
        Self { others }
    }

    /// Whether a call of `form` may run `function`.
    pub fn may_run(&self, form: Form, function: FunctionId) -> bool {
        !matches!(form, Form::Never(set) if self.others[set].contains(&function))
    }
}

/// The types that the program gives to the type parameters of its generic code.
struct GivenTypes<'m> {
    /// The type arguments in force in each function, one for each instantiation.
    arguments: BTreeMap<FunctionId, BTreeSet<&'m Env>>,
    /// The types of the program, and those that the type arguments make.
    types: Interner,
    /// What [`Self::of`] found.
    found: BTreeMap<(FunctionId, TypeId), BTreeSet<TypeId>>,
}

impl<'m> GivenTypes<'m> {
    fn new(mono: &'m Mono) -> Self {
        let mut arguments: BTreeMap<FunctionId, BTreeSet<&Env>> = BTreeMap::new();
        for instance in &mono.instances {
            arguments.entry(instance.function).or_default().insert(&instance.env);
        }
        Self { arguments, types: mono.types.clone(), found: BTreeMap::new() }
    }

    /// The types that `ty`, one of the code of `id`, is: more than one when it names a type parameter.
    fn of(&mut self, id: FunctionId, ty: TypeId) -> BTreeSet<TypeId> {
        if self.types.params_with(ty, |types| parameters(types, ty)).is_empty() {
            return BTreeSet::from([ty]);
        }
        if let Some(found) = self.found.get(&(id, ty)) {
            return found.clone();
        }
        let given = self.arguments.get(&id).into_iter().flatten();
        let found: BTreeSet<TypeId> = given.map(|env| apply(&mut self.types, ty, env)).collect();
        self.found.insert((id, ty), found.clone());
        found
    }
}

/// The functions that are values, by the types that their first parameter has in the program.
fn taken_by_values(
    model: &Model<'_>,
    given: &mut GivenTypes<'_>,
    flows: &[Flow],
) -> BTreeMap<BTreeSet<TypeId>, BTreeSet<FunctionId>> {
    let mut taken: BTreeMap<BTreeSet<TypeId>, BTreeSet<FunctionId>> = BTreeMap::new();
    for op in flows.iter().flat_map(|flow| &flow.ops) {
        if let Op::Function(_, id) = op
            && let Some(ty) = first_parameter(model, *id)
        {
            let types = given.of(*id, ty);
            // One without an instantiation says nothing of its types.
            if !types.is_empty() {
                taken.entry(types).or_default().insert(*id);
            }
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
