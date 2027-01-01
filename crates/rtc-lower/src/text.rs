//! The text of a value, as the `ToString` of ECMAScript gives it, and the elements of a list of lists. Both
//! follow the type of the value, so each array type has a function of its own for them, made the first time that
//! something asks for it.

use rtc_analysis::escape::Region;
use rtc_ir::inst::{ConvertOp, IntCond, IntOp, Overflow};
use rtc_ir::{Op, Signature, Type, Value};
use rtc_swc::ast::Expr;
use rtc_swc::common::Span;
use rtc_types::intern::{TypeId, well_known};

use crate::alloc::REGION_HEAP;
use crate::classes::Member;
use crate::context::{FunctionCx, Lower};
use crate::functions::emit;
use crate::integers::is_number;
use crate::primitives::Hint;
use crate::ssa::index;

/// The radix numbers are written in.
const DECIMAL: i64 = 10;
/// The text of any function: the executable has no source text to give (JD-038).
const FUNCTION_TEXT: &str = "function () { [native code] }";
/// The methods that give the text of an object.
pub(crate) const TEXT: &str = "toString";
pub(crate) const LOCAL_TEXT: &str = "toLocaleString";
const TO_STRING_TAG: &str = "[Symbol.toStringTag]";
/// The name every shape of a tuple starts with.
pub(crate) const TUPLE: &str = "@tuple.";

/// Whether a value of type `ty` is an object or a function.
pub(crate) fn is_no_primitive(ty: &Type) -> bool {
    ty.is_object() || matches!(ty, Type::Closure(_))
}

impl FunctionCx<'_, '_> {
    /// The text of `expr`, the argument of the call of `textOf` at `span`.
    pub fn text_of_expr(&mut self, expr: &Expr, span: Span) -> Lower<Value> {
        let types = self.cx.given(span);
        let value = self.expr(expr)?;
        let region = self.string_region(span)?;
        self.text_of(value, &types, region, span)
    }

    /// The text of `value`, of one of the types `types` when it is an object. A string made for it goes in `region`.
    pub fn text_of(&mut self, value: Value, types: &[TypeId], region: i64, span: Span) -> Lower<Value> {
        self.text_by(value, (types, Hint::Text), region, span)
    }

    /// The same for a use that asks an object for the primitive of `hint`.
    pub fn text_by(&mut self, value: Value, (types, hint): (&[TypeId], Hint), region: i64, span: Span) -> Lower<Value> {
        if let Some(held) = self.cx.held(&self.ty(value)) {
            let inner = self.load_field(value, 0, held);
            return self.text_by(inner, (types, hint), region, span);
        }
        match self.ty(value) {
            Type::Str => Ok(value),
            Type::F32 => {
                let number = self.as_float(value);
                self.text_of(number, types, region, span)
            }
            Type::F64 => {
                let (radix, region) = (self.int(Type::I32, DECIMAL), self.int(Type::I8, region));
                Ok(self.call_runtime("rt_number_to_string", vec![value, radix, region]))
            }
            ty if is_number(&ty) => Ok(self.text_of_native(value, region)),
            Type::I1 => {
                let (join, out) = self.join(Type::Str);
                let (yes, no) = (self.body.block(), self.body.block());
                self.body.branch(value, yes, no);
                for (block, text) in [(yes, "true"), (no, "false")] {
                    self.body.go_to(block);
                    let text = self.string(text);
                    self.body.jump_with(join, text);
                }
                self.body.go_to(join);
                Ok(out)
            }
            Type::BigInt => {
                let args = vec![value, self.int(Type::I32, DECIMAL), self.int(Type::I8, region)];
                Ok(self.call_runtime("rt_bigint_to_string", args))
            }
            Type::Symbol => Ok(self.never_converted(false, Type::Str)),
            Type::Null => Ok(self.string("null")),
            Type::Undefined => Ok(self.string("undefined")),
            Type::Union(_) => {
                let each = |f: &mut Self, inner, _: &Type| f.text_by(inner, (types, hint), region, span).map(Some);
                self.per_member(value, &Type::Str, each)
            }
            Type::Array(element) => self.text_of_array(value, &element, (types, region), span),
            Type::Closure(_) => Ok(self.string(FUNCTION_TEXT)),
            Type::Struct(shape) if self.is_tuple(shape) => self.text_of_tuple(value, shape, (types, region), span),
            Type::Struct(_) | Type::Ptr => {
                self.with_primitive(value, (types, hint), (&Type::Str, span), &|f, value| {
                    f.text_of(value, &[], region, span)
                })
            }
            ty => self.fail(span, format!("the text of a value of type {ty}")),
        }
    }

    /// The text of `list`, an array of `unknown`.
    pub fn text_of_list(&mut self, list: Value, region: i64, span: Span) -> Lower<Value> {
        let Type::Array(element) = self.ty(list) else { return self.fail(span, "a list that is not an array") };
        self.text_of_elements(list, &element, (&[well_known::UNKNOWN], region), span)
    }

    pub fn is_tuple(&self, shape: u32) -> bool {
        self.cx.out.shapes[shape as usize].name.starts_with(TUPLE)
    }

    /// The text of an element of a list: `""` for `null` and `undefined`.
    fn text_of_element(&mut self, value: Value, types: &[TypeId], region: i64, span: Span) -> Lower<Value> {
        match self.ty(value) {
            Type::Null | Type::Undefined => Ok(self.string("")),
            Type::Union(_) => self
                .per_member(value, &Type::Str, |f, inner, _| f.text_of_element(inner, types, region, span).map(Some)),
            _ => self.text_of(value, types, region, span),
        }
    }

    fn joined(&mut self, parts: Value, region: i64) -> Value {
        self.joined_with(",", parts, region)
    }

    /// The texts one after another, in a string of `region`.
    pub fn joined_texts(&mut self, texts: Vec<Value>, region: i64) -> Value {
        let size = self.int(Type::I64, i64::from(index(texts.len())));
        let parts = self.new_array(&Type::Str, size, Region::Both);
        for text in texts {
            self.push(parts, text);
        }
        self.joined_with("", parts, region)
    }

    fn joined_with(&mut self, separator: &str, parts: Value, region: i64) -> Value {
        let (separator, region) = (self.string(separator), self.int(Type::I8, region));
        let parts = self.body.emit(Op::Convert { op: ConvertOp::Cast, ty: Type::Ptr, arg: parts }, Type::Ptr);
        self.call_runtime("rt_string_join", vec![parts, separator, region])
    }

    fn text_of_array(
        &mut self,
        array: Value,
        element: &Type,
        (types, region): (&[TypeId], i64),
        span: Span,
    ) -> Lower<Value> {
        let types = self.cx.element_types(types, 0);
        self.text_of_elements(array, element, (&types, region), span)
    }

    /// The same for an array whose elements are of one of the types `types` when they are objects.
    fn text_of_elements(
        &mut self,
        array: Value,
        element: &Type,
        (types, region): (&[TypeId], i64),
        span: Span,
    ) -> Lower<Value> {
        let mut name = vec![format!("{}#@text.{region}.{}", self.cx.out.name, self.cx.identity(element))];
        let native = types.iter().any(|ty| !self.cx.natives_in(*ty).is_empty());
        if name[0].contains("ptr") || native {
            // The objects of two interfaces have one type here, and so do the integers with a sign and without.
            name.extend(types.iter().map(|ty| self.cx.short_name(*ty)));
        }
        let name = name.join(".");
        if self.cx.made.insert(name.clone()) {
            let signature = Signature::new(vec![self.ty(array)], Type::Str);
            emit(self.cx, name.clone(), span, &signature, None, |f, params| {
                let length = f.length(params[0]);
                let parts = f.new_array(&Type::Str, length, Region::Both);
                f.each_index(params[0], 0, |f, at, _, _| {
                    let value = f.element(params[0], at, element);
                    let text = f.text_of_element(value, types, region, span)?;
                    f.push(parts, text);
                    Ok(())
                })?;
                let text = f.joined(parts, region);
                f.body.end(Op::Return(Some(text)));
                Ok(())
            })?;
        }
        Ok(self.call_op(Op::Call { function: name, args: vec![array] }, Type::Str))
    }

    fn text_of_tuple(
        &mut self,
        tuple: Value,
        shape: u32,
        (types, region): (&[TypeId], i64),
        span: Span,
    ) -> Lower<Value> {
        let fields: Vec<Type> = self.cx.out.shapes[shape as usize].fields.iter().map(|f| f.ty.clone()).collect();
        let size = self.int(Type::I64, i64::from(index(fields.len())));
        let parts = self.new_array(&Type::Str, size, Region::Both);
        for (position, ty) in fields.into_iter().enumerate() {
            let value = self.load_field(tuple, index(position), ty);
            let types = self.cx.element_types(types, position);
            let text = self.text_of_element(value, &types, region, span)?;
            self.push(parts, text);
        }
        Ok(self.joined(parts, region))
    }

    /// The text of the object that the first of `args` gives, for the locales and the options of the others: what its
    /// `toLocaleString` gives, or its text when it has none.
    pub fn local_text(&mut self, args: &[&Expr], span: Span) -> Lower<Value> {
        let types = self.cx.given(span);
        let values = args.iter().map(|arg| self.expr(arg)).collect::<Lower<Vec<Value>>>()?;
        let [value, rest @ ..] = &values[..] else { return self.fail(span, "a text of no value") };
        let value = self.unheld(*value, span)?;
        let each = |f: &mut Self, inner: Value| {
            let ty = f.ty(inner);
            let is_object = matches!(ty, Type::Ptr) || matches!(ty, Type::Struct(shape) if !f.is_tuple(shape));
            let of_object = |f: &mut Self| f.text_by_method(inner, (&types, LOCAL_TEXT), rest, span);
            if is_object && f.may_be_list(inner, &types) {
                let of_list = |f: &mut Self, list| f.text_of_list(list, REGION_HEAP, span);
                return f.as_list_or(inner, (&Type::Str, span), of_list, of_object);
            }
            if is_object {
                return of_object(f);
            }
            f.text_of(inner, &types, REGION_HEAP, span)
        };
        if matches!(self.ty(value), Type::Union(_)) {
            return self.per_member(value, &Type::Str, |f, inner, _| each(f, inner).map(Some));
        }
        each(self, value)
    }

    /// The text of an object: what its `toString` gives, and `"[object Object]"` for one without it, with its
    /// `[Symbol.toStringTag]` in the place of `Object`.
    pub fn text_of_object(&mut self, object: Value, types: &[TypeId], span: Span) -> Lower<Value> {
        self.text_by_method(object, (types, TEXT), &[], span)
    }

    /// The text that the method `name` of `object`, called with `values`, gives. Without that method it is the text of
    /// the object, and without `toString` its tag.
    pub fn text_by_method(
        &mut self,
        object: Value,
        (types, name): (&[TypeId], &str),
        values: &[Value],
        span: Span,
    ) -> Lower<Value> {
        let member = Member::method(name);
        let holders = self.holders(object, types, member);
        let without = |f: &mut Self| {
            if name == TEXT {
                f.tagged_text(object, types, span, &|f| Ok(f.string("[object Object]")))
            } else {
                f.text_of_object(object, types, span)
            }
        };
        self.by_class(
            object,
            &holders,
            (&Type::Str, span),
            |f, key| {
                let text = f.returned(object, (key, member), values, span)?;
                f.text_returned(text, (object, types, name), span)
            },
            |f| {
                let params = values.iter().map(|value| f.ty(*value)).collect();
                let closure = Type::closure(params, Type::Str);
                let declared = f.property_type(types, name, span)?;
                if let Some(property) = declared.clone().filter(|_| !f.may_inherit(object, types, name)) {
                    let held = f.read_field(object, types, name, (&property, span))?;
                    return f.text_by_function((held, object), (types, name), (&closure, values), span);
                }
                // The object may have one that its type does not tell, or none where its type tells one.
                f.with_field(object, (types, name, span), &Type::Str, |f, held| {
                    let plain = Type::closure(Vec::new(), Type::Str);
                    let is_told = |ty: &Type| declared.as_ref().is_some_and(|told| f.cx.fits(ty, told));
                    let is_one = |ty: &Type| f.cx.fits(ty, &closure) || f.cx.fits(ty, &plain) || is_told(ty);
                    let Some(held) = held.filter(|held| is_one(&f.ty(*held))) else {
                        return without(f).map(Some);
                    };
                    f.text_by_function((held, object), (types, name), (&closure, values), span).map(Some)
                })
            },
        )
    }

    /// The text that `held`, the method of an object that holds it, gives when it is called with `values`; `closure` is the
    /// type of one that gives a string.
    fn text_by_function(
        &mut self,
        (held, object): (Value, Value),
        (types, name): (&[TypeId], &str),
        (closure, values): (&Type, &[Value]),
        span: Span,
    ) -> Lower<Value> {
        let gives_other = |ty: &Type| matches!(ty, Type::Closure(signature) if signature.ret != Type::Str);
        let own = Some(self.ty(held)).filter(|ty| gives_other(ty) && (name == TEXT || self.gives_primitive(ty)));
        let Some(Type::Closure(own)) = own else {
            let closure = self.convert(held, closure, span)?;
            return Ok(self.call_op(Op::CallIndirect { closure, args: values.to_vec() }, Type::Str));
        };
        let mut args = Vec::new();
        for (position, ty) in own.params.iter().enumerate() {
            let value = values.get(position).copied().unwrap_or_else(|| self.undefined());
            args.push(self.convert(value, ty, span)?);
        }
        let value = self.call_op(Op::CallIndirect { closure: held, args }, own.ret);
        self.text_returned(value, (object, types, name), span)
    }

    /// Whether what a function of type `ty` returns is never an object.
    fn gives_primitive(&self, ty: &Type) -> bool {
        matches!(ty, Type::Closure(signature) if !self.cx.members(&signature.ret).iter().any(is_no_primitive))
    }

    /// The text of `value`, which the method `name` of `object` returned: `"undefined"` when it returned nothing. Where a
    /// `toString` returned an object, it is the text of what `valueOf` gives.
    fn text_returned(
        &mut self,
        value: Value,
        (object, types, name): (Value, &[TypeId], &str),
        span: Span,
    ) -> Lower<Value> {
        let ty = self.ty(value);
        if !self.cx.members(&ty).iter().any(is_no_primitive) {
            return self.text_of(value, &[], REGION_HEAP, span);
        }
        if name != TEXT {
            return self.convert(value, &Type::Str, span);
        }
        self.text_or_value(value, (object, types), span)
    }

    /// `[object Tag]`, with what the `[Symbol.toStringTag]` of `object` gives when it is a string, or `untagged`.
    pub fn tagged_text(
        &mut self,
        object: Value,
        types: &[TypeId],
        span: Span,
        untagged: &dyn Fn(&mut Self) -> Lower<Value>,
    ) -> Lower<Value> {
        let member = Member::getter(TO_STRING_TAG);
        let holders = self.holders(object, types, member);
        let of_getter = |f: &mut Self, key| {
            let tag = f.invoke(object, (key, member), &[], (&Type::Str, span))?;
            Ok(f.text_with_tag(tag))
        };
        self.by_class(object, &holders, (&Type::Str, span), of_getter, |f| {
            f.with_field(object, (types, TO_STRING_TAG, span), &Type::Str, |f, held| {
                let tag = held.filter(|held| f.ty(*held) == Type::Str);
                Ok(Some(match tag {
                    Some(tag) => f.text_with_tag(tag),
                    None => untagged(f)?,
                }))
            })
        })
    }

    fn text_with_tag(&mut self, tag: Value) -> Value {
        let (open, close) = (self.string("[object "), self.string("]"));
        let opened = self.join_text(open, tag, REGION_HEAP);
        self.join_text(opened, close, REGION_HEAP)
    }

    /// Appends `value` to `target`, or, when it is a list and `depth` is above 0, each of its elements in the same way
    /// with one less. The types leave out what cannot happen: a list that is no element of `target` was gone into.
    pub fn flat_into(&mut self, target: Value, value: Value, depth: Value, span: Span) -> Lower<()> {
        let (to, from) = (self.ty(target), self.ty(value));
        let name = format!("{}#@flat.{}.{}", self.cx.out.name, self.cx.identity(&from), self.cx.identity(&to));
        if self.cx.made.insert(name.clone()) {
            let signature = Signature::new(vec![to, from.clone(), Type::I64], Type::Void);
            emit(self.cx, name.clone(), span, &signature, None, |f, params| {
                let [target, value, depth] = params else { return Ok(()) };
                if matches!(from, Type::Union(_)) {
                    f.per_member(*value, &Type::Undefined, |f, inner, _| {
                        f.flat_member(*target, inner, *depth, span)?;
                        Ok(Some(f.undefined()))
                    })?;
                } else {
                    f.flat_member(*target, *value, *depth, span)?;
                }
                f.body.end(Op::Return(None));
                Ok(())
            })?;
        }
        self.body.effect(Op::Call { function: name, args: vec![target, value, depth] });
        Ok(())
    }

    fn flat_member(&mut self, target: Value, value: Value, depth: Value, span: Span) -> Lower<()> {
        let tuple = match self.ty(value) {
            Type::Array(_) | Type::Ptr => None,
            Type::Struct(shape) if self.is_tuple(shape) => Some(shape),
            _ => return self.push_fitting(target, value, span),
        };
        let (inside, whole, next) = (self.body.block(), self.body.block(), self.body.block());
        let zero = self.int(Type::I64, 0);
        let deeper = self.compare(IntCond::Sgt, depth, zero);
        self.body.branch(deeper, inside, whole);
        self.body.go_to(inside);
        let list = if self.ty(value) == Type::Ptr {
            // An `unknown` or an interface may be a list.
            let (is_list, known) = (self.is_list_object(value), self.body.block());
            self.body.branch(is_list, known, whole);
            self.body.go_to(known);
            self.unknown_list(value)
        } else {
            value
        };
        let one = self.int(Type::I64, 1);
        let less = Op::Int { op: IntOp::Sub, overflow: Overflow::Wrapping, unsigned: false, args: [depth, one] };
        let less = self.body.emit(less, Type::I64);
        if let Some(shape) = tuple {
            let fields: Vec<Type> = self.cx.out.shapes[shape as usize].fields.iter().map(|f| f.ty.clone()).collect();
            for (position, ty) in fields.into_iter().enumerate() {
                let field = self.load_field(value, index(position), ty);
                self.flat_into(target, field, less, span)?;
            }
        } else if let Type::Array(element) = self.ty(list) {
            self.each_index(list, 0, |f, at, _, _| {
                let item = f.element(list, at, &element);
                f.flat_into(target, item, less, span)
            })?;
        }
        self.body.jump(next);
        self.body.go_to(whole);
        self.push_fitting(target, value, span)?;
        self.body.jump(next);
        self.body.go_to(next);
        Ok(())
    }

    /// Appends `value`, which cannot come here when it is no element of `target`.
    pub fn push_fitting(&mut self, target: Value, value: Value, span: Span) -> Lower<()> {
        let Type::Array(element) = self.ty(target) else { return self.fail(span, "a list that is not an array") };
        let ty = self.ty(value);
        let is_list = |ty: &Type| matches!(ty, Type::Array(_));
        // An empty list of no type is one of any type, which this cannot tell from one that is gone into.
        let members = self.cx.members(&element);
        if ty == Type::array(Type::Undefined) && !members.contains(&ty) && members.iter().any(is_list) {
            return self.fail(span, "an empty list without a type among lists");
        }
        if !self.cx.members(&ty).iter().any(|member| self.cx.fits(member, &element)) {
            self.unforeseen_value(&Type::Undefined);
            return Ok(());
        }
        let value = self.convert(value, &element, span)?;
        self.push(target, value);
        Ok(())
    }
}

/// Whether the text of a value of this type runs no code of the program.
pub fn is_plain(ty: &Type) -> bool {
    is_number(ty) || matches!(ty, Type::Str | Type::I1 | Type::BigInt | Type::Null | Type::Undefined)
}
