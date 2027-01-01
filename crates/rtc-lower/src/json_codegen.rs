//! `JSON.stringify`: the compiler makes a function for each type of value, which writes its text in an
//! append buffer. An object of a type that says nothing of it, an `unknown`, is written as its shape says.
//!
//! What a value gives after its `toJSON` is asked before its key is written, since `undefined` and a function leave the
//! key out.

use rtc_analysis::compat::may_be_library;
use rtc_analysis::escape::Region;
use rtc_analysis::layout::Absence;
use rtc_analysis::shapes::{SETTER, ShapeId};
use rtc_ir::inst::{FloatCond, IntCond};
use rtc_ir::{Op, Signature, Type, Value};
use rtc_swc::ast::Expr;
use rtc_swc::common::Span;
use rtc_types::intern::{TypeId, well_known};

use crate::alloc::REGION_HEAP;
use crate::classes::Member;
use crate::context::{FunctionCx, Lower, ModuleCx};
use crate::functions::emit;
use crate::instances::ClassKey;
use crate::integers::is_number;
use crate::objects::Slot;
use crate::ssa::index;

/// The method that gives what is written in place of an object.
const TO_JSON: &str = "toJSON";
/// The class whose invalid objects are written `null` without a call of their `toJSON`, which throws (JD-041), with the
/// field that is a NaN then.
const DATE: (&str, &str, &str) = ("rt:lang/date.ts", "Date", "#time");

/// Where the text goes.
struct Out {
    /// The append buffer.
    buffer: Value,
    /// The objects whose text has not ended.
    open: Value,
    /// Text that the program knows and that no instruction has added yet.
    pending: String,
}

impl Out {
    /// The same for the code of a branch, which adds its own text.
    fn branch(&self) -> Self {
        Self { pending: String::new(), ..*self }
    }
}

/// What goes before a key.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Before {
    /// Nothing: it is the first one.
    Nothing,
    Comma,
    /// A comma when another key was written.
    Unknown,
}

/// Where a value is written.
#[derive(Clone, Copy)]
enum Place<'n> {
    /// It is the whole text.
    Alone,
    /// An element of an array.
    Element(Value),
    /// An element of a tuple.
    Position(usize),
    /// A property.
    Property(&'n str, Before),
    /// A property whose name only the running program knows.
    Named(Value),
}

/// What to do with a value after its `toJSON`, which has one of these types.
type Each<'e, 'm, 'a> = &'e mut dyn FnMut(&mut FunctionCx<'m, 'a>, Value, &[TypeId]) -> Lower<Value>;

impl ModuleCx<'_> {
    /// Whether the objects of each shape of the program have a `toJSON`.
    fn shapes_with_converter(&self) -> Vec<bool> {
        let shapes = self.shapes().shapes.iter().enumerate();
        let has = shapes.map(|(id, shape)| {
            let key = self.shared.instances.of_shape(id);
            key.is_some_and(|key| self.owner(key, Member::method(TO_JSON)).is_some())
                || shape.layout.field(TO_JSON).is_some()
        });
        has.collect()
    }
}

impl<'m, 'a> FunctionCx<'m, 'a> {
    /// The call at `span` of `name`, a function of `std/lang/native.ts` for `JSON.stringify`.
    pub fn about_json(&mut self, name: &str, args: &[&Expr], span: Span) -> Lower<Value> {
        let types = self.cx.given(span);
        let values = args.iter().map(|arg| self.expr(arg)).collect::<Lower<Vec<Value>>>()?;
        match (name, values.as_slice()) {
            ("toJsonText", [value]) => self.json_text(*value, &types, span),
            ("toJsonValue", [value, key]) => self.json_prepared(*value, &types, *key, span),
            ("propertyOf", [object, key]) => {
                let object = self.convert(*object, &Type::Ptr, span)?;
                self.property_of(object, *key, span)
            }
            _ => self.fail(span, "the JSON of no value"),
        }
    }

    /// The JSON of `value`, of one of the types `types`, or `undefined` when it has none.
    fn json_text(&mut self, value: Value, types: &[TypeId], span: Span) -> Lower<Value> {
        let (ty, ret) = (self.ty(value), self.cx.union(&[Type::Str, Type::Undefined]));
        let name = self.json_name("text", &ty, types);
        if self.cx.made.insert(name.clone()) {
            let signature = Signature::new(vec![ty], ret.clone());
            emit(self.cx, name.clone(), span, &signature, None, |f, params| {
                let (region, none) = (f.int(Type::I8, REGION_HEAP), f.int(Type::I64, 0));
                let buffer = f.call_runtime("rt_string_buffer_new", vec![region]);
                let open = f.new_array(&Type::Ptr, none, Region::Both);
                let mut out = Out { buffer, open, pending: String::new() };
                f.json_value(params[0], types, Place::Alone, &mut out, span)?;
                f.flush(&mut out);
                let bytes = f.cast(buffer, &Type::array(Type::Str));
                let length = f.length(bytes);
                let is_empty = f.compare(IntCond::Eq, length, none);
                let (without, with) = (f.body.block(), f.body.block());
                f.body.branch(is_empty, without, with);
                f.body.go_to(without);
                let undefined = f.undefined();
                let undefined = f.convert(undefined, &ret, span)?;
                f.body.end(Op::Return(Some(undefined)));
                f.body.go_to(with);
                let text = f.call_runtime("rt_string_buffer_finish", vec![buffer, region]);
                let text = f.convert(text, &ret, span)?;
                f.body.end(Op::Return(Some(text)));
                Ok(())
            })?;
        }
        Ok(self.call_op(Op::Call { function: name, args: vec![value] }, ret))
    }

    /// The name of the function that does `what` with a value of type `ty`.
    fn json_name(&mut self, what: &str, ty: &Type, types: &[TypeId]) -> String {
        let mut name = vec![format!("{}#@json.{what}.{}", self.cx.out.name, self.cx.identity(ty))];
        if name[0].contains("ptr") {
            // The objects of two interfaces have one type here.
            name.extend(self.cx.names_of(ty, types));
        }
        name.join(".")
    }

    /// Adds the text that waits.
    fn flush(&mut self, out: &mut Out) {
        if !out.pending.is_empty() {
            let text = self.string(&std::mem::take(&mut out.pending));
            self.call_runtime("rt_string_buffer_append", vec![out.buffer, text]);
        }
    }

    /// Writes `value`, after its `toJSON`, in `place`.
    fn json_value(&mut self, value: Value, types: &[TypeId], place: Place<'_>, out: &mut Out, span: Span) -> Lower<()> {
        let ty = self.ty(value);
        if !matches!(ty, Type::Union(_)) && self.json_converters(&ty, types).is_empty() {
            return self.json_plain(value, types, place, out, span);
        }
        self.flush(out);
        self.after_to_json(value, types, (place, &Type::Undefined, span), &mut |f, value, types| {
            let mut own = out.branch();
            f.json_plain(value, types, place, &mut own, span)?;
            f.flush(&mut own);
            Ok(f.undefined())
        })?;
        Ok(())
    }

    /// The shapes of an object of type `ty`, one of `types`, that have a `toJSON`.
    fn json_converters(&self, ty: &Type, types: &[TypeId]) -> Vec<ShapeId> {
        if !matches!(ty, Type::Struct(_) | Type::Ptr) || self.cx.held(ty).is_some() {
            return Vec::new();
        }
        let converters = self.cx.converters.get_or_init(|| self.cx.shapes_with_converter());
        self.cx.admitted(types).iter().copied().filter(|id| converters[*id]).collect()
    }

    /// Gives to `each` what `value` is after its `toJSON`, and joins the results, of type `result`.
    fn after_to_json(
        &mut self,
        value: Value,
        types: &[TypeId],
        (place, result, span): (Place<'_>, &Type, Span),
        each: Each<'_, 'm, 'a>,
    ) -> Lower<Value> {
        let ty = self.ty(value);
        if let Type::Union(_) = ty {
            return self.per_member(value, result, |f, inner, _| {
                f.after_to_json(inner, types, (place, result, span), each).map(Some)
            });
        }
        let converters = self.json_converters(&ty, types);
        if converters.is_empty() {
            return each(self, value, types);
        }
        let (join, out) = self.join(result.clone());
        self.per_shape_of(value, &converters, span, |f, ty, id| {
            let key = f.cx.shared.instances.of_shape(id);
            let given = match key.filter(|key| f.cx.owner(*key, Member::method(TO_JSON)).is_some()) {
                Some(key) => f.by_method(value, (ty, id, key), (place, result, span), each)?,
                None => f.by_field(value, (ty, id), (types, place, result, span), each)?,
            };
            f.body.jump_with(join, given);
            Ok(())
        })?;
        let given = each(self, value, types)?;
        self.body.jump_with(join, given);
        self.body.go_to(join);
        Ok(out)
    }

    /// The same for an object of the class `key`, which has a method `toJSON`.
    fn by_method(
        &mut self,
        value: Value,
        (ty, id, key): (&Type, ShapeId, ClassKey),
        (place, result, span): (Place<'_>, &Type, Span),
        each: Each<'_, 'm, 'a>,
    ) -> Lower<Value> {
        let member = Member::method(TO_JSON);
        let owner = self.cx.owner(key, member).unwrap_or(key);
        let ret = self.cx.member(owner, member, span)?.signature.ret;
        let ret = if ret == Type::Void { Type::Undefined } else { ret };
        let property = self.cx.properties(&[self.cx.instance_type(owner)], TO_JSON).into_iter().next();
        let given = property.and_then(|property| self.cx.result_of(self.cx.callable(property.ty)?));
        let given: Vec<TypeId> = given.into_iter().collect();
        let call = |f: &mut Self, each: Each<'_, 'm, 'a>| {
            let name = f.name_of(place, span)?;
            let made = f.invoke(value, (key, member), &[name], (&ret, span))?;
            f.each_member(made, &given, (result, span), each)
        };
        if !self.is_date(owner) {
            return call(self, each);
        }
        let Some(time) = self.slot_named(value, ty, id, DATE.2) else { return call(self, each) };
        let time = self.present_in(&time, span)?;
        let is_valid = self.float(FloatCond::Eq, time, time);
        let (join, out) = self.join(result.clone());
        let (valid, invalid) = (self.body.block(), self.body.block());
        self.body.branch(is_valid, valid, invalid);
        self.body.go_to(valid);
        let made = call(self, each)?;
        self.body.jump_with(join, made);
        self.body.go_to(invalid);
        let null = self.body.emit(Op::Null, Type::Null);
        let made = each(self, null, &[well_known::NULL])?;
        self.body.jump_with(join, made);
        self.body.go_to(join);
        Ok(out)
    }

    pub fn is_date(&self, key: ClassKey) -> bool {
        let class = &self.cx.program().classes[self.cx.instance(key).class];
        let module = self.cx.program().modules.iter().find(|module| module.file == class.file);
        class.name == DATE.1 && module.is_some_and(|module| module.name == DATE.0)
    }

    /// The same for an object that holds a property `toJSON`, which may be no function.
    fn by_field(
        &mut self,
        value: Value,
        (ty, id): (&Type, ShapeId),
        (types, place, result, span): (&[TypeId], Place<'_>, &Type, Span),
        each: Each<'_, 'm, 'a>,
    ) -> Lower<Value> {
        let Some(slot) = self.slot_named(value, ty, id, TO_JSON) else { return each(self, value, types) };
        let (join, out) = self.join(result.clone());
        if let Some(has) = self.is_there(&slot) {
            let (there, missing) = (self.body.block(), self.body.block());
            self.body.branch(has, there, missing);
            self.body.go_to(missing);
            let given = each(self, value, types)?;
            self.body.jump_with(join, given);
            self.body.go_to(there);
        }
        let property = self.cx.shapes().shapes[id].properties.iter().find(|p| p.name == TO_JSON).map(|p| p.ty);
        let ret = property.and_then(|ty| self.cx.result_of(self.cx.callable(self.cx.concrete(ty))?));
        let ret: Vec<TypeId> = ret.into_iter().collect();
        let held = self.present_in(&slot, span)?;
        let given = self.each_member(held, &[], (result, span), &mut |f, held, _| {
            let Type::Closure(signature) = f.ty(held) else { return each(f, value, types) };
            let name = f.name_of(place, span)?;
            let args = f.passed(&[name], &signature.params, span)?;
            let made = f.call_op(Op::CallIndirect { closure: held, args }, signature.ret.clone());
            f.each_member(made, &ret, (result, span), each)
        })?;
        self.body.jump_with(join, given);
        self.body.go_to(join);
        Ok(out)
    }

    /// Gives `value` to `each`, or the member it holds when it is a union.
    fn each_member(
        &mut self,
        value: Value,
        types: &[TypeId],
        (result, span): (&Type, Span),
        each: Each<'_, 'm, 'a>,
    ) -> Lower<Value> {
        let ty = self.ty(value);
        if let Some(held) = self.cx.held(&ty) {
            let inner = self.load_field(value, 0, held);
            return self.each_member(inner, types, (result, span), each);
        }
        if matches!(ty, Type::Union(_)) {
            return self
                .per_member(value, result, |f, inner, _| f.each_member(inner, types, (result, span), each).map(Some));
        }
        each(self, value, types)
    }

    /// The name of the property that `place` is, as `toJSON` gets it.
    fn name_of(&mut self, place: Place<'_>, span: Span) -> Lower<Value> {
        Ok(match place {
            Place::Alone => self.string(""),
            Place::Element(at) => {
                let at = self.as_number(at);
                self.text_of(at, &[], REGION_HEAP, span)?
            }
            Place::Position(at) => self.string(&at.to_string()),
            Place::Property(name, _) => self.string(name),
            Place::Named(name) => name,
        })
    }

    /// Writes `value`, which has given its `toJSON` already, in `place`.
    fn json_plain(&mut self, value: Value, types: &[TypeId], place: Place<'_>, out: &mut Out, span: Span) -> Lower<()> {
        let ty = self.ty(value);
        if let Some(held) = self.cx.held(&ty) {
            let inner = self.load_field(value, 0, held);
            return self.json_value(inner, types, place, out, span);
        }
        match ty {
            Type::Undefined | Type::Void | Type::Closure(_) | Type::Symbol => {
                if matches!(place, Place::Element(_) | Place::Position(_)) {
                    self.json_start(place, out);
                    out.pending.push_str("null");
                }
                return Ok(());
            }
            Type::BigInt => {
                self.flush(out);
                self.call_runtime("rt_json_bigint_fail", Vec::new());
                return Ok(());
            }
            _ => self.json_start(place, out),
        }
        match ty {
            Type::Null => out.pending.push_str("null"),
            Type::Promise(_) => out.pending.push_str("{}"),
            Type::I1 => {
                self.flush(out);
                let text = self.either(value, &Type::Str, |f| f.string("true"), |f| f.string("false"));
                self.call_runtime("rt_string_buffer_append", vec![out.buffer, text]);
            }
            Type::Str => {
                self.flush(out);
                self.call_runtime("rt_json_string", vec![out.buffer, value]);
            }
            ty if is_number(&ty) => {
                self.flush(out);
                self.json_number(value, out);
            }
            ty => {
                self.flush(out);
                self.json_container(value, &ty, types, out, span)?;
            }
        }
        Ok(())
    }

    /// Writes a number: every digit of an integer.
    fn json_number(&mut self, value: Value, out: &Out) {
        let ty = self.ty(value);
        if ty.is_float() {
            let number = self.as_float(value);
            self.call_runtime("rt_json_number", vec![out.buffer, number]);
            return;
        }
        let long = self.widened(value, &Type::I64);
        let is_unsigned = self.int(Type::I8, i64::from(ty == Type::U64));
        self.call_runtime("rt_json_integer", vec![out.buffer, long, is_unsigned]);
    }

    /// Writes what goes before a value in `place`.
    fn json_start(&mut self, place: Place<'_>, out: &mut Out) {
        match place {
            Place::Alone | Place::Position(0) => {}
            Place::Position(_) => out.pending.push(','),
            Place::Element(at) => {
                self.flush(out);
                let (comma, next) = (self.body.block(), self.body.block());
                let zero = self.int(Type::I64, 0);
                let is_first = self.compare(IntCond::Eq, at, zero);
                self.body.branch(is_first, next, comma);
                self.body.go_to(comma);
                let text = self.string(",");
                self.call_runtime("rt_string_buffer_append", vec![out.buffer, text]);
                self.body.jump(next);
                self.body.go_to(next);
            }
            Place::Property(name, before) if before != Before::Unknown && is_plain(name) => {
                out.pending.push_str(if before == Before::Comma { ",\"" } else { "\"" });
                out.pending.push_str(name);
                out.pending.push_str("\":");
            }
            Place::Property(..) | Place::Named(_) => {
                self.flush(out);
                let key = match place {
                    Place::Named(key) => key,
                    Place::Property(name, _) => self.string(name),
                    _ => return,
                };
                self.call_runtime("rt_json_key", vec![out.buffer, key]);
            }
        }
    }

    /// Writes an array, a tuple or an object with the function of its type.
    fn json_container(&mut self, value: Value, ty: &Type, types: &[TypeId], out: &Out, span: Span) -> Lower<()> {
        let list = Type::array(Type::Ptr);
        let name = self.json_name("write", ty, types);
        if self.cx.made.insert(name.clone()) {
            let signature = Signature::new(vec![ty.clone(), Type::Ptr, list], Type::Void);
            emit(self.cx, name.clone(), span, &signature, None, |f, params| {
                let mut out = Out { buffer: params[1], open: params[2], pending: String::new() };
                f.json_inside(params[0], ty, types, &mut out, span)?;
                f.flush(&mut out);
                f.body.end(Op::Return(None));
                Ok(())
            })?;
        }
        self.body.effect(Op::Call { function: name, args: vec![value, out.buffer, out.open] });
        Ok(())
    }

    fn json_inside(&mut self, value: Value, ty: &Type, types: &[TypeId], out: &mut Out, span: Span) -> Lower<()> {
        match ty {
            Type::Array(element) => {
                let nests = self.may_nest(element);
                self.json_enter(value, nests, out);
                self.json_elements(value, element, types, out, span)?;
                self.json_leave(nests, out);
                Ok(())
            }
            Type::Struct(shape) if self.is_tuple(*shape) => {
                let fields: Vec<Type> =
                    self.cx.out.shapes[*shape as usize].fields.iter().map(|f| f.ty.clone()).collect();
                let nests = fields.iter().any(|ty| self.may_nest(ty));
                self.json_enter(value, nests, out);
                out.pending.push('[');
                for (position, ty) in fields.into_iter().enumerate() {
                    let field = self.load_field(value, index(position), ty);
                    let types = self.cx.element_types(types, position);
                    self.json_value(field, &types, Place::Position(position), out, span)?;
                }
                out.pending.push(']');
                self.json_leave(nests, out);
                Ok(())
            }
            Type::Struct(_) | Type::Ptr => self.json_object(value, types, out, span),
            ty => self.fail(span, format!("the JSON of a value of type {ty}")),
        }
    }

    /// Whether a value of type `ty` may be an object, which may hold the one it is in.
    fn may_nest(&self, ty: &Type) -> bool {
        let is_object = |ty: &Type| matches!(ty, Type::Array(_) | Type::Struct(_) | Type::Ptr);
        self.cx.members(ty).iter().any(is_object)
    }

    /// Notes that the text of `value` starts, and throws when it is inside itself.
    fn json_enter(&mut self, value: Value, nests: bool, out: &mut Out) {
        if nests {
            self.flush(out);
            let object = self.cast(value, &Type::Ptr);
            let open = self.cast(out.open, &Type::Ptr);
            self.call_runtime("rt_json_enter", vec![open, object]);
        }
    }

    fn json_leave(&mut self, nests: bool, out: &mut Out) {
        if nests {
            let open = self.cast(out.open, &Type::Ptr);
            self.call_runtime("rt_json_leave", vec![open]);
        }
    }

    fn json_elements(&mut self, list: Value, element: &Type, types: &[TypeId], out: &mut Out, span: Span) -> Lower<()> {
        let mut types = self.cx.element_types(types, 0);
        if types.is_empty() {
            types.push(well_known::UNKNOWN);
        }
        out.pending.push('[');
        self.flush(out);
        let length = self.length(list);
        self.each_below(length, |f, at| {
            // A `toJSON` or a getter may have taken elements out.
            let now = f.length(list);
            let is_there = f.compare(IntCond::Slt, at, now);
            let (there, gone, next) = (f.body.block(), f.body.block(), f.body.block());
            f.body.branch(is_there, there, gone);
            f.body.go_to(there);
            let value = f.element(list, at, element);
            f.json_element(value, &types, at, out, span)?;
            f.body.jump(next);
            f.body.go_to(gone);
            let undefined = f.undefined();
            f.json_element(undefined, &[well_known::UNDEFINED], at, out, span)?;
            f.body.jump(next);
            f.body.go_to(next);
            Ok(())
        })?;
        out.pending.push(']');
        Ok(())
    }

    fn json_element(&mut self, value: Value, types: &[TypeId], at: Value, out: &Out, span: Span) -> Lower<()> {
        let mut own = out.branch();
        self.json_value(value, types, Place::Element(at), &mut own, span)?;
        self.flush(&mut own);
        Ok(())
    }

    /// Writes an object, whose shape says what it has.
    fn json_object(&mut self, value: Value, types: &[TypeId], out: &mut Out, span: Span) -> Lower<()> {
        if !self.may_be_dynamic(value, types) {
            return self.json_known(value, types, out, span);
        }
        let own = out.branch();
        self.with_dynamic(
            value,
            |f, keys, values| {
                let mut own = own.branch();
                let unknown = f.cx.unknown();
                f.json_enter(value, true, &mut own);
                own.pending.push('{');
                f.flush(&mut own);
                f.each_index(keys, 0, |f, at, _, _| {
                    let key = f.element(keys, at, &Type::Str);
                    let held = f.element(values, at, &unknown);
                    f.json_value(held, &[well_known::UNKNOWN], Place::Named(key), &mut own, span)
                })?;
                own.pending.push('}');
                f.flush(&mut own);
                f.json_leave(true, &mut own);
                Ok(())
            },
            |f| {
                let mut own = own.branch();
                f.json_known(value, types, &mut own, span)?;
                f.flush(&mut own);
                Ok(())
            },
        )
    }

    /// The same for an object that the program makes.
    fn json_known(&mut self, value: Value, types: &[TypeId], out: &mut Out, span: Span) -> Lower<()> {
        let done = self.body.block();
        let shapes = self.cx.admitted(types);
        self.per_shape_of(value, &shapes, span, |f, ty, id| {
            if shapes.len() == 1 || !f.cx.shape_types.contains_key(&id) {
                let mut own = out.branch();
                f.json_properties(value, (ty, id), &mut own, span)?;
                f.flush(&mut own);
            } else {
                f.json_of_shape(value, (ty, id), out, span)?;
            }
            f.body.jump(done);
            Ok(())
        })?;
        let is_library = |ty: &TypeId| may_be_library(&self.cx.shared.types.borrow(), *ty);
        if self.ty(value) == Type::Ptr && types.iter().any(is_library) {
            let (list, other) = (self.body.block(), self.body.block());
            let is_list = self.is_list_object(value);
            self.body.branch(is_list, list, other);
            self.body.go_to(list);
            let mut own = out.branch();
            self.json_enter(value, true, &mut own);
            let elements = self.unknown_list(value);
            let unknown = self.cx.unknown();
            self.json_elements(elements, &unknown, &[], &mut own, span)?;
            self.flush(&mut own);
            self.json_leave(true, &mut own);
            self.body.jump(done);
            self.body.go_to(other);
        }
        // An object of the runtime has no property of its own to list.
        self.only_of_runtime(value, span)?;
        let empty = self.string("{}");
        self.call_runtime("rt_string_buffer_append", vec![out.buffer, empty]);
        self.body.jump(done);
        self.body.go_to(done);
        Ok(())
    }

    /// Writes an object of the shape `id` with the function of the shape, which every type that admits it calls: a type
    /// whose properties are all optional admits nearly all of them.
    fn json_of_shape(&mut self, value: Value, (ty, id): (&Type, ShapeId), out: &Out, span: Span) -> Lower<()> {
        let list = Type::array(Type::Ptr);
        let name = format!("{}#@json.shape.{}", self.cx.out.name, self.cx.shapes().key(id));
        if self.cx.made.insert(name.clone()) {
            let signature = Signature::new(vec![Type::Ptr, Type::Ptr, list], Type::Void);
            emit(self.cx, name.clone(), span, &signature, None, |f, params| {
                let mut out = Out { buffer: params[1], open: params[2], pending: String::new() };
                f.json_properties(params[0], (ty, id), &mut out, span)?;
                f.flush(&mut out);
                f.body.end(Op::Return(None));
                Ok(())
            })?;
        }
        let object = self.cast(value, &Type::Ptr);
        self.body.effect(Op::Call { function: name, args: vec![object, out.buffer, out.open] });
        Ok(())
    }

    /// Writes the enumerable properties of an object of the shape `id`.
    fn json_properties(&mut self, value: Value, (ty, id): (&Type, ShapeId), out: &mut Out, span: Span) -> Lower<()> {
        let slots = self.enumerable_slots(value, ty, id);
        let nests = slots.iter().any(|(_, slot)| self.may_nest(&slot.ty) || slot.is_accessor);
        self.json_enter(value, nests, out);
        out.pending.push('{');
        let mut before = Before::Nothing;
        for (name, slot) in slots {
            let property = self.cx.shapes().shapes[id].properties.iter().find(|p| p.name == name);
            let types: Vec<TypeId> = property.map(|p| self.cx.concrete(p.ty)).into_iter().collect();
            let place = Place::Property(&name, before);
            if self.is_surely_written(&slot, &types) {
                let held = self.present_in(&slot, span)?;
                self.json_value(held, &types, place, out, span)?;
                before = Before::Comma;
                continue;
            }
            self.flush(out);
            self.when_there(&slot, |f| {
                let mut own = out.branch();
                let held = f.present_in(&slot, span)?;
                f.json_value(held, &types, place, &mut own, span)?;
                f.flush(&mut own);
                Ok(())
            })?;
            if before == Before::Nothing {
                before = Before::Unknown;
            }
        }
        out.pending.push('}');
        if nests {
            self.flush(out);
        }
        self.json_leave(nests, out);
        Ok(())
    }

    /// Whether the property in `slot`, of one of the types `types`, is always written.
    fn is_surely_written(&self, slot: &Slot, types: &[TypeId]) -> bool {
        let is_left_out = |ty: &Type| match ty {
            Type::Undefined | Type::Void | Type::Closure(_) | Type::Symbol => true,
            Type::Struct(_) | Type::Ptr => self.cx.held(ty).is_some() || !self.json_converters(ty, types).is_empty(),
            _ => false,
        };
        slot.absence == Absence::Never && !self.cx.members(&slot.ty).iter().any(is_left_out)
    }

    /// `value` after its `toJSON(name)`, as an `unknown`.
    fn json_prepared(&mut self, value: Value, types: &[TypeId], name: Value, span: Span) -> Lower<Value> {
        let unknown = self.cx.unknown();
        self.after_to_json(value, types, (Place::Named(name), &unknown, span), &mut |f, value, _| {
            f.as_unknown(value, span)
        })
    }

    /// `value` as an `unknown`, out of the object that a type that names itself is held in.
    pub fn as_unknown(&mut self, value: Value, span: Span) -> Lower<Value> {
        let (ty, unknown) = (self.ty(value), self.cx.unknown());
        if let Some(held) = self.cx.held(&ty) {
            let inner = self.load_field(value, 0, held);
            return self.as_unknown(inner, span);
        }
        if matches!(ty, Type::Union(_)) && !self.cx.is_unknown(&ty) {
            return self.per_member(value, &unknown, |f, inner, _| f.as_unknown(inner, span).map(Some));
        }
        self.convert(value, &unknown, span)
    }

    /// The property `name` of `object`, an object of any type that is not a list: `undefined` when it has none.
    pub fn property_of(&mut self, object: Value, name: Value, span: Span) -> Lower<Value> {
        let unknown = self.cx.unknown();
        let function = format!("{}#@property", self.cx.out.name);
        if self.cx.made.insert(function.clone()) {
            let signature = Signature::new(vec![Type::Ptr, Type::Str], unknown.clone());
            emit(self.cx, function.clone(), span, &signature, None, |f, params| {
                let types = [well_known::UNKNOWN];
                let (object, name) = (params[0], params[1]);
                if f.may_be_dynamic(object, &types) {
                    f.return_dynamic(object, name, span)?;
                }
                f.per_shape(object, &types, span, |f, ty, id| f.return_property((object, name), (ty, id), span))?;
                f.return_undefined(span)
            })?;
        }
        Ok(self.call_op(Op::Call { function, args: vec![object, name] }, unknown))
    }

    pub fn return_undefined(&mut self, span: Span) -> Lower<()> {
        let (undefined, unknown) = (self.undefined(), self.cx.unknown());
        let undefined = self.convert(undefined, &unknown, span)?;
        self.body.end(Op::Return(Some(undefined)));
        Ok(())
    }

    /// Returns the property `name` of an object of the shape `id`: one it holds or one that its class has a getter for.
    fn return_property(&mut self, (object, name): (Value, Value), (ty, id): (&Type, ShapeId), span: Span) -> Lower<()> {
        for (written, slot) in self.own_slots(object, ty, id) {
            let next = self.when_named(name, &written);
            self.when_there(&slot, |f| {
                let held = f.present_in(&slot, span)?;
                let held = f.as_unknown(held, span)?;
                f.body.end(Op::Return(Some(held)));
                Ok(())
            })?;
            self.return_undefined(span)?;
            self.body.go_to(next);
        }
        let Some(key) = self.cx.shared.instances.of_shape(id) else { return self.return_undefined(span) };
        let properties = self.cx.shapes().shapes[id].properties.clone();
        for property in properties {
            let member = Member::getter(&property.name);
            if self.cx.owner(key, member).is_none() {
                continue;
            }
            let ty = self.cx.value_type(property.ty, span)?;
            let next = self.when_named(name, &property.name);
            let held = self.invoke(object, (key, member), &[], (&ty, span))?;
            let held = self.as_unknown(held, span)?;
            self.body.end(Op::Return(Some(held)));
            self.body.go_to(next);
        }
        self.return_undefined(span)
    }

    /// Goes on where `name` is `written`, and gives the block for where it is not.
    fn when_named(&mut self, name: Value, written: &str) -> rtc_ir::BlockId {
        let written = self.string(written);
        let is_it = self.binary(rtc_ir::inst::BinaryOp::Streq, name, written, Type::I1);
        let (yes, next) = (self.body.block(), self.body.block());
        self.body.branch(is_it, yes, next);
        self.body.go_to(yes);
        next
    }
}

/// Whether `name` is written in a JSON string as it is.
fn is_plain(name: &str) -> bool {
    !name.contains(|c: char| c < ' ' || c == '"' || c == '\\') && !name.starts_with(SETTER)
}
