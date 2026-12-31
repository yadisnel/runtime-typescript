//! Generic functions given where a function is expected: `values.map(same)` takes the type arguments of
//! `same` from the parameters expected of it, and `pipe(listed, same)`, which settles none, makes a generic function.

use rtc_swc::ast::Expr;
use rtc_swc::common::Spanned;

use crate::binder::Checker;
use crate::intern::{ABSTRACT_CONSTRUCT_KEY, CONSTRUCT_KEY, Signature, Type, TypeId, well_known};

/// What inference knows of type parameters: the type of each one told of.
type Inferences = Vec<(u32, TypeId)>;

impl Checker {
    /// The signature of a type that is one function without properties; `null` and `undefined` beside it are left out.
    pub(crate) fn lone_function(&mut self, ty: TypeId) -> Option<Signature> {
        let ty = self.types.expand(ty);
        let ty = self.without(ty, &[well_known::NULL, well_known::UNDEFINED]);
        let ty = self.types.expand(ty);
        match self.types.get(ty) {
            Type::Object { properties, calls } if properties.is_empty() && calls.len() == 1 => Some(calls[0].clone()),
            _ => None,
        }
    }

    /// The generic function an argument of type `ty` is, and the one that is not generic expected of it.
    fn generic_given(&mut self, ty: TypeId, expected: TypeId) -> Option<(Signature, Signature)> {
        let given = self.lone_function(ty).filter(|s| !s.type_params.is_empty())?;
        let expected = self.lone_function(expected).filter(|s| s.type_params.is_empty())?;
        Some((given, expected))
    }

    /// The constructor of the generic class that a value of type `ty` is, and the one that is not generic expected of it.
    fn generic_class_given(&mut self, ty: TypeId, expected: TypeId) -> Option<(Signature, Signature)> {
        let Type::Class(class) = *self.types.get(ty) else { return None };
        let given = self.classes[class as usize].constructs();
        let [given] = given.as_slice() else { return None };
        let expected = self.types.expand(expected);
        let expected = self.without(expected, &[well_known::NULL, well_known::UNDEFINED]);
        let expected = self.types.expand(expected);
        let keys = [CONSTRUCT_KEY, ABSTRACT_CONSTRUCT_KEY];
        let expected = keys.iter().find_map(|key| self.own_property(expected, key))?;
        let expected = self.lone_function(expected).filter(|s| s.type_params.is_empty())?;
        (!given.type_params.is_empty()).then(|| (given.clone(), expected))
    }

    /// Whether inference into a parameter of type `expected` waits for what the other arguments tell.
    pub(crate) fn waits_for_context(&mut self, ty: TypeId, expected: TypeId) -> bool {
        self.generic_given(ty, expected).is_some()
    }

    /// Adds to `map` what a generic function of type `ty`, given where `signature` expects `expected`, tells of the type
    /// parameters of `signature`: it is read with the type arguments that what `map` already knows gives it.
    pub(crate) fn infer_from_generic(
        &mut self,
        signature: &Signature,
        (expected, ty): (TypeId, TypeId),
        map: &mut Inferences,
    ) {
        let Some((given, asked)) = self.generic_given(ty, expected) else { return };
        let candidates = self.declared.found.candidates.clone();
        if self.compose(signature, &given, expected, map) {
            return;
        }
        self.declared.found.candidates = candidates;
        let mut known = map.clone();
        for param in &signature.type_params {
            if known.iter().all(|(told, _)| told != param) {
                known.push((*param, self.types.constraint(*param).unwrap_or(well_known::UNKNOWN)));
            }
        }
        let context = self.types.substitute(expected, &known);
        let Some(context) = self.lone_function(context) else { return };
        let told = self.told_by_parameters(&given, &context);
        let arguments = self.with_constraints(&given, &told);
        let read = self.types.substitute_signature(&Signature { type_params: Vec::new(), ..given }, &arguments);
        let read = self.types.intern(Type::Object { properties: Vec::new(), calls: vec![read] });
        // The function is made for the parameters asked of it, so what is known of those by then is settled.
        let is_settled = |c: &Self, param: u32| {
            map.iter().any(|(told, _)| *told == param)
                && asked.params.iter().any(|p| c.types.mentions_any(p.ty, &[param]))
        };
        let open: Vec<u32> = signature.type_params.iter().copied().filter(|p| !is_settled(self, *p)).collect();
        self.infer(expected, read, &open, map);
    }

    /// What the parameters of `context` tell of the type parameters of `given`.
    fn told_by_parameters(&mut self, given: &Signature, context: &Signature) -> Inferences {
        let mut told = Vec::new();
        self.infer_params(&given.params, context, &given.type_params, &mut told);
        told
    }

    /// The type arguments of `given`: what is `told` of each, or its constraint.
    fn with_constraints(&mut self, given: &Signature, told: &Inferences) -> Inferences {
        let mut arguments: Inferences = Vec::new();
        for param in &given.type_params {
            let constraint = self.types.constraint(*param).map(|c| self.types.substitute(c, &arguments));
            let own = told.iter().find(|(p, _)| p == param).map(|(_, ty)| *ty);
            let own = own.filter(|ty| constraint.is_none_or(|c| self.assignable(*ty, c)));
            arguments.push((*param, own.or(constraint).unwrap_or(well_known::UNKNOWN)));
        }
        arguments
    }

    /// Whether the generic function `given` keeps its type parameters: the call of `signature` returns a function, not
    /// everything is known of its type parameters, and what `given` tells is all new. The function returned takes them.
    fn compose(&mut self, signature: &Signature, given: &Signature, expected: TypeId, map: &mut Inferences) -> bool {
        let returns_function = self.lone_function(signature.ret).is_some_and(|s| s.type_params.is_empty());
        let settled = signature.type_params.iter().all(|param| map.iter().any(|(told, _)| told == param));
        if !returns_function || settled {
            return false;
        }
        // What a function took for its parameters may name them since the same function was composed before.
        let taken = |checker: &Self, param: u32| {
            let others = map.iter().filter(|told| !checker.declared.fixed.contains(told));
            checker.declared.composed.contains(&param)
                || others.map(|(_, ty)| *ty).any(|ty| checker.types.mentions_any(ty, &[param]))
        };
        // The same function given twice has type parameters of its own each time.
        let own: Vec<u32> = given
            .type_params
            .iter()
            .map(|param| if taken(self, *param) { self.types.renamed_param(*param, &[expected]) } else { *param })
            .collect();
        let renamed: Inferences =
            given.type_params.iter().copied().zip(own.iter().map(|p| self.types.intern(Type::Param(*p)))).collect();
        let read = Signature { type_params: Vec::new(), ..given.clone() };
        let read = self.types.substitute_signature(&read, &renamed);
        let read = self.types.intern(Type::Object { properties: Vec::new(), calls: vec![read] });
        let mut told = Vec::new();
        self.infer(expected, read, &signature.type_params, &mut told);
        if told.is_empty() || told.iter().any(|(param, _)| map.iter().any(|(known, _)| known == param)) {
            return false;
        }
        map.extend(told);
        self.declared.composed.extend(own);
        true
    }

    /// The type a call returns, generic in the type parameters its arguments left open.
    pub(crate) fn composed_result(&mut self, ret: TypeId, open: Vec<u32>) -> TypeId {
        let Some(function) = self.lone_function(ret).filter(|_| !open.is_empty()) else { return ret };
        self.types
            .intern(Type::Object { properties: Vec::new(), calls: vec![Signature { type_params: open, ..function }] })
    }

    /// The type parameters of `signature` that type the parameters without a type of the function given as its argument
    /// `index`.
    pub(crate) fn taken_by_function(&mut self, signature: &Signature, index: usize, function: &Expr) -> Vec<u32> {
        let untyped: Vec<bool> = match crate::flow::unparenthesized(function) {
            Expr::Arrow(arrow) => arrow.params.iter().map(crate::generics::untyped).collect(),
            Expr::Fn(function) => function.function.params.iter().map(|p| crate::generics::untyped(&p.pat)).collect(),
            _ => return Vec::new(),
        };
        let Some(expected) = signature.params.get(index).and_then(|p| self.lone_function(p.ty)) else {
            return Vec::new();
        };
        let taken = untyped.iter().enumerate().filter(|(_, untyped)| **untyped);
        let taken: Vec<TypeId> = taken
            .filter_map(|(i, _)| expected.params.get(i).or_else(|| expected.params.last().filter(|p| p.rest)))
            .map(|p| p.ty)
            .collect();
        let params = signature.type_params.iter().copied();
        params.filter(|p| taken.iter().any(|ty| self.types.mentions_any(*ty, &[*p]))).collect()
    }

    /// Records the type arguments of a generic function or class given by its name, or read from an object, where one of
    /// type `expected` is, at the span of what names it. What the parameters expected do not tell, the result does.
    pub(crate) fn record_function_value(&mut self, value: &Expr, ty: TypeId, expected: TypeId) {
        let value = crate::flow::unparenthesized(value);
        if !matches!(value, Expr::Ident(_) | Expr::Member(_)) {
            return;
        }
        let both = self.generic_given(ty, expected).or_else(|| self.generic_class_given(ty, expected));
        let Some((given, context)) = both else { return self.record_for_any(value, ty, expected) };
        let mut told = self.told_by_parameters(&given, &context);
        let untold = |param: &u32| told.iter().all(|(known, _)| known != param);
        let open: Vec<u32> = given.type_params.iter().copied().filter(untold).collect();
        self.infer(given.ret, context.ret, &open, &mut told);
        let arguments = self.with_constraints(&given, &told);
        self.record_value_arguments(value, &arguments);
    }

    /// Records the type arguments of a generic function that depends on them given where any value goes: what each one
    /// extends, or `unknown`.
    fn record_for_any(&mut self, value: &Expr, ty: TypeId, expected: TypeId) {
        if self.types.expand(expected) != well_known::UNKNOWN || !self.types.needs_type_arguments(ty) {
            return;
        }
        let Some(given) = self.lone_function(ty).filter(|s| !s.type_params.is_empty()) else { return };
        let arguments = self.with_constraints(&given, &Vec::new());
        self.record_value_arguments(value, &arguments);
    }

    fn record_value_arguments(&mut self, value: &Expr, arguments: &[(u32, TypeId)]) {
        let parameters = arguments.iter().map(|(param, _)| self.type_param(*param).name.clone()).collect();
        // A literal needs no code of its own.
        let arguments = arguments.iter().map(|(_, ty)| self.types.widen(*ty)).collect();
        self.ir.type_arguments(self.file, value.span(), crate::ir::TypeArguments { parameters, arguments });
    }
}
