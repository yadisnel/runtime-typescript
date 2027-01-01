//! `packed` of `std/encoding/native.ts`: for each type of value, a function that tells the parts of the value
//! to a function of the library, which writes them. The kinds of the parts are the constants of `std/encoding/parts.ts`.
//!
//! A property that holds `undefined` is no part, as in JSON, so a map says first how many it has.

use rtc_analysis::layout::Absence;
use rtc_analysis::shapes::ShapeId;
use rtc_analysis::subst::open;
use rtc_ir::inst::IntCond;
use rtc_ir::{Op, Signature, Type, Value};
use rtc_swc::ast::Expr;
use rtc_swc::common::Span;
use rtc_types::intern::{TypeId, well_known};

use crate::context::{FunctionCx, Lower};
use crate::functions::emit;
use crate::integers::is_number;
use crate::objects::Slot;
use crate::ssa::index;

/// The parts of a value, by the constants of `std/encoding/parts.ts`.
#[derive(Clone, Copy)]
enum Part {
    /// `null`, or `undefined` in a list.
    Nothing,
    /// A boolean, which is the count.
    Boolean,
    /// A `number`, which is held.
    Number,
    /// An `f32`.
    Single,
    /// An integer with a sign, which is the count.
    Integer,
    /// An integer without a sign, whose bits are the count.
    Unsigned,
    /// A `bigint`, which is held.
    BigInt,
    Text,
    /// An object of one of the classes that the library writes itself.
    Object,
    /// The start of a list, with how many elements it has.
    List,
    /// The start of a map, with how many keys it has and the object, which is held.
    Map,
    /// The key of the next value.
    Key,
    /// The end of a list or of a map.
    End,
    /// A value that has no form.
    Other,
}

/// Where the parts go.
#[derive(Clone, Copy)]
struct Sink<'c> {
    /// The function of the library.
    tell: Value,
    /// The classes whose objects are one part, by their place in the program.
    classes: &'c [usize],
}

impl FunctionCx<'_, '_> {
    /// The call at `span` of `packed<T, Classes>(value, tell)`. The properties of `Classes` are the classes whose objects are
    /// one part.
    pub fn about_packing(&mut self, args: &[&Expr], span: Span) -> Lower<Value> {
        let given = self.cx.given(span);
        let values = args.iter().map(|arg| self.expr(arg)).collect::<Lower<Vec<Value>>>()?;
        let ([ty, classes], [value, tell]) = (given.as_slice(), values.as_slice()) else {
            return self.fail(span, "the arguments of `packed`");
        };
        let classes: Vec<usize> = {
            let types = &mut *self.cx.shared.types.borrow_mut();
            let properties = types.declared_properties(*classes);
            let types_of_classes: Vec<TypeId> = properties.iter().map(|class| open(types, class.ty)).collect();
            types_of_classes.into_iter().filter_map(|ty| self.cx.program().class_of_instance(ty)).collect()
        };
        self.pack(*value, &[*ty], Sink { tell: *tell, classes: &classes }, span)?;
        Ok(self.undefined())
    }

    /// Tells a part: its kind, a count and a value.
    fn tell_part(&mut self, sink: Sink<'_>, part: Part, count: Value, held: Option<Value>, span: Span) -> Lower<()> {
        let kind = self.int(Type::I32, part as i64);
        let held = held.unwrap_or_else(|| self.undefined());
        let unknown = self.cx.unknown();
        let held = self.convert(held, &unknown, span)?;
        self.body.effect(Op::CallIndirect { closure: sink.tell, args: vec![kind, count, held] });
        Ok(())
    }

    /// Tells the parts of `value`, of one of the types `types`.
    fn pack(&mut self, value: Value, types: &[TypeId], sink: Sink<'_>, span: Span) -> Lower<()> {
        let ty = self.ty(value);
        if let Some(held) = self.cx.held(&ty) {
            let inner = self.load_field(value, 0, held);
            return self.pack(inner, types, sink, span);
        }
        let none = self.int(Type::I64, 0);
        match ty {
            Type::Union(_) => {
                self.per_member(value, &Type::Undefined, |f, inner, _| {
                    f.pack(inner, types, sink, span)?;
                    Ok(Some(f.undefined()))
                })?;
                Ok(())
            }
            Type::Null | Type::Undefined | Type::Void => self.tell_part(sink, Part::Nothing, none, None, span),
            Type::I1 => {
                let count = self.either(value, &Type::I64, |f| f.int(Type::I64, 1), |f| f.int(Type::I64, 0));
                self.tell_part(sink, Part::Boolean, count, None, span)
            }
            Type::Str => self.tell_part(sink, Part::Text, none, Some(value), span),
            Type::BigInt => self.tell_part(sink, Part::BigInt, none, Some(value), span),
            Type::Closure(_) | Type::Symbol | Type::Promise(_) => self.tell_part(sink, Part::Other, none, None, span),
            ty if ty.is_float() => {
                let part = if ty == Type::F32 { Part::Single } else { Part::Number };
                let number = self.as_float(value);
                self.tell_part(sink, part, none, Some(number), span)
            }
            ty if is_number(&ty) => {
                let part = if ty == Type::U64 { Part::Unsigned } else { Part::Integer };
                let count = self.widened(value, &Type::I64);
                self.tell_part(sink, part, count, None, span)
            }
            ty => self.pack_container(value, &ty, types, sink, span),
        }
    }

    /// Tells the parts of an array, a tuple or an object with the function of its type.
    fn pack_container(&mut self, value: Value, ty: &Type, types: &[TypeId], sink: Sink<'_>, span: Span) -> Lower<()> {
        let mut name = vec![format!("{}#@pack.{}", self.cx.out.name, self.cx.identity(ty))];
        name.extend(self.cx.names_of(ty, types));
        let name = name.join(".");
        if self.cx.made.insert(name.clone()) {
            let signature = Signature::new(vec![ty.clone(), self.ty(sink.tell)], Type::Void);
            emit(self.cx, name.clone(), span, &signature, None, |f, params| {
                f.pack_inside(params[0], ty, types, Sink { tell: params[1], ..sink }, span)?;
                f.body.end(Op::Return(None));
                Ok(())
            })?;
        }
        self.body.effect(Op::Call { function: name, args: vec![value, sink.tell] });
        Ok(())
    }

    fn pack_inside(&mut self, value: Value, ty: &Type, types: &[TypeId], sink: Sink<'_>, span: Span) -> Lower<()> {
        match ty {
            Type::Array(element) => self.pack_list(value, element, types, sink, span),
            Type::Struct(shape) if self.is_tuple(*shape) => {
                let fields: Vec<Type> =
                    self.cx.out.shapes[*shape as usize].fields.iter().map(|f| f.ty.clone()).collect();
                let count = self.int(Type::I64, i64::from(index(fields.len())));
                self.tell_part(sink, Part::List, count, None, span)?;
                for (position, ty) in fields.into_iter().enumerate() {
                    let field = self.load_field(value, index(position), ty);
                    let types = self.cx.element_types(types, position);
                    self.pack(field, &types, sink, span)?;
                }
                self.tell_part(sink, Part::End, count, None, span)
            }
            Type::Struct(_) | Type::Ptr => self.pack_object(value, types, sink, span),
            ty => self.fail(span, format!("the parts of a value of type {ty}")),
        }
    }

    fn pack_list(&mut self, list: Value, element: &Type, types: &[TypeId], sink: Sink<'_>, span: Span) -> Lower<()> {
        let mut types = self.cx.element_types(types, 0);
        if types.is_empty() {
            types.push(well_known::UNKNOWN);
        }
        let length = self.length(list);
        self.tell_part(sink, Part::List, length, None, span)?;
        self.each_below(length, |f, at| {
            // A getter may have taken elements out.
            let now = f.length(list);
            let is_there = f.compare(IntCond::Slt, at, now);
            let (there, gone, next) = (f.body.block(), f.body.block(), f.body.block());
            f.body.branch(is_there, there, gone);
            f.body.go_to(there);
            let value = f.element(list, at, element);
            f.pack(value, &types, sink, span)?;
            f.body.jump(next);
            f.body.go_to(gone);
            f.tell_part(sink, Part::Nothing, at, None, span)?;
            f.body.jump(next);
            f.body.go_to(next);
            Ok(())
        })?;
        self.tell_part(sink, Part::End, length, None, span)
    }

    /// Tells the parts of an object, whose shape says what it has.
    fn pack_object(&mut self, value: Value, types: &[TypeId], sink: Sink<'_>, span: Span) -> Lower<()> {
        if !self.may_be_dynamic(value, types) {
            return self.pack_known(value, types, sink, span);
        }
        self.with_dynamic(
            value,
            |f, keys, values| {
                let unknown = f.cx.unknown();
                let count = f.length(keys);
                f.tell_part(sink, Part::Map, count, Some(value), span)?;
                f.each_index(keys, 0, |f, at, _, _| {
                    let key = f.element(keys, at, &Type::Str);
                    f.tell_part(sink, Part::Key, at, Some(key), span)?;
                    let held = f.element(values, at, &unknown);
                    f.pack(held, &[well_known::UNKNOWN], sink, span)
                })?;
                f.tell_part(sink, Part::End, count, None, span)
            },
            |f| f.pack_known(value, types, sink, span),
        )
    }

    /// The same for an object that the program makes.
    fn pack_known(&mut self, value: Value, types: &[TypeId], sink: Sink<'_>, span: Span) -> Lower<()> {
        let done = self.body.block();
        let shapes = self.cx.admitted(types);
        self.per_shape_of(value, &shapes, span, |f, ty, id| {
            let class = f.cx.shared.instances.of_shape(id).map(|key| f.cx.instance(key).class);
            if class.is_some_and(|class| sink.classes.contains(&class)) {
                let none = f.int(Type::I64, 0);
                f.tell_part(sink, Part::Object, none, Some(value), span)?;
            } else if shapes.len() == 1 || !f.cx.shape_types.contains_key(&id) {
                f.pack_properties(value, (ty, id), sink, span)?;
            } else {
                f.pack_of_shape(value, (ty, id), sink, span)?;
            }
            f.body.jump(done);
            Ok(())
        })?;
        if self.ty(value) == Type::Ptr {
            let (list, other) = (self.body.block(), self.body.block());
            let is_list = self.is_list_object(value);
            self.body.branch(is_list, list, other);
            self.body.go_to(list);
            let elements = self.unknown_list(value);
            let unknown = self.cx.unknown();
            self.pack_list(elements, &unknown, &[], sink, span)?;
            self.body.jump(done);
            self.body.go_to(other);
        }
        self.only_of_runtime(value, span)?;
        let none = self.int(Type::I64, 0);
        self.tell_part(sink, Part::Other, none, None, span)?;
        self.body.jump(done);
        self.body.go_to(done);
        Ok(())
    }

    /// Tells the parts of an object of the shape `id` with the function of the shape, which every type that admits it calls.
    fn pack_of_shape(&mut self, value: Value, (ty, id): (&Type, ShapeId), sink: Sink<'_>, span: Span) -> Lower<()> {
        let name = format!("{}#@pack.shape.{}", self.cx.out.name, self.cx.shapes().key(id));
        if self.cx.made.insert(name.clone()) {
            let signature = Signature::new(vec![Type::Ptr, self.ty(sink.tell)], Type::Void);
            emit(self.cx, name.clone(), span, &signature, None, |f, params| {
                f.pack_properties(params[0], (ty, id), Sink { tell: params[1], ..sink }, span)?;
                f.body.end(Op::Return(None));
                Ok(())
            })?;
        }
        let object = self.cast(value, &Type::Ptr);
        self.body.effect(Op::Call { function: name, args: vec![object, sink.tell] });
        Ok(())
    }

    /// Tells the enumerable properties of an object of the shape `id`.
    fn pack_properties(&mut self, value: Value, (ty, id): (&Type, ShapeId), sink: Sink<'_>, span: Span) -> Lower<()> {
        let slots = self.enumerable_slots(value, ty, id);
        let mut count = self.int(Type::I64, 0);
        let mut present = Vec::with_capacity(slots.len());
        for (_, slot) in &slots {
            let there = self.holds_value(slot);
            let one = match there {
                Some(there) => self.either(there, &Type::I64, |f| f.int(Type::I64, 1), |f| f.int(Type::I64, 0)),
                None => self.int(Type::I64, 1),
            };
            count = self.sum(count, one);
            present.push(there);
        }
        self.tell_part(sink, Part::Map, count, Some(value), span)?;
        for ((name, slot), there) in slots.iter().zip(present) {
            let property = self.cx.shapes().shapes[id].properties.iter().find(|p| p.name == *name);
            let types: Vec<TypeId> = property.map(|p| self.cx.concrete(p.ty)).into_iter().collect();
            let next = self.body.block();
            if let Some(there) = there {
                let held = self.body.block();
                self.body.branch(there, held, next);
                self.body.go_to(held);
            }
            let key = self.string(name);
            self.tell_part(sink, Part::Key, count, Some(key), span)?;
            let held = self.present_in(slot, span)?;
            self.pack(held, &types, sink, span)?;
            self.body.jump(next);
            self.body.go_to(next);
        }
        self.tell_part(sink, Part::End, count, None, span)
    }

    /// Whether the property in `slot` holds something that is not `undefined`; none when it always does. What a getter gives
    /// is not asked before its turn.
    fn holds_value(&mut self, slot: &Slot) -> Option<Value> {
        let there = self.is_there(slot);
        let may_be_undefined = self.cx.members(&slot.ty).contains(&Type::Undefined);
        if slot.is_accessor || slot.absence == Absence::Undefined || !may_be_undefined {
            return there;
        }
        let is_defined = |f: &mut Self| {
            let held = f.held_in(slot);
            f.holds(held, |member| *member != Type::Undefined)
        };
        Some(match there {
            Some(there) => self.either(there, &Type::I1, is_defined, |f| f.boolean(false)),
            None => is_defined(self),
        })
    }
}
