//! The keys of `Map` and `Set` (019 FR-005): the hash of a value of any type, and the value a map keeps for it.

use rtc_ir::inst::BinaryOp;
use rtc_ir::{Type, Value};
use rtc_swc::ast::Expr;
use rtc_swc::common::Span;

use crate::context::{FunctionCx, Lower};
use crate::integers::is_number;

/// The hashes of the values that are the only ones of their type, and of the two booleans.
const UNDEFINED: i64 = 1;
const NULL: i64 = 2;
const FALSE: i64 = 4;

impl FunctionCx<'_, '_> {
    /// The call at `span` of `hashOf`.
    pub fn hash_call(&mut self, value: &Expr, secret: Option<&Expr>, span: Span) -> Lower<Value> {
        let value = self.expr(value)?;
        let secret = self.secret(secret)?;
        let hash = self.hash_of(value, secret, span)?;
        Ok(self.as_number(hash))
    }

    /// The secret of the hashes of a call: the number it is given, or that of the process.
    pub fn secret(&mut self, given: Option<&Expr>) -> Lower<Value> {
        let Some(given) = given else { return Ok(self.int(Type::I32, 0)) };
        let given = self.expr(given)?;
        Ok(self.int32_of(given))
    }

    /// A number of 31 bits for `value`, with `secret`: the same for two values that `SameValueZero` takes as one.
    pub fn hash_of(&mut self, value: Value, secret: Value, span: Span) -> Lower<Value> {
        Ok(match self.ty(value) {
            Type::Union(_) => {
                self.per_member(value, &Type::I32, |f, inner, _| f.hash_of(inner, secret, span).map(Some))?
            }
            Type::Undefined => self.int(Type::I32, UNDEFINED),
            Type::Null => self.int(Type::I32, NULL),
            Type::I1 => {
                let bit = self.number_of(value, &[], span)?;
                let bit = self.int32_of(bit);
                let first = self.int(Type::I32, FALSE);
                self.binary(BinaryOp::Bor, first, bit, Type::I32)
            }
            Type::Str => self.call_runtime("rt_string_hash", vec![value, secret]),
            Type::BigInt => self.call_runtime("rt_bigint_hash", vec![value, secret]),
            ty if is_number(&ty) => {
                let number = self.as_float(value);
                self.call_runtime("rt_number_hash", vec![number, secret])
            }
            ty if ty.is_object() || ty == Type::Symbol => {
                let object = self.cast(value, &Type::Ptr);
                self.call_runtime("rt_object_hash", vec![object])
            }
            Type::Closure(_) => self.function_hash(value, span)?,
            ty => return self.fail(span, format!("a value of type {ty} as a key")),
        })
    }

    /// `value`, or 0 when it is −0.
    pub fn map_key(&mut self, value: Value) -> Value {
        match self.ty(value) {
            Type::F64 => {
                let zero = self.number(0.0);
                self.binary(BinaryOp::Fadd, value, zero, Type::F64)
            }
            union @ Type::Union(_) if self.cx.members(&union).contains(&Type::F64) => {
                let is_float = self.holds(value, |member| *member == Type::F64);
                let key = |f: &mut Self| {
                    let (number, zero) = (f.payload(value, &Type::F64), f.number(0.0));
                    let key = f.binary(BinaryOp::Fadd, number, zero, Type::F64);
                    f.as_member(key, &union)
                };
                self.either(is_float, &union, key, |_| value)
            }
            _ => value,
        }
    }
}
