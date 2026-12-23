//! The functions of `std/lang/native.ts` over numbers that are operations of the IR (019 FR-006).

use rtc_ir::inst::{BinaryOp, ConvertOp, IntOp, Overflow, UnaryOp};
use rtc_ir::{Op, Type, Value};
use rtc_swc::ast::Expr;
use rtc_swc::common::Span;

use crate::context::{FunctionCx, Lower};

/// Their names.
pub(crate) const OPERATIONS: [&str; 9] =
    ["mathAbs", "mathCeil", "mathFloor", "mathFround", "mathImul", "mathMax", "mathMin", "mathSqrt", "mathTrunc"];

/// The functions between a `number` and an integer type, whose value the caller knows to fit.
pub(crate) const CONVERSIONS: [&str; 3] = ["numberOf", "pointOf", "wholeOf"];

impl FunctionCx<'_, '_> {
    /// The call of the function `name` of [`CONVERSIONS`].
    pub fn conversion(&mut self, name: &str, args: &[&Expr], span: Span) -> Lower<Value> {
        let [arg] = args else { return self.fail(span, "a conversion with other arguments") };
        let value = self.expr(arg)?;
        Ok(match name {
            "numberOf" => self.as_number(value),
            "pointOf" => self.int32_of(value),
            _ => self.whole(value),
        })
    }

    /// The call at `span` of `name`, one of [`OPERATIONS`], with `args`.
    pub fn operation(&mut self, name: &str, args: &[&Expr], span: Span) -> Lower<Value> {
        let args = args.iter().map(|arg| self.expr(arg)).collect::<Lower<Vec<Value>>>()?;
        let op = match (name, args.as_slice()) {
            ("mathAbs", [arg]) => Op::Unary { op: UnaryOp::Fabs, arg: *arg },
            ("mathCeil", [arg]) => Op::Unary { op: UnaryOp::Fceil, arg: *arg },
            ("mathFloor", [arg]) => Op::Unary { op: UnaryOp::Ffloor, arg: *arg },
            ("mathSqrt", [arg]) => Op::Unary { op: UnaryOp::Fsqrt, arg: *arg },
            ("mathTrunc", [arg]) => Op::Unary { op: UnaryOp::Fwhole, arg: *arg },
            ("mathFround", [arg]) => {
                let narrow = Op::Convert { op: ConvertOp::Ftrunc, ty: Type::F32, arg: *arg };
                let arg = self.body.emit(narrow, Type::F32);
                Op::Convert { op: ConvertOp::Fext, ty: Type::F64, arg }
            }
            ("mathImul", [left, right]) => {
                let args = [self.int32_of(*left), self.int32_of(*right)];
                let product = Op::Int { op: IntOp::Mul, overflow: Overflow::Wrapping, unsigned: false, args };
                let arg = self.body.emit(product, Type::I32);
                Op::Convert { op: ConvertOp::Sitof, ty: Type::F64, arg }
            }
            ("mathMax", [left, right]) => Op::Binary { op: BinaryOp::Fmax, args: [*left, *right] },
            ("mathMin", [left, right]) => Op::Binary { op: BinaryOp::Fmin, args: [*left, *right] },
            _ => return self.fail(span, "an operation with other arguments"),
        };
        Ok(self.body.emit(op, Type::F64))
    }
}
