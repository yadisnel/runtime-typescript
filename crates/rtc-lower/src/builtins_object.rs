//! `Object.keys` and `Object.values`: what the shapes of a program say of the properties of a value.

use rtc_analysis::compat::may_be_library;
use rtc_analysis::escape::Region as Decision;
use rtc_analysis::escape::ops::AllocationKind;
use rtc_analysis::layout::Absence;
use rtc_ir::inst::IntCond;
use rtc_ir::{Op, Signature, Type, Value};
use rtc_swc::ast::Expr;
use rtc_swc::common::Span;
use rtc_types::intern::TypeId;

use crate::alloc::REGION_HEAP;
use crate::context::{FunctionCx, Lower};
use crate::functions::emit;
use crate::objects::Slot;
use crate::ssa::index;
use crate::text::TUPLE;

/// What a list of the properties of an object has of each one.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    /// Its name.
    Key,
    /// Its value.
    Value,
    /// Its value, or the text of one that the list cannot hold.
    Shown,
}

/// Whether a value of type `ty` is an object with a header. A function has none, nor a property to write.
fn is_object(ty: &Type) -> bool {
    matches!(ty, Type::Array(_) | Type::Struct(_) | Type::Ptr)
}

impl FunctionCx<'_, '_> {
    /// The call at `span` of `name`, a function of `std/lang/native.ts` about the properties of `value`.
    pub fn about_properties(&mut self, name: &str, value: &Expr, span: Span) -> Lower<Value> {
        let types = self.cx.given(span);
        let value = self.expr(value)?;
        let value = self.unheld(value, span)?;
        match (name, types.as_slice()) {
            ("keysOf", [of, ..]) => self.properties_of(value, (Part::Key, &Type::Str), &[*of], span),
            ("valuesOf" | "shownOf", [of, held]) => {
                let element = self.cx.value_type(*held, span)?;
                let part = if name == "shownOf" { Part::Shown } else { Part::Value };
                self.properties_of(value, (part, &element), &[*of], span)
            }
            ("isList", _) => self.is_list(value, &types, true),
            ("isArrayValue", _) => self.is_list(value, &types, false),
            ("setFrozen", _) => {
                self.set_frozen(value)?;
                Ok(self.undefined())
            }
            ("isFrozenValue", _) => self.is_frozen(value),
            _ => self.fail(span, "the properties of a value without a type"),
        }
    }

    /// Marks `value` as frozen when it is an object.
    fn set_frozen(&mut self, value: Value) -> Lower<()> {
        let ty = self.ty(value);
        if matches!(ty, Type::Union(_)) {
            self.per_member(value, &Type::Undefined, |f, inner, _| {
                f.set_frozen(inner)?;
                Ok(Some(f.undefined()))
            })?;
        } else if self.cx.is_view(&ty) {
            let whole = self.seen_through(value);
            self.set_frozen(whole)?;
        } else if is_object(&ty) {
            let object = self.cast(value, &Type::Ptr);
            self.call_runtime("rt_object_freeze", vec![object]);
        }
        Ok(())
    }

    /// Whether `value` is a frozen object, or no object with a header.
    fn is_frozen(&mut self, value: Value) -> Lower<Value> {
        let ty = self.ty(value);
        if matches!(ty, Type::Union(_)) {
            return self.per_member(value, &Type::I1, |f, inner, _| f.is_frozen(inner).map(Some));
        }
        if !is_object(&ty) {
            return Ok(self.boolean(true));
        }
        if self.cx.is_view(&ty) {
            let whole = self.seen_through(value);
            return self.is_frozen(whole);
        }
        let object = self.cast(value, &Type::Ptr);
        let (frozen, zero) = (self.call_runtime("rt_object_is_frozen", vec![object]), self.int(Type::I8, 0));
        Ok(self.compare(IntCond::Ne, frozen, zero))
    }

    /// The list, with elements of type `element`, of the `part` of each property of `value`, which is of one of the types
    /// `types` when it is an object.
    fn properties_of(
        &mut self,
        value: Value,
        (part, element): (Part, &Type),
        types: &[TypeId],
        span: Span,
    ) -> Lower<Value> {
        let what = match part {
            Part::Key => "keys",
            Part::Value => "values",
            Part::Shown => "shown",
        };
        let (from, to) = (self.ty(value), self.cx.identity(element));
        let mut name = vec![format!("{}#@{what}.{}.{to}", self.cx.out.name, self.cx.identity(&from))];
        if name[0].contains("ptr") || matches!(from, Type::Closure(_)) {
            // The objects of two interfaces have one type here.
            name.extend(self.cx.names_of(&from, types));
        }
        // The list holds the values themselves, so it goes where the analysis says for this call. It leaves the function
        // that makes it, whose frame cannot keep it.
        let region = match self.cx.region_of(AllocationKind::Native, span)? {
            Decision::Stack | Decision::Arena => Decision::Arena,
            other => other,
        };
        if region != Decision::Heap {
            name.push(format!("{region:?}").to_lowercase());
        }
        let name = name.join(".");
        let list = Type::array(element.clone());
        if self.cx.made.insert(name.clone()) {
            let signature = Signature::new(vec![from], list.clone());
            emit(self.cx, name.clone(), span, &signature, None, |f, params| {
                let none = f.int(Type::I64, 0);
                let out = f.new_array(element, none, region);
                f.append_properties(out, params[0], part, (types, span))?;
                f.body.end(Op::Return(Some(out)));
                Ok(())
            })?;
        }
        Ok(self.call_op(Op::Call { function: name, args: vec![value] }, list))
    }

    fn append_properties(&mut self, out: Value, value: Value, part: Part, of: (&[TypeId], Span)) -> Lower<()> {
        let span = of.1;
        match self.ty(value) {
            Type::Union(_) => {
                self.per_member(value, &Type::Undefined, |f, inner, _| {
                    f.append_properties(out, inner, part, of)?;
                    Ok(Some(f.undefined()))
                })?;
                Ok(())
            }
            Type::Array(element) => self.each_index(value, 0, |f, at, _, _| {
                if part != Part::Key {
                    let held = f.element(value, at, &element);
                    return f.push_held(out, ("", held), part, span);
                }
                let at = f.as_number(at);
                let key = f.text_of(at, &[], REGION_HEAP, span)?;
                f.push_fitting(out, key, span)
            }),
            Type::Str => {
                let units = self.code_units(value);
                self.append_properties(out, units, part, of)
            }
            Type::Struct(shape) if self.is_tuple(shape) => {
                let fields = self.cx.out.shapes[shape as usize].fields.clone();
                for (position, field) in fields.into_iter().enumerate() {
                    let held = match part {
                        Part::Key => self.string(&position.to_string()),
                        Part::Value | Part::Shown => self.load_field(value, index(position), field.ty),
                    };
                    self.push_fitting(out, held, span)?;
                }
                Ok(())
            }
            Type::Struct(_) | Type::Ptr => self.append_of_object(out, value, part, of),
            // The properties that the program gave to a function.
            Type::Closure(_) => {
                let listed = |f: &mut Self, object| {
                    f.append_properties(out, object, part, of)?;
                    Ok(f.undefined())
                };
                self.with_properties(value, (&Type::Undefined, span), listed, |f| Ok(f.undefined()))?;
                Ok(())
            }
            // A number and the rest have no enumerable property.
            _ => Ok(()),
        }
    }

    /// The code units of a string, which are its properties, one by one.
    fn code_units(&mut self, text: Value) -> Value {
        let (separator, all) = (self.string(""), self.int(Type::I64, -1));
        let region = self.int(Type::I8, REGION_HEAP);
        let units = self.call_runtime("rt_string_split", vec![text, separator, all, region]);
        self.cast(units, &Type::array(Type::Str))
    }

    /// The same for an object whose type may not tell that it is a list.
    fn append_of_object(&mut self, out: Value, value: Value, part: Part, of: (&[TypeId], Span)) -> Lower<()> {
        let (types, span) = of;
        let value = self.never_a_list(value, "the properties of an `Iterable` that may be a list", span);
        if !self.may_be_list(value, types) {
            return self.append_of_no_list(out, value, part, of);
        }
        self.as_list_or(
            value,
            (&Type::Undefined, span),
            |f, list| {
                f.append_properties(out, list, part, of)?;
                Ok(f.undefined())
            },
            |f| {
                f.append_of_no_list(out, value, part, of)?;
                Ok(f.undefined())
            },
        )?;
        Ok(())
    }

    /// The same for an object that is no list.
    fn append_of_no_list(&mut self, out: Value, value: Value, part: Part, of: (&[TypeId], Span)) -> Lower<()> {
        let (types, span) = of;
        if !self.may_be_dynamic(value, types) {
            return self.append_known(out, value, part, of);
        }
        self.with_dynamic(
            value,
            |f, keys, values| {
                let from = if part == Part::Key { keys } else { values };
                let Type::Array(element) = f.ty(from) else { return Ok(()) };
                f.each_index(from, 0, |f, at, _, _| {
                    let held = f.element(from, at, &element);
                    f.push_held(out, ("", held), part, span)
                })
            },
            |f| f.append_known(out, value, part, of),
        )
    }

    /// The same for the object `value` of a shape of the program.
    fn append_known(&mut self, out: Value, value: Value, part: Part, (types, span): (&[TypeId], Span)) -> Lower<()> {
        self.each_property(value, types, span, |f, name, slot| {
            if part == Part::Shown && slot.absence == Absence::Unset {
                return f.append_shown_unset(out, (name, slot), span);
            }
            if part != Part::Key {
                let held = f.present_in(slot, span)?;
                return f.push_held(out, (name, held), part, span);
            }
            let key = f.string(name);
            f.push_fitting(out, key, span)
        })
    }

    /// Adds what the property `name` in `slot` shows, which is `undefined` until it has a value.
    fn append_shown_unset(&mut self, out: Value, (name, slot): (&str, &Slot), span: Span) -> Lower<()> {
        let set = self.body.emit(Op::HasField { object: slot.object, field: slot.field }, Type::I1);
        let (held, missing, next) = (self.body.block(), self.body.block(), self.body.block());
        self.body.branch(set, held, missing);
        self.body.go_to(held);
        let value = self.load_field(slot.object, slot.field, slot.ty.clone());
        self.push_held(out, (name, value), Part::Shown, span)?;
        self.body.jump(next);
        self.body.go_to(missing);
        let undefined = self.undefined();
        self.push_held(out, (name, undefined), Part::Shown, span)?;
        self.body.jump(next);
        self.body.go_to(next);
        Ok(())
    }

    /// Whether `value`, of one of the types `types`, is an array, a tuple or, when `with_text`, a string.
    pub fn is_list(&mut self, value: Value, types: &[TypeId], with_text: bool) -> Lower<Value> {
        let ty = self.ty(value);
        if self.cx.is_view(&ty) {
            // An `Iterable` of an array is that array.
            let whole = self.seen_through(value);
            return self.is_list(whole, types, with_text);
        }
        if self.cx.members(&ty).iter().any(|member| self.cx.is_view(member)) {
            return self.per_member(value, &Type::I1, |f, inner, _| f.is_list(inner, types, with_text).map(Some));
        }
        Ok(self.is_known_list(value, types, with_text))
    }

    /// The same for a value that no view holds.
    fn is_known_list(&mut self, value: Value, types: &[TypeId], with_text: bool) -> Value {
        let ty = self.ty(value);
        let is_open = |ty: &TypeId| may_be_library(&self.cx.shared.types.borrow(), *ty);
        if self.cx.members(&ty).contains(&Type::Ptr) && types.iter().any(is_open) {
            return self.is_open_list(value, with_text);
        }
        self.is_typed_list(value, with_text)
    }

    /// The same as far as the type of the value tells.
    fn is_typed_list(&mut self, value: Value, with_text: bool) -> Value {
        let shapes = self.cx.out.shapes.iter().map(|shape| shape.name.starts_with(TUPLE)).collect::<Vec<_>>();
        self.holds(value, |ty| match ty {
            Type::Struct(shape) => shapes[*shape as usize],
            Type::Str => with_text,
            ty => matches!(ty, Type::Array(_)),
        })
    }

    /// The same for a value whose type, as `unknown` or `object`, says nothing of the object it is: its header tells.
    fn is_open_list(&mut self, value: Value, with_text: bool) -> Value {
        if self.ty(value) == Type::Ptr {
            return self.is_list_object(value);
        }
        let (inside, (join, out)) = (self.body.block(), self.join(Type::I1));
        let other = self.body.block();
        let is_object = self.holds(value, |ty| *ty == Type::Ptr);
        self.body.branch(is_object, inside, other);
        self.body.go_to(inside);
        let object = self.payload(value, &Type::Ptr);
        let found = self.is_list_object(object);
        self.body.jump_with(join, found);
        self.body.go_to(other);
        let is_list = self.is_typed_list(value, with_text);
        self.body.jump_with(join, is_list);
        self.body.go_to(join);
        out
    }

    /// Appends to `out` the value `held` of the property `name`. The object may be of a type with more properties than
    /// the one the program sees, and a value that no element can be is an error.
    fn push_held(&mut self, out: Value, (name, held): (&str, Value), part: Part, span: Span) -> Lower<()> {
        let Type::Array(element) = self.ty(out) else { return self.fail(span, "a list that is not an array") };
        let ty = self.ty(held);
        if self.cx.members(&ty).iter().all(|member| self.cx.fits(member, &element)) {
            return self.push_fitting(out, held, span);
        }
        if !matches!(ty, Type::Union(_)) {
            if part == Part::Shown {
                let text = self.text_of(held, &[], REGION_HEAP, span)?;
                return self.push_fitting(out, text, span);
            }
            self.wrong_property(name);
            return Ok(());
        }
        self.per_member(held, &Type::Undefined, |f, inner, _| {
            f.push_held(out, (name, inner), part, span)?;
            Ok(Some(f.undefined()))
        })?;
        Ok(())
    }

    /// Throws the error of the property `name`, whose value its type does not admit, or of an object about which
    /// nothing is known when it is empty.
    pub fn wrong_property(&mut self, name: &str) {
        let name = self.string(name);
        self.call_runtime("rt_property_type_fail", vec![name]);
        self.never(Type::Undefined);
    }

    /// Ends a path that the types say nothing takes. An object that they do not foresee may take it (JD-136): it throws.
    pub fn end_unforeseen(&mut self) {
        if self.body.is_reached() {
            self.wrong_property("");
        }
        self.body.end(Op::Unreachable);
    }

    /// The same where a value of type `ty` is asked for.
    pub fn unforeseen_value(&mut self, ty: &Type) -> Value {
        if self.body.is_reached() && !self.body.is_dead() {
            self.wrong_property("");
        }
        self.never(ty.clone())
    }
}
