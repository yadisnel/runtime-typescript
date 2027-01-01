//! What tells apart the calls of the function values that one object holds. A function gives an error to one of them
//! and an output to another; when no value may be both, the call of the first never runs the second, though the graph
//! has one node for all that the object holds.

use std::collections::{BTreeMap, BTreeSet};

use rtc_swc::ast::Pat;
use rtc_types::intern::{Interner, TypeId};

use crate::escape::facts::Facts;
use crate::escape::ops::{Flow, Op};
use crate::model::{FunctionId, Model, Param};
use crate::mono::Mono;
use crate::subst::{Env, apply, parameters};

/// What tells which functions a call of a value never runs. A function has the places of each form that it calls with,
/// so there are few, and almost every call of a program has the same one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Form {
    /// It gives no error first, so it never runs a function that takes only errors.
    #[default]
    Usual,
    /// It gives an error first, so it never runs a function that takes none.
    Errors,
    /// Nothing: it may run any of them.
    Any,
    /// The type of its first argument, which [`Forms::new`] reads.
    Taking(TypeId),
}

/// The functions that the calls of each form never run.
#[derive(Clone, Debug, Default)]
pub struct Forms {
    /// Those that take only errors.
    of_errors: BTreeSet<FunctionId>,
    /// Those that take no error that some call gives.
    of_others: BTreeSet<FunctionId>,
}

impl Forms {
    /// The forms of the calls of `flows`.
    pub fn new((model, mono): (&Model<'_>, &Mono), facts: &Facts, flows: &mut [Flow]) -> Self {
        let mut given = GivenTypes::new(mono);
        let taken = taken_by_values(model, &mut given, flows);
        let mut asked: BTreeMap<(FunctionId, TypeId), BTreeSet<TypeId>> = BTreeMap::new();
        for (id, flow) in flows.iter().enumerate() {
            for op in &flow.ops {
                if let Op::Call(call) = op
                    && let Form::Taking(ty) = call.form
                {
                    asked.entry((id, ty)).or_insert_with(|| given.of(id, ty));
                }
            }
        }
        let types = &given.types;
        let are_errors = |all: &BTreeSet<TypeId>| {
            !all.is_empty() && all.iter().all(|ty| facts.admits_only_errors((model, types), *ty))
        };
        let are_apart = |one: &BTreeSet<TypeId>, other: &BTreeSet<TypeId>| {
            one.iter().all(|one| other.iter().all(|other| facts.are_apart((model, types), *one, *other)))
        };
        let (errors, others): (Vec<_>, Vec<_>) = taken.iter().partition(|(taken, _)| are_errors(taken));
        let told: BTreeMap<&BTreeSet<TypeId>, Form> = asked
            .values()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .map(|given| {
                let form = if are_errors(given) {
                    Form::Errors
                } else if !given.is_empty() && errors.iter().all(|(taken, _)| are_apart(given, taken)) {
                    Form::Usual
                } else {
                    Form::Any
                };
                (given, form)
            })
            .collect();
        let given: BTreeSet<TypeId> =
            told.iter().filter(|(_, form)| **form == Form::Errors).flat_map(|(given, _)| *given).copied().collect();
        let functions = |all: Vec<(&BTreeSet<TypeId>, &BTreeSet<FunctionId>)>| {
            all.into_iter().flat_map(|(_, functions)| functions).copied().collect()
        };
        let others = others.into_iter().filter(|(taken, _)| are_apart(taken, &given)).collect();
        let forms = Self { of_errors: functions(errors), of_others: functions(others) };
        set_forms(flows, |id, ty| told[&asked[&(id, ty)]]);
        forms
    }

    /// Whether a call of `form` may run `function`.
    pub fn may_run(&self, form: Form, function: FunctionId) -> bool {
        match form {
            Form::Usual => !self.of_errors.contains(&function),
            Form::Errors => !self.of_others.contains(&function),
            Form::Any | Form::Taking(_) => true,
        }
    }
}

/// Gives each call of `flows` its form: the one that `told` says of the type that it gives first. One that gives
/// nothing gives no error.
fn set_forms(flows: &mut [Flow], told: impl Fn(FunctionId, TypeId) -> Form) {
    for (id, flow) in flows.iter_mut().enumerate() {
        for op in &mut flow.ops {
            let Op::Call(call) = op else { continue };
            call.form = match call.form {
                Form::Taking(ty) => told(id, ty),
                _ if call.arguments.is_empty() => Form::Usual,
                form => form,
            };
        }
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
