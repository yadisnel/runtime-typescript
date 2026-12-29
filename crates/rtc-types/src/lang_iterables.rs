//! What the calls of a program do with an iterable (019 FR-017): the members with a function for one that is no list, and
//! `[Symbol.iterator]()` of a list or of an `Iterable` that may be one (009 FR-007).

use std::collections::HashMap;

use rtc_swc::ast::{Expr, ExprOrSpread, Ident, IdentName, MemberExpr, MemberProp};
use rtc_swc::common::Span;

use crate::intern::{Type, TypeId, well_known};
use crate::lang::{Calls, Member, find, known_global};
use crate::lib_types::ITERATOR;

/// The name in `std/lang/` of the functions over any iterable.
pub(crate) const ITERABLE: &str = "Iterable";

/// The function for an `Iterable` that may be a list.
const OF_ANY: &str = "iteratorOf";
/// The one for a list.
const OF_LIST: &str = "overList";

/// Whether `text` writes the method that gives an iterator.
pub(crate) fn is_written(text: &str) -> bool {
    text.contains("Symbol.iterator")
}

impl Calls<'_> {
    /// The function that the call at `span` of `member` with `args`, which gives a `result`, calls, and its receiver,
    /// when it is `[Symbol.iterator]()` of a value that may be a list.
    pub(crate) fn iterator_call(
        &mut self,
        member: &MemberExpr,
        args: &[ExprOrSpread],
        (span, result): (Span, Option<TypeId>),
    ) -> Option<(Ident, Option<ExprOrSpread>)> {
        let written = iterator_name(&member.prop)?;
        if !args.is_empty() {
            return None;
        }
        let object = self.program.type_of(self.file, &member.obj)?;
        let object = self.program.types.widen(object);
        let members = self.program.types.members(object).into_iter();
        // The call after a `?.` has a value.
        let present: Vec<TypeId> =
            members.filter(|ty| ![well_known::NULL, well_known::UNDEFINED].contains(ty)).collect();
        let object = self.program.types.union(&present);
        let name = if self.is_list(object) {
            OF_LIST
        } else if self.may_iterate_list(object) {
            OF_ANY
        } else {
            return None;
        };
        let elements = self.yielded(object).map(|element| vec![element])?;
        let elements = self.elements_given(elements, result);
        let kinds = self.kinds_of(present)?;
        let members = self.members;
        // The module of the function calls the method of the objects that are no lists.
        let found = find(&members.of_values, ITERABLE, name, args, false).filter(|found| found.file != self.file)?;
        let mut callee = Ident::from(written.clone());
        callee.sym = name.into();
        // The iterator of each kind of list gives the elements of that list.
        self.program.set_receivers(self.file, span, kinds);
        let name = self.name_of(found, callee, (args, elements), (span, result));
        Some((name, Some(ExprOrSpread { spread: None, expr: member.obj.clone() })))
    }

    /// The types of the elements that values of the types `present` give, each once. That of the objects that are no
    /// lists is the last: the code that runs tells one kind of list from another, and an object from a list, but not one
    /// kind of object from another, so there is one type for all of them.
    fn kinds_of(&mut self, present: Vec<TypeId>) -> Option<Vec<TypeId>> {
        let (lists, objects): (Vec<TypeId>, Vec<TypeId>) = present.into_iter().partition(|ty| self.is_list(*ty));
        let mut kinds = self.elements_of(lists)?;
        let objects = self.elements_of(objects)?;
        if !objects.is_empty() {
            let of_objects = self.program.types.union(&objects);
            kinds.retain(|kind| *kind != of_objects);
            kinds.push(of_objects);
        }
        Some(kinds)
    }

    fn elements_of(&mut self, types: Vec<TypeId>) -> Option<Vec<TypeId>> {
        types.into_iter().try_fold(Vec::new(), |mut all, ty| {
            let element = self.yielded(ty)?;
            if !all.contains(&element) {
                all.push(element);
            }
            Some(all)
        })
    }

    /// Whether some value of type `ty` may be a list: all it asks for is an iterator, and it is no class.
    fn may_iterate_list(&mut self, ty: TypeId) -> bool {
        if self.is_class(ty) {
            return false;
        }
        let ty = self.program.types.expand(ty);
        match self.program.types.get(ty).clone() {
            Type::Union(members) => {
                members.into_iter().any(|member| self.is_list(member) || self.may_iterate_list(member))
            }
            Type::Param(param) => self
                .program
                .types
                .constraint(param)
                .is_some_and(|bound| self.is_list(bound) || self.may_iterate_list(bound)),
            _ => {
                let properties = self.program.types.object_properties(ty).unwrap_or_default();
                matches!(&properties[..], [only] if only.name == ITERATOR && !only.optional)
            }
        }
    }

    /// Whether the values of type `ty` are the instances of a class.
    fn is_class(&self, ty: TypeId) -> bool {
        let types = &self.program.types;
        let generic_of = |ty: TypeId| match types.get(ty) {
            Type::Instance { generic, .. } => Some(*generic),
            _ => None,
        };
        let generic = generic_of(ty);
        self.program.classes.iter().any(|class| {
            let is_body = generic.is_some_and(|generic| types.generic_body(generic) == class.instance);
            class.instance == ty || is_body || generic.is_some() && generic_of(class.instance) == generic
        })
    }

    /// The member `name$i`, for a first argument that is iterable and is no list: an array, a tuple or a string.
    pub(crate) fn for_iterable<'m>(
        &mut self,
        (group, global, name): (&'m HashMap<(&'static str, String), Member>, &str, &str),
        args: &[ExprOrSpread],
    ) -> Option<&'m Member> {
        let found = group.get(&(known_global(global)?, format!("{name}$i")))?;
        let given = self.program.type_of(self.file, &args.first()?.expr)?;
        let given = self.program.types.widen(given);
        (!self.is_list(given)).then_some(found)
    }

    /// Whether every value of type `ty` is an array, a tuple or a string.
    pub(crate) fn is_list(&mut self, ty: TypeId) -> bool {
        let ty = self.program.types.expand(ty);
        match self.program.types.get(ty).clone() {
            Type::Array { .. } | Type::Tuple { .. } | Type::String | Type::Template { .. } | Type::StringLiteral(_) => {
                true
            }
            Type::Union(members) => members.into_iter().all(|member| self.is_list(member)),
            Type::Param(param) => {
                self.program.types.constraint(param).is_some_and(|constraint| self.is_list(constraint))
            }
            _ => false,
        }
    }

    /// The type of the elements that an iterable of type `ty` gives.
    pub(crate) fn yielded(&mut self, ty: TypeId) -> Option<TypeId> {
        let ty = self.program.types.expand(ty);
        match self.program.types.get(ty).clone() {
            Type::Array { .. } | Type::Tuple { .. } => return self.elements(ty),
            Type::String | Type::Template { .. } | Type::StringLiteral(_) => return Some(well_known::STRING),
            Type::Union(members) => {
                let given = members.into_iter().map(|member| self.yielded(member)).collect::<Option<Vec<TypeId>>>()?;
                return Some(self.program.types.union(&given));
            }
            Type::Param(param) => return self.program.types.constraint(param).and_then(|bound| self.yielded(bound)),
            _ => {}
        }
        let method = self.property_of(ty, ITERATOR)?;
        let iterator = self.signature(method)?.ret;
        let next = self.property_of(iterator, "next")?;
        let step = self.signature(next)?.ret;
        let step = self.program.types.expand(step);
        // The object of the last step, the one with `done: true`, has no element.
        let steps: Vec<TypeId> = self.program.types.members(step);
        let mut given = Vec::new();
        for step in steps {
            if self.property_of(step, "done") != Some(well_known::TRUE) {
                given.extend(self.property_of(step, "value"));
            }
        }
        (!given.is_empty()).then(|| self.program.types.union(&given))
    }
}

/// The word `iterator` of `[Symbol.iterator]`, when `prop` is that.
fn iterator_name(prop: &MemberProp) -> Option<&IdentName> {
    let MemberProp::Computed(computed) = prop else { return None };
    let Expr::Member(member) = &*computed.expr else { return None };
    let (Expr::Ident(object), MemberProp::Ident(name)) = (&*member.obj, &member.prop) else { return None };
    (&*object.sym == "Symbol" && &*name.sym == "iterator").then_some(name)
}
