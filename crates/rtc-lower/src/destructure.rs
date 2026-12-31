//! Patterns: each name or place of a pattern takes its part of a value, from left to right.

use rtc_analysis::escape::Region;
use rtc_analysis::escape::ops::AllocationKind;
use rtc_analysis::model::peel;
use rtc_ir::{Type, Value};
use rtc_swc::ast::{ArrayPat, Expr, ObjectPat, ObjectPatProp, Pat};
use rtc_swc::common::{Span, Spanned};
use rtc_types::intern::{TypeId, well_known};

use crate::assign::Reference;
use crate::context::{FunctionCx, Lower};
use crate::keys::{Key, Named};
use crate::ssa::index;

/// What a pattern does with its names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// It gives them their first value.
    Declare,
    /// It assigns to them.
    Assign,
}

/// A part of a value, with the checker's types it can have.
type Part = (Value, Vec<TypeId>);

impl FunctionCx<'_, '_> {
    /// Gives the names and the places of `pat` their parts of `value`, what `expr` gives.
    pub fn bind_to(&mut self, pat: &Pat, (value, expr): (Value, &Expr), ty: TypeId, mode: Mode) -> Lower<()> {
        if matches!(pat, Pat::Object(_))
            && let Some(class) = self.class_with_statics(expr)?
        {
            self.classes.insert(value, class);
        }
        self.bind(pat, value, &[ty], mode)
    }

    /// Gives the names and the places of `pat` their parts of `value`, which has one of the checker's types `types`.
    pub fn bind(&mut self, pat: &Pat, value: Value, types: &[TypeId], mode: Mode) -> Lower<()> {
        let span = pat.span();
        match pat {
            Pat::Ident(ident) if mode == Mode::Declare => {
                let symbol = self.cx.declared(&ident.id)?;
                self.define(symbol, value, ident.id.span)
            }
            Pat::Ident(ident) => {
                let reference = self.reference(&Expr::Ident(ident.id.clone()))?;
                self.store(&reference, value, span)
            }
            Pat::Assign(assign) => {
                let value = self.or_default(value, &assign.right)?;
                let types: Vec<TypeId> = types.iter().copied().chain([self.checked(&assign.right)?]).collect();
                self.bind(&assign.left, value, &types, mode)
            }
            Pat::Object(object) => self.object_pattern(object, value, types, mode),
            Pat::Array(array) => self.array_pattern(array, value, types, mode),
            Pat::Expr(target) => {
                let reference = self.reference(target)?;
                self.store(&reference, value, span)
            }
            Pat::Rest(rest) => self.bind(&rest.arg, value, types, mode),
            Pat::Invalid(_) => self.fail(span, "this pattern"),
        }
    }

    /// Binds `pat` to the part `read` gives. The object and the index of a place are evaluated before the part is read.
    fn part(&mut self, pat: &Pat, mode: Mode, read: impl FnOnce(&mut Self) -> Lower<Part>) -> Lower<()> {
        let (target, default) = match pat {
            Pat::Assign(assign) => (&*assign.left, Some(&*assign.right)),
            pat => (pat, None),
        };
        let Pat::Expr(target) = target else {
            let (value, types) = read(self)?;
            self.only_as_read(value, pat.span())?;
            return self.bind(pat, value, &types, mode);
        };
        let reference: Reference = self.reference(target)?;
        let (mut value, _) = read(self)?;
        self.only_as_read(value, pat.span())?;
        if let Some(default) = default {
            value = self.or_default(value, default)?;
        }
        self.store(&reference, value, target.span())
    }

    /// `value`, or what `default` gives when it is `undefined`.
    fn or_default(&mut self, value: Value, default: &Expr) -> Lower<Value> {
        let given = self.ty(value);
        let mut members = self.cx.members(&given);
        if !members.contains(&Type::Undefined) {
            return Ok(value);
        }
        members.retain(|m| *m != Type::Undefined);
        // A generic function has the signature that the type of the binding gives it.
        let named = peel(default);
        let is_read = matches!(named, Expr::Ident(_) | Expr::Member(_));
        if !is_read || self.cx.given(named.span()).is_empty() {
            let made = self.type_at(default)?;
            // `[]` has no type but its own: it is an empty list of what the other member has.
            let is_list = |member: &Type| matches!(member, Type::Array(_));
            if made != Type::array(Type::Undefined) || !members.iter().any(is_list) {
                members.push(made);
            }
        }
        let ty = self.cx.union(&members);
        let (join, out) = self.join(ty.clone());
        let (missing, present) = (self.body.block(), self.body.block());
        let absent = self.holds(value, |member| *member == Type::Undefined);
        self.body.branch(absent, missing, present);
        self.body.go_to(missing);
        let other = self.expr_as(default, &ty)?;
        self.body.jump_with(join, other);
        self.body.go_to(present);
        self.keep(value, &ty, join, default.span())?;
        self.body.go_to(join);
        Ok(out)
    }

    fn object_pattern(&mut self, pat: &ObjectPat, value: Value, types: &[TypeId], mode: Mode) -> Lower<()> {
        let mut taken = Vec::new();
        for prop in &pat.props {
            match prop {
                ObjectPatProp::KeyValue(pair) => {
                    let named = self.names_of(&pair.key)?;
                    match &named {
                        Named::One(name) => taken.push(name.clone()),
                        Named::OneOf(..) if pat.props.iter().any(|prop| matches!(prop, ObjectPatProp::Rest(_))) => {
                            return self.fail(pair.key.span(), "a key of several names beside the rest of an object");
                        }
                        Named::OneOf(..) => {}
                    }
                    self.part(&pair.value, mode, |f| f.named_part(value, types, &named, pat.span))?;
                }
                ObjectPatProp::Assign(assign) => {
                    taken.push(assign.key.id.sym.to_string());
                    let (mut piece, _) = self.property_part(value, types, &assign.key.id.sym, assign.span)?;
                    self.only_as_read(piece, assign.key.id.span)?;
                    if let Some(default) = &assign.value {
                        piece = self.or_default(piece, default)?;
                    }
                    self.bind(&Pat::Ident(assign.key.clone()), piece, &[], mode)?;
                }
                ObjectPatProp::Rest(_) if self.ty(value) != Type::Ptr => {
                    return self.fail(pat.span, "the rest of a value that may be no object");
                }
                ObjectPatProp::Rest(rest) => {
                    let object = self.object_rest(value, types, (rest, std::mem::take(&mut taken)))?;
                    self.bind(&rest.arg, object, &[], mode)?;
                }
            }
        }
        Ok(())
    }

    /// The property of `object` that a key of a pattern names.
    fn named_part(&mut self, object: Value, types: &[TypeId], named: &Named, span: Span) -> Lower<Part> {
        match named {
            Named::One(name) => self.property_part(object, types, name, span),
            Named::OneOf(key, keys) => {
                let options: Vec<String> = keys.iter().map(Key::name).collect();
                let of = options.iter().flat_map(|name| self.cx.properties(types, name)).map(|p| p.ty).collect();
                let read = |f: &mut Self, position: usize| f.read_part(object, types, &options[position], span);
                Ok((self.choose((*key, keys), span, read)?, of))
            }
        }
    }

    fn property_part(&mut self, object: Value, types: &[TypeId], name: &str, span: Span) -> Lower<Part> {
        let value = self.read_part(object, types, name, span)?;
        let of = self.cx.properties(types, name).into_iter().map(|p| p.ty).collect();
        Ok((value, of))
    }

    /// The member `name` of `object`, which may be a class.
    fn read_part(&mut self, object: Value, types: &[TypeId], name: &str, span: Span) -> Lower<Value> {
        let class = self.classes.get(&object).copied().or_else(|| match types {
            [first, others @ ..] if others.iter().all(|other| other == first) => self.only_class(*first),
            _ => None,
        });
        match class {
            Some(class) => self.read_static(class, name, span),
            None => self.read_member(object, types, name, span),
        }
    }

    fn array_pattern(&mut self, pat: &ArrayPat, value: Value, types: &[TypeId], mode: Mode) -> Lower<()> {
        let ty = self.ty(value);
        let size = self.cx.tuple_size(&ty);
        if matches!(ty, Type::Union(_)) {
            let values = self.any_iterable(value, types, pat.span)?;
            return self.iterated_pattern(pat, values, types, mode);
        }
        if ty == Type::Str {
            // A string goes over its code points.
            let none = self.int(Type::I64, 0);
            let parts = self.new_array(&Type::Str, none, Region::Both);
            self.append(parts, value, types, pat.span)?;
            return self.array_pattern(pat, parts, types, mode);
        }
        if size.is_none() && ty.is_object() && !matches!(ty, Type::Array(_)) {
            return self.iterated_pattern(pat, value, types, mode);
        }
        for (position, item) in pat.elems.iter().enumerate() {
            let Some(item) = item else { continue };
            match (&ty, size) {
                (Type::Array(element), _) if matches!(item, Pat::Rest(_)) => {
                    let (rest, types) = self.list_rest(value, (element, types), position, item.span())?;
                    self.bind(item, rest, &types, mode)?;
                }
                (Type::Array(element), _) => self.part(item, mode, |f| {
                    let at = f.number(f64::from(index(position)));
                    let element = f.read_element(value, at, element, pat.span)?;
                    Ok((element, f.cx.element_types(types, position)))
                })?,
                (_, Some(size)) if position < size && !matches!(item, Pat::Rest(_)) => self.part(item, mode, |f| {
                    let ty = f.cx.field_of(&ty, position);
                    let element = f.load_field(value, index(position), ty);
                    Ok((element, f.cx.element_types(types, position)))
                })?,
                (_, Some(_)) if matches!(item, Pat::Rest(_)) => {
                    let (rest, types) = self.tuple_rest(value, types, position, item.span())?;
                    self.bind(item, rest, &types, mode)?;
                }
                // A tuple has nothing after its last element.
                (_, Some(_)) => self.part(item, mode, |f| Ok((f.undefined(), vec![well_known::UNDEFINED])))?,
                _ => return self.fail(item.span(), "an array pattern on this value"),
            }
        }
        Ok(())
    }

    /// The array of the elements of `list` from the position `from` on. Those of a tuple of any length may be of fewer
    /// types than all its elements.
    fn list_rest(&mut self, list: Value, (element, types): (&Type, &[TypeId]), from: usize, span: Span) -> Lower<Part> {
        let members: Vec<TypeId> = types.iter().flat_map(|ty| self.cx.type_members(*ty)).collect();
        let types: Vec<TypeId> = members.into_iter().map(|ty| self.cx.tuple_from(ty, from)).collect();
        let held: Lower<Vec<Type>> = types.iter().map(|ty| self.cx.value_type(*ty, span)).collect();
        let kept = match self.cx.union(&held?) {
            Type::Array(kept) => *kept,
            _ => element.clone(),
        };
        let none = self.int(Type::I64, 0);
        let region = self.cx.region_of(AllocationKind::Array, span)?;
        let rest = self.new_array(&kept, none, region);
        self.each_index(list, i64::from(index(from)), |f, at, _, _| {
            let left = f.element(list, at, element);
            let left = f.convert(left, &kept, span)?;
            f.push(rest, left);
            Ok(())
        })?;
        Ok((rest, types))
    }

    /// The tuple of the elements of `tuple` from the position `from` on.
    fn tuple_rest(&mut self, tuple: Value, types: &[TypeId], from: usize, span: Span) -> Lower<Part> {
        let mut left = self.positions(tuple, span)?;
        let left = left.split_off(from.min(left.len()));
        let elements: Vec<Type> = left.iter().map(|value| self.ty(*value)).collect();
        let region = self.cx.region_of(AllocationKind::Array, span)?;
        let ty = self.cx.tuple_of(elements);
        let rest = self.alloc(ty, region);
        for (position, value) in left.into_iter().enumerate() {
            self.store_field(rest, index(position), value);
        }
        let types = types.iter().flat_map(|ty| self.cx.type_members(*ty)).collect::<Vec<_>>();
        Ok((rest, types.into_iter().map(|ty| self.cx.tuple_from(ty, from)).collect()))
    }

    /// An array pattern on an object with an iterator, which gives a value for each place.
    fn iterated_pattern(&mut self, pat: &ArrayPat, value: Value, types: &[TypeId], mode: Mode) -> Lower<()> {
        let iterator = self.iterator(value, types, pat.span)?;
        let of = iterator.values().to_vec();
        self.within_iterator(&iterator, |f, ended| {
            for item in &pat.elems {
                match item {
                    None => drop(f.take(&iterator, ended)?),
                    Some(item @ Pat::Rest(_)) => {
                        let none = f.int(Type::I64, 0);
                        let region = f.cx.region_of(AllocationKind::Array, item.span())?;
                        let rest = f.new_array(iterator.value_type(), none, region);
                        f.take_rest(&iterator, ended, rest)?;
                        f.bind(item, rest, &of, mode)?;
                    }
                    Some(item) => f.part(item, mode, |f| Ok((f.take(&iterator, ended)?, of.clone())))?,
                }
            }
            Ok(())
        })
    }
}
