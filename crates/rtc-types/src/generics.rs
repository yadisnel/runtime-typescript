//! Generics: type parameters with their constraints, defaults and `const` marks; generic
//! aliases, interfaces and classes instantiated by their type arguments (TS2314, TS2315, TS2344); generic signatures
//! whose type arguments are given or inferred from the arguments at each call.

use rtc_swc::ast::{TsType, TsTypeParam, TsTypeParamDecl};
use rtc_swc::common::{Span, Spanned};

use crate::binder::{Checker, ResultLiterals};
use crate::codes;
use crate::intern::{Parameter, Signature, Type, TypeId, well_known};
use crate::tuples::TupleShape;
use crate::type_order::Declared;

/// A type parameter of the program.
#[derive(Clone, Debug)]
pub(crate) struct TypeParamInfo {
    /// Its name.
    pub name: String,
    /// Whether it is declared `const`: what it infers keeps its literal types.
    pub is_const: bool,
    /// Whether it is an `infer` of a conditional type, which stands for all that is found for it together.
    pub is_infer: bool,
}

/// The constraint of a type argument, with its type parameter; the one of an alias has none.
pub(crate) type Constraint = (Option<u32>, TypeId);

/// How many objects inside objects inference opens before it reads no further.
const MAX_INFERENCE_DEPTH: usize = 4;

impl Checker {
    /// A new type parameter that stands for one of `keys` in a mapped type of the library.
    pub(crate) fn key_parameter(&mut self, keys: TypeId) -> u32 {
        let id = u32::try_from(self.type_params.len()).expect("fewer type parameters than u32::MAX");
        self.types.places.derive(Declared::Param(id), "P", (None, &[keys]));
        let ty = self.types.intern(Type::Param(id));
        self.types.set_name(ty, "P");
        self.type_params.push(TypeParamInfo { name: "P".to_owned(), is_const: false, is_infer: false });
        self.types.set_constraint(id, keys);
        id
    }

    /// The index of the type parameter declared at `param`, added on first use; its type is [`Type::Param`].
    pub(crate) fn type_param_id(&mut self, param: &TsTypeParam) -> u32 {
        if let Some(id) = self.type_param_ids.get(&(self.file, param.name.span)) {
            return *id;
        }
        let id = u32::try_from(self.type_params.len()).expect("fewer type parameters than u32::MAX");
        self.place_declared(Declared::Param(id), &param.name.sym, (self.file, param.name.span.lo));
        let ty = self.types.intern(Type::Param(id));
        self.types.set_name(ty, &param.name.sym);
        self.type_params.push(TypeParamInfo {
            name: param.name.sym.to_string(),
            is_const: param.is_const,
            is_infer: false,
        });
        self.type_param_ids.insert((self.file, param.name.span), id);
        self.note_key_parameter(&param.name.sym, id);
        id
    }

    /// What the declaration of a type parameter says of it.
    pub(crate) fn type_param(&self, param: u32) -> &TypeParamInfo {
        &self.type_params[self.types.declared_param(param) as usize]
    }

    /// The indices of the type parameters of a declaration.
    pub(crate) fn type_param_list(&mut self, decl: Option<&TsTypeParamDecl>) -> Vec<u32> {
        decl.map(|d| d.params.iter().map(|p| self.type_param_id(p)).collect()).unwrap_or_default()
    }

    /// Declares the type parameters of `decl` in the current scope, then their constraints and defaults, which may
    /// name one another.
    pub(crate) fn declare_type_params(&mut self, decl: &TsTypeParamDecl) {
        let ids: Vec<u32> = decl.params.iter().map(|p| self.type_param_id(p)).collect();
        for (i, param) in decl.params.iter().enumerate() {
            if decl.params[..i].iter().any(|p| p.name.sym == param.name.sym) {
                let message = format!("Duplicate identifier '{}'.", param.name.sym);
                self.report(codes::DUPLICATE, param.name.span, message);
            }
        }
        for (param, id) in decl.params.iter().zip(&ids) {
            let ty = self.types.intern(Type::Param(*id));
            self.declare_type(&param.name.sym, ty);
        }
        let reported = self.diagnostics.len();
        self.read_constraints(decl, &ids);
        // A constraint may read its own parameter or one after it: what counts is what they say once all are known.
        if self.diagnostics.len() > reported {
            self.diagnostics.truncate(reported);
            self.read_constraints(decl, &ids);
        }
    }

    /// The constraints and the defaults of the type parameters `ids` of `decl`.
    fn read_constraints(&mut self, decl: &TsTypeParamDecl, ids: &[u32]) {
        for (param, id) in decl.params.iter().zip(ids) {
            let circular = |ty: &TsType| self.declared.circular_constraints.contains(&(self.file, ty.span().lo));
            if let Some(constraint) = param.constraint.as_deref().filter(|ty| !circular(ty)) {
                let compared = self.relations.compared();
                let constraint = self.resolve(constraint);
                let changed = self.types.constraint(*id) != Some(constraint);
                self.types.set_constraint(*id, constraint);
                // Reading it compared types whose parameters had other constraints, or none.
                if changed && self.relations.compared() != compared {
                    self.relations.forget();
                }
            }
            if let Some(default) = &param.default {
                let default = self.resolve(default);
                self.types.set_type_default(*id, default);
            }
        }
    }

    /// A callable type made generic: the signature of `ty` gets the type parameters `ids`.
    pub(crate) fn generic_signature(&mut self, ty: TypeId, ids: Vec<u32>) -> TypeId {
        if ids.is_empty() {
            return ty;
        }
        match self.types.get(ty).clone() {
            Type::Object { properties, mut calls } if calls.len() == 1 => {
                calls[0].type_params = ids;
                self.types.intern(Type::Object { properties, calls })
            }
            _ => ty,
        }
    }

    /// Whether `params` take `given` type arguments: at least the ones without a default and at most all of them.
    pub(crate) fn takes_type_arguments(&self, params: &[u32], given: usize) -> bool {
        let whole = given == 0 || given == params.len() || !self.is_untold(params);
        whole && given >= self.required_type_arguments(params) && given <= params.len()
    }

    /// Whether `params` are those of `new Map()`: every one is `any` when nothing tells it. The official library writes
    /// a signature without them beside another that asks for them all, so a call gives all or none.
    fn is_untold(&self, params: &[u32]) -> bool {
        params.len() > 1 && params.iter().all(|param| self.types.type_default(*param) == Some(well_known::ERROR))
    }

    fn required_type_arguments(&self, params: &[u32]) -> usize {
        params.iter().take_while(|p| self.types.type_default(**p).is_none()).count()
    }

    /// Type arguments no overload takes: TS2743 when some take fewer and others more, TS2558 with the closest count
    /// otherwise.
    pub(crate) fn report_overload_type_arguments(&mut self, calls: &[Signature], given: usize, at: Span) {
        let counts = |call: &Signature| {
            let (least, most) = (self.required_type_arguments(&call.type_params), call.type_params.len());
            if self.is_untold(&call.type_params) && given < most { (most, 0) } else { (least, most) }
        };
        let counts: Vec<(usize, usize)> = calls.iter().map(counts).collect();
        let fewer = counts.iter().map(|(_, most)| *most).filter(|most| *most < given).max();
        let more = counts.iter().map(|(least, _)| *least).filter(|least| *least > given).min();
        let (official, message) = match (fewer, more) {
            (Some(below), Some(above)) => (
                2743,
                format!(
                    "No overload expects {given} type arguments, but overloads do exist that expect either {below} or {above} type arguments."
                ),
            ),
            (below, above) => {
                let expected = below.or(above).unwrap_or(0);
                (2558, format!("Expected {expected} type arguments, but got {given}."))
            }
        };
        self.report_official(official, at, message);
    }

    /// Whether `given` explicit type arguments fit `params`: at least the ones without a default and at most all of
    /// them; TS2558 at `at` otherwise.
    pub(crate) fn type_argument_count_fits(&mut self, params: &[u32], given: usize, at: Span) -> bool {
        let required = params.iter().take_while(|p| self.types.type_default(**p).is_none()).count();
        if given >= required && given <= params.len() {
            return true;
        }
        let expected =
            if required == params.len() { required.to_string() } else { format!("{required}-{}", params.len()) };
        let message = format!("Expected {expected} type arguments, but got {given}.");
        self.report_official(2558, at, message);
        false
    }

    /// Whether the generic type `name`, with the type parameters `params`, the first `required` of them without a default,
    /// takes `given` type arguments: TS2314 or, with defaults, TS2707 otherwise.
    pub(crate) fn takes_as_many(
        &mut self,
        name: &str,
        params: &[String],
        (required, given): (usize, usize),
        at: Span,
    ) -> bool {
        if (required..=params.len()).contains(&given) {
            return true;
        }
        // With defaults the official compiler names the range (TS2707); without, the count (TS2314).
        let (official, message) = if required == params.len() {
            (2314, format!("Generic type '{name}<{}>' requires {required} type argument(s).", params.join(", ")))
        } else {
            let most = params.len();
            (2707, format!("Generic type '{name}' requires between {required} and {most} type arguments."))
        };
        self.report_official(official, at, message);
        false
    }

    /// A reference to the generic type `name` whose type parameters are `params`, with the type arguments `args`
    /// at `spans`: TS2314 when their number does not fit, TS2344 for one that breaks its constraint; the missing
    /// ones take their defaults.
    pub(crate) fn instantiate_named(
        &mut self,
        name: &str,
        generic: u32,
        params: &[u32],
        args: &[TypeId],
        spans: &[Span],
        at: Span,
    ) -> TypeId {
        let required = params.iter().take_while(|p| self.types.type_default(**p).is_none()).count();
        let names: Vec<String> = params.iter().map(|p| self.type_param(*p).name.clone()).collect();
        if !self.takes_as_many(name, &names, (required, args.len()), at) {
            return well_known::ERROR;
        }
        let mut map: Vec<(u32, TypeId)> = Vec::new();
        for (i, param) in params.iter().enumerate() {
            let ty = if let Some(arg) = args.get(i) {
                *arg
            } else {
                let default = self.types.type_default(*param).unwrap_or(well_known::UNKNOWN);
                self.types.substitute(default, &map)
            };
            map.push((*param, ty));
        }
        self.check_constraints(&map, spans);
        self.check_written_option(generic, args.first().copied(), spans.first().copied().unwrap_or(at));
        let instance = self.types.intern(Type::Instance { generic, args: map.into_iter().map(|(_, ty)| ty).collect() });
        if self.building_types || params.is_empty() {
            return instance;
        }
        // An alias of a library generic is that generic: `await`, generators and `for…of` read its arguments.
        self.open_instance(instance)
    }

    /// What the types of the first arguments `args` and what the context expects of the result tell of the type
    /// parameters of `signature`.
    fn inferred(
        &mut self,
        signature: &Signature,
        args: &[TypeId],
        return_context: Option<TypeId>,
    ) -> Vec<(u32, TypeId)> {
        let outer = std::mem::take(&mut self.declared.told_by_mapped);
        let taken = std::mem::take(&mut self.declared.found);
        // A type parameter that types a parameter of a function keeps what it was then.
        let mut map = self.declared.fixed.clone();
        let open: Vec<u32> =
            signature.type_params.iter().copied().filter(|p| map.iter().all(|(fixed, _)| fixed != p)).collect();
        let signature = &Signature { type_params: open, ..signature.clone() };
        if let (Some(wanted), Some(receiver)) = (signature.this, self.declared.call_receiver) {
            self.infer(wanted, receiver, &signature.type_params, &mut map);
        }
        self.declared.composed.clear();
        self.declared.given_any.clear();
        let mut generic = Vec::new();
        for (i, arg) in args.iter().enumerate() {
            let param = signature.params.get(i).or_else(|| signature.params.last().filter(|p| p.rest));
            let Some(param) = param else { continue };
            // `...args: A` takes the tuple of the arguments from there on.
            if param.rest && self.is_inferred_here(param.ty, &signature.type_params) {
                let left = self.tuple_of_arguments(param.ty, &args[i..]);
                self.infer(param.ty, left, &signature.type_params, &mut map);
                break;
            }
            let target = if param.rest { self.element_of(param.ty) } else { param.ty };
            if *arg == well_known::ERROR {
                continue;
            }
            if self.waits_for_context(*arg, target) {
                generic.push((target, *arg));
            } else {
                self.infer(target, *arg, &signature.type_params, &mut map);
            }
        }
        for given in generic {
            self.infer_from_generic(signature, given, &mut map);
        }
        // What the context expects of the result infers the parameters the arguments leave open.
        for (param, ty) in self.told_by_return(signature, return_context) {
            match map.iter().position(|(p, _)| *p == param) {
                None => map.push((param, ty)),
                // The elements of an empty literal have no type, and the array is one of those the context expects.
                Some(at) if self.is_empty_list(map[at].1) && self.assignable(map[at].1, ty) => map[at].1 = ty,
                Some(_) => {}
            }
        }
        self.declared.fixed.clear();
        self.declared.told_by_mapped = outer;
        self.declared.found = taken;
        map
    }

    /// Whether `ty` is the type of the literal `[]`.
    fn is_empty_list(&self, ty: TypeId) -> bool {
        matches!(self.types.get(ty), Type::Array { element: well_known::NEVER, .. })
    }

    /// What the type a context expects of the result tells of the type parameters of `signature`.
    pub(crate) fn told_by_return(
        &mut self,
        signature: &Signature,
        return_context: Option<TypeId>,
    ) -> Vec<(u32, TypeId)> {
        let mut told = Vec::new();
        if let Some(expected) = return_context {
            let around = std::mem::take(&mut self.declared.found);
            let given = self.declared.given_any.clone();
            self.infer(signature.ret, expected, &signature.type_params, &mut told);
            self.declared.given_any = given;
            self.declared.found = around;
        }
        // What breaks the constraint of a parameter is a result that no call gives.
        told.retain(|(param, ty)| {
            let constraint = self.types.constraint(*param).filter(|c| !self.types.mentions_param(*c));
            constraint.is_none_or(|constraint| self.assignable(*ty, constraint))
        });
        told
    }

    /// What an argument of type `ty` tells inference: a literal it writes widens when it is given for a type parameter
    /// that keeps none, unless `told`, what the context expects of the result, has literals of its primitive.
    pub(crate) fn inferred_argument(
        &mut self,
        signature: &Signature,
        index: usize,
        (argument, ty): (&rtc_swc::ast::Expr, TypeId),
        told: &[(u32, TypeId)],
    ) -> TypeId {
        let Some(param) = signature.params.get(index).or_else(|| signature.params.last().filter(|p| p.rest)) else {
            return ty;
        };
        let wanted = match self.types.get(param.ty) {
            Type::Array { element, .. } if param.rest => *element,
            _ => param.ty,
        };
        let open = self.types.members(wanted).into_iter().find_map(|m| match self.types.get(m) {
            Type::Param(param) if signature.type_params.contains(param) => Some(*param),
            _ => None,
        });
        let Some(open) = open.filter(|open| self.widens_inferred(signature, *open)) else { return ty };
        let told = told.iter().find(|(param, _)| *param == open).map(|(_, expected)| *expected);
        let kept = told.is_some_and(|expected| self.context_keeps(expected, ty));
        if kept { ty } else { self.widen_value(argument, ty) }
    }

    /// The types of the arguments `args` as inference reads them.
    pub(crate) fn inferred_arguments(
        &mut self,
        signature: &Signature,
        (args, types): (&[rtc_swc::ast::ExprOrSpread], &[TypeId]),
        return_context: Option<TypeId>,
    ) -> Vec<TypeId> {
        let told = self.told_by_return(signature, return_context);
        let given = args.iter().zip(types).enumerate();
        given.map(|(i, (arg, ty))| self.inferred_argument(signature, i, (&arg.expr, *ty), &told)).collect()
    }

    /// The tuple the arguments from a rest parameter on infer for its type parameter, their literals widened unless its
    /// constraint keeps them.
    fn tuple_of_arguments(&mut self, rest: TypeId, args: &[TypeId]) -> TypeId {
        let constraint = match self.types.get(rest) {
            Type::Param(param) => self.types.constraint(*param),
            _ => None,
        };
        let element = constraint.map(|c| self.element_of(c));
        let kept = element.is_some_and(|e| e != well_known::ERROR && self.keeps_literals(e));
        let elements = args.iter().map(|ty| if kept { *ty } else { self.types.widen(*ty) }).collect();
        self.types.tuple(elements, false, TupleShape::default())
    }

    /// Whether the declaration of a type parameter keeps the literals given for it: `const`, or a constraint of
    /// primitives.
    fn declares_literals(&self, param: u32) -> bool {
        self.type_param(param).is_const || self.types.constraint(param).is_some_and(|c| self.keeps_literals(c))
    }

    /// Whether the literals inferred for `param` widen: it is what an argument is, not a part of it, the result is not
    /// the parameter itself unless a callback takes it, and nothing in its declaration keeps them.
    fn widens_inferred(&self, signature: &Signature, param: u32) -> bool {
        if self.declares_literals(param) {
            return false;
        }
        let is_param = |ty: TypeId| self.types.members(ty).iter().any(|m| *self.types.get(*m) == Type::Param(param));
        let given = signature.params.iter().any(|p| match self.types.get(p.ty) {
            Type::Array { element, .. } if p.rest => is_param(*element),
            _ => is_param(p.ty),
        });
        // A callback that takes it settles it before the result is looked at: `reduce((text, n) => text + n, "")`.
        let taken = signature.params.iter().any(|p| match self.types.get(p.ty) {
            Type::Object { calls, .. } => calls.iter().any(|call| call.params.iter().any(|p| is_param(p.ty))),
            _ => false,
        });
        given && (taken || !is_param(signature.ret))
    }

    /// Whether `ty` is one of the type parameters being inferred.
    fn is_inferred_here(&self, ty: TypeId, params: &[u32]) -> bool {
        matches!(self.types.get(ty), Type::Param(param) if params.contains(param))
    }

    /// The signature a generic signature takes at a call: its type parameters replaced by the type arguments given,
    /// or by those inferred from the types of the arguments; one inferred from nothing is its constraint or
    /// `unknown`.
    pub(crate) fn instantiate_call(
        &mut self,
        signature: &Signature,
        given: &[TypeId],
        args: &[TypeId],
        return_context: Option<TypeId>,
    ) -> Signature {
        let map = if given.is_empty() { self.inferred(signature, args, return_context) } else { Vec::new() };
        let composed = std::mem::take(&mut self.declared.composed);
        let given_any = std::mem::take(&mut self.declared.given_any);
        let mut full = Vec::new();
        for (i, param) in signature.type_params.iter().enumerate() {
            if let Some(given) = given.get(i) {
                self.check_type_argument(*param, *given, &full, i);
            }
            let inferred = given.get(i).copied().or_else(|| map.iter().find(|(p, _)| p == param).map(|(_, t)| *t));
            // The constraint of a parameter may name the others, with what is known of them.
            let known: Vec<(u32, TypeId)> =
                full.iter().chain(map.iter().filter(|(p, _)| full.iter().all(|(f, _)| f != p))).copied().collect();
            let constraint = self.constraint_with(*param, &known);
            // An inferred type that breaks the constraint gives way to it, and the arguments are checked against it.
            let inferred = inferred.filter(|ty| {
                constraint.is_none_or(|c| given.len() > i || self.keeps_constraint(*ty, (Some(*param), c)))
            });
            // A default may name the parameters before it.
            let default = self.types.type_default(*param).map(|ty| self.types.substitute(ty, &full));
            let default = if given_any.contains(param) { Some(well_known::ERROR) } else { default };
            let ty = inferred.or(default).or(constraint).unwrap_or(well_known::UNKNOWN);
            full.push((*param, ty));
        }
        // An inferred literal needs no code of its own: the instantiation recorded is that of its primitive.
        self.last_type_arguments = full
            .iter()
            .enumerate()
            .map(
                |(i, (param, ty))| {
                    if i < given.len() || self.declares_literals(*param) { *ty } else { self.types.widen(*ty) }
                },
            )
            .collect();
        self.declared.last_inferred.clone_from(&full);
        self.last_type_parameters = full.iter().map(|(p, _)| self.type_param(*p).name.clone()).collect();
        let mut instantiated =
            self.types.substitute_signature(&Signature { type_params: Vec::new(), ..signature.clone() }, &full);
        instantiated.type_params = Vec::new();
        // A utility type over the parameters (`NonNullable<T>`) is worked out now that they have types.
        for param in &mut instantiated.params {
            param.ty = self.settle(param.ty);
        }
        instantiated.ret = self.settle(instantiated.ret);
        instantiated.ret = self.composed_result(instantiated.ret, composed);
        instantiated.this = instantiated.this.map(|ty| self.settle(ty));
        if let Some(predicate) = &mut instantiated.predicate {
            predicate.ty = predicate.ty.map(|ty| self.settle(ty));
        }
        instantiated
    }

    /// The constraint of `param` with the types `known` of the parameters it names.
    fn constraint_with(&mut self, param: u32, known: &[(u32, TypeId)]) -> Option<TypeId> {
        let constraint = self.types.constraint(param)?;
        let constraint = self.types.substitute(constraint, known);
        Some(self.settle(constraint))
    }

    /// TS2344 for a type argument written at a call that breaks the constraint of its parameter, with it and the
    /// arguments before it in place.
    fn check_type_argument(&mut self, param: u32, given: TypeId, before: &[(u32, TypeId)], position: usize) {
        let Some(constraint) = self.constraint_with(param, &[before, &[(param, given)]].concat()) else { return };
        let Some(span) = self.call_type_arg_spans.get(position).copied() else { return };
        if !self.keeps_constraint(given, (Some(param), constraint)) {
            self.report_unsatisfied(given, constraint, span);
        } else if let Some(lost) = self.callable_lost_in(given, constraint) {
            self.ir.lost(self.file, span, Some(lost));
        }
    }

    /// Whether `given` fits `constraint`, that of `param`. A tuple given for an array that can be written is one only
    /// where the code with the type parameter uses it so, and so is a type parameter given for one. An alias has no
    /// `param`: what it stands for names `given` itself.
    fn keeps_constraint(&mut self, given: TypeId, (param, constraint): Constraint) -> bool {
        let Type::Array { element, readonly: false } = *self.types.get(constraint) else {
            return self.assignable(given, constraint);
        };
        match self.types.get(given).clone() {
            Type::Tuple { elements, readonly: false, .. } => {
                let fits = elements.iter().all(|one| self.assignable(*one, element));
                if let Some(param) = param.filter(|_| fits) {
                    self.types.note_list_of_param(param, elements, element);
                }
                fits
            }
            Type::Param(own) => {
                let fits = self.would_fit(given, constraint);
                if let Some(param) = param.filter(|_| fits) {
                    self.types.note_param_of_param(own, param);
                }
                fits
            }
            _ => self.assignable(given, constraint),
        }
    }

    /// Checks the type arguments `map` gives the parameters of a type, those written at `spans`, against the
    /// constraints, which may name any of the parameters (`T extends Node<T>`).
    fn check_constraints(&mut self, map: &[(u32, TypeId)], spans: &[Span]) {
        for ((param, given), at) in map.iter().zip(spans) {
            let Some(constraint) = self.types.constraint(*param) else { continue };
            let constraint = self.types.substitute(constraint, map);
            let constraint = self.settle(constraint);
            self.check_constraint(*given, (Some(*param), constraint), *at);
        }
    }

    /// Checks the type argument `given`, written at `at`, against its constraint; one that does not fit while the types
    /// of a list of declarations are built is checked again after them.
    pub(crate) fn check_constraint(&mut self, given: TypeId, constraint: Constraint, at: Span) {
        if self.keeps_constraint(given, constraint) {
            if let Some(lost) = self.callable_lost_in(given, constraint.1) {
                self.ir.lost(self.file, at, Some(lost));
            }
            return;
        }
        match &mut self.declared.unfit_arguments {
            Some(waiting) => waiting.push((given, constraint, at)),
            None => self.report_unsatisfied(given, constraint.1, at),
        }
    }

    /// Checks again the type arguments that did not fit while the types of a list of declarations were built.
    pub(crate) fn check_unfit_arguments(&mut self, waiting: Vec<(TypeId, Constraint, Span)>) {
        for (given, constraint, at) in waiting {
            if !self.keeps_constraint(given, constraint) {
                self.report_unsatisfied(given, constraint.1, at);
            }
        }
    }

    /// A type argument that breaks its constraint: the properties it lacks (TS2741), or TS2344 when it lacks none.
    pub(crate) fn report_unsatisfied(&mut self, given: TypeId, constraint: TypeId, at: Span) {
        if self.lacks_property(given, constraint) {
            return self.report_not_fitting(given, constraint, at, false);
        }
        let (shown, wanted) = (self.types.display(given), self.types.display(constraint));
        let message = format!("Type '{shown}' does not satisfy the constraint '{wanted}'.");
        self.report_numbered(codes::NOT_ASSIGNABLE, 2344, at, message);
    }

    /// The signature a generic call uses: the arguments that are not functions are checked first and give their
    /// types; functions are checked against the parameter types those give, and their own types add to the
    /// inference.
    pub(crate) fn instantiate_with_literals(
        &mut self,
        signature: &Signature,
        given: &[TypeId],
        args: &[rtc_swc::ast::ExprOrSpread],
    ) -> Signature {
        let return_context = self.call_expected.take();
        if !given.is_empty() {
            // The arguments tell nothing: they are checked once, against the parameters with the types written.
            return self.instantiate_call(signature, given, &[], return_context);
        }
        // A function with a parameter of no type needs the context; one without such parameters is checked first, as
        // the official compiler checks it.
        let is_function = crate::overloads::needs_context;
        let receiver = self.declared.call_receiver.take();
        // The literals the context expects of the result are expected of the arguments too.
        let expected = self.told_by_return(signature, return_context);
        let mut types: Vec<TypeId> = Vec::new();
        // Where the type of each argument is: a spread tuple gives one for each of its elements.
        let mut places = Vec::new();
        for arg in args {
            places.push(types.len());
            if is_function(&arg.expr) {
                types.push(self.early_argument(signature, types.len(), &arg.expr));
                continue;
            }
            let param = signature.params.get(types.len()).or_else(|| signature.params.last().filter(|p| p.rest));
            // The call of a generic function takes from the context what the arguments before it told.
            let known = if matches!(crate::flow::unparenthesized(&arg.expr), rtc_swc::ast::Expr::Call(_)) {
                self.inferred(signature, &types, return_context)
            } else {
                Vec::new()
            };
            let wanted = param.cloned().map(|p| {
                let ty = if p.rest { self.element_of(p.ty) } else { p.ty };
                let ty = self.types.substitute(ty, &known);
                self.types.substitute(ty, &expected)
            });
            let context = wanted.and_then(|ty| self.open_context(ty, &signature.type_params));
            let place = types.len();
            let ty = self.in_open_lists(&arg.expr, (wanted, &signature.type_params), |checker| {
                checker.check_argument(signature, place, &arg.expr, context)
            });
            for ty in self.passed_types(arg, ty) {
                types.push(self.inferred_argument(signature, types.len(), (&arg.expr, ty), &expected));
            }
        }
        self.declared.call_receiver = receiver;
        if !args.iter().any(|a| is_function(&a.expr)) {
            return self.instantiate_call(signature, &[], &types, return_context);
        }
        self.check_functions_given(signature, args, (types, &places), return_context)
    }

    /// The signature a generic signature takes once the functions among `args` that need a context are checked with what
    /// the other arguments, of types `types`, told; `places` is where the type of each argument is.
    fn check_functions_given(
        &mut self,
        signature: &Signature,
        args: &[rtc_swc::ast::ExprOrSpread],
        (mut types, places): (Vec<TypeId>, &[usize]),
        return_context: Option<TypeId>,
    ) -> Signature {
        let receiver = self.declared.call_receiver;
        let mut partial = self.instantiate_call(signature, &[], &types, return_context);
        let mut fixed: Vec<(u32, TypeId)> = Vec::new();
        for (arg, i) in args.iter().zip(places).filter(|(arg, _)| crate::overloads::needs_context(&arg.expr)) {
            let expected = partial.params.get(*i).map(|p| p.ty);
            let expected = expected.map(|ty| self.with_passed_parameters(signature, *i, &arg.expr, ty));
            let taken = self.taken_by_function(signature, *i, &arg.expr);
            for (param, ty) in std::mem::take(&mut self.declared.last_inferred) {
                if taken.contains(&param) && fixed.iter().all(|(known, _)| *known != param) {
                    fixed.push((param, ty));
                }
            }
            types[*i] = self.check_argument(signature, *i, &arg.expr, expected);
            self.declared.call_receiver = receiver;
            self.take_parameters(signature, *i, types[*i], &mut fixed);
            // What one function returns tells the next ones what they take.
            self.declared.fixed.clone_from(&fixed);
            partial = self.instantiate_call(signature, &[], &types, return_context);
        }
        self.declared.fixed = fixed;
        self.instantiate_call(signature, &[], &types, return_context)
    }

    /// `expected`, the type the context expects of the function `argument`, with a parameter of type `unknown` for each one
    /// the function takes after those the call passes on to it.
    fn with_passed_parameters(
        &mut self,
        signature: &Signature,
        index: usize,
        argument: &rtc_swc::ast::Expr,
        expected: TypeId,
    ) -> TypeId {
        let taken = match crate::flow::unparenthesized(argument) {
            rtc_swc::ast::Expr::Arrow(arrow) => arrow.params.len(),
            rtc_swc::ast::Expr::Fn(function) => function.function.params.len(),
            _ => return expected,
        };
        let wanted = signature.params.get(index).and_then(|p| self.first_signature(p.ty));
        let Some([Parameter { rest: true, ty: passed, .. }]) = wanted.as_ref().map(|s| s.params.as_slice()) else {
            return expected;
        };
        if !self.is_inferred_here(*passed, &signature.type_params) {
            return expected;
        }
        let Some(own) = self.first_signature(expected) else { return expected };
        let mut own = self.types.spread_params(&own);
        if own.params.len() >= taken || own.params.last().is_some_and(|p| p.rest) {
            return expected;
        }
        let unknown =
            |i: usize| Parameter { name: format!("args_{i}"), ty: well_known::UNKNOWN, optional: false, rest: false };
        own.params.extend((own.params.len()..taken).map(unknown));
        self.types.object(Vec::new(), vec![own])
    }

    /// A function of type `given`, the argument `index` of a call of `signature`, that needs more arguments than those the
    /// call passes on to it (`run((a) => a)` for `run<A extends unknown[]>(f: (...args: A) => void, ...args: A)`): the
    /// parameter that stands for them is the tuple of what the function takes.
    fn take_parameters(&mut self, signature: &Signature, index: usize, given: TypeId, fixed: &mut [(u32, TypeId)]) {
        let Some(wanted) = signature.params.get(index).and_then(|p| self.first_signature(p.ty)) else { return };
        let [Parameter { rest: true, ty: passed, .. }] = wanted.params.as_slice() else { return };
        let Type::Param(passed) = *self.types.get(*passed) else { return };
        let (Some((_, known)), Some(own)) =
            (fixed.iter_mut().find(|(param, _)| *param == passed), self.first_signature(given))
        else {
            return;
        };
        let taken = self.types.parameters_tuple(&own);
        if matches!(self.types.get(taken), Type::Tuple { .. }) && !self.assignable(*known, taken) {
            *known = taken;
        }
    }

    /// The type of an argument of a generic call. What the context expects of the result reaches the results of a
    /// function given for `() => T`, but not the literals an `async` one returns for `() => Promise<T>`, as in the
    /// official compiler.
    fn check_argument(
        &mut self,
        signature: &Signature,
        index: usize,
        argument: &rtc_swc::ast::Expr,
        context: Option<TypeId>,
    ) -> TypeId {
        let is_async = match crate::flow::unparenthesized(argument) {
            rtc_swc::ast::Expr::Arrow(arrow) => arrow.is_async,
            rtc_swc::ast::Expr::Fn(function) => function.function.is_async,
            _ => false,
        };
        let wanted = signature.params.get(index).filter(|_| is_async).map(|p| p.ty);
        let result = wanted.and_then(|ty| self.first_signature(ty)).map(|s| s.ret);
        let widens = result.is_some_and(|ret| {
            self.types.mentions_any(ret, &signature.type_params)
                && !self.types.members(ret).iter().any(|m| self.is_inferred_here(*m, &signature.type_params))
        });
        self.declared.result_literals = if widens { ResultLiterals::Widened } else { ResultLiterals::AsExpected };
        let declared = signature.params.get(index).or_else(|| signature.params.last().filter(|p| p.rest));
        let ty = match declared {
            Some(param) => self.check_const_parts(argument, param.ty, context),
            None => self.check_expr(argument, context),
        };
        self.declared.result_literals = ResultLiterals::AsExpected;
        ty
    }

    /// Whether what is given for `ty` is read as with `as const`: a `const` type parameter, or a union with one.
    pub(crate) fn takes_const(&self, ty: TypeId) -> bool {
        self.types.members(ty).into_iter().any(|member| match self.types.get(member) {
            Type::Param(param) => self.type_param(*param).is_const,
            _ => false,
        })
    }

    /// Records the instantiation a call of `callee` at `span` made, with its type arguments.
    pub(crate) fn record_instantiation(
        &mut self,
        callee: &rtc_swc::ast::Expr,
        span: Span,
        arguments: Vec<TypeId>,
        explicit: bool,
    ) {
        let rtc_swc::ast::Expr::Ident(ident) = callee else { return };
        let Some(symbol) = self.lookup(&ident.sym) else { return };
        let generic = self.symbols[symbol].alias.unwrap_or(symbol);
        let parameters = std::mem::take(&mut self.last_type_parameters);
        self.ir.instantiation(crate::ir::Instantiation {
            generic,
            arguments,
            file: self.file,
            span,
            explicit,
            parameters,
        });
    }

    /// Records the type arguments the `extends` clause of `class` gives its base, at the span of the base.
    pub(crate) fn record_heritage_arguments(&mut self, class: &rtc_swc::ast::Class, map: &[(u32, TypeId)]) {
        let Some(base) = class.super_class.as_deref().filter(|_| !map.is_empty()) else { return };
        let parameters = map.iter().map(|(p, _)| self.type_param(*p).name.clone()).collect();
        let arguments = map.iter().map(|(_, ty)| *ty).collect();
        let span = base.span();
        self.ir.type_arguments(self.file, span, crate::ir::TypeArguments { parameters, arguments });
    }

    /// Records the type arguments the last generic signature took as those of the call or the `new` at `span`.
    pub(crate) fn record_type_arguments(&mut self, span: Span) {
        let written = self.call_type_arg_spans.clone();
        self.record_type_arguments_at(span, &written);
    }

    /// The same with the places of the type arguments, for a call that has them `written`.
    pub(crate) fn record_type_arguments_at(&mut self, span: Span, written: &[Span]) {
        self.check_key_type(span, written);
        let parameters = self.last_type_parameters.clone();
        let arguments = self.last_type_arguments.clone();
        self.ir.type_arguments(self.file, span, crate::ir::TypeArguments { parameters, arguments });
    }

    /// The types that an inference into `target` from a `source` reads of each: those of their members.
    fn inferred_sides(&mut self, source: TypeId, target: TypeId) -> (TypeId, TypeId) {
        // A class value given for an object type infers from its static side.
        let source = match (self.types.get(source), self.types.get(target)) {
            (Type::Class(class), Type::Object { .. } | Type::Class(_)) => {
                self.types.class_shape(*class).unwrap_or(source)
            }
            // A reference to a generic read as its members, as a class reads its own, gives them.
            (Type::Instance { .. }, Type::Object { .. }) => self.types.expand(source),
            _ => source,
        };
        let target = match self.types.get(target) {
            Type::Class(class) => self.types.class_shape(*class).unwrap_or(target),
            _ => target,
        };
        (source, target)
    }

    /// Infers the type parameters of `params` that `target` mentions from a value of type `source` given for it.
    pub(crate) fn infer(&mut self, target: TypeId, source: TypeId, params: &[u32], map: &mut Vec<(u32, TypeId)>) {
        if source == well_known::ERROR {
            return self.give_any(target, params);
        }
        let (source, target) = self.inferred_sides(source, target);
        // Each member of a union gives what it tells of a structure.
        if let Type::Union(members) = self.types.get(source).clone()
            && !matches!(self.types.get(target), Type::Param(_) | Type::Union(_))
        {
            for member in members {
                self.infer(target, member, params, map);
            }
            return;
        }
        let source = self.source_of(source, target);
        if let Some((generic, arguments)) = self.same_generic(target, source) {
            return self.infer_arguments(generic, arguments, params, map);
        }
        match self.types.get(target).clone() {
            Type::Intersection(members) => self.infer_intersection(&members, source, params, map),
            Type::Param(param) if params.contains(&param) => self.add_candidate(param, source, map),
            Type::Array { element, .. } => match self.types.get(source).clone() {
                Type::Array { element: from, .. } => self.infer(element, from, params, map),
                Type::Tuple { elements, .. } => {
                    let from = self.types.union(&elements);
                    self.infer(element, from, params, map);
                }
                // An array is an iterable of its elements.
                Type::Instance { .. } if self.iterable(source) => {
                    let from = self.element_of(source);
                    self.infer(element, from, params, map);
                }
                _ => {}
            },
            Type::Union(members) => self.infer_union(&members, source, params, map),
            Type::Utility { name, args } => self.infer_mapped((&name, &args), source, params, map),
            Type::Template { parts, .. } => self.infer_template((target, &parts), source, params, map),
            Type::Tuple { shape: TupleShape { ending: Some(_), .. }, .. } => {
                self.infer_ending(target, source, params, map);
            }
            Type::Tuple { elements, .. } => self.infer_tuple(&elements, source, params, map),
            Type::Instance { generic, args } => self.infer_instance(target, (generic, &args), source, params, map),
            Type::Object { properties, calls } if self.opens(target, source, params) => {
                self.declared.inference_depth += 1;
                self.infer_object(properties, &calls, source, params, map);
                self.declared.inference_depth -= 1;
            }
            _ => {}
        }
    }

    /// Keeps the type parameters of `params` that `target` mentions and that have a default: `catch((error) => error)`
    /// gives an `any`, not the `never` that its `TResult` is without a value.
    fn give_any(&mut self, target: TypeId, params: &[u32]) {
        if self.declared.found.in_parameter {
            return;
        }
        for param in params {
            if self.types.type_default(*param).is_some() && self.types.mentions_any(target, &[*param]) {
                self.declared.given_any.push(*param);
            }
        }
    }

    /// The generic that two references name and their type arguments, one beside the other; none for any other pair.
    fn same_generic(&self, one: TypeId, other: TypeId) -> Option<(u32, Vec<(TypeId, TypeId)>)> {
        let (generic, arguments) = self.types.reference_of(one)?;
        let (from, given) = self.types.reference_of(other)?;
        (generic == from).then(|| (generic, arguments.into_iter().zip(given).collect()))
    }

    /// Inference into the type arguments of a reference to `generic` from those of another: each in the direction the
    /// generic uses it.
    fn infer_arguments(
        &mut self,
        generic: u32,
        arguments: Vec<(TypeId, TypeId)>,
        params: &[u32],
        map: &mut Vec<(u32, TypeId)>,
    ) {
        for (index, (argument, from)) in arguments.into_iter().enumerate() {
            if !self.types.mentions_any(argument, params) {
                continue;
            }
            if self.relations.only_takes(&mut self.types, generic, index) {
                self.of_parameters(|c| c.infer(argument, from, params, map));
            } else {
                self.infer(argument, from, params, map);
            }
        }
    }

    /// What inference reads of an intersection for a `target` that has a structure: what is known of its parts, together.
    fn source_of(&mut self, source: TypeId, target: TypeId) -> TypeId {
        match self.types.get(source).clone() {
            Type::Intersection(members)
                if !matches!(self.types.get(target), Type::Param(_) | Type::Intersection(_)) =>
            {
                let known = self.types.constrained(&members);
                self.put_together(known)
            }
            _ => source,
        }
    }

    /// Inference into an intersection: a part that both sides have tells nothing, and each part left takes what is left of
    /// the source, whole. Of two type parameters none is told which part is its own.
    fn infer_intersection(&mut self, members: &[TypeId], source: TypeId, params: &[u32], map: &mut Vec<(u32, TypeId)>) {
        let given = self.types.conjuncts(source);
        let left: Vec<TypeId> = given.iter().copied().filter(|part| !members.contains(part)).collect();
        if left.is_empty() {
            return;
        }
        let source = if left.len() == given.len() { source } else { self.types.intersect(&left) };
        let source = self.written_as_native(source, members);
        let is_open = |ty: &TypeId| matches!(self.types.get(*ty), Type::Param(param) if params.contains(param));
        let (open, mut wanted): (Vec<TypeId>, Vec<TypeId>) =
            members.iter().filter(|member| !given.contains(member)).partition(|member| is_open(member));
        if let [only] = open[..] {
            wanted.push(only);
        }
        for member in &wanted {
            self.infer(*member, source, params, map);
        }
    }

    /// Whether inference reads the members of `target` for a value of type `source`: once for each pair, since a type
    /// whose members name it again has no end, and only so many levels in.
    pub(crate) fn opens(&mut self, target: TypeId, source: TypeId, params: &[u32]) -> bool {
        if self.declared.inference_depth == 0 {
            self.declared.inferred_pairs.clear();
        }
        self.declared.inference_depth < MAX_INFERENCE_DEPTH
            && self.types.mentions_any(target, params)
            && self.declared.inferred_pairs.insert((target, source))
    }

    /// Inference into an object type: its properties and its call signature.
    fn infer_object(
        &mut self,
        properties: Vec<crate::intern::Property>,
        calls: &[Signature],
        source: TypeId,
        params: &[u32],
        map: &mut Vec<(u32, TypeId)>,
    ) {
        if let Some(element) = self.indexed_by_number(source) {
            // An array and a string have their elements by number.
            let index = properties.iter().find(|p| p.name == crate::intern::NUMBER_INDEX_KEY);
            return index.into_iter().for_each(|index| self.infer(index.ty, element, params, map));
        }
        let Type::Object { properties: from, calls: from_calls } = self.types.get(source).clone() else { return };
        for property in properties {
            if let Some(found) = from.iter().find(|p| p.name == property.name) {
                self.infer(property.ty, found.ty, params, map);
            } else if crate::intern::is_signature_key(&property.name) {
                // An object without an index signature gives it the types of its properties together, and to one of
                // numbers those of the properties that have a number as their name. Without any, it says nothing.
                let by_number = property.name == crate::intern::NUMBER_INDEX_KEY;
                let is_read = |name: &str| !by_number || crate::enum_constants::is_number_name(name);
                let own = from.iter().filter(|p| !crate::intern::is_signature_key(&p.name) && is_read(&p.name));
                let mut own: Vec<TypeId> = own.map(|p| p.ty).collect();
                if self.numeric_enum_objects.contains(&source) {
                    // The object of an enum of numbers has the names of its members too, by their values.
                    own.push(well_known::STRING);
                }
                if !own.is_empty() {
                    let own = self.types.union(&own);
                    self.infer(property.ty, own, params, map);
                }
            }
        }
        // The last signatures go together, and a function with one gives it to every one of an intersection.
        for (position, call) in calls.iter().rev().enumerate() {
            let paired = if from_calls.len() == 1 { from_calls.first() } else { from_calls.iter().rev().nth(position) };
            if let Some(from_call) = paired {
                self.infer_call(call, from_call, params, map);
            }
        }
    }

    /// Inference into a call signature from another. Of two generic methods, `union` of two sets, the type parameters of
    /// the one given mean nothing outside it, so what names them tells nothing.
    fn infer_call(&mut self, call: &Signature, from: &Signature, params: &[u32], map: &mut Vec<(u32, TypeId)>) {
        if call.type_params.is_empty() || from.type_params.is_empty() {
            let from = self.base_signature(from);
            return self.infer_signature(call, &from, params, map);
        }
        let mut told = Vec::new();
        let candidates = self.declared.found.candidates.clone();
        self.infer_signature(call, from, params, &mut told);
        self.declared.found.candidates = candidates;
        for (param, ty) in told {
            if !self.types.mentions_any(ty, &from.type_params) && map.iter().all(|(known, _)| *known != param) {
                self.add_candidate(param, ty, map);
            }
        }
    }

    fn infer_signature(&mut self, call: &Signature, from: &Signature, params: &[u32], map: &mut Vec<(u32, TypeId)>) {
        // The function's own type parameters are not the ones to infer, though one has the name of another.
        let params = &params.iter().copied().filter(|p| !call.type_params.contains(p)).collect::<Vec<_>>();
        // The parameters of a method fit either way.
        let either_way = self.declared.found.either_way;
        self.declared.found.either_way |= call.method;
        self.of_parameters(|c| {
            if let (Some(asked), Some(own)) = (call.this, from.this) {
                c.infer(asked, own, params, map);
            }
            c.infer_params(&call.params, from, params, map);
        });
        self.declared.found.either_way = either_way;
        self.infer(call.ret, from.ret, params, map);
        let told = [call, from].map(|signature| signature.predicate.and_then(|predicate| predicate.ty));
        if let [Some(asked), Some(told)] = told {
            self.infer(asked, told, params, map);
        }
    }

    /// What a generic signature tells an inference: each of its type parameters is its constraint, or `unknown`. A
    /// parameter that such a constraint names again is `unknown` there.
    fn base_signature(&mut self, signature: &Signature) -> Signature {
        if signature.type_params.is_empty() {
            return signature.clone();
        }
        let own = &signature.type_params;
        let unknown: Vec<(u32, TypeId)> = own.iter().map(|param| (*param, well_known::UNKNOWN)).collect();
        let constraint = |checker: &mut Self, param: u32| {
            let constraint = checker.types.constraint(param).unwrap_or(well_known::UNKNOWN);
            (param, checker.types.substitute(constraint, &unknown))
        };
        let map: Vec<(u32, TypeId)> = own.iter().map(|param| constraint(self, *param)).collect();
        self.types.substitute_signature(&Signature { type_params: Vec::new(), ..signature.clone() }, &map)
    }

    /// What a list or a string has at each index.
    fn indexed_by_number(&mut self, source: TypeId) -> Option<TypeId> {
        match self.types.get(source).clone() {
            Type::Array { element, .. } => Some(element),
            Type::Tuple { elements, .. } => Some(self.types.union(&elements)),
            Type::String | Type::Template { .. } | Type::StringLiteral(_) => Some(well_known::STRING),
            _ => None,
        }
    }

    /// Inference into the parameters `wanted` from those of `from`: one by one, and into a rest parameter from all the
    /// ones left.
    pub(crate) fn infer_params(
        &mut self,
        wanted: &[Parameter],
        from: &Signature,
        params: &[u32],
        map: &mut Vec<(u32, TypeId)>,
    ) {
        let from = self.types.spread_params(from).params;
        for (i, param) in wanted.iter().enumerate() {
            let left = from.get(i..).unwrap_or_default();
            if param.rest {
                let left = match left {
                    [only] if only.rest => only.ty,
                    _ => self.types.tuple_of_params(left),
                };
                self.infer(param.ty, left, params, map);
            } else if let Some(own) = left.first().or_else(|| from.last().filter(|p| p.rest)) {
                let own = if own.rest { self.element_of(own.ty) } else { own.ty };
                self.infer(param.ty, own, params, map);
            }
        }
    }

    /// A tuple infers element by element; an array gives its element to each of them.
    fn infer_tuple(&mut self, elements: &[TypeId], source: TypeId, params: &[u32], map: &mut Vec<(u32, TypeId)>) {
        let from = match self.types.get(source).clone() {
            Type::Tuple { elements: from, shape, .. } => {
                (0..elements.len()).map_while(|i| shape.position(from.len(), i).map(|at| from[at])).collect()
            }
            Type::Array { element: from, .. } => vec![from; elements.len()],
            _ => return,
        };
        for (element, from) in elements.iter().zip(from) {
            self.infer(*element, from, params, map);
        }
    }

    /// Inference into a union target: `T | undefined` takes from a value what is not one of the other members.
    fn infer_union(&mut self, members: &[TypeId], source: TypeId, params: &[u32], map: &mut Vec<(u32, TypeId)>) {
        // A parameter that is not inferred here, `U` in the `T | U` of a method of `Set<T>`, is a member like the others.
        let is_open = |m: &TypeId| matches!(self.types.get(*m), Type::Param(param) if params.contains(param));
        let (open, fixed): (Vec<TypeId>, Vec<TypeId>) = members.iter().copied().partition(is_open);
        // A member that names the parameters inside (`T[]`, `PromiseLike<T>`, `(x: T) => U`) infers from the members of
        // the value of its kind; the rest goes to the bare parameters.
        let shapes = fixed.iter().copied().filter(|m| self.types.mentions_any(*m, params));
        let mut pairs = Vec::new();
        for shape in shapes.collect::<Vec<_>>() {
            pairs.extend(self.types.members(source).into_iter().map(|member| (shape, member)));
        }
        // The references to one generic go together, and what is left of both sides by its structure. A thenable takes
        // every promise there is: the library writes `T | PromiseLike<T>` where the official one gives `Awaited<T>`.
        let (named, others): (Vec<_>, Vec<_>) =
            pairs.into_iter().partition(|(shape, member)| self.same_generic(*shape, *member).is_some());
        let is_thenable = |shape: TypeId| {
            self.types.reference_of(shape).is_some_and(|(generic, _)| self.is_thenable_generic(generic))
        };
        let is_left = |pair: &(TypeId, TypeId)| {
            is_thenable(pair.0) || named.iter().all(|(shape, member)| *shape != pair.0 && *member != pair.1)
        };
        let others = others.into_iter().filter(is_left).collect::<Vec<_>>();
        let mut taken = Vec::new();
        for (shape, member) in named.into_iter().chain(others) {
            if self.same_generic(shape, member).is_some() || self.same_shape(shape, member) {
                self.infer(shape, member, params, map);
                taken.push(member);
            }
        }
        // What the fixed members do not take goes to the open one; when they take it all, it still does when
        // nothing else told of it, as the official compiler infers. With several open members, each takes it.
        let rest: Vec<TypeId> =
            self.types.members(source).into_iter().filter(|m| !fixed.contains(m) && !taken.contains(m)).collect();
        let rest = self.types.union(&rest);
        if rest == well_known::NEVER && !taken.is_empty() {
            return;
        }
        let given = if rest == well_known::NEVER { source } else { rest };
        let told =
            |param: &TypeId, checker: &Self| map.iter().any(|(p, _)| *checker.types.get(*param) == Type::Param(*p));
        let open: Vec<TypeId> = open.into_iter().filter(|o| rest != well_known::NEVER || !told(o, self)).collect();
        for open in open {
            self.infer(open, given, params, map);
        }
    }

    /// Whether a value of type `source` is of the kind of `shape`, so that one infers from the other: instances of one
    /// generic, functions, arrays or tuples, a list for what has elements by number, a text for a template that has it.
    fn same_shape(&mut self, shape: TypeId, source: TypeId) -> bool {
        if matches!(self.types.get(shape), Type::Template { .. }) {
            return self.types.template_parts(source, shape).is_some();
        }
        // Two types that wait where the same one is written.
        if let (Type::Utility { name, .. }, Type::Utility { name: other, .. }) =
            (self.types.get(shape), self.types.get(source))
        {
            return name == other;
        }
        if matches!(self.types.get(shape), Type::Instance { .. } | Type::Object { .. })
            && self.indexed_by_number(source).is_some()
        {
            let expanded = self.types.expand(shape);
            if self.own_property(expanded, crate::intern::NUMBER_INDEX_KEY).is_some() {
                return true;
            }
        }
        match (self.types.get(shape), self.types.get(source)) {
            (Type::Instance { generic: a, .. }, Type::Instance { generic: b, .. }) if a == b => true,
            (Type::Instance { generic, .. }, _) if self.is_thenable_generic(*generic) => {
                self.promised(source).is_some() || self.is_thenable(source)
            }
            // An iterable is read by what it yields.
            (Type::Instance { generic, .. }, _) if self.is_iterable_generic(*generic) => self.iterable(source),
            (Type::Object { calls: a, .. }, Type::Object { calls: b, .. }) => a.is_empty() == b.is_empty(),
            (Type::Object { .. }, Type::Instance { .. }) => self.types.has_members_of(shape, source),
            (Type::Array { .. } | Type::Tuple { .. }, Type::Array { .. } | Type::Tuple { .. }) => true,
            (Type::Instance { .. }, Type::Object { .. }) => {
                self.types.has_members_of(source, shape) || self.types.has_elements_of(source, shape)
            }
            (Type::Instance { .. }, Type::Instance { .. }) => self.types.has_each_member_of(source, shape),
            _ => false,
        }
    }

    /// Inference into a reference to a generic: from the arguments of a reference to the same generic, otherwise
    /// from the expansion.
    fn infer_instance(
        &mut self,
        target: TypeId,
        (generic, args): (u32, &[TypeId]),
        source: TypeId,
        params: &[u32],
        map: &mut Vec<(u32, TypeId)>,
    ) {
        if let Type::Instance { generic: from_generic, args: from } = self.types.get(source).clone()
            && from_generic == generic
        {
            for (arg, from) in args.iter().zip(&from) {
                self.infer(*arg, *from, params, map);
            }
            return;
        }
        // `Promise<T>` and `PromiseLike<T>` infer from what a promise is resolved with.
        if let Some(inner) = self.promised(target)
            && let Some(resolved) = self.promised(source)
        {
            return self.infer(inner, resolved, params, map);
        }
        // `Iterable<T>` infers from what the value yields.
        if self.is_iterable_generic(generic)
            && let Some(element) = args.first()
            && self.iterable(source)
        {
            // Of several methods with one name, inference reads the last.
            let parts = self.types.conjuncts(source);
            let last = parts.into_iter().rev().find(|part| self.iterable(*part)).unwrap_or(source);
            let yielded = self.element_of(last);
            return self.infer(*element, yielded, params, map);
        }
        // And `AsyncIterable<T>` from what a `for await` gets of it.
        if let Some(element) = self.library_argument(target, &["AsyncIterable"], 0)
            && self.iterates_async_alone(source)
            && let Some(yielded) = self.iterated(source)
        {
            return self.infer(element, yielded, params, map);
        }
        let expanded = self.types.expand(target);
        if expanded != target {
            self.infer(expanded, source, params, map);
        }
    }

    /// `ty` without the members `left_out`.
    pub(crate) fn without(&mut self, ty: TypeId, left_out: &[TypeId]) -> TypeId {
        let kept: Vec<TypeId> = self.types.members(ty).into_iter().filter(|m| !left_out.contains(m)).collect();
        self.types.union(&kept)
    }

    /// Whether a constraint asks for literal types to be kept, as the official compiler looks for it: something in its
    /// unions and intersections is a primitive or a `keyof`, whose types are literals.
    pub(crate) fn keeps_literals(&self, constraint: TypeId) -> bool {
        match self.types.get(constraint) {
            Type::Union(members) | Type::Intersection(members) => members.iter().any(|m| self.keeps_literals(*m)),
            Type::Utility { name, .. } => name == crate::type_ops::KEYOF,
            ty => matches!(
                ty,
                Type::String
                    | Type::Number
                    | Type::Boolean
                    | Type::BigInt
                    | Type::Symbol
                    | Type::StringLiteral(_)
                    | Type::Template { .. }
                    | Type::NumberLiteral(_)
                    | Type::BigIntLiteral(_)
                    | Type::BooleanLiteral(_)
                    | Type::EnumMember { .. }
                    | Type::Undefined
                    | Type::Void
                    | Type::Null
            ),
        }
    }
}

/// Whether a parameter has no type of its own.
pub(crate) fn untyped(pat: &rtc_swc::ast::Pat) -> bool {
    match pat {
        rtc_swc::ast::Pat::Ident(binding) => binding.type_ann.is_none(),
        rtc_swc::ast::Pat::Assign(assign) => untyped(&assign.left),
        rtc_swc::ast::Pat::Array(array) => array.type_ann.is_none(),
        rtc_swc::ast::Pat::Object(object) => object.type_ann.is_none(),
        rtc_swc::ast::Pat::Rest(rest) => rest.type_ann.is_none(),
        _ => false,
    }
}
