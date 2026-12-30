//! The values of type `any` inside another type (`strict::any`): a `Promise<any>` given where a `Promise<Box>` is. An
//! `any` that goes alone to another type is asked what it holds when the program runs (`any_use.rs`). What a promise, a
//! list, a property or the result of a function will hold cannot be asked there, so the program does not compile.

use std::collections::HashMap;

use rtc_swc::ast::ExprOrSpread;
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::intern::{NUMBER_INDEX_KEY, STRING_INDEX_KEY, Signature, Type, TypeId, well_known};

/// How many pairs of types one comparison looks at: a type that holds a wider one of itself has no end.
const MOST_PAIRS: usize = 4096;

/// What each pair of types compared gave; the ones being compared count as fine.
type Seen = HashMap<(TypeId, TypeId), bool>;

/// Whether a value of type `any` has to be asked whether it is a `ty`.
pub(crate) fn is_asked(ty: TypeId) -> bool {
    ![well_known::ERROR, well_known::UNKNOWN, well_known::VOID].contains(&ty)
}

impl Checker {
    /// Records whether what is at `at`, of type `ty`, has an `any` where `target` has another type.
    pub(crate) fn record_lost(&mut self, at: Span, ty: TypeId, target: TypeId) {
        let lost = self.loses_any(ty, target).then_some((ty, target));
        self.ir.lost_any(self.file, at, lost);
    }

    /// Records whether the call with the arguments `args` infers an `any` for a type parameter whose constraint has
    /// another type: the generic code reads what the constraint says.
    pub(crate) fn record_inferred(&mut self, args: &[ExprOrSpread]) {
        let (Some(first), Some(last)) = (args.first(), args.last()) else { return };
        let given = self.declared.last_inferred.clone();
        let found = given.iter().find_map(|(param, ty)| {
            let constraint = self.types.constraint(*param)?;
            let constraint = self.types.substitute(constraint, &given);
            let constraint = self.settle(constraint);
            self.loses_any(*ty, constraint).then_some((*ty, constraint))
        });
        if found.is_some() {
            let at = Span { lo: first.expr.span().lo, hi: last.expr.span().hi };
            self.ir.lost_any(self.file, at, found);
        }
    }

    /// Whether a value of type `ty` has an `any` where `target` has another type.
    pub(crate) fn loses_any(&mut self, ty: TypeId, target: TypeId) -> bool {
        self.loses(ty, target, &mut Seen::new())
    }

    /// The same for a function of type `ty`, whose parameters of the first level are asked when it is called.
    pub(crate) fn loses_result(&mut self, own: &Signature, target: &Signature) -> bool {
        self.loses_in_call(own, target, true, &mut Seen::new())
    }

    fn loses(&mut self, given: TypeId, taken: TypeId, seen: &mut Seen) -> bool {
        let given = self.with_late_members(given);
        if given == taken || taken == well_known::ERROR || taken == well_known::UNKNOWN {
            return false;
        }
        if given == well_known::ERROR {
            return is_asked(taken);
        }
        if self.is_flat(given) || self.is_flat(taken) {
            return false;
        }
        if let Some(known) = seen.get(&(given, taken)) {
            return *known;
        }
        // Nothing says that the rest has no `any`.
        if seen.len() >= MOST_PAIRS {
            return true;
        }
        seen.insert((given, taken), false);
        let lost = self.loses_in_type(given, taken, seen);
        seen.insert((given, taken), lost);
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
            if gives.rest != takes.rest {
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
