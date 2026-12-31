//! The generic types of the library that `await`, `async` functions, generators and `for…of` read:
//! `Promise`, `PromiseLike`, `Generator`, `Iterator`, `Iterable`, `IterableIterator` and their async forms, which
//! `library.rs` declares. Each stays an instance of its generic, so its type arguments can be read.

use rtc_swc::common::Spanned;

use crate::binder::Checker;
use crate::inferred_results::GivenValue;
use crate::intern::{Type, TypeId, ValueTypes, well_known};
use crate::thenables::Awaiting;

/// The generics of the library whose type arguments the checker reads.
const LIBRARY: [&str; 18] = [
    "Promise",
    "PromiseLike",
    "Generator",
    "AsyncGenerator",
    "Iterator",
    "AsyncIterator",
    "Iterable",
    "AsyncIterable",
    "IterableIterator",
    "AsyncIterableIterator",
    "ArrayIterator",
    "StringIterator",
    "MapIterator",
    "SetIterator",
    "RegExpStringIterator",
    "IteratorObject",
    "IteratorResult",
    "IteratorReturnResult",
];

/// The names of the members that give an iterator.
pub(crate) const ITERATOR: &str = "[Symbol.iterator]";
pub(crate) const ASYNC_ITERATOR: &str = "[Symbol.asyncIterator]";

/// The generics a `for…of` or a `for await…of` iterates, whose first type argument is the element.
const ITERATED: [&str; 12] = [
    "Generator",
    "Iterable",
    "IterableIterator",
    "AsyncGenerator",
    "AsyncIterable",
    "AsyncIterableIterator",
    "ArrayIterator",
    "StringIterator",
    "MapIterator",
    "SetIterator",
    "RegExpStringIterator",
    "IteratorObject",
];

/// The generics that `for await…of` alone iterates.
const ITERATED_ASYNC: [&str; 3] = ["AsyncGenerator", "AsyncIterable", "AsyncIterableIterator"];

/// The generics an iteration method returns that are not iterable themselves.
const ITERATORS: [&str; 2] = ["Iterator", "AsyncIterator"];

/// How many aliases of aliases [`Checker::unaliased`] opens.
const MAX_ALIASES: usize = 8;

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
        if !LIBRARY.contains(&name) || self.lookup_type_name(name).is_some() {
            return None;
        }
        // Naming it opens the library, which records them all.
        self.library_generic_type(name).map(|(_, generic)| generic)
    }

    /// Records the interner's index of each generic whose type arguments are read, once the library is open.
    pub(crate) fn record_library_generics(&mut self) {
        for name in LIBRARY {
            if let Some((_, generic)) = self.library_scope_of(name).and_then(|scope| scope.generic_of(name)) {
                self.library_generics.insert(name.to_owned(), generic);
                match name {
                    "Iterable" => self.types.set_iterable(generic),
                    "Promise" | "PromiseLike" => self.types.set_promise(generic),
                    "IteratorReturnResult" => self.types.set_last_step(generic),
                    _ => {}
                }
            }
        }
    }

    /// Opens the library and records its declarations of arrays and strings, which any comparison may need.
    pub(crate) fn record_value_types(&mut self) {
        let values = ValueTypes {
            array: self.library_generic_type("Array").map(|(_, generic)| generic),
            readonly_array: self.library_generic_type("ReadonlyArray").map(|(_, generic)| generic),
            string: self.library_type("String"),
        };
        self.types.set_value_types(values);
    }

    /// An instance of the library generic `name` with `args`.
    pub(crate) fn library_instance(&mut self, name: &str, args: Vec<TypeId>) -> TypeId {
        match self.library_generic(name) {
            Some(generic) => {
                // The parameters left out take their defaults.
                let params = self.types.generic_params(generic);
                let missing = params.iter().skip(args.len());
                let defaults: Vec<TypeId> =
                    missing.map(|p| self.types.type_default(*p).unwrap_or(well_known::UNKNOWN)).collect();
                let args = args.into_iter().chain(defaults).collect();
                self.types.intern(Type::Instance { generic, args })
            }
            None => well_known::ERROR,
        }
    }

    /// `ty` with the aliases of a library generic around it opened: `type Later<T> = Promise<T>` is a `Promise`.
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

    /// Whether a generic is the library's `PromiseLike`.
    pub(crate) fn is_thenable_generic(&self, generic: u32) -> bool {
        self.library_generics.get("PromiseLike") == Some(&generic)
    }

    /// What a promise of the library is resolved with.
    pub(crate) fn promised(&mut self, ty: TypeId) -> Option<TypeId> {
        self.library_argument(ty, &["Promise", "PromiseLike"], 0)
    }

    /// The type argument `index` of an instance of one of the library generics `names`.
    pub(crate) fn library_argument(&mut self, ty: TypeId, names: &[&str], index: usize) -> Option<TypeId> {
        let ty = self.unaliased(ty);
        let Type::Instance { generic, args } = self.types.get(ty) else { return None };
        let is_one = names.iter().any(|n| self.library_generics.get(*n) == Some(generic));
        if is_one { args.get(index).copied() } else { None }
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
            // What a body being checked gives is not known yet.
            Type::Instance { generic, .. } if self.declared.recursive_returns.is_pending(*generic) => named,
            Type::Instance { generic, args } => {
                let (generic, args) = (*generic, args.clone());
                let opened = self.types.expand(ty);
                let opened = self.settle_opened(opened);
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

    /// Whether only `for await…of` iterates a value of type `ty`.
    pub(crate) fn iterates_async_alone(&mut self, ty: TypeId) -> bool {
        if self.library_argument(ty, &ITERATED_ASYNC, 0).is_some() {
            return true;
        }
        let expanded = self.types.expand(ty);
        self.own_property(expanded, ASYNC_ITERATOR).is_some() && self.own_property(expanded, ITERATOR).is_none()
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
        self.member_of_symbol(object, &format!("[Symbol.{}]", name.sym))
    }

    pub(crate) fn member_of_symbol(&mut self, object: TypeId, name: &str) -> Option<TypeId> {
        let object = self.types.expand(object);
        let library = match self.types.get(object).clone() {
            Type::Union(members) => {
                let all = members.into_iter().map(|member| self.member_of_symbol(member, name));
                let all = all.collect::<Option<Vec<TypeId>>>()?;
                return Some(self.types.union(&all));
            }
            Type::Param(param) => {
                let constraint = self.types.constraint(param).filter(|constraint| *constraint != object)?;
                return self.member_of_symbol(constraint, name);
            }
            Type::Array { .. } | Type::Tuple { .. } => Some("ArrayIterator"),
            Type::String | Type::Template { .. } | Type::StringLiteral(_) => Some("StringIterator"),
            _ => None,
        };
        if let Some(library) = library.filter(|_| name == ITERATOR) {
            let element = self.element_of(object);
            let iterator = self.library_instance(library, vec![element]);
            return Some(crate::builtins::function(&mut self.types, &[], iterator));
        }
        self.own_property(object, name).map(|own| self.inferred_member(object, name).unwrap_or(own))
    }

    /// The element an iterable yields, for `for…of`, spreads and patterns: the type argument of one of the library, the
    /// element of an array type an interface extends, or what the iterator its `[Symbol.iterator]()` returns gives.
    pub(crate) fn iterated(&mut self, ty: TypeId) -> Option<TypeId> {
        if let Some(element) = self.library_argument(ty, &ITERATED, 0) {
            return Some(element);
        }
        let expanded = self.types.expand(ty);
        if self.is_array_like(expanded) {
            return self.own_property(expanded, crate::intern::NUMBER_INDEX_KEY);
        }
        let method = [ITERATOR, ASYNC_ITERATOR].iter().find_map(|name| self.own_property(expanded, name))?;
        let Some(signature) = self.first_signature(method) else { return Some(well_known::ERROR) };
        // A method that returns `this` returns the object itself.
        let iterator = if signature.ret == well_known::ERROR { expanded } else { signature.ret };
        if let Some(element) =
            self.library_argument(iterator, &ITERATED, 0).or_else(|| self.library_argument(iterator, &ITERATORS, 0))
        {
            return Some(element);
        }
        let next = self.property(iterator, "next").and_then(|next| self.first_signature(next));
        // An asynchronous iterator gives a promise of each result.
        let result = next.map_or(well_known::ERROR, |next| self.awaited(next.ret));
        if result == well_known::ERROR {
            return Some(well_known::ERROR);
        }
        // What the iterator returns at its end is no element.
        if let Some(element) = self.library_argument(result, &["IteratorResult"], 0) {
            return Some(element);
        }
        // The object of the last step, the one with `done: true`, has no element.
        let results = self.types.members(result);
        let yielded: Vec<TypeId> =
            results.into_iter().filter(|m| self.property(*m, "done") != Some(well_known::TRUE)).collect();
        let yielded = self.types.union(&yielded);
        Some(self.property(yielded, "value").unwrap_or(well_known::ERROR))
    }

    /// Whether a generic of the interner is the library's `Iterable`.
    pub(crate) fn is_iterable_generic(&self, generic: u32) -> bool {
        self.library_generics.get("Iterable") == Some(&generic)
    }

    /// The type a `return` of a function of `kind` declared to return `declared` must fit: what the promise of an
    /// `async` function holds, the return type of a generator.
    pub(crate) fn return_target(&mut self, kind: FunctionKind, declared: TypeId) -> TypeId {
        if kind.is_generator {
            let names = if kind.is_async {
                ["AsyncGenerator", "AsyncIterator", "AsyncIterableIterator"]
            } else {
                ["Generator", "Iterator", "IterableIterator"]
            };
            let returned = self.library_argument(declared, &names, 1);
            let returned = returned.or_else(|| self.returned_at_end(declared, kind.is_async));
            return returned.unwrap_or(well_known::ERROR);
        }
        if kind.is_async {
            // Another type is TS1064, and what is returned still fits what awaiting it gives.
            return self.library_argument(declared, &["Promise"], 0).unwrap_or_else(|| self.awaited(declared));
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
        let at = annotation.type_ann.span();
        if declared == well_known::VOID {
            self.report_official(2505, at, "A generator cannot have a 'void' type annotation.".to_owned());
            return;
        }
        if self.yield_target(kind, Some(declared)).is_some() || declared == well_known::ERROR {
            return;
        }
        let name = if kind.is_async { "AsyncGenerator" } else { "Generator" };
        // What an iterator alone returns and takes is compared where the body gives it.
        let arguments = match self.iterated(declared) {
            Some(yields) => {
                let returned = self.returned_at_end(declared, kind.is_async).unwrap_or(yields);
                vec![yields, returned, well_known::UNKNOWN]
            }
            None => vec![well_known::ERROR; 3],
        };
        let generator = self.library_instance(name, arguments);
        if !self.assignable(generator, declared) {
            let message = self.not_assignable(generator, declared, false);
            self.report(crate::codes::NOT_ASSIGNABLE, at, message);
        }
    }

    /// The type a `yield` of a generator declared to return `declared` must fit.
    pub(crate) fn yield_target(&mut self, kind: FunctionKind, declared: Option<TypeId>) -> Option<TypeId> {
        let names = if kind.is_async {
            ["AsyncGenerator", "AsyncIterator", "AsyncIterable", "AsyncIterableIterator"]
        } else {
            ["Generator", "Iterator", "Iterable", "IterableIterator"]
        };
        declared.and_then(|d| self.library_argument(d, &names, 0))
    }

    /// What iterating a value of a type that is no generator gives; none for one that cannot be iterated.
    fn elements_of_other(&mut self, ty: TypeId) -> Option<TypeId> {
        let ty = self.types.expand(ty);
        match self.types.get(ty) {
            Type::Array { .. } | Type::Tuple { .. } | Type::String => Some(self.element_of(ty)),
            _ => self.iterated(ty),
        }
    }

    /// What a generator expression yields where its context expects it to return `expected`: of a union, the members a
    /// generator may be count.
    pub(crate) fn expected_yield(&mut self, kind: FunctionKind, expected: TypeId) -> Option<TypeId> {
        if !kind.is_generator {
            return None;
        }
        let members = self.types.members(expected);
        // Any other iterable of a union counts with its elements, though no generator fits it.
        let found: Vec<TypeId> = members
            .into_iter()
            .filter_map(|m| self.yield_target(kind, Some(m)).or_else(|| self.elements_of_other(m)))
            .collect();
        (!found.is_empty()).then(|| self.types.union(&found))
    }

    /// What the caller of a generator expression sends to it where its context expects it to return `expected`: of a union,
    /// the one member that is a generator tells.
    pub(crate) fn expected_sent(&mut self, kind: FunctionKind, expected: TypeId) -> Option<TypeId> {
        if !kind.is_generator {
            return None;
        }
        let name = if kind.is_async { "AsyncGenerator" } else { "Generator" };
        let members = self.types.members(expected);
        let found: Vec<TypeId> =
            members.into_iter().filter_map(|member| self.library_argument(member, &[name], 2)).collect();
        let [sent] = found.as_slice() else { return None };
        (!matches!(*sent, well_known::ERROR | well_known::UNKNOWN)).then_some(*sent)
    }

    /// What a function expression of `kind` returns where its context expects it to return `expected`, in the same way.
    pub(crate) fn expected_return(&mut self, kind: FunctionKind, expected: TypeId) -> Option<TypeId> {
        let is_known = |ty: &TypeId| !matches!(*ty, well_known::ERROR | well_known::VOID);
        if !kind.is_generator {
            return Some(self.return_target(kind, expected)).filter(is_known);
        }
        let members = self.types.members(expected);
        let found: Vec<TypeId> = members.into_iter().map(|m| self.return_target(kind, m)).filter(is_known).collect();
        (!found.is_empty()).then(|| self.types.union(&found))
    }

    /// The type a function of `kind` returns from what its body returns and yields, and what its context says it is sent,
    /// without an annotation.
    pub(crate) fn inferred_return(
        &mut self,
        kind: FunctionKind,
        returned: TypeId,
        (yielded, sent): (TypeId, Option<TypeId>),
    ) -> TypeId {
        let sent = sent.unwrap_or(well_known::UNKNOWN);
        match (kind.is_async, kind.is_generator) {
            (false, false) => returned,
            (true, false) => {
                let inner = self.awaited(returned);
                self.library_instance("Promise", vec![inner])
            }
            (false, true) => self.library_instance("Generator", vec![yielded, returned, sent]),
            (true, true) => self.library_instance("AsyncGenerator", vec![yielded, returned, sent]),
        }
    }

    /// The context of `source` in `yield* source`: an iterable of what the generator yields, or a generator of it that
    /// returns what is expected of the whole expression.
    fn delegated_context(&mut self, yielded: Option<TypeId>, returned: Option<TypeId>) -> Option<TypeId> {
        let element = yielded.unwrap_or(well_known::ERROR);
        let iterable = yielded.map(|element| self.library_instance("Iterable", vec![element]));
        let generator = returned
            .filter(|ty| *ty != well_known::ERROR)
            .map(|returned| self.library_instance("Generator", vec![element, returned, well_known::UNKNOWN]));
        let contexts: Vec<TypeId> = iterable.into_iter().chain(generator).collect();
        (!contexts.is_empty()).then(|| self.types.union(&contexts))
    }

    /// A `yield` without a value at `at`, in a generator that yields `target`: it yields `undefined`.
    fn bare_yield(&mut self, at: rtc_swc::common::Span, target: Option<TypeId>) -> TypeId {
        if let Some(target) = target
            && !self.assignable(well_known::UNDEFINED, target)
        {
            let message = self.not_assignable(well_known::UNDEFINED, target, false);
            self.report(crate::codes::NOT_ASSIGNABLE, at, message);
        }
        well_known::UNDEFINED
    }

    /// `yield value`: the value against what the generator yields (TS2322 at it), recorded for an inferred
    /// generator type; its own value is what the caller sends back, the declared generator's third argument (the
    /// error type without one). `yield* source`: what the source yields against the same, and its value what a
    /// delegated generator returns.
    pub(crate) fn yield_expr(&mut self, value: &rtc_swc::ast::YieldExpr, context: Option<TypeId>) -> TypeId {
        let (kind, declared) = self.returns.last().map_or((FunctionKind::default(), None), |r| (r.kind, r.declared));
        // Its value used where nothing types it, in a generator without a return type, is implicitly any (TS7057); the
        // value of `yield*` is what the source returns.
        let expected_sent = self.returns.last().and_then(|r| r.expected_sent);
        if context.is_none() && declared.is_none() && expected_sent.is_none() && !value.delegate {
            let message = "'yield' expression implicitly results in an 'any' type because its containing generator lacks a return-type annotation.";
            self.report_numbered(crate::codes::IMPLICIT_ANY, 7057, value.span, message.to_owned());
        }
        let target = self.yield_target(kind, declared).or_else(|| self.iterated(declared?));
        let expected = target.or_else(|| self.returns.last().and_then(|r| r.expected_yield));
        // The value of `yield` is what the caller sends back: the declared generator's third argument.
        let sent = declared.and_then(|d| self.library_argument(d, &["Generator", "AsyncGenerator"], 2));
        let mut result = sent.or(expected_sent).unwrap_or(well_known::ERROR);
        let mut given = None;
        let ty = match (&value.arg, target) {
            (Some(arg), Some(target)) if !value.delegate => {
                self.check_given(arg, target, arg.span(), kind.is_async.then_some(Awaiting::Yielded))
            }
            // `yield* source` yields what the source yields, which must fit, and is what a delegated generator
            // returns.
            (Some(arg), target) if value.delegate => {
                let context = self.delegated_context(expected, context);
                let source = self.check_expr(arg, context);
                self.check_iterated(source, arg.span(), kind.is_async);
                self.check_sends(source, sent, arg.span(), kind.is_async);
                let element = if kind.is_async { self.awaited_element(source) } else { self.element_of(source) };
                if let Some(target) = target
                    && !self.assignable(element, target)
                {
                    let message = self.not_assignable(element, target, false);
                    self.report(crate::codes::NOT_ASSIGNABLE, arg.span(), message);
                }
                if let Some(target) = target {
                    self.record_lost(arg.span(), element, target);
                }
                let returned = self.record_delegation(source, (value.span.lo, arg.span()), kind.is_async);
                result = returned.unwrap_or(well_known::ERROR);
                element
            }
            (Some(arg), _) => {
                let ty = self.check_expr(arg, expected);
                let ty = if kind.is_async { self.awaited_at(ty, arg.span(), Awaiting::Yielded) } else { ty };
                let kept = expected.is_some_and(|expected| self.context_keeps(expected, ty));
                given = Some(self.given_value(arg, ty, kept));
                ty
            }
            // A bare `yield` yields `undefined`, which the generator's yield type must take.
            (None, target) => self.bare_yield(value.span, target),
        };
        let asked = context.filter(|ty| *ty != well_known::ERROR && !value.delegate);
        if let Some(context) = self.returns.last_mut() {
            context.asked.extend(asked);
            context.yielded.push(given.unwrap_or(GivenValue::of(ty)));
        }
        result
    }
}
