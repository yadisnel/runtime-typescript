//! The objects that a type of TypeScript lets through and that the shapes it admits do not foresee. An object keeps its
//! shape for ever, but its type may forget a property, or say another one of it, when it goes through a wider type:
//! `const wide: { d: A | B } = narrow` and then `wide.d = b` leave a `B` where `narrow.d` says that there is an `A`. So
//! code asks an object for its shape before it uses a place of it. A field of data with the same kind of value
//! is read where that object has it, and anything else throws (JD-136).

use std::collections::HashMap;
use std::rc::Rc;

use rtc_analysis::layout::{Absence, Field as Placed};
use rtc_ir::inst::IntCond;
use rtc_ir::{Op, Signature, Type, Value};
use rtc_swc::common::Span;
use rtc_types::intern::TypeId;

use crate::classes::Member;
use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::functions::emit;
use crate::objects::{At, Slot};
use crate::shape_walk::{is_accessor, property_name};

/// What a function of the module does with a field of an object of any shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Side {
    Read,
    Written,
}

/// What the types say of the field that code uses.
pub(crate) struct Foreseen<'f> {
    pub name: &'f str,
    /// What it holds, when it is one thing in all the shapes.
    pub held: Option<Type>,
    /// The shapes that the types admit, each with its place.
    pub views: &'f [(Type, Placed)],
    pub side: Side,
}

/// The fields with one name and one type, and what is done with them.
pub(crate) type Unforeseen = (String, Type, Side);

/// The functions made so far for them, each with the places that it knows.
pub(crate) type Known = HashMap<Unforeseen, (Rc<str>, Rc<[(Type, Placed)]>)>;

impl ModuleCx<'_> {
    /// Whether a value of type `ty` may be a function. The analysis follows the functions that a call may run by the
    /// types of the program, so none of an object that they do not foresee may run.
    fn may_be_function(&self, ty: &Type) -> bool {
        self.members(ty).iter().any(|member| matches!(member, Type::Closure(_)))
    }

    /// The shapes of the program with a field `name` that holds a `ty` from the start, each with its place.
    fn shapes_with(&mut self, name: &str, ty: &Type, span: Span) -> Lower<Vec<(Type, Placed)>> {
        let mut found = Vec::new();
        for id in 0..self.shapes().shapes.len() {
            let field = self.shapes().shapes[id].layout.field(name).cloned();
            let Some(placed) = field.filter(|field| field.absence == Absence::Never) else { continue };
            let view = (self.own_shape_type(id, span)?, placed);
            if self.type_of_field(&view) == *ty {
                found.push(view);
            }
        }
        Ok(found)
    }

    /// The function of the module that reads or writes the field `name`, which holds a `ty`, of an object of any shape,
    /// and throws for one without it; none when only the shapes `views` have it.
    fn over_shapes(
        &mut self,
        (name, ty, side): Unforeseen,
        views: &[(Type, Placed)],
        span: Span,
    ) -> Lower<Option<Rc<str>>> {
        if name.starts_with('#') || self.may_be_function(&ty) || !self.open_types.is_empty() {
            return Ok(None);
        }
        let key = (name.clone(), ty.clone(), side);
        if !self.unforeseen.contains_key(&key) {
            let places: Rc<[(Type, Placed)]> = self.shapes_with(&name, &ty, span)?.into();
            let function = format!("{}#@field.{}", self.out.name, self.unforeseen.len());
            self.unforeseen.insert(key.clone(), (Rc::from(function), places));
        }
        let (function, places) = self.unforeseen[&key].clone();
        if places.iter().all(|(shape, _)| views.iter().any(|view| view.0 == *shape)) {
            return Ok(None);
        }
        if self.made.insert(function.to_string()) {
            let params = if side == Side::Read { vec![Type::Ptr] } else { vec![Type::Ptr, ty.clone()] };
            let signature = Signature::new(params, if side == Side::Read { ty } else { Type::Void });
            emit(self, function.to_string(), span, &signature, None, |f, params| {
                f.each_place(params, (&name, &places, side), span)
            })?;
        }
        Ok(Some(function))
    }
}

impl FunctionCx<'_, '_> {
    /// The code of a function of [`ModuleCx::over_shapes`].
    fn each_place(
        &mut self,
        params: &[Value],
        (name, places, side): (&str, &[(Type, Placed)], Side),
        span: Span,
    ) -> Lower<()> {
        for view in places {
            let Type::Struct(shape) = view.0 else { continue };
            let (yes, next) = (self.body.block(), self.body.block());
            let held = self.body.emit(Op::InstanceOf { value: params[0], shape }, Type::I1);
            self.body.branch(held, yes, next);
            self.body.go_to(yes);
            let slot = self.slot(params[0], view);
            if side == Side::Read {
                let value = self.load_field(slot.object, slot.field, slot.ty);
                self.return_value(value, span)?;
            } else {
                self.store_field(slot.object, slot.field, params[1]);
                self.body.end(Op::Return(None));
            }
            self.body.go_to(next);
        }
        self.wrong_property(name);
        self.body.end(Op::Unreachable);
        Ok(())
    }

    /// Whether the class of `object`, or its shape, is known here without asking it.
    pub fn is_known(&self, object: Value) -> bool {
        self.exact.contains_key(&object) || self.cx.class_of(self.body.type_of(object)).is_some()
    }

    /// Whether every one of `views` has the field at one place and with one type.
    pub fn is_one_place(&self, views: &[(Type, Placed)]) -> bool {
        views.split_first().is_some_and(|(first, others)| {
            let ty = self.cx.type_of_field(first);
            others.iter().all(|view| view.1 == first.1 && self.cx.type_of_field(view) == ty)
        })
    }

    /// What the field of `views` holds, when it is a value of one type in all of them and they always have it.
    pub fn held_by_all(&self, views: &[(Type, Placed)]) -> Option<Type> {
        let ty = self.cx.type_of_field(views.first()?);
        let is_plain = |view: &(Type, Placed)| {
            view.1.absence == Absence::Never && !is_accessor(&view.1.name) && self.cx.type_of_field(view) == ty
        };
        views.iter().all(is_plain).then_some(ty)
    }

    /// Whether `object` has the property `name` in a shape that the types `receivers` do not admit; none when the program
    /// has no such shape.
    pub fn is_hidden(
        &mut self,
        object: Value,
        (receivers, name, span): (&[TypeId], &str, Span),
    ) -> Lower<Option<Value>> {
        let has = |f: &Self, id: usize| {
            let members = [Member::method(name), Member::getter(name), Member::setter(name)];
            let class = f.cx.shared.instances.of_shape(id);
            f.cx.shapes().shapes[id].layout.fields.iter().any(|field| property_name(&field.name) == name)
                || class.is_some_and(|key| members.into_iter().any(|member| f.cx.owner(key, member).is_some()))
        };
        let admitted = self.cx.admitted(receivers);
        let every = 0..self.cx.shapes().shapes.len();
        let holders: Vec<usize> = every.filter(|id| has(self, *id)).collect();
        if self.is_known(object) || name.starts_with('#') || holders.iter().all(|id| admitted.contains(id)) {
            return Ok(None);
        }
        let function = format!("{}#@has.{name}", self.cx.out.name);
        if self.cx.made.insert(function.clone()) {
            let signature = Signature::new(vec![Type::Ptr], Type::I1);
            emit(self.cx, function.clone(), span, &signature, None, |f, params| {
                f.per_shape_of(params[0], &holders, span, |f, ty, id| {
                    let slot = f.slot_named(params[0], ty, id, name);
                    let there = slot.and_then(|slot| f.is_there(&slot));
                    let there = there.unwrap_or_else(|| f.boolean(true));
                    f.return_value(there, span)
                })?;
                let none = f.boolean(false);
                f.return_value(none, span)
            })?;
        }
        let object = self.cast(object, &Type::Ptr);
        Ok(Some(self.call_op(Op::Call { function, args: vec![object] }, Type::I1)))
    }

    /// Lowers `then` for an `object` that lacks the property `name`; the code goes on for one that has it in a shape that
    /// its types do not admit.
    pub fn when_lacking(
        &mut self,
        object: Value,
        of: (&[TypeId], &str, Span),
        then: impl FnOnce(&mut Self) -> Lower<()>,
    ) -> Lower<()> {
        let Some(has) = self.is_hidden(object, of)? else { return then(self) };
        let (hidden, lacking) = (self.body.block(), self.body.block());
        self.body.branch(has, hidden, lacking);
        self.body.go_to(lacking);
        then(self)?;
        if self.body.is_reached() {
            self.wrong_property(of.1);
            self.body.end(Op::Unreachable);
        }
        self.body.go_to(hidden);
        Ok(())
    }

    /// Throws when `object`, which is no list, is one that the program makes: it has none of the shapes that its types
    /// admit. A promise and an object of the runtime have no property to list.
    pub fn only_of_runtime(&mut self, object: Value, span: Span) -> Lower<()> {
        if self.ty(object) != Type::Ptr {
            return Ok(());
        }
        let function = format!("{}#@only_of_runtime", self.cx.out.name);
        if self.cx.made.insert(function.clone()) {
            let signature = Signature::new(vec![Type::Ptr], Type::Void);
            emit(self.cx, function.clone(), span, &signature, None, |f, params| {
                let (made, zero) = (f.call_runtime("rt_object_is_made", vec![params[0]]), f.int(Type::I8, 0));
                let is_made = f.compare(IntCond::Ne, made, zero);
                let (asked, wrong, done) = (f.body.block(), f.body.block(), f.body.block());
                f.body.branch(is_made, asked, done);
                f.body.go_to(asked);
                let is_promise = f.is_promise(params[0])?;
                f.body.branch(is_promise, done, wrong);
                f.body.go_to(wrong);
                f.wrong_property("");
                f.body.end(Op::Unreachable);
                f.body.go_to(done);
                f.body.end(Op::Return(None));
                Ok(())
            })?;
        }
        self.call_op(Op::Call { function, args: vec![object] }, Type::Void);
        Ok(())
    }

    /// Goes to a new block when `object` has one of the shapes of `views`, and gives it; the code goes on for any other
    /// object.
    pub fn when_one_of(&mut self, object: Value, views: &[(Type, Placed)]) -> rtc_ir::BlockId {
        let found = self.body.block();
        for (at, view) in views.iter().enumerate() {
            let Type::Struct(shape) = view.0 else { continue };
            // The objects of a class are those of its superclass too, which has the field at the same place.
            if self.cx.is_seen(shape, &views[..at]) {
                continue;
            }
            let next = self.body.block();
            let held = self.body.emit(Op::InstanceOf { value: object, shape }, Type::I1);
            self.body.branch(held, found, next);
            self.body.go_to(next);
        }
        found
    }

    /// What `each` makes of the field of `of` in an `object` that has none of its shapes. None once the code throws, which it
    /// does for an object without a field that holds the same.
    pub fn not_foreseen(
        &mut self,
        object: Value,
        of: &Foreseen<'_>,
        span: Span,
        each: &mut impl FnMut(&mut Self, Option<&Slot>) -> Lower<Option<Value>>,
    ) -> Lower<Option<Value>> {
        let mut value = None;
        if let Some(ty) = &of.held
            && let Some(function) = self.cx.over_shapes((of.name.to_owned(), ty.clone(), of.side), of.views, span)?
        {
            let object = self.cast(object, &Type::Ptr);
            let (ty, absence, at) = (ty.clone(), Absence::Never, At::Unforeseen(function));
            value = each(self, Some(&Slot { object, field: 0, ty, absence, is_accessor: false, at }))?;
        }
        if value.is_none() {
            self.wrong_property(of.name);
        }
        Ok(value)
    }
}
