//! Where a value that does not fit its target is wrong (007 T005): the official compiler puts the error on the part of
//! a literal or on the value an arrow returns when that part alone explains it.

use rtc_swc::ast::{ArrayLit, ArrowFunctionBody, Expr, ExprOrSpread, ObjectLit, Prop, PropOrSpread};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::classes::prop_name;
use crate::codes;
use crate::intern::{NUMBER_INDEX_KEY, Property, Signature, Type, TypeId, well_known};
use crate::tuples::TupleShape;

/// A part of a value that does not fit: its type, the type expected there and where it is.
type Misfit = (TypeId, TypeId, Span);

impl Checker {
    /// The parts of `expr`, a value of type `source`, that keep it out of `target`; none when no part alone does.
    pub(crate) fn misfits(&mut self, expr: &Expr, source: TypeId, target: TypeId) -> Vec<Misfit> {
        // What a type parameter's property is depends on its type argument: the whole value is wrong.
        if matches!(self.types.get(target), Type::Param(_) | Type::Utility { .. }) {
            return Vec::new();
        }
        match expr {
            Expr::Paren(paren) => self.misfits(&paren.expr, source, target),
            Expr::Arrow(arrow) => match arrow.body.as_ref() {
                ArrowFunctionBody::Expr(body) if arrow.params.iter().all(crate::generics::untyped) => {
                    self.returned_misfits(body, source, target)
                }
                _ => Vec::new(),
            },
            Expr::Object(object) => self.property_misfits(object, source, target),
            Expr::Array(array) => self.element_misfits(array, target, false),
            _ => Vec::new(),
        }
    }

    /// The same for the argument of a call of several overloads, where a literal given for an iterable is wrong at its
    /// elements: the official compiler tells the error of the overload that takes a list.
    pub(crate) fn overload_misfits(&mut self, expr: &Expr, source: TypeId, target: TypeId) -> Vec<Misfit> {
        match crate::flow::unparenthesized(expr) {
            Expr::Array(array) => self.element_misfits(array, target, true),
            expr => self.misfits(expr, source, target),
        }
    }

    /// The elements of an array literal that do not fit those of `target`, or what `target` gives when it `iterates`.
    fn element_misfits(&mut self, array: &ArrayLit, target: TypeId, iterates: bool) -> Vec<Misfit> {
        let target = self.non_null(target);
        let members = self.types.members(target);
        let mut found = Vec::new();
        if members.iter().all(|m| self.is_primitive(*m)) {
            return found;
        }
        let iterated: Vec<Option<TypeId>> = members
            .iter()
            .map(|member| if iterates { self.library_argument(*member, &["Iterable"], 0) } else { None })
            .collect();
        let members: Vec<TypeId> = members.into_iter().map(|m| self.types.expand(m)).collect();
        let is_list = |member: &&TypeId| matches!(self.types.get(**member), Type::Array { .. } | Type::Tuple { .. });
        let lists = members.iter().filter(is_list).count();
        for (i, item) in array.elems.iter().enumerate() {
            let Some(item) = item.as_ref().filter(|item| item.spread.is_none()) else { return found };
            let given: Vec<(bool, TypeId)> = members
                .iter()
                .zip(&iterated)
                .filter_map(|(member, element)| {
                    let element = element.or_else(|| self.expected_element(*member, i))?;
                    Some((self.is_primitive(*member), element))
                })
                .collect();
            // Where some members of the union have no elements, the literal is compared with the one that has, which is
            // no text, or with all of them when they are lists.
            let some = given.len() != members.len() && given.len() != 1;
            let wanted: Vec<TypeId> =
                given.into_iter().filter(|(is_text, _)| !(some && *is_text)).map(|(_, element)| element).collect();
            if some && wanted.len() != 1 && wanted.len() != lists.max(1) {
                return found;
            }
            let wanted = self.types.union(&wanted);
            let Some(own) = self.ir.type_of(self.file, &item.expr) else { continue };
            found.extend(self.part_misfits(&item.expr, own, wanted, item.expr.span()));
        }
        found
    }

    /// What an array, a tuple, a string or an object that names its places, or has an index signature of numbers, has at
    /// `index`.
    pub(crate) fn expected_element(&self, ty: TypeId, index: usize) -> Option<TypeId> {
        match self.types.get(ty) {
            Type::Array { element, .. } => Some(*element),
            // One of the rest is no error of its own, but of the whole literal.
            Type::Tuple { elements, shape, .. } => {
                elements[..elements.len() - usize::from(shape.rest)].get(index).copied()
            }
            Type::String | Type::Template { .. } | Type::StringLiteral(_) => Some(well_known::STRING),
            // A list with members of its own, as `string[] & MinLength<1>`.
            Type::Intersection(parts) => parts.iter().find_map(|part| self.expected_element(*part, index)),
            _ => self.own_property(ty, &index.to_string()).or_else(|| self.own_property(ty, NUMBER_INDEX_KEY)),
        }
    }

    /// The properties of an object literal that do not fit those of `target`.
    fn property_misfits(&mut self, object: &ObjectLit, source: TypeId, target: TypeId) -> Vec<Misfit> {
        let closest = self.closest_member(source, target);
        let members = self.types.members(target);
        let mut found = Vec::new();
        for prop in &object.props {
            let PropOrSpread::Prop(prop) = prop else { continue };
            let (key, value) = match prop.as_ref() {
                Prop::KeyValue(kv) => (&kv.key, Some(kv.value.as_ref())),
                Prop::Method(method) => (&method.key, None),
                _ => continue,
            };
            let Some(name) = prop_name(key) else { continue };
            let (Some(own), Some(wanted)) =
                (self.own_property(source, &name), self.wanted_of(&members, closest, &name))
            else {
                continue;
            };
            match value {
                Some(value) => found.extend(self.part_misfits(value, own, wanted, key.span())),
                None if !self.assignable(own, wanted) => found.push((own, wanted, key.span())),
                None => {}
            }
        }
        found
    }

    /// What a target asks of property `name`: what its members give it when all have it, otherwise what the closest does.
    fn wanted_of(&mut self, members: &[TypeId], closest: TypeId, name: &str) -> Option<TypeId> {
        let given: Option<Vec<TypeId>> = members.iter().map(|m| self.property(*m, name)).collect();
        match given {
            Some(types) => Some(self.types.union(&types)),
            None => self.property(closest, name).or_else(|| self.asked_of(closest, name)),
        }
    }

    /// What the object type `ty` asks of property `name`, through an index signature when it does not name it.
    fn asked_of(&mut self, ty: TypeId, name: &str) -> Option<TypeId> {
        let ty = self.types.expand(ty);
        let Type::Object { properties, .. } = self.types.get(ty).clone() else { return None };
        self.wanted_property(&properties, name).map(|property| property.ty)
    }

    /// The member of a union a value is most like, whose parts explain the error: for an object literal the first that
    /// is no array when one is, otherwise the one that shares the most properties with it.
    fn closest_member(&mut self, source: TypeId, target: TypeId) -> TypeId {
        let Type::Union(members) = self.types.get(target).clone() else { return target };
        let expanded: Vec<TypeId> = members.iter().map(|m| self.types.expand(*m)).collect();
        if expanded.iter().any(|m| self.is_array_like(*m)) {
            return expanded.into_iter().find(|m| !self.is_array_like(*m)).unwrap_or(target);
        }
        let Type::Object { properties, .. } = self.types.get(source).clone() else { return target };
        let shared = |checker: &Self, member: TypeId| {
            properties.iter().filter(|p| checker.own_property(member, &p.name).is_some()).count()
        };
        let mut best = (0, target);
        for member in expanded {
            let count = shared(self, member);
            if count > 0 && count >= best.0 {
                best = (count, member);
            }
        }
        best.1
    }

    /// Whether a type is an array, a tuple or an interface that extends one.
    pub(crate) fn is_array_like(&self, ty: TypeId) -> bool {
        match self.types.get(ty) {
            Type::Array { .. } | Type::Tuple { .. } => true,
            Type::Object { .. } => {
                self.own_property(ty, NUMBER_INDEX_KEY).is_some() && self.own_property(ty, "concat").is_some()
            }
            _ => false,
        }
    }

    /// The one array type of a union whose other members no array fits.
    pub(crate) fn only_array(&mut self, members: &[TypeId]) -> Option<TypeId> {
        let expanded: Vec<TypeId> = members.iter().map(|m| self.types.expand(*m)).collect();
        let (arrays, others): (Vec<TypeId>, Vec<TypeId>) = expanded.into_iter().partition(|m| self.is_array_like(*m));
        let [only] = *arrays.as_slice() else { return None };
        others.into_iter().all(|other| self.is_never_array(other, only)).then_some(only)
    }

    /// Whether no array is an `other`, a type that is not one: `array` says what members they all have.
    fn is_never_array(&mut self, other: TypeId, array: TypeId) -> bool {
        match self.types.get(other).clone() {
            Type::Object { properties, calls } => {
                let is_other = |p: &Property| !p.optional && !crate::intern::is_signature_key(&p.name);
                !calls.is_empty() || properties.iter().any(|p| is_other(p) && self.property(array, &p.name).is_none())
            }
            Type::Error
            | Type::Unknown
            | Type::NonPrimitive
            | Type::Param(_)
            | Type::Utility { .. }
            | Type::Instance { .. } => false,
            _ => true,
        }
    }

    /// Checks each element of the literal `array` against the one at its place in a tuple; whether the literal is not
    /// wrong as a whole.
    fn fits_places(&mut self, array: &ArrayLit, elements: &[TypeId], shape: TupleShape) -> bool {
        let (least, most) = shape.lengths(elements.len());
        let given = array.elems.len();
        if given < least || most.is_some_and(|most| given > most) {
            return false;
        }
        let named = elements.len() - usize::from(shape.rest);
        let ending = self.types.ending(shape);
        let reported = self.diagnostics.len();
        let mut misfit = false;
        for (i, item) in array.elems.iter().flatten().enumerate() {
            if let Some(element) = elements[..named].get(i) {
                self.check_against(&item.expr, *element, item.expr.span(), false);
            } else {
                // One of the rest that does not fit is an error of the whole literal.
                let after = (i + ending.len()).checked_sub(given).filter(|place| *place > 0);
                let wanted = ending.get(after.unwrap_or(0)).copied().unwrap_or(elements[named]);
                let ty = self.check_expr(&item.expr, Some(wanted));
                misfit |= !self.assignable(ty, wanted);
                self.record_any(&item.expr, ty, wanted);
            }
        }
        !misfit || self.diagnostics.len() > reported
    }

    /// An array literal checked element by element where the target says what each is; `None` when it says nothing and
    /// the literal is checked whole.
    pub(crate) fn array_against(
        &mut self,
        expr: &Expr,
        array: &ArrayLit,
        target: TypeId,
        at: Span,
        argument: bool,
    ) -> Option<TypeId> {
        let plain = array.elems.iter().flatten().all(|e| e.spread.is_none());
        match self.types.get(target).clone() {
            Type::Tuple { elements, shape, .. } if plain && array.elems.iter().all(Option::is_some) => {
                if !self.fits_places(array, &elements, shape) {
                    return None;
                }
            }
            Type::Tuple { elements, shape, .. } if !plain && shape.ending.is_none() => {
                return self.spread_against_tuple(expr, array, target, &elements);
            }
            Type::Array { element, .. } if plain || array.elems.len() > 1 => {
                let items: Vec<&ExprOrSpread> = array.elems.iter().flatten().collect();
                let first_spread = items.iter().position(|item| item.spread.is_some()).unwrap_or(items.len());
                let (before, rest) = items.split_at(first_spread);
                for item in before {
                    self.check_against(&item.expr, element, item.expr.span(), false);
                }
                self.check_after_spread(rest, element);
            }
            // One array type among types no array fits: the literal is checked against it.
            Type::Union(members) => {
                let only = self.only_array(&members)?;
                let is_string = |m: &TypeId| self.types.get(*m).is_text();
                if members.iter().any(is_string) {
                    return self.array_beside_string(expr, only, at, argument);
                }
                self.check_against(expr, only, at, argument);
                return Some(only);
            }
            Type::Object { .. } if plain && self.own_property(target, NUMBER_INDEX_KEY).is_some() => {
                return Some(self.array_against_object(expr, array, target, at, argument));
            }
            _ => return None,
        }
        self.ir.expression(self.file, expr, target);
        Some(target)
    }

    /// An array literal that spreads tuples, against the tuple `target`: TS2322 at each item written where an element does
    /// not fit. None leaves the literal to be checked whole.
    fn spread_against_tuple(
        &mut self,
        expr: &Expr,
        array: &ArrayLit,
        target: TypeId,
        wanted: &[TypeId],
    ) -> Option<TypeId> {
        let ty = self.check_expr(expr, Some(target));
        let given = self.tuple_elements(ty).filter(|given| given.len() == wanted.len())?;
        let reported = self.diagnostics.len();
        for ((item, given), wanted) in array.elems.iter().flatten().zip(given).zip(wanted) {
            if self.assignable(given, *wanted) {
                self.record_lost(item.expr.span(), given, *wanted);
                continue;
            }
            let own = self.ir.type_of(self.file, &item.expr).unwrap_or(given);
            let own = if item.spread.is_some() { self.element_of(own) } else { own };
            let message = self.not_assignable(own, *wanted, false);
            self.report(codes::NOT_ASSIGNABLE, item.spread.unwrap_or_else(|| item.expr.span()), message);
        }
        (self.diagnostics.len() > reported || self.assignable(ty, target)).then_some(target)
    }

    /// An array literal against the union of `array` and a string, which has elements too: one that would fit a string is
    /// no error of its own, and with no other the literal is left to be checked whole.
    fn array_beside_string(&mut self, expr: &Expr, array: TypeId, at: Span, argument: bool) -> Option<TypeId> {
        let reported = self.diagnostics.len();
        self.check_against(expr, array, at, argument);
        if self.diagnostics.len() == reported {
            return Some(array);
        }
        self.diagnostics.truncate(reported);
        let or_string = |c: &mut Self, ty: TypeId| c.types.union(&[ty, well_known::STRING]);
        let looser = match self.types.get(array).clone() {
            Type::Array { element, readonly } => Type::Array { element: or_string(self, element), readonly },
            Type::Tuple { elements, readonly, shape } => {
                let elements = elements.into_iter().map(|e| or_string(self, e)).collect();
                Type::Tuple { elements, readonly, shape: TupleShape { ending: None, ..shape } }
            }
            other => other,
        };
        let looser = self.types.intern(looser);
        self.check_against(expr, looser, at, argument);
        (self.diagnostics.len() > reported).then_some(array)
    }

    /// The elements of an array literal from its first spread on. How many a spread adds is not known, so any of them may
    /// stand at each place: when one does not fit, each place is TS2322, a spread at its dots.
    fn check_after_spread(&mut self, items: &[&ExprOrSpread], target: TypeId) {
        let mut types = Vec::new();
        let mut reported = Vec::new();
        for item in items {
            let before = self.diagnostics.len();
            types.push(if item.spread.is_some() {
                let iterated = self.check_expr(&item.expr, None);
                let element = if self.iterable(iterated) { self.element_of(iterated) } else { well_known::ERROR };
                self.record_lost(item.expr.span(), element, target);
                element
            } else {
                self.check_against(&item.expr, target, item.expr.span(), false)
            });
            reported.push(self.diagnostics.len() > before);
        }
        let any = self.types.union(&types);
        if any == well_known::ERROR || self.assignable(any, target) {
            return;
        }
        let message = self.not_assignable(any, target, false);
        for (item, _) in items.iter().zip(reported).filter(|(_, reported)| !reported) {
            let at = item.spread.unwrap_or_else(|| item.expr.span());
            self.report(codes::NOT_ASSIGNABLE, at, message.clone());
        }
    }

    /// An array literal where an interface that extends an array type is expected: each element against the interface's,
    /// and the array against the rest of it when they fit.
    fn array_against_object(
        &mut self,
        expr: &Expr,
        array: &ArrayLit,
        target: TypeId,
        at: Span,
        argument: bool,
    ) -> TypeId {
        let element = self.own_property(target, NUMBER_INDEX_KEY).unwrap_or(well_known::ERROR);
        let reported = self.diagnostics.len();
        let mut types = Vec::new();
        for item in array.elems.iter().flatten() {
            types.push(self.check_against(&item.expr, element, item.expr.span(), false));
        }
        let given = self.types.union(&types);
        if self.diagnostics.len() == reported {
            let ty = self.types.intern(Type::Array { element: given, readonly: false });
            if !self.assignable(ty, target) {
                let message = self.not_assignable(ty, target, argument);
                self.report(codes::NOT_ASSIGNABLE, at, message);
            }
        }
        // The literal is an array all the same, with room for what the object type says that it holds.
        let element = if element == well_known::ERROR { self.types.widen(given) } else { element };
        let made = if self.types.is_array_interface(target) {
            target
        } else {
            self.types.intern(Type::Array { element, readonly: false })
        };
        self.ir.expression(self.file, expr, made);
        target
    }

    /// The misfits of a part of a value: those inside it, or the part itself at `at`.
    fn part_misfits(&mut self, part: &Expr, source: TypeId, target: TypeId, at: Span) -> Vec<Misfit> {
        if self.assignable(source, target) {
            return Vec::new();
        }
        let inner = self.misfits(part, source, target);
        if inner.is_empty() { vec![(source, target, at)] } else { inner }
    }

    /// The misfit of an arrow's returned expression, when what it returns is what does not fit.
    fn returned_misfits(&mut self, body: &Expr, source: TypeId, target: TypeId) -> Vec<Misfit> {
        let (Some(own), Some(wanted)) = (self.only_signature(source), self.only_signature(target)) else {
            return Vec::new();
        };
        if wanted.ret == well_known::VOID || !wanted.type_params.is_empty() {
            return Vec::new();
        }
        self.part_misfits(body, own.ret, wanted.ret, body.span())
    }

    /// The one call signature of a function type; none for a union, not even with `undefined`, whose misfit the official
    /// compiler reports whole.
    fn only_signature(&mut self, ty: TypeId) -> Option<Signature> {
        let ty = self.types.expand(ty);
        match self.types.get(ty) {
            Type::Object { calls, .. } if calls.len() == 1 => calls.first().cloned(),
            _ => None,
        }
    }

    /// Reports the properties of `object`, of type `ty`, that keep it out of union `target`; whether some did. A
    /// property that every member has is compared with all of them, any other with the closest member's.
    pub(crate) fn elaborate_in_union(&mut self, object: &ObjectLit, ty: TypeId, target: TypeId) -> bool {
        if !matches!(self.types.get(target), Type::Union(_)) {
            return false;
        }
        let closest = self.closest_member(ty, target);
        if closest == target {
            return false;
        }
        let reported = self.diagnostics.len();
        for prop in &object.props {
            let PropOrSpread::Prop(prop) = prop else { continue };
            let Some((name, at)) = named_key(prop) else { continue };
            let members: Vec<TypeId> = self.types.members(target).into_iter().map(|m| self.types.expand(m)).collect();
            let everywhere: Option<Vec<TypeId>> = members.iter().map(|m| self.own_property(*m, &name)).collect();
            let wanted = match everywhere {
                Some(types) => Some(self.types.union(&types)),
                None => self.asked_of(closest, &name),
            };
            let (Some(wanted), Some(own)) = (wanted, self.own_property(ty, &name)) else { continue };
            if self.assignable(own, wanted) {
                continue;
            }
            if let Prop::KeyValue(kv) = prop.as_ref() {
                self.check_against(&kv.value, wanted, at, false);
            } else {
                let message = self.not_assignable(own, wanted, false);
                self.report(codes::NOT_ASSIGNABLE, at, message);
            }
        }
        self.diagnostics.len() > reported
    }

    /// TS2353 at the first property of `object` that no member of union `target` has, when each member is an object
    /// that says what properties it takes; whether there is one.
    pub(crate) fn excess_in_union(&mut self, object: &ObjectLit, target: TypeId) -> bool {
        let Type::Union(members) = self.types.get(target).clone() else { return false };
        let mut objects = Vec::new();
        for member in members {
            let member = self.types.expand(member);
            match self.types.get(member) {
                Type::Object { properties, calls } if calls.is_empty() && !properties.is_empty() => {
                    if properties.iter().any(|p| crate::intern::is_signature_key(&p.name)) {
                        return false;
                    }
                    objects.push(member);
                }
                _ if self.is_primitive(member) => {}
                _ => return false,
            }
        }
        for prop in &object.props {
            let PropOrSpread::Prop(prop) = prop else { continue };
            let Some((name, at)) = named_key(prop) else { continue };
            if objects.iter().all(|member| self.property(*member, &name).is_none()) && !objects.is_empty() {
                self.report_excess(&name, at, target);
                return true;
            }
        }
        false
    }
}

/// The keys that the literal `expr` writes, with those of the literals in it.
pub(crate) fn written_keys(expr: &Expr) -> Vec<Span> {
    let mut keys = Vec::new();
    match expr {
        Expr::Paren(paren) => keys.extend(written_keys(&paren.expr)),
        Expr::Array(array) => {
            keys.extend(array.elems.iter().flatten().flat_map(|item| written_keys(&item.expr)));
        }
        Expr::Object(object) => {
            for prop in &object.props {
                let PropOrSpread::Prop(prop) = prop else { continue };
                keys.extend(named_key(prop).map(|(_, at)| at));
                if let Prop::KeyValue(pair) = prop.as_ref() {
                    keys.extend(written_keys(&pair.value));
                }
            }
        }
        _ => {}
    }
    keys
}

/// The value that the literal `expr`, or one in it, gives the property whose key is at `key`.
pub(crate) fn value_at(expr: &Expr, key: Span) -> Option<&Expr> {
    match expr {
        Expr::Paren(paren) => value_at(&paren.expr, key),
        Expr::Array(array) => array.elems.iter().flatten().find_map(|item| value_at(&item.expr, key)),
        Expr::Object(object) => object.props.iter().find_map(|prop| {
            let PropOrSpread::Prop(prop) = prop else { return None };
            let Prop::KeyValue(pair) = prop.as_ref() else { return None };
            if pair.key.span() == key { Some(&*pair.value) } else { value_at(&pair.value, key) }
        }),
        _ => None,
    }
}

/// The written name of a property and the place of its key.
pub(crate) fn named_key(prop: &Prop) -> Option<(String, Span)> {
    let key = match prop {
        Prop::Shorthand(ident) => return Some((ident.sym.to_string(), ident.span)),
        Prop::KeyValue(kv) => &kv.key,
        Prop::Method(method) => &method.key,
        Prop::Getter(getter) => &getter.key,
        Prop::Setter(setter) => &setter.key,
        Prop::Assign(_) => return None,
    };
    prop_name(key).map(|name| (name, key.span()))
}
