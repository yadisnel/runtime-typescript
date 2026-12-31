//! Conditional types: `A extends B ? X : Y` is worked out once what it compares is known, member by member
//! when `A` is a type parameter that stands for a union. Until then it waits (`waiting_places.rs`).

use rtc_swc::ast::{TsConditionalType, TsLit, TsType, TsTypeParam};

use crate::binder::Checker;
use crate::indexed_types::Bounds;
use crate::intern::{Type, TypeId, well_known};
use crate::spread_tuples::ElementKind;
use crate::tuples::element_kind;
use crate::waiting_places::names_in;

/// How the types found for the `infer` of a conditional type, or for the type parameters of a call, go together.
#[derive(Clone, Debug, Default)]
pub(crate) struct Found {
    /// Whether what is being read is a parameter of a function, or of one that a parameter returns.
    pub(crate) in_parameter: bool,
    /// Whether it is inside a method, whose parameters fit either way.
    pub(crate) either_way: bool,
    /// The type parameters that only parameters have told of.
    by_parameters: Vec<u32>,
    /// What is told of each type parameter of the call being read.
    pub(crate) candidates: std::collections::HashMap<u32, crate::candidates::Candidates>,
}

impl Checker {
    /// Runs `read` on the types of parameters.
    pub(crate) fn of_parameters<R>(&mut self, read: impl FnOnce(&mut Self) -> R) -> R {
        self.declared.found.in_parameter = !self.declared.found.in_parameter;
        let result = read(self);
        self.declared.found.in_parameter = !self.declared.found.in_parameter;
        result
    }

    /// Adds `found` to what an `infer`, `param`, stands for: any of the types found, or, when only parameters tell of
    /// it, all of them at once.
    pub(crate) fn add_found(&mut self, param: u32, found: TypeId, map: &mut Vec<(u32, TypeId)>) {
        let in_parameter = self.declared.found.in_parameter;
        let by_parameters = self.declared.found.by_parameters.contains(&param);
        let Some((_, known)) = map.iter_mut().find(|(known, _)| *known == param) else {
            if in_parameter {
                self.declared.found.by_parameters.push(param);
            }
            return map.push((param, found));
        };
        match (in_parameter, by_parameters) {
            (true, true) => *known = self.types.intersect(&[*known, found]),
            (true, false) => {}
            (false, true) => {
                *known = found;
                self.declared.found.by_parameters.retain(|told| *told != param);
            }
            (false, false) => *known = self.types.union(&[*known, found]),
        }
    }

    /// `A extends B ? X : Y`, for each member of the union that a type parameter alone as `A` stands for.
    pub(crate) fn conditional_type(&mut self, conditional: &TsConditionalType) -> TypeId {
        let of_constraint = std::mem::take(&mut self.declared.places.of_constraint);
        let Some(name) = self.distributed_name(conditional) else {
            return self.conditional_once(conditional, of_constraint);
        };
        let bound = self.resolve(&conditional.check_type);
        let opened = self.opened(bound);
        let members = match self.types.get(opened) {
            Type::Union(_) => self.types.members_in_order(opened),
            Type::Boolean => [true, false].map(|value| self.types.intern(Type::BooleanLiteral(value))).to_vec(),
            Type::Never => return well_known::NEVER,
            _ => return self.conditional_once(conditional, of_constraint),
        };
        let results: Vec<TypeId> = members
            .into_iter()
            .map(|member| self.with_named_type(&name, member, |c| c.conditional_once(conditional, of_constraint)))
            .collect();
        self.types.union_in_order(&results)
    }

    /// The name of the type parameter that a conditional type compares alone, whose members it takes apart.
    fn distributed_name(&self, conditional: &TsConditionalType) -> Option<String> {
        self.parameter_name(&conditional.check_type)
    }

    /// The name of the type parameter that a conditional type compares, alone or in a tuple of its own that keeps it whole.
    fn compared_name(&self, conditional: &TsConditionalType) -> Option<String> {
        match (conditional.check_type.as_ref(), conditional.extends_type.as_ref()) {
            (TsType::TsTupleType(one), TsType::TsTupleType(other))
                if one.elem_types.len() == 1 && other.elem_types.len() == 1 =>
            {
                self.parameter_name(&one.elem_types[0].ty)
            }
            _ => self.distributed_name(conditional),
        }
    }

    /// The conditional type for what it compares, whole. `of_constraint` says that this is the constraint of a type
    /// parameter: a type that fits it may fit what it is compared with when the constraint does not, which gives both
    /// branches.
    fn conditional_once(&mut self, conditional: &TsConditionalType, of_constraint: bool) -> TypeId {
        let check = self.resolve(&conditional.check_type);
        if check == well_known::ERROR {
            return well_known::ERROR;
        }
        if self.waits_whole(check) {
            return self.waiting_here(&TsType::TsConditionalType(conditional.clone()));
        }
        let inferred = infer_params(&conditional.extends_type);
        let (extends, found) = self.compared_type(conditional, &inferred, check);
        if self.types.waits(extends) {
            return self.waiting_here(&TsType::TsConditionalType(conditional.clone()));
        }
        match self.compares(check, extends) {
            Some(true) => self.inferred_branch(conditional, &inferred, &found),
            Some(false) => {
                let is_nested = matches!(*conditional.false_type, TsType::TsConditionalType(_));
                self.declared.places.of_constraint = of_constraint && is_nested;
                let other = self.resolve(&conditional.false_type);
                self.declared.places.of_constraint = false;
                if !of_constraint || !self.may_fit(check, extends) {
                    return other;
                }
                let taken = self.inferred_branch(conditional, &inferred, &found);
                self.types.union(&[taken, other])
            }
            None => self.waiting_here(&TsType::TsConditionalType(conditional.clone())),
        }
    }

    /// What `source`, given for the conditional type `target` that waits, tells of `params`: what it tells of each branch.
    /// One that needs what an `infer` finds tells nothing.
    pub(crate) fn infer_branches(
        &mut self,
        target: TypeId,
        source: TypeId,
        params: &[u32],
        map: &mut Vec<(u32, TypeId)>,
    ) {
        let Type::Utility { name, args } = self.types.get(target).clone() else { return };
        if !self.opens(target, source, params) {
            return;
        }
        let branches = self.at_place(&name, &args, |checker, written| {
            let TsType::TsConditionalType(conditional) = written else { return Vec::new() };
            let taken = infer_params(&conditional.extends_type).is_empty().then_some(&conditional.true_type);
            let branches = taken.into_iter().chain([&conditional.false_type]);
            branches.map(|branch| checker.resolve(branch)).collect()
        });
        self.declared.inference_depth += 1;
        for branch in branches.unwrap_or_default() {
            if self.declared.found.in_parameter {
                // What a function takes says less than any value.
                self.infer_last(branch, source, params, map);
            } else {
                self.infer(branch, source, params, map);
            }
        }
        self.declared.inference_depth -= 1;
    }

    /// Whether some type may fit both `constraint` and `extends`, which the first does not fit: a member of `extends` does.
    fn may_fit(&mut self, constraint: TypeId, extends: TypeId) -> bool {
        self.types
            .members(extends)
            .into_iter()
            .any(|member| member != well_known::NEVER && self.compares(member, constraint) != Some(false))
    }

    /// Whether what a conditional type compares waits for a type parameter as a whole, or is a tuple with an element
    /// that does.
    fn waits_whole(&self, check: TypeId) -> bool {
        match self.types.get(check) {
            Type::Tuple { elements, .. } => elements.iter().any(|element| self.types.waits(*element)),
            _ => self.types.waits(check),
        }
    }

    /// What `extends` compares with, and what `check` gives for each `infer` in it.
    fn compared_type(
        &mut self,
        conditional: &TsConditionalType,
        inferred: &[TsTypeParam],
        check: TypeId,
    ) -> (TypeId, Vec<(u32, TypeId)>) {
        if inferred.is_empty() {
            return (self.resolve(&conditional.extends_type), Vec::new());
        }
        let ids: Vec<u32> = inferred.iter().map(|param| self.type_param_id(param)).collect();
        self.push_scope();
        for (param, id) in inferred.iter().zip(&ids) {
            self.type_params[*id as usize].is_const = true;
            self.type_params[*id as usize].is_infer = true;
            let ty = self.types.intern(Type::Param(*id));
            self.declare_type(&param.name.sym, ty);
        }
        let placed = placed_names(&conditional.extends_type);
        let is_in = |names: &[String], param: &TsTypeParam| names.iter().any(|name| **name == *param.name.sym);
        for (param, id) in inferred.iter().zip(&ids) {
            if let Some(constraint) = &param.constraint {
                let constraint = self.resolve(constraint);
                self.types.set_constraint(*id, constraint);
            } else if is_in(&placed.texts, param) {
                self.types.set_constraint(*id, well_known::STRING);
            } else if is_in(&placed.lists, param) {
                let list = self.types.intern(Type::Array { element: well_known::UNKNOWN, readonly: false });
                self.types.set_constraint(*id, list);
            }
        }
        let extends = self.resolve(&conditional.extends_type);
        self.pop_scope();
        let mut map = Vec::new();
        let outer = std::mem::take(&mut self.declared.found);
        self.infer(extends, check, &ids, &mut map);
        self.declared.found = outer;
        let found: Vec<(u32, TypeId)> = ids.iter().map(|id| (*id, self.inferred_type(*id, &map))).collect();
        let extends = self.types.substitute(extends, &found);
        (self.settle(extends), found)
    }

    /// What the `infer` of type parameter `id` stands for: what was found for it if its constraint takes it, or its
    /// constraint, `unknown` without one.
    fn inferred_type(&mut self, id: u32, map: &[(u32, TypeId)]) -> TypeId {
        let found = map.iter().find(|(param, _)| *param == id).map(|(_, ty)| *ty);
        let Some(constraint) = self.types.constraint(id) else { return found.unwrap_or(well_known::UNKNOWN) };
        let constraint = self.types.substitute(constraint, map);
        found.filter(|ty| self.would_fit(*ty, constraint)).unwrap_or(constraint)
    }

    /// The branch taken when the types compared fit, which reads what was inferred.
    fn inferred_branch(
        &mut self,
        conditional: &TsConditionalType,
        inferred: &[TsTypeParam],
        found: &[(u32, TypeId)],
    ) -> TypeId {
        if inferred.is_empty() {
            return self.resolve(&conditional.true_type);
        }
        let mut names = self.deferred_params.last().cloned().unwrap_or_default();
        names.extend(inferred.iter().map(|param| param.name.sym.to_string()));
        self.deferred_params.push(names);
        self.push_scope();
        for (param, (_, ty)) in inferred.iter().zip(found) {
            self.declare_type(&param.name.sym, *ty);
        }
        let result = self.resolve(&conditional.true_type);
        self.pop_scope();
        self.deferred_params.pop();
        result
    }

    /// Whether `check` fits `extends` whatever the type parameters inside them turn out to be; nothing when it depends
    /// on them.
    fn compares(&mut self, check: TypeId, extends: TypeId) -> Option<bool> {
        let mut params = self.types.every_param(check);
        params.extend(self.types.every_param(extends));
        if params.is_empty() {
            return Some(self.would_fit(check, extends));
        }
        let any: Vec<(u32, TypeId)> = params.iter().map(|param| (*param, well_known::ERROR)).collect();
        if !self.fits_with(check, extends, &any) {
            return Some(false);
        }
        let bare: Vec<(u32, TypeId)> = params.iter().map(|param| (*param, self.types.bare_param(*param))).collect();
        self.fits_with(check, extends, &bare).then_some(true)
    }

    fn fits_with(&mut self, check: TypeId, extends: TypeId, map: &[(u32, TypeId)]) -> bool {
        let [check, extends] = [check, extends].map(|ty| {
            let ty = self.types.substitute(ty, map);
            self.settle(ty)
        });
        self.would_fit(check, extends)
    }

    /// What is known of a conditional type that waits.
    pub(crate) fn conditional_bounds(&mut self, conditional: &TsConditionalType) -> Bounds {
        Bounds { read: self.conditional_read(conditional), write: self.conditional_write(conditional) }
    }

    /// What a value of a conditional type that waits is at least: what the constraint of the type parameter it compares
    /// gives, or else either branch.
    fn conditional_read(&mut self, conditional: &TsConditionalType) -> TypeId {
        let branches = self.either_branch(conditional);
        match self.conditional_of_constraint(conditional) {
            Some(given) if given != well_known::NEVER && !self.types.waits(given) => {
                // A branch that is the type compared says more of it than its constraint does.
                let is_param = |ty: &TypeId| self.types.conjuncts(*ty).iter().any(|m| self.is_parameter(*m));
                let names_it = self.types.members(branches).iter().any(is_param);
                if names_it { self.types.intersect(&[branches, given]) } else { given }
            }
            _ => branches,
        }
    }

    fn is_parameter(&self, ty: TypeId) -> bool {
        matches!(self.types.get(ty), Type::Param(_))
    }

    /// What a conditional type gives for the constraint of the type parameter it compares, if that is one with a constraint.
    fn conditional_of_constraint(&mut self, conditional: &TsConditionalType) -> Option<TypeId> {
        let name = self.distributed_name(conditional)?;
        let check = self.resolve(&conditional.check_type);
        let Type::Param(param) = *self.types.get(check) else { return None };
        let constraint = self.types.constraint(param)?;
        let constraint = self.read_as(constraint);
        Some(self.with_named_type(&name, constraint, |c| {
            c.declared.places.of_constraint = true;
            let given = c.conditional_type(conditional);
            c.declared.places.of_constraint = false;
            given
        }))
    }

    /// Either branch of a conditional type that waits.
    fn either_branch(&mut self, conditional: &TsConditionalType) -> TypeId {
        let name = self.distributed_name(conditional);
        let check = self.resolve(&conditional.check_type);
        let inferred = infer_params(&conditional.extends_type);
        let (extends, found) = self.compared_type(conditional, &inferred, well_known::ERROR);
        // The branch taken when the type fits reads it as one that does.
        let compared = self.compared_name(conditional).filter(|name| self.lookup_type(name).is_some());
        let (check, extends) = match (self.types.get(check), self.types.get(extends)) {
            (Type::Tuple { elements: one, .. }, Type::Tuple { elements: other, .. })
                if name.is_none() && one.len() == 1 && other.len() == 1 =>
            {
                (one[0], other[0])
            }
            _ => (check, extends),
        };
        let fitting = self.types.intersect(&[check, extends]);
        let taken = match &compared {
            Some(name) if !self.types.mentions_any(extends, &self.types.params_in(check)) => {
                self.with_named_type(name, fitting, |c| c.inferred_branch(conditional, &inferred, &found))
            }
            _ => self.inferred_branch(conditional, &inferred, &found),
        };
        let other = self.resolve(&conditional.false_type);
        if [taken, other].contains(&well_known::ERROR) { well_known::ERROR } else { self.types.union(&[taken, other]) }
    }

    /// What a value must be to fit a conditional type that waits: what both branches take, when neither depends on what
    /// it compares.
    fn conditional_write(&mut self, conditional: &TsConditionalType) -> TypeId {
        let depends = self
            .distributed_name(conditional)
            .is_some_and(|name| names_in(&[&conditional.true_type, &conditional.false_type]).contains(&name));
        if depends || !infer_params(&conditional.extends_type).is_empty() {
            return well_known::NEVER;
        }
        let branches = [&conditional.true_type, &conditional.false_type].map(|branch| self.resolve(branch));
        self.types.intersect(&branches)
    }
}

/// The names of the `infer` in `ty` whose place says what they are.
#[derive(Default)]
struct PlacedNames {
    /// Those that are a part of a template literal type.
    texts: Vec<String>,
    /// Those that a tuple type spreads.
    lists: Vec<String>,
}

fn placed_names(ty: &TsType) -> PlacedNames {
    fn name_of(ty: &TsType) -> Option<String> {
        match ty {
            TsType::TsInferType(infer) => Some(infer.type_param.name.sym.to_string()),
            TsType::TsParenthesizedType(inner) => name_of(&inner.type_ann),
            _ => None,
        }
    }
    struct Finder(PlacedNames);
    impl<'a> crate::walk::Visit<'a> for Finder {
        fn ts_type(&mut self, ty: &'a TsType) {
            match ty {
                TsType::TsLitType(literal) => {
                    if let TsLit::Tpl(template) = &literal.lit {
                        self.0.texts.extend(template.types.iter().filter_map(|part| name_of(part)));
                    }
                }
                TsType::TsTupleType(tuple) => {
                    let spread =
                        tuple.elem_types.iter().map(element_kind).filter(|(kind, _)| *kind == ElementKind::Spread);
                    self.0.lists.extend(spread.filter_map(|(_, ty)| name_of(ty)));
                }
                _ => {}
            }
            crate::walk::walk_type(self, ty);
        }
    }
    let mut finder = Finder(PlacedNames::default());
    crate::walk::Visit::ts_type(&mut finder, ty);
    finder.0
}

/// The type parameters an `extends` side declares with `infer`, outside nested conditional types, each name once.
fn infer_params(ty: &TsType) -> Vec<TsTypeParam> {
    struct Finder(Vec<TsTypeParam>);
    impl<'a> crate::walk::Visit<'a> for Finder {
        fn ts_type(&mut self, ty: &'a TsType) {
            match ty {
                TsType::TsInferType(infer) => self.0.push(infer.type_param.clone()),
                TsType::TsConditionalType(_) => {}
                _ => crate::walk::walk_type(self, ty),
            }
        }
    }
    let mut finder = Finder(Vec::new());
    crate::walk::Visit::ts_type(&mut finder, ty);
    finder.0
}
