//! The instructions on numbers, strings and constants (`contracts/lowering.md`).

use rtc_codegen_common::constants::constant_symbol;
use rtc_codegen_common::data::{self, BigIntImage};
use rtc_codegen_common::layout::{PROMISE_REASON, PROMISE_STATE, PROMISE_VALUE};
use rtc_codegen_common::objects::{NULL, UNDEFINED};
use rtc_codegen_common::runtime::Runtime;
use rtc_cranelift::ir::condcodes::{FloatCC, IntCC};
use rtc_cranelift::ir::immediates::{Ieee32, Ieee64};
use rtc_cranelift::ir::{self, InstBuilder, MemFlagsData, types};
use rtc_ir::inst::{BinaryOp, ConvertOp, FloatCond, IntCond, IntOp, Overflow, UnaryOp};
use rtc_ir::{Op, Type, Value};

use crate::func::{Codegen, FunctionCx, Parts, WORD_PART};
use crate::object::clif;
use crate::unions::null_when;

/// An integer operation: what it does, whether it throws when the result does not fit, and whether it is unsigned.
#[derive(Clone, Copy)]
struct Arithmetic {
    op: IntOp,
    checked: bool,
    unsigned: bool,
}

impl FunctionCx<'_, '_> {
    /// What the promise `arg` has: its state, its value, of type `ty`, or its error.
    fn of_promise(&mut self, op: UnaryOp, arg: Value, ty: &Type) -> Parts {
        let promise = self.one(arg);
        match op {
            UnaryOp::PromiseState => {
                let state = PROMISE_STATE.cast_signed();
                vec![self.b.ins().load(types::I32, MemFlagsData::trusted(), promise, state)]
            }
            UnaryOp::PromiseReason => vec![self.load(WORD_PART, promise, PROMISE_REASON)],
            _ => {
                let layout = self.layout(ty);
                self.load_value(&layout, promise, PROMISE_VALUE)
            }
        }
    }

    /// The value of an instruction that does not end its block; `ty` is its type.
    pub fn op(&mut self, op: &Op, ty: &Type) -> Codegen<Parts> {
        let value = match op {
            Op::Iconst { value, .. } => {
                let ty = self.scalar(ty);
                self.int(ty, *value)
            }
            Op::Fconst { ty: Type::F32, bits } => {
                self.b.ins().f32const(Ieee32::with_bits(u32::try_from(bits & u64::from(u32::MAX)).unwrap_or_default()))
            }
            Op::Fconst { bits, .. } => self.b.ins().f64const(Ieee64::with_bits(*bits)),
            Op::Strconst(text) => {
                let image = data::string(text).map_err(|message| self.error(message))?;
                self.constant(image)?
            }
            Op::Bigconst(digits) => match data::bigint(digits).map_err(|message| self.error(message))? {
                BigIntImage::Inline(word) => self.int(types::I64, word.cast_signed()),
                BigIntImage::Limbs(image) => self.constant(image)?,
            },
            Op::Bytesconst(bytes) => self.constant(data::bytes(bytes))?,
            Op::LoadConstant(id) => {
                let object = self.cx.import(&constant_symbol(&self.cx.ir.name, *id))?;
                self.address(object)
            }
            Op::Null => self.int(types::I64, NULL),
            Op::Undefined => self.int(types::I64, UNDEFINED),
            Op::Int { op, overflow, unsigned, args } => {
                let checked = matches!(overflow, Overflow::Checked);
                self.arithmetic(Arithmetic { op: *op, checked, unsigned: *unsigned }, *args)?
            }
            Op::IntOrNull { op, unsigned, args, .. } => return Ok(self.int_or_null(*op, *unsigned, *args)),
            Op::Binary { op, args } => self.binary(*op, *args)?,
            Op::Unary { op: UnaryOp::UnionTag, arg } => self.union_tag(*arg)?,
            Op::Unary { op: op @ (UnaryOp::PromiseState | UnaryOp::PromiseReason | UnaryOp::PromiseValue), arg } => {
                return Ok(self.of_promise(*op, *arg, ty));
            }
            Op::Unary { op, arg } => self.unary(*op, *arg)?,
            Op::Convert { op, ty, arg } => return self.convert(*op, ty, *arg),
            Op::Icmp { cond, args } => {
                let [a, b] = args.map(|arg| self.one(arg));
                let held = if *cond == IntCond::Eq { self.optional_test(a, b) } else { None };
                held.unwrap_or_else(|| self.b.ins().icmp(int_condition(*cond), a, b))
            }
            Op::Fcmp { cond, args } => {
                let (a, b) = (self.one(args[0]), self.one(args[1]));
                self.b.ins().fcmp(float_condition(*cond), a, b)
            }
            Op::Breakpoint => return self.breakpoint(),
            // The collector runs only inside calls and scans the frames, so a safepoint needs no code.
            Op::Safepoint => return Ok(Vec::new()),
            op => return self.memory(op, ty),
        };
        Ok(vec![value])
    }

    /// An operation as a `T | null`, which is null when its result does not fit.
    fn int_or_null(&mut self, op: IntOp, unsigned: bool, args: [Value; 2]) -> Parts {
        let (value, overflow) = self.overflowing(Arithmetic { op, checked: true, unsigned }, args);
        null_when(overflow, value)
    }

    /// Stops at the line of the statement, and only when a debugger traces the process: the trap ends any other.
    fn breakpoint(&mut self) -> Codegen<Parts> {
        if self.has_breakpoints() {
            let attached = self.runtime_value(Runtime::DebuggerAttached, &[])?;
            self.when(attached, |f| {
                f.b.ins().debugtrap();
                Ok(())
            })?;
        }
        Ok(Vec::new())
    }

    /// `arg` as a `ty`. A closure is two words, its code and its environment: as an integer or a pointer it is one.
    fn cast(&self, ty: &Type, arg: Value) -> Parts {
        let parts = self.parts(arg);
        match (ty, parts.as_slice()) {
            (Type::I64, [code, _]) => vec![*code],
            (Type::Ptr, [_, environment]) => vec![*environment],
            _ => parts,
        }
    }

    /// The Cranelift type of a type with one scalar.
    pub fn scalar(&self, ty: &Type) -> ir::Type {
        self.layout(ty).parts.first().map_or(types::I64, |part| clif(part.scalar))
    }

    fn constant(&mut self, image: Vec<u8>) -> Codegen<ir::Value> {
        let id = self.cx.constant(image)?;
        Ok(self.address(id))
    }

    pub fn type_of(&self, value: ir::Value) -> ir::Type {
        self.b.func.dfg.value_type(value)
    }

    /// `value` as an integer of type `ty`, which is not narrower.
    fn widen(&mut self, value: ir::Value, ty: ir::Type, unsigned: bool) -> ir::Value {
        match (self.type_of(value) == ty, unsigned) {
            (true, _) => value,
            (false, true) => self.b.ins().uextend(ty, value),
            (false, false) => self.b.ins().sextend(ty, value),
        }
    }

    fn arithmetic(&mut self, op: Arithmetic, args: [Value; 2]) -> Codegen<ir::Value> {
        let [a, b] = args.map(|arg| self.one(arg));
        if matches!(op.op, IntOp::Div | IntOp::Rem) {
            let zero = self.b.ins().icmp_imm_u(IntCC::Equal, b, 0);
            self.when(zero, |f| f.fail(Runtime::DivZeroFail))?;
            if self.type_of(a).bits() >= 32 {
                return self.divide(op, a, b);
            }
        }
        if !op.checked {
            return Ok(self.wrapping(op, a, b));
        }
        let (value, overflow) = self.overflowing(op, args);
        self.when(overflow, |f| f.fail(Runtime::OverflowFail))?;
        Ok(value)
    }

    /// The low bits of an operation that is no division of 32 or 64 bits.
    fn wrapping(&mut self, op: Arithmetic, a: ir::Value, b: ir::Value) -> ir::Value {
        let ty = self.type_of(a);
        if ty.bits() < 32 {
            let exact = self.exact(op, a, b);
            return self.b.ins().ireduce(ty, exact);
        }
        match op.op {
            IntOp::Add => self.b.ins().iadd(a, b),
            IntOp::Sub => self.b.ins().isub(a, b),
            _ => self.b.ins().imul(a, b),
        }
    }

    /// The low bits of such an operation, and whether its result does not fit.
    fn overflowing(&mut self, op: Arithmetic, args: [Value; 2]) -> (ir::Value, ir::Value) {
        let [a, b] = args.map(|arg| self.one(arg));
        let ty = self.type_of(a);
        if ty.bits() < 32 {
            let exact = self.exact(op, a, b);
            let value = self.b.ins().ireduce(ty, exact);
            let kept = self.widen(value, types::I32, op.unsigned);
            return (value, self.b.ins().icmp(IntCC::NotEqual, kept, exact));
        }
        match (op.op, op.unsigned) {
            (IntOp::Add, false) => self.b.ins().sadd_overflow(a, b),
            (IntOp::Add, true) => self.b.ins().uadd_overflow(a, b),
            (IntOp::Sub, false) => self.b.ins().ssub_overflow(a, b),
            (IntOp::Sub, true) => self.b.ins().usub_overflow(a, b),
            (_, false) => self.b.ins().smul_overflow(a, b),
            (_, true) => self.b.ins().umul_overflow(a, b),
        }
    }

    /// The result in 32 bits of an operation on integers of 8 or 16, which always fits.
    fn exact(&mut self, op: Arithmetic, a: ir::Value, b: ir::Value) -> ir::Value {
        let (a, b) = (self.widen(a, types::I32, op.unsigned), self.widen(b, types::I32, op.unsigned));
        match (op.op, op.unsigned) {
            (IntOp::Add, _) => self.b.ins().iadd(a, b),
            (IntOp::Sub, _) => self.b.ins().isub(a, b),
            (IntOp::Mul, _) => self.b.ins().imul(a, b),
            (IntOp::Div, false) => self.b.ins().sdiv(a, b),
            (IntOp::Div, true) => self.b.ins().udiv(a, b),
            (IntOp::Rem, false) => self.b.ins().srem(a, b),
            (IntOp::Rem, true) => self.b.ins().urem(a, b),
        }
    }

    /// A division of 32 or 64 bits by a divisor that is not zero. The machine traps, or gives another result, when the
    /// least integer is divided by −1, so that divisor never reaches it.
    fn divide(&mut self, op: Arithmetic, a: ir::Value, b: ir::Value) -> Codegen<ir::Value> {
        if op.unsigned {
            return Ok(if op.op == IntOp::Div { self.b.ins().udiv(a, b) } else { self.b.ins().urem(a, b) });
        }
        let ty = self.type_of(a);
        let minus_one = self.b.ins().icmp_imm_s(IntCC::Equal, b, -1);
        let one = self.int(ty, 1);
        let divisor = self.b.ins().select(minus_one, one, b);
        if op.op == IntOp::Rem {
            // The remainder by 1 is the one by −1: zero.
            return Ok(self.b.ins().srem(a, divisor));
        }
        if op.checked {
            let least = self.int(ty, i64::MIN >> (64 - ty.bits()));
            let is_least = self.b.ins().icmp(IntCC::Equal, a, least);
            let overflow = self.b.ins().band(minus_one, is_least);
            self.when(overflow, |f| f.fail(Runtime::OverflowFail))?;
        }
        let quotient = self.b.ins().sdiv(a, divisor);
        let negated = self.b.ins().ineg(a);
        Ok(self.b.ins().select(minus_one, negated, quotient))
    }

    fn binary(&mut self, op: BinaryOp, args: [Value; 2]) -> Codegen<ir::Value> {
        let [a, b] = args.map(|arg| self.one(arg));
        Ok(match op {
            BinaryOp::Fadd => self.b.ins().fadd(a, b),
            BinaryOp::Fsub => self.b.ins().fsub(a, b),
            BinaryOp::Fmul => self.b.ins().fmul(a, b),
            BinaryOp::Fdiv => self.b.ins().fdiv(a, b),
            BinaryOp::Frem => self.by_runtime(Runtime::NumberRemainder, a, b)?,
            BinaryOp::Fpow => self.by_runtime(Runtime::NumberPower, a, b)?,
            BinaryOp::Fmin => self.b.ins().fmin(a, b),
            BinaryOp::Fmax => self.b.ins().fmax(a, b),
            BinaryOp::Band => self.b.ins().band(a, b),
            BinaryOp::Bor => self.b.ins().bor(a, b),
            BinaryOp::Bxor => self.b.ins().bxor(a, b),
            // Cranelift takes the count modulo the width, as the IR does.
            BinaryOp::Ishl => self.b.ins().ishl(a, b),
            BinaryOp::Sshr => self.b.ins().sshr(a, b),
            BinaryOp::Ushr => self.b.ins().ushr(a, b),
            BinaryOp::Rotl => self.b.ins().rotl(a, b),
            BinaryOp::Strcmp => self.runtime_value(Runtime::StringCompare, &[a, b])?,
            BinaryOp::Streq => self.runtime_value(Runtime::StringEquals, &[a, b])?,
        })
    }

    /// An operation of the runtime on two `f64`.
    fn by_runtime(&mut self, function: Runtime, a: ir::Value, b: ir::Value) -> Codegen<ir::Value> {
        if self.type_of(a) == types::F64 {
            return self.runtime_value(function, &[a, b]);
        }
        let args = [a, b].map(|value| self.b.ins().fpromote(types::F64, value));
        let value = self.runtime_value(function, &args)?;
        Ok(self.b.ins().fdemote(types::F32, value))
    }

    fn unary(&mut self, op: UnaryOp, arg: Value) -> Codegen<ir::Value> {
        let value = self.one(arg);
        Ok(match op {
            UnaryOp::Fneg => self.b.ins().fneg(value),
            UnaryOp::Fabs => self.b.ins().fabs(value),
            UnaryOp::Fsqrt => self.b.ins().sqrt(value),
            UnaryOp::Ffloor => self.b.ins().floor(value),
            UnaryOp::Fceil => self.b.ins().ceil(value),
            UnaryOp::Fwhole => self.b.ins().trunc(value),
            UnaryOp::Bnot if self.ty(arg)? == Type::I1 => self.b.ins().bxor_imm_u(value, 1),
            UnaryOp::Bnot => self.b.ins().bnot(value),
            UnaryOp::Popcnt | UnaryOp::Clz | UnaryOp::Ctz | UnaryOp::Bswap => self.bits_of(op, value),
            _ => self.array_length(value),
        })
    }

    /// The bits of an integer counted, or its bytes in the opposite order.
    fn bits_of(&mut self, op: UnaryOp, value: ir::Value) -> ir::Value {
        let ty = self.type_of(value);
        if op == UnaryOp::Bswap {
            return if ty.bits() == 8 { value } else { self.b.ins().bswap(value) };
        }
        if ty.bits() >= 32 {
            return match op {
                UnaryOp::Popcnt => self.b.ins().popcnt(value),
                UnaryOp::Clz => self.b.ins().clz(value),
                _ => self.b.ins().ctz(value),
            };
        }
        let wide = self.b.ins().uextend(types::I32, value);
        let count = match op {
            UnaryOp::Popcnt => self.b.ins().popcnt(wide),
            UnaryOp::Clz => {
                let zeros = self.b.ins().clz(wide);
                self.b.ins().iadd_imm_s(zeros, i64::from(ty.bits()) - 32)
            }
            _ => {
                // The bit above the last one stops the count of a 0.
                let stopped = self.b.ins().bor_imm_u(wide, 1 << ty.bits());
                self.b.ins().ctz(stopped)
            }
        };
        self.b.ins().ireduce(ty, count)
    }

    fn convert(&mut self, op: ConvertOp, ty: &Type, arg: Value) -> Codegen<Parts> {
        let value = self.parts(arg)[0];
        let (from, to) = (self.type_of(value), self.scalar(ty));
        Ok(vec![match op {
            ConvertOp::Cast => return Ok(self.cast(ty, arg)),
            ConvertOp::ToInt => self.int32_of(value)?,
            ConvertOp::Sext => self.widen(value, to, false),
            ConvertOp::Uext => self.widen(value, to, true),
            ConvertOp::Trunc => self.b.ins().ireduce(to, value),
            ConvertOp::Sitof | ConvertOp::Uitof => {
                let unsigned = op == ConvertOp::Uitof;
                let wide = if from.bits() < 32 { self.widen(value, types::I32, unsigned) } else { value };
                if unsigned { self.b.ins().fcvt_from_uint(to, wide) } else { self.b.ins().fcvt_from_sint(to, wide) }
            }
            ConvertOp::Ftosi | ConvertOp::Ftoui => self.integer_of(value, to, op == ConvertOp::Ftoui),
            ConvertOp::Fext => self.b.ins().fpromote(to, value),
            ConvertOp::Ftrunc => self.b.ins().fdemote(to, value),
        }])
    }

    /// The integer nearest to a float in the range of `ty`, 0 for a NaN.
    fn integer_of(&mut self, value: ir::Value, ty: ir::Type, unsigned: bool) -> ir::Value {
        let wide = if ty.bits() < 32 { types::I32 } else { ty };
        let integer = if unsigned {
            self.b.ins().fcvt_to_uint_sat(wide, value)
        } else {
            self.b.ins().fcvt_to_sint_sat(wide, value)
        };
        if wide == ty {
            return integer;
        }
        let bits = if unsigned { ty.bits() } else { ty.bits() - 1 };
        let (least, greatest) = (if unsigned { 0 } else { -1 << bits }, (1 << bits) - 1);
        let (less, greater) = if unsigned {
            (IntCC::UnsignedLessThan, IntCC::UnsignedGreaterThan)
        } else {
            (IntCC::SignedLessThan, IntCC::SignedGreaterThan)
        };
        let mut clamped = integer;
        for (outside, limit) in [(less, least), (greater, greatest)] {
            let limit = self.int(wide, limit);
            let is_outside = self.b.ins().icmp(outside, clamped, limit);
            clamped = self.b.ins().select(is_outside, limit, clamped);
        }
        self.b.ins().ireduce(ty, clamped)
    }

    /// The `ToInt32` of ECMAScript: the low bits of the integer when an `i64` holds it, and else a call.
    fn int32_of(&mut self, value: ir::Value) -> Codegen<ir::Value> {
        let integer = self.b.ins().fcvt_to_sint_sat(types::I64, value);
        let low = self.b.ins().ireduce(types::I32, integer);
        let (slow, done) = (self.b.create_block(), self.b.create_block());
        self.b.set_cold_block(slow);
        let result = self.b.append_block_param(done, types::I32);
        // The conversion gives the greatest or the least integer for what is outside: 0 and 1 once the greatest is taken
        // away.
        let from_greatest = self.b.ins().iadd_imm_s(integer, i64::MIN + 1);
        let outside = self.b.ins().icmp_imm_u(IntCC::UnsignedLessThan, from_greatest, 2);
        self.b.ins().brif(outside, slow, &[], done, &[low.into()]);
        self.b.switch_to_block(slow);
        let exact = self.runtime_value(Runtime::NumberToInt32, &[value])?;
        self.b.ins().jump(done, &[exact.into()]);
        self.b.switch_to_block(done);
        Ok(result)
    }
}

fn int_condition(cond: IntCond) -> IntCC {
    match cond {
        IntCond::Eq => IntCC::Equal,
        IntCond::Ne => IntCC::NotEqual,
        IntCond::Slt => IntCC::SignedLessThan,
        IntCond::Sle => IntCC::SignedLessThanOrEqual,
        IntCond::Sgt => IntCC::SignedGreaterThan,
        IntCond::Sge => IntCC::SignedGreaterThanOrEqual,
        IntCond::Ult => IntCC::UnsignedLessThan,
        IntCond::Ule => IntCC::UnsignedLessThanOrEqual,
        IntCond::Ugt => IntCC::UnsignedGreaterThan,
        IntCond::Uge => IntCC::UnsignedGreaterThanOrEqual,
    }
}

fn float_condition(cond: FloatCond) -> FloatCC {
    match cond {
        FloatCond::Eq => FloatCC::Equal,
        FloatCond::Ne => FloatCC::NotEqual,
        FloatCond::Lt => FloatCC::LessThan,
        FloatCond::Le => FloatCC::LessThanOrEqual,
        FloatCond::Gt => FloatCC::GreaterThan,
        FloatCond::Ge => FloatCC::GreaterThanOrEqual,
    }
}
