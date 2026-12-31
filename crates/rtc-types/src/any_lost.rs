//! The values of type `any` inside another type (`strict::any`): a `Promise<any>` given where a `Promise<Box>` is. An
//! `any` that goes alone to another type is asked what it holds when the program runs (`any_use.rs`). What a promise, a
//! list, a property or the result of a function will hold cannot be asked there, so the program does not compile.
//!
//! The same walk finds the tuples given where an array that can be written is (`strict::tuple-as-array`), and the
//! classes and the functions given where an object with properties is (`strict::class-value`,
//! `strict::function-constant`): a compiled function is code, and has no place for them.

use std::collections::HashMap;

use rtc_swc::ast::{Expr, ExprOrSpread, ObjectLit, Prop, PropOrSpread};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::flow::unparenthesized;
use crate::intern::well_known;
use crate::intern::{NUMBER_INDEX_KEY, Property, STRING_INDEX_KEY, Signature, Type, TypeId, is_construct_key};
use crate::ir::{Lost, LostKind};

/// How many pairs of types one comparison looks at: a type that holds a wider one of itself has no end.
const MOST_PAIRS: usize = 4096;

/// One walk over two types.
struct Seen {
    /// What it looks for: with a tuple, also a class or a function.
    kind: LostKind,
    /// The class or the function that it found.
    callable: Option<Lost>,
    /// What each pair of types compared gave; the ones being compared count as fine.
    pairs: HashMap<(TypeId, TypeId), bool>,
}

impl Seen {
    fn of(kind: LostKind) -> Self {
        Self { kind, callable: None, pairs: HashMap::new() }
    }
}

/// Whether a value of type `any` has to be asked whether it is a `ty`.
pub(crate) fn is_asked(ty: TypeId) -> bool {
    ![well_known::ERROR, well_known::UNKNOWN, well_known::VOID].contains(&ty)
}

/// Whether `object` writes an array literal in one of its properties.
fn has_list(object: &ObjectLit) -> bool {
    object.props.iter().any(|prop| match prop {
        PropOrSpread::Prop(prop) => match prop.as_ref() {
            Prop::KeyValue(property) => match unparenthesized(&property.value) {
                Expr::Array(_) => true,
                Expr::Object(inner) => has_list(inner),
                _ => false,
            },
            _ => false,
        },
        PropOrSpread::Spread(_) => false,
    })
}

/// Whether an object with `properties` has places for them. An interface of every function or of every object is no
/// object of its own.
fn has_places(properties: &[Property]) -> bool {
    let is_of_all = |property: &Property| ["apply", "propertyIsEnumerable"].contains(&&*property.name);
    properties.iter().any(|property| !is_construct_key(&property.name)) && !properties.iter().any(is_of_all)
}

impl Checker {
    /// Records what the value at `at`, of type `ty`, loses where a `target` is asked for.
    pub(crate) fn record_lost(&mut self, at: Span, ty: TypeId, target: TypeId) {
        let lost = self.lost_in(ty, target);
        self.ir.lost(self.file, at, lost);
    }

    /// What a value of type `ty` loses where a `target` is asked for.
    pub(crate) fn lost_in(&mut self, ty: TypeId, target: TypeId) -> Option<Lost> {
        if self.loses_any(ty, target) {
            return Some(Lost { kind: LostKind::Any, from: ty, to: target });
        }
        self.tuple_lost_in(ty, target)
    }

    /// The same when `ty` is a tuple, a class or a function, or has one, where `target` has an array that can be written
    /// or an object with properties. One that does not fit is a type error.
    pub(crate) fn tuple_lost_in(&mut self, ty: TypeId, target: TypeId) -> Option<Lost> {
        let mut seen = Seen::of(LostKind::Tuple);
        let is_lost = self.loses(ty, target, &mut seen) && self.would_fit(ty, target);
        let tuple = Lost { kind: LostKind::Tuple, from: ty, to: target };
        is_lost.then(|| seen.callable.unwrap_or(tuple))
    }

    /// The same for a class or a function alone.
    pub(crate) fn callable_lost_in(&mut self, ty: TypeId, target: TypeId) -> Option<Lost> {
        let mut seen = Seen::of(LostKind::Callable);
        self.loses(ty, target, &mut seen).then_some(seen.callable).flatten()
    }

    /// The same for the tuple `given` that the arguments at `at` make for the parameter of type `rest` that takes them all.
    /// The call puts them in an array when the parameter is one.
    pub(crate) fn record_together(&mut self, at: Span, given: TypeId, rest: TypeId) {
        if !self.is_array(rest) || self.loses_any(given, rest) {
            return self.record_lost(at, given, rest);
        }
        let (element, asked) = (self.element_of(given), self.element_of(rest));
        let lost = self.tuple_lost_in(element, asked);
        self.ir.lost(self.file, at, lost);
    }

    /// The same for the rest of an array pattern, which is an array of its own: it goes to the name or the member at `at`.
    pub(crate) fn record_rest(&mut self, at: Span) {
        if let Some(Lost { kind: LostKind::Tuple, from, to }) = self.ir.lost_at(self.file, at) {
            self.record_together(at, from, to);
        }
    }

    /// The tuple that `expr`, of type `ty`, loses where a `target` is asked for. An array literal is made as what is asked
    /// for, so only its items can.
    pub(crate) fn tuple_lost_of(&mut self, expr: &Expr, ty: TypeId, target: TypeId) -> Option<Lost> {
        match unparenthesized(expr) {
            Expr::Array(array) => {
                let expanded = self.types.expand(target);
                let asked = self.element_of(expanded);
                array.elems.iter().flatten().filter(|item| item.spread.is_none()).find_map(|item| {
                    let own = self.ir.type_of(self.file, &item.expr)?;
                    self.tuple_lost_of(&item.expr, own, asked)
                })
            }
            Expr::Cond(cond) => [&cond.cons, &cond.alt].into_iter().find_map(|way| {
                let own = self.ir.type_of(self.file, way)?;
                self.tuple_lost_of(way, own, target)
            }),
            Expr::Object(object) if has_list(object) => None,
            _ => self.tuple_lost_in(ty, target),
        }
    }

    /// What a call loses when it infers an `any`, a class or a function for a type parameter whose constraint has another
    /// type: the generic code reads what the constraint says.
    pub(crate) fn inferred_lost(&mut self) -> Option<Lost> {
        let given = self.declared.last_inferred.clone();
        given.iter().find_map(|(param, ty)| {
            let constraint = self.types.constraint(*param)?;
            let constraint = self.types.substitute(constraint, &given);
            let constraint = self.settle(constraint);
            if self.loses_any(*ty, constraint) {
                return Some(Lost { kind: LostKind::Any, from: *ty, to: constraint });
            }
            self.callable_lost_in(*ty, constraint)
        })
    }

    /// Records what the call with the arguments `args` loses in a type that it infers. An argument alone has the same
    /// place, so it goes after what the arguments lose.
    pub(crate) fn record_inferred(&mut self, args: &[ExprOrSpread], lost: Lost) {
        let (Some(first), Some(end)) = (args.first(), args.last()) else { return };
        let at = Span { lo: first.expr.span().lo, hi: end.expr.span().hi };
        self.ir.lost(self.file, at, Some(lost));
    }

    /// Whether a value of type `ty` has an `any` where `target` has another type.
    pub(crate) fn loses_any(&mut self, ty: TypeId, target: TypeId) -> bool {
        self.loses(ty, target, &mut Seen::of(LostKind::Any))
    }

    /// The same for a function of type `ty`, whose parameters of the first level are asked when it is called.
    pub(crate) fn loses_result(&mut self, own: &Signature, target: &Signature) -> bool {
        self.loses_in_call(own, target, true, &mut Seen::of(LostKind::Any))
    }

    fn loses(&mut self, given: TypeId, taken: TypeId, seen: &mut Seen) -> bool {
        let given = self.with_late_members(given);
        if given == taken || taken == well_known::ERROR || taken == well_known::UNKNOWN {
            return false;
        }
        if given == well_known::ERROR {
            return seen.kind == LostKind::Any && is_asked(taken);
        }
        if self.is_flat(given) || self.is_flat(taken) {
            return false;
        }
        if let Some(known) = seen.pairs.get(&(given, taken)) {
            return *known;
        }
        // Nothing says that the rest has no `any`. The build finds a tuple that is there.
        if seen.pairs.len() >= MOST_PAIRS {
            return seen.kind == LostKind::Any;
        }
        seen.pairs.insert((given, taken), false);
        let lost = self.loses_in_type(given, taken, seen);
        seen.pairs.insert((given, taken), lost);
        lost
    }

    fn loses_in_type(&mut self, given: TypeId, taken: TypeId, seen: &mut Seen) -> bool {
        if let Some(lost) = self.loses_in_arguments(given, taken, seen) {
            return lost;
        }
        let (given, taken) = (self.types.expand(given), self.types.expand(taken));
        let targets = self.types.members(taken);
        self.types.members(given).into_iter().any(|one| self.loses_in_union(one, &targets, seen))
    }

    /// Whether `one` loses an `any` in every member of a union that takes it.
    fn loses_in_union(&mut self, one: TypeId, targets: &[TypeId], seen: &mut Seen) -> bool {
        if targets.contains(&one) || self.is_flat(one) {
            return false;
        }
        let mut lost = false;
        for target in targets {
            if targets.len() > 1 && !self.would_fit(one, *target) {
                continue;
            }
            if !self.loses_in_parts(one, *target, seen) {
                return false;
            }
            lost = true;
        }
        lost
    }

    /// The same for two instances of one generic type, or two promises, by their type arguments; none for others.
    fn loses_in_arguments(&mut self, given: TypeId, taken: TypeId, seen: &mut Seen) -> Option<bool> {
        if let (Some(given), Some(taken)) = (self.types.promised(given), self.types.promised(taken)) {
            return Some(self.loses(given, taken, seen));
        }
        let ((generic, own), (other, asked)) = (self.types.reference_of(given)?, self.types.reference_of(taken)?);
        if generic != other {
            return None;
        }
        for (index, (own, asked)) in own.into_iter().zip(asked).enumerate() {
            let lost = if self.relations.never_gives(&mut self.types, generic, index) {
                !(asked == well_known::ERROR && self.is_told_by_kind(own)) && self.loses(asked, own, seen)
            } else {
                self.loses(own, asked, seen)
            };
            if lost {
                return Some(true);
            }
        }
        Some(false)
    }

    /// The same for two types that are no unions.
    fn loses_in_parts(&mut self, given: TypeId, taken: TypeId, seen: &mut Seen) -> bool {
        if given == taken || self.is_flat(taken) {
            return false;
        }
        if let Some(lost) = self.loses_in_arguments(given, taken, seen) {
            return lost;
        }
        let (given, taken) = (self.types.expand(given), self.types.expand(taken));
        match (self.types.get(given).clone(), self.types.get(taken).clone()) {
            (_, Type::Intersection(parts)) => parts.into_iter().any(|part| self.loses(given, part, seen)),
            (Type::Intersection(parts), _) => {
                let fitting: Vec<TypeId> = parts.into_iter().filter(|part| self.would_fit(*part, taken)).collect();
                !fitting.is_empty() && fitting.into_iter().all(|part| self.loses(part, taken, seen))
            }
            (Type::Param(param), _) if seen.kind != LostKind::Any => {
                self.types.constraint(param).is_some_and(|bound| self.loses(bound, taken, seen))
            }
            (Type::Class(_), Type::Object { properties, calls })
                if seen.kind != LostKind::Any && calls.is_empty() && has_places(&properties) =>
            {
                seen.callable = Some(Lost { kind: LostKind::Callable, from: given, to: taken });
                true
            }
            (Type::Object { calls: own, .. }, Type::Object { properties, calls })
                if seen.kind != LostKind::Any && !own.is_empty() && calls.is_empty() && has_places(&properties) =>
            {
                seen.callable = Some(Lost { kind: LostKind::Callable, from: given, to: taken });
                true
            }
            // A tuple whose length is not fixed is laid out as an array.
            (Type::Tuple { shape, .. }, Type::Array { readonly: false, .. })
                if seen.kind == LostKind::Tuple && shape.is_fixed() =>
            {
                true
            }
            (Type::Tuple { elements: own, .. }, Type::Tuple { elements: asked, .. }) if own.len() == asked.len() => {
                own.into_iter().zip(asked).any(|(own, asked)| self.loses(own, asked, seen))
            }
            (Type::Array { .. } | Type::Tuple { .. }, _) => self.loses_in_elements(given, taken, seen),
            (Type::Object { calls: own, .. }, Type::Object { calls: asked, .. }) => {
                self.loses_in_properties(given, taken, seen)
                    || !own.is_empty()
                        && asked.iter().any(|asked| own.iter().all(|own| self.loses_in_call(own, asked, false, seen)))
            }
            _ => false,
        }
    }

    /// The same for the elements of the list `given`, where `taken` has elements too.
    fn loses_in_elements(&mut self, given: TypeId, taken: TypeId, seen: &mut Seen) -> bool {
        let asked = match self.types.get(taken) {
            Type::Array { .. } | Type::Tuple { .. } => Some(self.element_of(taken)),
            _ => self.own_property(taken, NUMBER_INDEX_KEY).or_else(|| self.iterated(taken)),
        };
        let own = self.element_of(given);
        asked.is_some_and(|asked| self.loses(own, asked, seen))
    }

    /// The same for the properties of two object types.
    fn loses_in_properties(&mut self, given: TypeId, taken: TypeId, seen: &mut Seen) -> bool {
        let Type::Object { properties: asked, .. } = self.types.get(taken).clone() else { return false };
        for asked in asked {
            if let Some(own) = self.own_property(given, &asked.name) {
                if self.loses(own, asked.ty, seen) {
                    return true;
                }
            } else if asked.name == STRING_INDEX_KEY
                && let Type::Object { properties, .. } = self.types.get(given).clone()
                && properties.iter().any(|own| self.loses(own.ty, asked.ty, seen))
            {
                return true;
            }
        }
        false
    }

    /// The same for a function `own` that is called as an `asked`: what it returns, and what it gets for its parameters.
    /// The ones that get an `any` itself do not count when `is_first` says that the call asks them, nor when the
    /// conversion of the argument tells their values from the others: `return(value: any)` of an iterator that takes none.
    fn loses_in_call(&mut self, own: &Signature, asked: &Signature, is_first: bool, seen: &mut Seen) -> bool {
        let own = &self.called_as(own, asked);
        if self.loses(own.ret, asked.ret, seen) {
            return true;
        }
        for at in 0..own.params.len().min(asked.params.len()) {
            let (gives, takes) = (&asked.params[at], &own.params[at]);
            let (mut gives_ty, mut takes_ty) = (gives.ty, takes.ty);
            // The call makes the array of a rest parameter.
            let is_made = seen.kind == LostKind::Tuple && gives.rest && takes.rest && self.is_array(takes_ty);
            if gives.rest != takes.rest || is_made {
                gives_ty = if gives.rest { self.element_of(gives_ty) } else { gives_ty };
                takes_ty = if takes.rest { self.element_of(takes_ty) } else { takes_ty };
            }
            let is_asked_there = is_first && !gives.rest && !takes.rest || self.is_told_by_kind(takes_ty);
            if !(is_asked_there && gives_ty == well_known::ERROR) && self.loses(gives_ty, takes_ty, seen) {
                return true;
            }
        }
        false
    }

    /// The signature `own` with its type parameters given what a call as an `asked` tells of them.
    fn called_as(&mut self, own: &Signature, asked: &Signature) -> Signature {
        if own.type_params.is_empty() {
            return own.clone();
        }
        let map = crate::relate::given_by(&mut self.types, own, asked);
        self.types.substitute_signature(&Signature { type_params: Vec::new(), ..own.clone() }, &map)
    }

    fn is_array(&mut self, ty: TypeId) -> bool {
        let ty = self.types.expand(ty);
        matches!(self.types.get(ty), Type::Array { .. })
    }

    /// Whether the values of `ty` hold no other value: a number, a text, `undefined`.
    fn is_flat(&self, ty: TypeId) -> bool {
        let empty = [well_known::NULL, well_known::UNDEFINED, well_known::VOID, well_known::NEVER];
        self.types.members(ty).iter().all(|member| empty.contains(member) || self.is_primitive(*member))
    }

    /// Whether the kind of a value tells that it is a `ty`: a primitive, or a list or a promise of primitives.
    fn is_told_by_kind(&mut self, ty: TypeId) -> bool {
        let ty = self.types.expand(ty);
        self.types.members(ty).into_iter().all(|member| {
            let held = self.types.promised(member).or_else(|| match self.types.get(member) {
                Type::Array { element, .. } => Some(*element),
                _ => None,
            });
            self.is_flat(held.unwrap_or(member))
        })
    }

    /// Whether a value tells when the program runs that it is a `ty`. An object says of what class it is, and of what kind
    /// each of its properties is. Nothing says of what objects a list, a promise or an instance of a generic type is, nor
    /// what a type parameter stands for.
    pub(crate) fn is_checkable(&mut self, ty: TypeId) -> bool {
        let opened = self.types.expand(ty);
        let is_union = matches!(self.types.get(opened), Type::Union(_));
        // What names one object type may have type arguments; an alias of a union is its members.
        let members = if is_union { self.types.members(opened) } else { vec![ty] };
        members.into_iter().all(|member| self.is_member_checkable(member))
    }

    /// The same for an instance of a generic type: a promise of values that hold no other, or a view of bytes.
    fn is_instance_checkable(&mut self, ty: TypeId, arguments: &[TypeId]) -> bool {
        if let Some(held) = self.types.promised(ty) {
            return self.is_flat(held);
        }
        arguments.iter().all(|argument| {
            self.types
                .members(*argument)
                .iter()
                .all(|member| self.name_of(*member).is_some_and(|name| is_buffer(&name)))
        })
    }

    fn is_member_checkable(&mut self, member: TypeId) -> bool {
        if self.is_flat(member) {
            return true;
        }
        if let Some((_, arguments)) = self.types.reference_of(member).filter(|(_, given)| !given.is_empty()) {
            return self.is_instance_checkable(member, &arguments);
        }
        let member = self.types.expand(member);
        match self.types.get(member).clone() {
            Type::Param(_) | Type::Utility { .. } => false,
            Type::Array { element, .. } => self.is_flat(element),
            Type::Tuple { elements, .. } => elements.into_iter().all(|element| self.is_flat(element)),
            Type::Object { properties, calls } => {
                // No value of type `any` is taken for a function.
                !calls.is_empty()
                    || self.is_nominal(member)
                    || properties.iter().all(|own| own.ty == well_known::UNKNOWN || self.is_flat(own.ty))
            }
            Type::Intersection(parts) => parts.into_iter().all(|part| self.is_checkable(part)),
            _ => true,
        }
    }

    /// Whether the object type `ty` is that of the instances of a class, of the program or of the library.
    fn is_nominal(&mut self, ty: TypeId) -> bool {
        if self.own_property(ty, crate::inferred_members::CLASS).is_some() {
            return true;
        }
        let Some(name) = self.name_of(ty) else { return false };
        let Some(declared) = self.library_type(&name) else { return false };
        self.types.expand(declared) == ty && self.library_value(&name).is_some()
    }

    /// The name of the generic type or of the interface that `ty` is of.
    fn name_of(&self, ty: TypeId) -> Option<String> {
        match self.types.reference_of(ty) {
            Some((generic, _)) => Some(self.types.generic_name(generic).to_owned()),
            None => self.types.name(ty).map(str::to_owned),
        }
    }
}

/// Whether `name` is that of what a view of bytes may be of.
fn is_buffer(name: &str) -> bool {
    matches!(name, "ArrayBuffer" | "SharedArrayBuffer" | "ArrayBufferLike")
}
