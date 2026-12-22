//! The arithmetic of the native integers (004 FR-006): a result that does not fit throws `ERR_INT_OVERFLOW` in a
//! development build and keeps its low bits in a release build.

use rtc_ir::inst::{IntOp, Overflow};
use rtc_ir::{Op, Value};
use rtc_swc::ast::BinaryOp;
use rtc_swc::common::Span;
use rtc_types::numeric::Native;

use crate::context::{FunctionCx, Lower};
use crate::integers::{ir_type, is_unsigned};

impl FunctionCx<'_, '_> {
    /// `left op right`, both of the type `native`, as one of it.
    pub fn checked_arithmetic(&mut self, op: BinaryOp, native: Native, args: [Value; 2], span: Span) -> Lower<Value> {
        let op = match op {
            BinaryOp::Add => IntOp::Add,
            BinaryOp::Sub => IntOp::Sub,
            BinaryOp::Mul => IntOp::Mul,
            BinaryOp::Mod => IntOp::Rem,
            op => return self.fail(span, format!("`{}` on integers", op.as_str())),
        };
        let release = self.cx.shared.options.release;
        // A remainder always fits, and a divisor that is 0 throws in every build.
        let overflow = if release || op == IntOp::Rem { Overflow::Wrapping } else { Overflow::Checked };
        let ty = ir_type(native);
        Ok(self.body.emit(Op::Int { op, overflow, unsigned: is_unsigned(native), args }, ty))
    }
}
