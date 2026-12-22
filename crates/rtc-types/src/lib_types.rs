//! The generic types of the library that the checker models (007 T017, FR-001): `Promise`, `PromiseLike`,
//! `Generator`, `Iterator`, `Iterable`, `IterableIterator` and their async forms. Each is a generic of the interner
//! whose body holds the members a program uses, typed loosely until the library's declarations are checked; what
//! matters is its type arguments, which `await`, `async` functions, generators and `for…of` read.

use crate::binder::Checker;
use crate::generics::TypeParamInfo;
use crate::intern::{Property, Type, TypeId, well_known};

/// The modelled generics of the library, with their type parameters and the members of their bodies.
const LIBRARY: &[(&str, &[&str], &[&str])] = &[
    ("Promise", &["T"], &["then", "catch", "finally"]),
    ("PromiseLike", &["T"], &["then"]),
    ("Generator", &["T", "TReturn", "TNext"], &["next", "return", "throw"]),
    ("AsyncGenerator", &["T", "TReturn", "TNext"], &["next", "return", "throw"]),
    ("Iterator", &["T", "TReturn", "TNext"], &["next"]),
    ("AsyncIterator", &["T", "TReturn", "TNext"], &["next"]),
    ("Iterable", &["T"], &[]),
    ("AsyncIterable", &["T"], &[]),
    ("IterableIterator", &["T"], &["next"]),
    ("AsyncIterableIterator", &["T"], &["next"]),
];

/// How many aliases of aliases [`Checker::unaliased`] opens.
const MAX_ALIASES: usize = 8;

/// The library types a `for…of` iterates or an iteration method returns, whose first type argument is the element.
const ITERATED: &[&str] = &[
    "Generator",
    "Iterator",
    "Iterable",
    "IterableIterator",
    "AsyncGenerator",
    "AsyncIterable",
    "AsyncIterableIterator",
];

/// The methods that make an object iterable.
const ITERATION_METHODS: [&str; 2] = ["[Symbol.iterator]", "[Symbol.asyncIterator]"];

/// What a function is, for its returns and its `yield`s.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct FunctionKind {
    /// Declared `async`.
    pub is_async: bool,
    /// Declared with `*`.
    pub is_generator: bool,
    /// A function expression or an arrow: one whose end is never reached returns `never`, not `void`.
    pub is_expression: bool,
}

impl Checker {
    /// The interner's index of the library generic `name`, when the program does not declare a type of that name.
    pub(crate) fn library_generic(&mut self, name: &str) -> Option<u32> {
        let (_, params, members) = LIBRARY.iter().find(|(n, _, _)| *n == name)?;
        if self.lookup_type_name(name).is_some() {
            return None;
        }
        if let Some(id) = self.library_generics.get(name) {
            return Some(*id);
        }
        let ids: Vec<u32> = params
            .iter()
            .enumerate()
            .map(|(i, param)| {
                let id = u32::try_from(self.type_params.len()).expect("fewer type parameters than u32::MAX");
                let ty = self.types.intern(Type::Param(id));
                self.types.set_name(ty, param);
                // A generator's return and next types default to `any`, read as the error type.
                let default = (i > 0).then_some(well_known::ERROR);
                self.type_params.push(TypeParamInfo { name: (*param).to_owned(), default, is_const: false });
                id
            })
            .collect();
        let anything = self.types.intern(Type::Array { element: well_known::ERROR, readonly: false });
        let loose = self.types.intern(Type::Object {
            properties: Vec::new(),
            calls: vec![crate::intern::Signature {
                params: vec![crate::intern::Parameter {
                    name: "args".to_owned(),
                    ty: anything,
                    optional: false,
                    rest: true,
                }],
                ret: well_known::ERROR,
                type_params: Vec::new(),
                predicate: None,
                method: false,
            }],
        });
        let mut properties: Vec<Property> = members.iter().map(|m| Property::new(*m, loose)).collect();
        properties.sort_by(|a, b| a.name.cmp(&b.name));
        let body = self.types.intern(Type::Object { properties, calls: Vec::new() });
        let generic = self.types.new_generic(name, ids);
        self.types.set_generic_body(generic, body);
        self.library_generics.insert(name.to_owned(), generic);
        Some(generic)
    }

    /// An instance of the library generic `name` with `args`.
    pub(crate) fn library_instance(&mut self, name: &str, args: Vec<TypeId>) -> TypeId {
        match self.library_generic(name) {
            Some(generic) => self.types.intern(Type::Instance { generic, args }),
            None => well_known::ERROR,
        }
    }

    /// The type argument `index` of an instance of one of the library generics `names`.
    fn library_argument(&self, ty: TypeId, names: &[&str], index: usize) -> Option<TypeId> {
        let Type::Instance { generic, args } = self.types.get(ty) else { return None };
        let is_one = names.iter().any(|n| self.library_generics.get(*n) == Some(generic));
        if is_one { args.get(index).copied() } else { None }
    }

    /// The library type an alias names (`type P<T> = Promise<T>`), or `ty` itself.
    pub(crate) fn unaliased(&mut self, ty: TypeId) -> TypeId {
        let mut current = ty;
        for _ in 0..MAX_ALIASES {
            let Type::Instance { generic, .. } = self.types.get(current) else { return ty };
            if self.library_generics.values().any(|g| g == generic) {
                return current;
            }
            current = self.types.expand_once(current);
        }
        ty
    }

    /// `ty` with the generic types of the program it names, alone or in a union, replaced by what they stand for. Those
    /// of the library stay: what reads them wants their arguments.
    pub(crate) fn opened(&mut self, ty: TypeId) -> TypeId {
        match self.types.get(ty).clone() {
            Type::Instance { .. } => self.open_instance(ty),
            Type::Union(members) if members.iter().any(|m| matches!(self.types.get(*m), Type::Instance { .. })) => {
                let opened: Vec<TypeId> = members.into_iter().map(|m| self.open_instance(m)).collect();
                let union = self.types.union(&opened);
                if let (Some(name), None) = (self.types.name(ty).map(str::to_owned), self.types.name(union)) {
                    self.types.set_name(union, &name);
                }
                union
            }
            _ => ty,
        }
    }

    pub(crate) fn open_instance(&mut self, ty: TypeId) -> TypeId {
        let named = self.unaliased(ty);
        match self.types.get(named) {
            Type::Instance { generic, .. } if self.library_generics.values().any(|g| g == generic) => named,
            Type::Instance { generic, args } => {
                let (generic, args) = (*generic, args.clone());
                let opened = self.types.expand(ty);
                self.keep_this(generic, &args, opened);
                opened
            }
            _ => self.types.expand(ty),
        }
    }

    /// TS1064 for the return type of an `async` function that is not the library's `Promise`.
    pub(crate) fn check_async_annotation(
        &mut self,
        kind: FunctionKind,
        annotation: &rtc_swc::ast::TsTypeAnn,
        declared: TypeId,
    ) {
        use rtc_swc::common::Spanned;
        let named = self.unaliased(declared);
        let promise = self.library_argument(named, &["Promise"], 0).is_some();
        if !kind.is_async || kind.is_generator || promise || declared == well_known::ERROR {
            return;
        }
        let shown = self.types.display(declared);
        let message = format!(
            "The return type of an async function or method must be the global Promise<T> type. Did you mean to write 'Promise<{shown}>'?"
        );
        self.report_official(1064, annotation.type_ann.span(), message);
    }

    /// The type `await` gives a value: what a promise holds, member by member, and the value itself otherwise.
    pub(crate) fn awaited(&mut self, ty: TypeId) -> TypeId {
        let members: Vec<TypeId> = self
            .types
            .members(ty)
            .into_iter()
            .map(|m| self.library_argument(m, &["Promise", "PromiseLike"], 0).map_or(m, |inner| self.awaited(inner)))
            .collect();
        self.types.union(&members)
    }

    /// The element a generator, an iterator or an iterable yields, for `for…of`.
    pub(crate) fn iterated(&self, ty: TypeId) -> Option<TypeId> {
        self.library_argument(ty, ITERATED, 0).or_else(|| self.iterated_by_method(ty))
    }

    /// The type of the function `new Promise(…)` takes, which gives the parameters of an arrow their types: the
    /// functions that settle the promise, with the value its type argument tells.
    pub(crate) fn promise_executor(&mut self, new: &rtc_swc::ast::NewExpr) -> Option<TypeId> {
        let rtc_swc::ast::Expr::Ident(name) = new.callee.as_ref() else { return None };
        if &*name.sym != "Promise" || self.lookup(&name.sym).is_some() {
            return None;
        }
        let written = new.type_args.iter().flat_map(|a| &a.params).next().map(|t| self.resolve(t));
        let value = written.unwrap_or(well_known::ERROR);
        let types = &mut self.types;
        let resolve = crate::builtins::function(types, &[("value", value, true, false)], well_known::VOID);
        let reject = crate::builtins::function(types, &[("reason", well_known::ERROR, true, false)], well_known::VOID);
        let settle = [("resolve", resolve, false, false), ("reject", reject, false, false)];
        Some(crate::builtins::function(types, &settle, well_known::VOID))
    }

    /// The member of `object` that a read by a well-known symbol gives (`object[Symbol.iterator]`): the one the object
    /// declares, or the iteration method of an array, a tuple or a string.
    pub(crate) fn symbol_keyed_member(&mut self, object: TypeId, key: &rtc_swc::ast::Expr) -> Option<TypeId> {
        let rtc_swc::ast::Expr::Member(member) = key else { return None };
        let rtc_swc::ast::Expr::Ident(symbol) = member.obj.as_ref() else { return None };
        let rtc_swc::ast::MemberProp::Ident(name) = &member.prop else { return None };
        if &*symbol.sym != "Symbol" {
            return None;
        }
        let object = self.types.expand(object);
        if &*name.sym == "iterator"
            && matches!(
                self.types.get(object),
                Type::Array { .. } | Type::Tuple { .. } | Type::String | Type::StringLiteral(_)
            )
        {
            let element = self.element_of(object);
            let iterator = self.library_instance("IterableIterator", vec![element]);
            return Some(crate::builtins::function(&mut self.types, &[], iterator));
        }
        self.own_property(object, &format!("[Symbol.{}]", name.sym))
    }

    /// The element an object with a `[Symbol.iterator]` or `[Symbol.asyncIterator]` method yields: the type
    /// argument of the library type the method returns; for an iterator of the program's own, the error type, as
    /// the members of its results are not followed.
    fn iterated_by_method(&self, ty: TypeId) -> Option<TypeId> {
        let object = match self.types.get(ty) {
            Type::Instance { generic, .. } => self.types.generic_body(*generic),
            _ => ty,
        };
        let Type::Object { properties, .. } = self.types.get(object) else { return None };
        let method = properties.iter().find(|p| ITERATION_METHODS.contains(&p.name.as_str()))?;
        let Type::Object { calls, .. } = self.types.get(method.ty) else { return Some(well_known::ERROR) };
        let element =
            |ret| self.library_argument(ret, ITERATED, 0).or_else(|| self.library_argument(ret, &["AsyncIterator"], 0));
        let returned = calls.first().and_then(|call| element(call.ret));
        // Inside a generic type the element may name its type parameters, which this instance replaces.
        Some(
            returned
                .filter(|element| object == ty || !self.types.mentions_param(*element))
                .unwrap_or(well_known::ERROR),
        )
    }

    /// The type a `return` of a function of `kind` declared to return `declared` must fit: what the promise of an
    /// `async` function holds, the return type of a generator.
    pub(crate) fn return_target(&self, kind: FunctionKind, declared: TypeId) -> TypeId {
        if kind.is_generator {
            let names = if kind.is_async { ["AsyncGenerator", "AsyncIterator"] } else { ["Generator", "Iterator"] };
            return self.library_argument(declared, &names, 1).unwrap_or(well_known::ERROR);
        }
        if kind.is_async {
            return self.library_argument(declared, &["Promise"], 0).unwrap_or(well_known::ERROR);
        }
        declared
    }

    /// A generator's return type: `void` is TS2505, and a type no generator fits, one that is not an iterator or a
    /// generator of the library, TS2322.
    pub(crate) fn check_generator_annotation(
        &mut self,
        kind: FunctionKind,
        annotation: &rtc_swc::ast::TsTypeAnn,
        declared: TypeId,
    ) {
        use rtc_swc::common::Spanned;
        let at = annotation.type_ann.span();
        if declared == well_known::VOID {
            self.report_official(2505, at, "A generator cannot have a 'void' type annotation.".to_owned());
            return;
        }
        if self.yield_target(kind, Some(declared)).is_some() || declared == well_known::ERROR {
            return;
        }
        let name = if kind.is_async { "AsyncGenerator" } else { "Generator" };
        let generator = self.library_instance(name, vec![well_known::NEVER, well_known::VOID, well_known::UNKNOWN]);
        if !self.assignable(generator, declared) {
            let message = self.not_assignable(generator, declared, false);
            self.report(crate::codes::NOT_ASSIGNABLE, at, message);
        }
    }

    /// The type a `yield` of a generator declared to return `declared` must fit.
    pub(crate) fn yield_target(&self, kind: FunctionKind, declared: Option<TypeId>) -> Option<TypeId> {
        let names = if kind.is_async { ["AsyncGenerator", "AsyncIterator"] } else { ["Generator", "Iterator"] };
        declared.and_then(|d| {
            self.library_argument(d, &names, 0)
                .or_else(|| self.library_argument(d, &["Iterable", "IterableIterator"], 0))
        })
    }

    /// The type a function of `kind` returns from what its body returns and yields, without an annotation.
    pub(crate) fn inferred_return(&mut self, kind: FunctionKind, returned: TypeId, yielded: TypeId) -> TypeId {
        match (kind.is_async, kind.is_generator) {
            (false, false) => returned,
            (true, false) => {
                let inner = self.awaited(returned);
                self.library_instance("Promise", vec![inner])
            }
            (false, true) => self.library_instance("Generator", vec![yielded, returned, well_known::UNKNOWN]),
            (true, true) => self.library_instance("AsyncGenerator", vec![yielded, returned, well_known::UNKNOWN]),
        }
    }

    /// `yield value`: the value against what the generator yields (TS2322 at it), recorded for an inferred
    /// generator type; its own value is what the caller sends back, the declared generator's third argument (the
    /// error type without one). `yield* source`: what the source yields against the same, and its value what a
    /// delegated generator returns.
    pub(crate) fn yield_expr(&mut self, value: &rtc_swc::ast::YieldExpr, typed_context: bool) -> TypeId {
        let (kind, declared) = self.returns.last().map_or((FunctionKind::default(), None), |r| (r.kind, r.declared));
        // Its value used where nothing types it, in a generator without a return type, is implicitly any (TS7057); the
        // value of `yield*` is what the source returns.
        if !typed_context && declared.is_none() && !value.delegate {
            let message = "'yield' expression implicitly results in an 'any' type because its containing generator lacks a return-type annotation.";
            self.report_numbered(crate::codes::IMPLICIT_ANY, 7057, value.span, message.to_owned());
        }
        let target = self.yield_target(kind, declared);
        // The value of `yield` is what the caller sends back: the declared generator's third argument.
        let sent = declared.and_then(|d| self.library_argument(d, &["Generator", "AsyncGenerator"], 2));
        let mut result = sent.unwrap_or(well_known::ERROR);
        let ty = match (&value.arg, target) {
            (Some(arg), Some(target)) if !value.delegate => {
                use rtc_swc::common::Spanned;
                self.check_against(arg, target, arg.span(), false)
            }
            // `yield* source` yields what the source yields, which must fit, and is what a delegated generator
            // returns.
            (Some(arg), target) if value.delegate => {
                use rtc_swc::common::Spanned;
                let source = self.check_expr(arg, None);
                let element = self.element_of(source);
                if let Some(target) = target
                    && !self.assignable(element, target)
                {
                    let message = self.not_assignable(element, target, false);
                    self.report(crate::codes::NOT_ASSIGNABLE, arg.span(), message);
                }
                let names = ["Generator", "AsyncGenerator"];
                result = self.library_argument(source, &names, 1).unwrap_or(well_known::ERROR);
                element
            }
            (Some(arg), _) => {
                let ty = self.check_expr(arg, None);
                self.types.widen(ty)
            }
            // A bare `yield` yields `undefined`, which the generator's yield type must take.
            (None, target) => {
                if let Some(target) = target
                    && !self.assignable(well_known::UNDEFINED, target)
                {
                    let message = self.not_assignable(well_known::UNDEFINED, target, false);
                    self.report(crate::codes::NOT_ASSIGNABLE, value.span, message);
                }
                well_known::UNDEFINED
            }
        };
        if let Some(context) = self.returns.last_mut() {
            context.yielded.push(ty);
        }
        result
    }
}
