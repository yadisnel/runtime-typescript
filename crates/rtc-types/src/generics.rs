//! Generics (007 T014, FR-001, FR-002): type parameters with their constraints, defaults and `const` marks; generic
//! aliases, interfaces and classes instantiated by their type arguments (TS2314, TS2315, TS2344); generic signatures
//! whose type arguments are given or inferred from the arguments at each call.

use rtc_swc::ast::{TsTypeParam, TsTypeParamDecl};
use rtc_swc::common::Span;

use crate::binder::Checker;
use crate::codes;
use crate::intern::{Signature, Type, TypeId, well_known};

/// A type parameter of the program.
#[derive(Clone, Debug)]
pub(crate) struct TypeParamInfo {
    /// Its name.
    pub name: String,
    /// Its default, if it has one.
    pub default: Option<TypeId>,
    /// Whether it is declared `const`: what it infers keeps its literal types.
    pub is_const: bool,
}

impl Checker {
    /// The index of the type parameter declared at `param`, added on first use; its type is [`Type::Param`].
    pub(crate) fn type_param_id(&mut self, param: &TsTypeParam) -> u32 {
        if let Some(id) = self.type_param_ids.get(&(self.file, param.name.span)) {
            return *id;
        }
        let id = u32::try_from(self.type_params.len()).expect("fewer type parameters than u32::MAX");
        let ty = self.types.intern(Type::Param(id));
        self.types.set_name(ty, &param.name.sym);
        self.type_params.push(TypeParamInfo {
            name: param.name.sym.to_string(),
            default: None,
            is_const: param.is_const,
        });
        self.type_param_ids.insert((self.file, param.name.span), id);
        id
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
        for (param, id) in decl.params.iter().zip(&ids) {
            if let Some(constraint) = &param.constraint {
                let constraint = self.resolve(constraint);
                self.types.set_constraint(*id, constraint);
            }
            if let Some(default) = &param.default {
                let default = self.resolve(default);
                self.type_params[*id as usize].default = Some(default);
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
        given >= self.required_type_arguments(params) && given <= params.len()
    }

    fn required_type_arguments(&self, params: &[u32]) -> usize {
        params.iter().take_while(|p| self.type_params[**p as usize].default.is_none()).count()
    }

    /// Type arguments no overload takes: TS2743 when some take fewer and others more, TS2558 with the closest count
    /// otherwise.
    pub(crate) fn report_overload_type_arguments(&mut self, calls: &[Signature], given: usize, at: Span) {
        let fewer = calls.iter().map(|c| c.type_params.len()).filter(|most| *most < given).max();
        let more =
            calls.iter().map(|c| self.required_type_arguments(&c.type_params)).filter(|least| *least > given).min();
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
        let required = params.iter().take_while(|p| self.type_params[**p as usize].default.is_none()).count();
        if given >= required && given <= params.len() {
            return true;
        }
        let expected =
            if required == params.len() { required.to_string() } else { format!("{required}-{}", params.len()) };
        let message = format!("Expected {expected} type arguments, but got {given}.");
        self.report_official(2558, at, message);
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
        let required = params.iter().take_while(|p| self.type_params[**p as usize].default.is_none()).count();
        if args.len() < required || args.len() > params.len() {
            let names: Vec<String> = params.iter().map(|p| self.type_params[*p as usize].name.clone()).collect();
            let count = if required == params.len() {
                required.to_string()
            } else {
                format!("between {required} and {}", params.len())
            };
            // With defaults the official compiler names the range (TS2707); without, the count (TS2314).
            let (official, message) = if required == params.len() {
                (2314, format!("Generic type '{name}<{}>' requires {count} type argument(s).", names.join(", ")))
            } else {
                (2707, format!("Generic type '{name}' requires {count} type arguments."))
            };
            self.report_official(official, at, message);
            return well_known::ERROR;
        }
        let mut map: Vec<(u32, TypeId)> = Vec::new();
        for (i, param) in params.iter().enumerate() {
            let ty = if let Some(arg) = args.get(i) {
                *arg
            } else {
                let default = self.type_params[*param as usize].default.unwrap_or(well_known::UNKNOWN);
                self.types.substitute(default, &map)
            };
            if let (Some(constraint), Some(span)) = (self.types.constraint(*param), spans.get(i)) {
                let constraint = self.types.substitute(constraint, &map);
                if !self.assignable(ty, constraint) {
                    let (shown, wanted) = (self.types.display(ty), self.types.display(constraint));
                    let message = format!("Type '{shown}' does not satisfy the constraint '{wanted}'.");
                    self.report_numbered(codes::NOT_ASSIGNABLE, 2344, *span, message);
                }
            }
            map.push((*param, ty));
        }
        let instance = self.types.intern(Type::Instance { generic, args: map.into_iter().map(|(_, ty)| ty).collect() });
        if self.building_types || params.is_empty() {
            return instance;
        }
        // An alias of a library generic is that generic: `await`, generators and `for…of` read its arguments.
        self.open_instance(instance)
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
        let mut map: Vec<(u32, TypeId)> = Vec::new();
        if given.is_empty() {
            if let (Some(wanted), Some(receiver)) = (signature.this, self.declared.call_receiver) {
                self.infer(wanted, receiver, &signature.type_params, &mut map);
            }
            for (i, arg) in args.iter().enumerate() {
                let param = signature.params.get(i).or_else(|| signature.params.last().filter(|p| p.rest));
                let Some(param) = param else { continue };
                let target = if param.rest { self.element_of(param.ty) } else { param.ty };
                self.infer(target, *arg, &signature.type_params, &mut map);
            }
            // What the context expects of the result infers the parameters the arguments leave open.
            if let Some(expected) = return_context {
                let mut from_return = Vec::new();
                self.infer(signature.ret, expected, &signature.type_params, &mut from_return);
                for (param, ty) in from_return {
                    if map.iter().all(|(p, _)| *p != param) {
                        map.push((param, ty));
                    }
                }
            }
        }
        let mut full = Vec::new();
        for (i, param) in signature.type_params.iter().enumerate() {
            if let Some(given) = given.get(i) {
                self.check_type_argument(*param, *given, &full, i);
            }
            let inferred = given.get(i).copied().or_else(|| map.iter().find(|(p, _)| p == param).map(|(_, t)| *t));
            let constraint = self.types.constraint(*param);
            // An inferred type that breaks the constraint gives way to it, and the arguments are checked against it.
            let inferred = inferred.filter(|ty| constraint.is_none_or(|c| given.len() > i || self.assignable(*ty, c)));
            let ty = inferred.unwrap_or_else(|| {
                self.type_params[*param as usize].default.or(constraint).unwrap_or(well_known::UNKNOWN)
            });
            full.push((*param, ty));
        }
        self.last_type_arguments = full.iter().map(|(_, ty)| *ty).collect();
        self.last_type_parameters = full.iter().map(|(p, _)| self.type_params[*p as usize].name.clone()).collect();
        let mut instantiated =
            self.types.substitute_signature(&Signature { type_params: Vec::new(), ..signature.clone() }, &full);
        instantiated.type_params = Vec::new();
        // A utility type over the parameters (`NonNullable<T>`) is worked out now that they have types.
        for param in &mut instantiated.params {
            param.ty = self.settle(param.ty);
        }
        instantiated.ret = self.settle(instantiated.ret);
        instantiated.this = instantiated.this.map(|ty| self.settle(ty));
        if let Some(predicate) = &mut instantiated.predicate {
            predicate.ty = predicate.ty.map(|ty| self.settle(ty));
        }
        instantiated
    }

    /// TS2344 for a type argument written at a call that breaks the constraint of its parameter, with the arguments
    /// before it in place.
    fn check_type_argument(&mut self, param: u32, given: TypeId, before: &[(u32, TypeId)], position: usize) {
        let Some(constraint) = self.types.constraint(param) else { return };
        let Some(span) = self.call_type_arg_spans.get(position).copied() else { return };
        let constraint = self.types.substitute(constraint, before);
        if !self.assignable(given, constraint) {
            let (shown, wanted) = (self.types.display(given), self.types.display(constraint));
            let message = format!("Type '{shown}' does not satisfy the constraint '{wanted}'.");
            self.report_numbered(codes::NOT_ASSIGNABLE, 2344, span, message);
        }
    }

    /// The signature a generic call uses: the arguments that are not functions are checked first and give their
    /// types; functions are checked against the parameter types those give, and their own types add to the
    /// inference.
    pub(crate) fn instantiate_at_call(
        &mut self,
        signature: &Signature,
        given: &[TypeId],
        args: &[rtc_swc::ast::ExprOrSpread],
    ) -> Signature {
        // A function with a parameter of no type needs the context; one without such parameters is checked first, as
        // the official compiler checks it.
        let is_function = |e: &rtc_swc::ast::Expr| match crate::flow::unparenthesized(e) {
            rtc_swc::ast::Expr::Arrow(arrow) => arrow.params.iter().any(untyped),
            rtc_swc::ast::Expr::Fn(function) => function.function.params.iter().any(|p| untyped(&p.pat)),
            _ => false,
        };
        let return_context = self.call_expected.take();
        let receiver = self.declared.call_receiver.take();
        let mut types: Vec<TypeId> = args
            .iter()
            .enumerate()
            .map(|(i, a)| {
                if is_function(&a.expr) {
                    return well_known::ERROR;
                }
                let context = self.pairs_context(signature, i, &a.expr);
                let ty = self.check_expr(&a.expr, context);
                if a.spread.is_some() { self.element_of(ty) } else { ty }
            })
            .collect();
        self.declared.call_receiver = receiver;
        if !given.is_empty() || !args.iter().any(|a| is_function(&a.expr)) {
            return self.instantiate_call(signature, given, &types, return_context);
        }
        let partial = self.instantiate_call(signature, given, &types, return_context);
        for (i, arg) in args.iter().enumerate() {
            if is_function(&arg.expr) {
                let expected = partial.params.get(i).map(|p| p.ty);
                types[i] = self.check_expr(&arg.expr, expected);
            }
        }
        self.declared.call_receiver = receiver;
        self.instantiate_call(signature, given, &types, return_context)
    }

    /// The context of an array literal given for an iterable of tuples (`new Map([["a", 1]])`): its elements are read
    /// as those tuples.
    fn pairs_context(&mut self, signature: &Signature, at: usize, arg: &rtc_swc::ast::Expr) -> Option<TypeId> {
        if !matches!(arg, rtc_swc::ast::Expr::Array(_)) {
            return None;
        }
        let expected = self.non_null(signature.params.get(at)?.ty);
        let element = self.iterated(expected)?;
        matches!(self.types.get(element), Type::Tuple { .. })
            .then(|| self.types.intern(Type::Array { element, readonly: false }))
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
        let parameters = map.iter().map(|(p, _)| self.type_params[*p as usize].name.clone()).collect();
        let arguments = map.iter().map(|(_, ty)| *ty).collect();
        let span = rtc_swc::common::Spanned::span(base);
        self.ir.type_arguments(self.file, span, crate::ir::TypeArguments { parameters, arguments });
    }

    /// Records the type arguments the last generic signature took as those of the call or the `new` at `span`.
    pub(crate) fn record_type_arguments(&mut self, span: Span) {
        let parameters = self.last_type_parameters.clone();
        let arguments = self.last_type_arguments.clone();
        self.ir.type_arguments(self.file, span, crate::ir::TypeArguments { parameters, arguments });
    }

    /// Infers the type parameters of `params` that `target` mentions from a value of type `source` given for it.
    pub(crate) fn infer(&mut self, target: TypeId, source: TypeId, params: &[u32], map: &mut Vec<(u32, TypeId)>) {
        if source == well_known::ERROR {
            return;
        }
        // A class value given for an object type infers from its static side.
        let source = match (self.types.get(source), self.types.get(target)) {
            (Type::Class(class), Type::Object { .. }) => self.types.class_shape(*class).unwrap_or(source),
            _ => source,
        };
        let target_type = self.types.get(target).clone();
        // The structure of a target is met by each member of a union.
        if let Type::Union(members) = self.types.get(source).clone()
            && !matches!(target_type, Type::Param(_) | Type::Union(_))
        {
            for member in members {
                self.infer(target, member, params, map);
            }
            return;
        }
        match target_type {
            Type::Param(param) if params.contains(&param) => self.add_candidate(param, source, map),
            Type::Array { element, .. } => match self.types.get(source).clone() {
                Type::Array { element: from, .. } => self.infer(element, from, params, map),
                Type::Tuple { elements, .. } => {
                    let from = self.types.union(&elements);
                    self.infer(element, from, params, map);
                }
                _ => {}
            },
            Type::Union(members) => self.infer_union(&members, source, params, map),
            // A tuple infers element by element; an array gives its element to each of them.
            Type::Tuple { elements, .. } => match self.types.get(source).clone() {
                Type::Tuple { elements: from, .. } => {
                    for (element, from) in elements.iter().zip(&from) {
                        self.infer(*element, *from, params, map);
                    }
                }
                Type::Array { element: from, .. } => {
                    for element in elements {
                        self.infer(element, from, params, map);
                    }
                }
                _ => {}
            },
            Type::Instance { generic, args } => self.infer_instance(target, (generic, &args), source, params, map),
            Type::Object { properties, calls } => self.infer_object(properties, &calls, source, params, map),
            _ => {}
        }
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
        let Type::Object { properties: from, calls: from_calls } = self.types.get(source).clone() else { return };
        for property in properties {
            if let Some(found) = from.iter().find(|p| p.name == property.name) {
                self.infer(property.ty, found.ty, params, map);
            }
        }
        if let (Some(call), Some(from_call)) = (calls.first(), from_calls.first()) {
            for (param, from_param) in call.params.iter().zip(&from_call.params) {
                self.infer(param.ty, from_param.ty, params, map);
            }
            self.infer(call.ret, from_call.ret, params, map);
        }
    }

    /// Inference into a union target. Its members with a structure infer first (`{ data: T }`, `Iterable<T>`); a type
    /// parameter of its own takes the members of `source` none of them met, less those the union names
    /// (`T | undefined`). When nothing is left it takes the whole of `source`, unless a structure said what it is.
    fn infer_union(&mut self, members: &[TypeId], source: TypeId, params: &[u32], map: &mut Vec<(u32, TypeId)>) {
        let (open, fixed): (Vec<TypeId>, Vec<TypeId>) =
            members.iter().copied().partition(|m| matches!(self.types.get(*m), Type::Param(_)));
        let mut rest = self.types.members(source);
        rest.retain(|m| !fixed.contains(m));
        let mut met: Vec<TypeId> = Vec::new();
        for member in fixed {
            if !self.types.mentions_param(member) {
                continue;
            }
            for given in &rest {
                let mut found = Vec::new();
                self.infer(member, *given, params, &mut found);
                if !found.is_empty() {
                    met.push(*given);
                    self.infer(member, *given, params, map);
                }
            }
        }
        rest.retain(|m| !met.contains(m));
        let given = match rest.as_slice() {
            [] if !met.is_empty() => return,
            [] => source,
            _ => self.types.union(&rest),
        };
        for open in open {
            self.infer(open, given, params, map);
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
        // An iterable takes what any other iterable gives.
        if let Some(element) = self.iterated(target)
            && matches!(args, [only, ..] if *only == element)
        {
            if self.iterable(source) {
                let from = self.element_of(source);
                self.infer(element, from, params, map);
            }
            return;
        }
        let expanded = self.types.expand(target);
        if expanded != target {
            self.infer(expanded, source, params, map);
        }
    }

    /// A candidate for type parameter `param`: widened unless the parameter is `const` or its constraint keeps
    /// literals; a later candidate that the first fits is wider and replaces it, one that fits neither way is left.
    fn add_candidate(&mut self, param: u32, source: TypeId, map: &mut Vec<(u32, TypeId)>) {
        let is_const = self.type_params[param as usize].is_const;
        let candidate = if is_const || self.types.constraint(param).is_some_and(|c| self.keeps_literals(c)) {
            source
        } else {
            self.types.widen(source)
        };
        match map.iter().position(|(p, _)| *p == param) {
            None => map.push((param, candidate)),
            Some(i) => {
                // The candidates are compared without `null` and `undefined`, which the result keeps from either.
                // A later candidate that the first fits is the wider one, and replaces it. Without a common
                // supertype the first stays, and the argument that gave the other one does not fit.
                let first = map[i].1;
                let nullish = [well_known::NULL, well_known::UNDEFINED];
                let (first_core, candidate_core) = (self.without(first, &nullish), self.without(candidate, &nullish));
                // Literals of one primitive join in a union, as the official compiler's common supertype does.
                let chosen = if self.literals_of_one_primitive(&[first_core, candidate_core]) {
                    self.types.union(&[first_core, candidate_core])
                } else if !self.assignable(candidate_core, first_core) && self.assignable(first_core, candidate_core) {
                    candidate_core
                } else {
                    first_core
                };
                let mut members = vec![chosen];
                for both in [first, candidate] {
                    members.extend(self.types.members(both).into_iter().filter(|m| nullish.contains(m)));
                }
                map[i].1 = self.types.union(&members);
            }
        }
    }

    /// Whether every member of `types` is a literal and all are literals of one primitive or members of one enum.
    fn literals_of_one_primitive(&self, types: &[TypeId]) -> bool {
        let enum_of = |ty: &TypeId| match self.types.get(*ty) {
            Type::EnumMember { enum_id, .. } => Some(*enum_id),
            _ => None,
        };
        let base = |m: TypeId| match self.types.get(m) {
            Type::StringLiteral(_) => Some(well_known::STRING),
            Type::NumberLiteral(_) => Some(well_known::NUMBER),
            Type::BooleanLiteral(_) => Some(well_known::BOOLEAN),
            _ => None,
        };
        let members: Vec<TypeId> = types.iter().flat_map(|t| self.types.members(*t)).collect();
        if let Some(first) = members.first().and_then(enum_of) {
            return members.iter().all(|m| enum_of(m) == Some(first));
        }
        let bases: Vec<Option<TypeId>> = members.into_iter().map(base).collect();
        bases.first().copied().flatten().is_some_and(|first| bases.iter().all(|b| *b == Some(first)))
    }

    /// `ty` without the members `left_out`.
    fn without(&mut self, ty: TypeId, left_out: &[TypeId]) -> TypeId {
        let kept: Vec<TypeId> = self.types.members(ty).into_iter().filter(|m| !left_out.contains(m)).collect();
        self.types.union(&kept)
    }

    /// Whether a constraint asks for literal types to be kept: a primitive or a union of them.
    fn keeps_literals(&self, constraint: TypeId) -> bool {
        // `keyof T` is made of literals, as the official compiler's index types are.
        if matches!(self.types.get(constraint), Type::Utility { name, .. } if name == crate::type_ops::KEYOF) {
            return true;
        }
        self.types.members(constraint).iter().all(|m| {
            matches!(self.types.get(*m), Type::String | Type::Number | Type::Boolean | Type::BigInt | Type::Symbol)
                || matches!(
                    self.types.get(*m),
                    Type::StringLiteral(_) | Type::NumberLiteral(_) | Type::BooleanLiteral(_)
                )
        })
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
