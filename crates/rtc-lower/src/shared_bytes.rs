//! The operations of `std/bytes/native.ts` over an array of `u8`: the numbers that start at any byte, read
//! and written without a call, and the array that a typed array or a list has. None of the places is checked.

use rtc_ir::inst::ConvertOp;
use rtc_ir::{Op, Type, Value};
use rtc_swc::ast::{Expr, Lit};
use rtc_swc::common::Span;

use crate::classes::Member;
use crate::context::{FunctionCx, Lower};
use crate::dispatch::Holders;
use crate::views::Element;

/// The names of the functions.
pub(crate) const OPERATIONS: [&str; 6] =
    ["bytesOf", "bytesOfList", "bytesProtect", "bytesRead", "bytesShare", "bytesWrite"];

/// A method that only `ArrayBuffer` has.
const ONLY_IN_BUFFERS: &str = "transferToFixedLength";

/// The functions of the runtime that `std/lang/` writes in the bytes of a buffer with, their first argument.
pub(crate) const WRITERS: [&str; 7] = [
    "rt_bytes_copy",
    "rt_bytes_from_base64",
    "rt_bytes_from_hex",
    "rt_bytes_set_bigint",
    "rt_bytes_set_number",
    "rt_bytes_sort",
    "rt_encoding_put",
];

/// Whether `expr` is the literal `true`.
fn is_true(expr: &Expr) -> bool {
    matches!(expr, Expr::Lit(Lit::Bool(literal)) if literal.value)
}

impl FunctionCx<'_, '_> {
    /// The call at `span` of `name`, one of [`OPERATIONS`].
    pub fn shared_bytes_operation(&mut self, name: &str, args: &[&Expr], span: Span) -> Lower<Value> {
        match (name, args) {
            ("bytesOf", [array]) => self.bytes_of_view(array, span),
            ("bytesOfList", [list]) => {
                let list = self.expr(list)?;
                Ok(self.cast(list, &Type::Ptr))
            }
            ("bytesProtect", [bytes]) => {
                let bytes = self.expr(bytes)?;
                self.call_runtime("rt_object_freeze", vec![bytes]);
                Ok(self.undefined())
            }
            ("bytesShare", [buffer, bytes]) => self.share_bytes(buffer, bytes, span),
            ("bytesRead", [bytes, at, big]) => {
                let element = self.cx.elements_given(span)?;
                let (array, at) = self.byte_place(bytes, at, span)?;
                let Some(target) = self.cx.given(span).get(1).copied() else {
                    return self.fail(span, "a number of no type");
                };
                let ty = self.cx.value_type(target, span)?;
                Ok(self.read_bytes((array, at), element, &ty, is_true(big)))
            }
            ("bytesWrite", [bytes, at, value, big]) => {
                let element = self.cx.elements_given(span)?;
                let (array, at) = self.byte_place(bytes, at, span)?;
                let value = self.expr(value)?;
                let value = if self.ty(value).int_bits() > element.ty().int_bits() {
                    let op = Op::Convert { op: ConvertOp::Trunc, ty: element.ty().clone(), arg: value };
                    self.body.emit(op, element.ty().clone())
                } else {
                    value
                };
                self.body.effect(Op::StoreBytes { big: is_true(big), array, at, value });
                Ok(self.undefined())
            }
            _ => self.fail(span, format!("`{name}` with these arguments")),
        }
    }

    /// Makes `bytes` those of `buffer`, an `ArrayBuffer` without any.
    fn share_bytes(&mut self, buffer: &Expr, bytes: &Expr, span: Span) -> Lower<Value> {
        let receivers = self.checked(buffer)?;
        let receivers = self.cx.type_members(receivers);
        let object = self.expr(buffer)?;
        let bytes = self.expr(bytes)?;
        let array = self.cast(bytes, &Type::array(Type::I8));
        let length = self.length(array);
        let room = self.as_number(length);
        let classes = self.holders(object, &receivers, Member::method(ONLY_IN_BUFFERS)).classes;
        self.by_class(
            object,
            &Holders { classes, others: self.cx.may_lack(&receivers, "#bytes") },
            (&Type::Undefined, span),
            |f, key| {
                let ty = f.cx.class_type(key, span)?;
                let buffer = f.cast(object, &ty);
                f.put_field(buffer, "#bytes", bytes, span)?;
                f.put_field(buffer, "#room", room, span)?;
                Ok(f.undefined())
            },
            |f| Ok(f.fail_cast(receivers[0], &Type::Undefined)),
        )
    }

    /// In a development build, throws when a `Bytes` shares the array `bytes`, which the program is about to write.
    pub fn check_writable(&mut self, bytes: Value) {
        if !self.cx.shared.options.release {
            let bytes = self.cast(bytes, &Type::Ptr);
            self.call_runtime("rt_bytes_check", vec![bytes]);
        }
    }

    /// The array of bytes `bytes` and the place `at` in it.
    fn byte_place(&mut self, bytes: &Expr, at: &Expr, span: Span) -> Lower<(Value, Value)> {
        let array = self.bytes(bytes)?;
        let at = self.expr(at)?;
        Ok((array, self.list_place(at, span)?))
    }

    /// The `element` at a byte of an array, as a `ty`: an integer of 8 or 16 bits comes in one of 32.
    fn read_bytes(&mut self, (array, at): (Value, Value), element: &Element, ty: &Type, big: bool) -> Value {
        let is_same = element.ty().int_bits() == ty.int_bits();
        let read = if is_same { ty } else { element.ty() };
        let value = self.body.emit(Op::LoadBytes { ty: read.clone(), big, array, at }, read.clone());
        if is_same {
            return value;
        }
        let op = if element.has_sign() { ConvertOp::Sext } else { ConvertOp::Uext };
        self.body.emit(Op::Convert { op, ty: ty.clone(), arg: value }, ty.clone())
    }

    /// Stores `value` in the field `name` of `object`, an object of a class of `std/lang`.
    fn put_field(&mut self, object: Value, name: &str, value: Value, span: Span) -> Lower<()> {
        let Type::Struct(shape) = self.ty(object) else {
            return self.fail(span, format!("the field `{name}` of a {}", self.ty(object)));
        };
        let fields = &self.cx.out.shapes[shape as usize].fields;
        let Some(position) = fields.iter().position(|field| field.name == name) else {
            return self.fail(span, format!("the field `{name}`"));
        };
        self.store_field(object, crate::ssa::index(position), value);
        Ok(())
    }
}
