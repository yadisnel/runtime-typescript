//! Bodies that give a function which calls them again: `function f() { return () => f(); }`. What `f` returns has a name
//! of its own there, a generic type whose body is the type found once the body of `f` has been checked, so the type of
//! `f` names itself as an interface does. The body is checked again while what it gives inside those functions still
//! lacks a type. One that needs the type to know what it returns, and not later, is circular (TS7023).

use std::collections::{HashMap, HashSet};

use rtc_swc::ast::Expr;
use rtc_swc::common::{BytePos, Span, Spanned};

use crate::binder::Checker;
use crate::intern::{OWN_RESULT, Signature, Type, TypeId, well_known};
use crate::late_returns::Inferred;
use crate::type_order::Declared;

/// How many times a body is checked for a type that names itself.
const ROUNDS: usize = 4;

/// The types of the bodies that name themselves.
#[derive(Clone, Debug, Default)]
pub(crate) struct RecursiveReturns {
    /// By body, the generic type that stands for what it gives, and the instance inside it.
    named: HashMap<Inferred, (u32, TypeId)>,
    /// Those whose type has been found.
    found: HashSet<Inferred>,
    /// By body, the others that were checked inside it and were given the type that stands for it.
    pub given: HashMap<Inferred, HashSet<Inferred>>,
    /// The instances by the types found, which are the same types.
    results: HashMap<TypeId, TypeId>,
    /// The function values without a type for what they return, by file and place, in the round being checked.
    lacking: Vec<(usize, BytePos)>,
    /// Those that need what they return themselves.
    circular: HashSet<(usize, BytePos)>,
    /// Whether the last body checked before its turn has errors.
    pub explained: bool,
    /// The names those are given: of a variable or of a property.
    names: HashMap<(usize, BytePos), (String, Span)>,
}

impl RecursiveReturns {
    /// Whether `generic` stands for what a body being checked gives.
    pub(crate) fn is_pending(&self, generic: u32) -> bool {
        self.named.iter().any(|(what, (own, _))| *own == generic && !self.found.contains(what))
    }

    /// What a function is found to return, by its name when the type names itself.
    pub(crate) fn named_result(&self, ty: TypeId) -> TypeId {
        self.results.get(&ty).copied().unwrap_or(ty)
    }
}

/// What a round of checking a body found.
enum Round {
    /// The body does not name its own type.
    Plain,
    Found,
    Again,
    /// A function inside the body needs what it returns itself.
    Inside,
    Circular,
    /// A part has no type because of an error of its own.
    Wrong,
}

impl Checker {
    /// Records where the types that name `generic`, the result of the body of `what`, go in a union.
    fn place_result(&mut self, generic: u32, what: &Inferred) {
        let (name, at) = match what {
            Inferred::Function(symbol) => {
                let symbol = &self.symbols[*symbol];
                (symbol.name.clone(), (symbol.file, symbol.decl.lo))
            }
            Inferred::Member(class, is_static, name) => {
                let class = &self.classes[*class as usize];
                (format!("{}.{name}.{is_static}", class.name), (class.file, class.decl.lo))
            }
            Inferred::Property(file, start, name) => (name.clone(), (*file, *start)),
        };
        self.place_declared(Declared::Generic(generic), &name, at);
    }

    /// The type that stands for what the body of `what` gives.
    fn own_result(&mut self, what: &Inferred, params: &[u32]) -> TypeId {
        if let Some((_, instance)) = self.declared.recursive_returns.named.get(what) {
            return *instance;
        }
        let scopes = self.scopes.iter().flat_map(crate::binder::Scope::declared_types);
        let declared = scopes.chain(self.declared.this_type);
        let mut all: Vec<u32> = declared
            .filter_map(|ty| match self.types.get(ty) {
                Type::Param(param) => Some(*param),
                _ => None,
            })
            .chain(params.iter().copied())
            .collect();
        all.sort_unstable();
        all.dedup();
        let generic = self.types.new_generic(OWN_RESULT, all.clone());
        self.place_result(generic, what);
        let args = all.into_iter().map(|param| self.types.intern(Type::Param(param))).collect();
        let instance = self.types.intern(Type::Instance { generic, args });
        self.declared.recursive_returns.named.insert(what.clone(), (generic, instance));
        instance
    }

    /// The type of the function `callee`, whose body `what` is being checked, for a call that waits: the call returns the
    /// type that stands for what the body gives.
    pub(crate) fn waiting_callee(&mut self, what: &Inferred, callee: TypeId) -> Option<TypeId> {
        let Type::Object { properties, calls } = self.types.get(callee).clone() else { return None };
        let [signature] = calls.as_slice() else { return None };
        let ret = self.own_result(what, &signature.type_params);
        let calls = vec![Signature { ret, ..signature.clone() }];
        Some(self.types.intern(Type::Object { properties, calls }))
    }

    /// The type of a getter or a field, whose body `what` is being checked, for a read that waits.
    pub(crate) fn waiting_value(&mut self, what: &Inferred) -> TypeId {
        self.own_result(what, &[])
    }

    /// What `ty`, the type the body of `what` was found to give in its turn, is: where that type names itself, the one
    /// found first.
    pub(crate) fn settled(&mut self, what: &Inferred, ty: TypeId, called: bool) -> TypeId {
        if !self.declared.recursive_returns.found.contains(what) {
            return ty;
        }
        if called { self.waiting_callee(what, ty).unwrap_or(ty) } else { self.waiting_value(what) }
    }

    /// Checks a body with `check`, which gives its type, until that type says all it can.
    pub(crate) fn in_rounds(
        &mut self,
        what: &Inferred,
        called: bool,
        mut check: impl FnMut(&mut Self) -> Option<TypeId>,
    ) -> Option<TypeId> {
        let lacking = self.declared.recursive_returns.lacking.len();
        let (mut told, mut partial) = (false, None);
        for _ in 0..ROUNDS {
            self.declared.recursive_returns.lacking.truncate(lacking);
            let ty = check(self);
            match self.end_round(what, ty, called) {
                Round::Plain => return ty.filter(|ty| !self.has_error(*ty)),
                Round::Found => {
                    let late = &mut self.declared.recursive_returns;
                    late.found.insert(what.clone());
                    if let Some((generic, instance)) = late.named.get(what) {
                        late.results.insert(self.types.generic_body(*generic), *instance);
                    }
                    return ty.map(|ty| self.settled(what, ty, called));
                }
                Round::Again => self.retry_inside(),
                Round::Inside => {
                    let late = &mut self.declared.recursive_returns;
                    let found = late.lacking.split_off(lacking);
                    told = !found.is_empty() || late.explained;
                    // The body has a type; what lacks one is what the function inside it returns.
                    partial = ty.filter(|_| !found.is_empty());
                    late.circular.extend(found);
                    break;
                }
                Round::Wrong => {
                    told = true;
                    break;
                }
                Round::Circular => break,
            }
        }
        if let Some((generic, _)) = self.declared.recursive_returns.named.remove(what) {
            self.set_generic_body(generic, well_known::ERROR);
            let given = self.declared.recursive_returns.given.remove(what).unwrap_or_default();
            let needing: Vec<Inferred> = given.into_iter().filter(|body| self.gives_now(body, generic)).collect();
            self.circular_through(needing);
        }
        if !told {
            self.needs_running(what);
        }
        partial
    }

    fn end_round(&mut self, what: &Inferred, ty: Option<TypeId>, called: bool) -> Round {
        let Some((generic, _)) = self.declared.recursive_returns.named.get(what).copied() else { return Round::Plain };
        let result =
            if called { ty.and_then(|ty| self.first_signature(ty)).map(|signature| signature.ret) } else { ty };
        let Some(result) = result else { return Round::Circular };
        if self.needs_now(result, generic) {
            return Round::Circular;
        }
        if self.has_now(result, &|part| matches!(part, Type::Error)) {
            return if self.declared.recursive_returns.explained { Round::Wrong } else { Round::Circular };
        }
        let before = self.types.generic_body(generic);
        self.set_generic_body(generic, result);
        if !self.has_error(result) {
            return Round::Found;
        }
        if before == result { Round::Inside } else { Round::Again }
    }

    /// Keeps the name a variable or a property gives to `value`, for a function that needs what it returns itself.
    pub(crate) fn name_function(&mut self, name: &str, at: Span, value: &Expr) {
        let value = crate::flow::unparenthesized(value);
        if matches!(value, Expr::Arrow(_) | Expr::Fn(_)) {
            self.name_place(name, at, value.span());
        }
    }

    /// Keeps the name, written at `at`, of the function at `value`.
    pub(crate) fn name_place(&mut self, name: &str, at: Span, value: Span) {
        self.declared.recursive_returns.names.insert((self.file, value.lo), (name.to_owned(), at));
    }

    /// TS7024 at a function value of type `ty` that needs what it returns itself, or TS7023 at the name it is given.
    /// `reported` is how many errors there were before it was checked: one inside it is why it has no type, unless that
    /// error writes the type itself.
    pub(crate) fn check_own_result(&mut self, at: Span, ty: TypeId, reported: usize) {
        let lacks = self.first_signature(ty).is_some_and(|signature| signature.ret == well_known::ERROR);
        if !lacks {
            return;
        }
        let place = (self.file, at.lo);
        if !self.declared.recursive_returns.circular.contains(&place) {
            self.declared.recursive_returns.lacking.push(place);
            return;
        }
        let unwritten = format!("=> {}", self.types.display(well_known::ERROR));
        let inside = &self.diagnostics[reported.min(self.diagnostics.len())..];
        if !inside.is_empty() && inside.iter().all(|error| !error.message.contains(&unwritten)) {
            return;
        }
        if let Some((name, at)) = self.declared.recursive_returns.names.get(&place).cloned() {
            self.report_needs_itself(&name, at, true);
            return;
        }
        let message = "Function implicitly has return type 'any' because it does not have a return type annotation and is referenced directly or indirectly in one of its return expressions.";
        self.report_numbered(crate::codes::IMPLICIT_ANY, 7024, at, message.to_owned());
    }

    /// Whether what the body `what` gives has the type of `generic` at once.
    fn gives_now(&mut self, what: &Inferred, generic: u32) -> bool {
        let Some(ty) = self.given_by(what) else { return false };
        let result = self.first_signature(ty).map_or(ty, |signature| signature.ret);
        self.needs_now(result, generic)
    }

    /// Whether `ty` has the type of `generic` outside what its functions give.
    fn needs_now(&self, ty: TypeId, generic: u32) -> bool {
        self.has_now(ty, &|part| matches!(part, Type::Instance { generic: own, .. } if *own == generic))
    }

    /// Whether `ty` is, or has outside what its functions give, a type that `wanted` tells.
    fn has_now(&self, ty: TypeId, wanted: &dyn Fn(&Type) -> bool) -> bool {
        let own = self.types.get(ty);
        let has = |part: &TypeId| self.has_now(*part, wanted);
        wanted(own)
            || match own {
                Type::Instance { args: parts, .. } | Type::Union(parts) | Type::Tuple { elements: parts, .. } => {
                    parts.iter().any(has)
                }
                Type::Array { element, .. } => has(element),
                Type::Object { properties, .. } if self.types.name(ty).is_none() => {
                    properties.iter().any(|property| has(&property.ty))
                }
                _ => false,
            }
    }
}
