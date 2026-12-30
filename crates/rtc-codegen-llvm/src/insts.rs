//! The instructions on numbers, strings and constants (052 FR-002, 012 `contracts/lowering.md`).

use rtc_codegen_common::constants::constant_symbol;
use rtc_codegen_common::data::{self, BigIntImage};
use rtc_codegen_common::layout::{PROMISE_REASON, PROMISE_STATE, PROMISE_VALUE};
use rtc_codegen_common::objects::{NULL, UNDEFINED};
use rtc_codegen_common::runtime::Runtime;
use rtc_ir::inst::{BinaryOp, ConvertOp, FloatCond, IntCond, IntOp, Overflow, UnaryOp};
use rtc_ir::{Op, Type, Value};

use crate::func::{Codegen, FunctionCx, Parts};
use crate::module::Memory;
use crate::text::{Ty, Val};

/// An integer operation: what it does, whether it throws when the result does not fit, and whether it is unsigned.
#[derive(Clone, Copy)]
struct Arithmetic {
    op: IntOp,
    checked: bool,
    unsigned: bool,
}

/// The word with the address of the function or the variable whose name in LLVM is `name`.
pub(crate) fn address_of(name: &str) -> Val {
    Val::new(Ty::I64, format!("ptrtoint (ptr {name} to i64)"))
}

/// A constant of type `ty` with these bits.
fn float(ty: &Type, bits: u64) -> Val {
    if *ty == Type::F32 {
        // LLVM writes an `f32` as the `f64` of the same value.
        let value = f32::from_bits(u32::try_from(bits & u64::from(u32::MAX)).unwrap_or_default());
        return Val::new(Ty::F32, format!("0x{:016X}", f64::from(value).to_bits()));
    }
    Val::new(Ty::F64, format!("0x{bits:016X}"))
}

impl FunctionCx<'_, '_> {
    /// What the promise `arg` has: its state, its value, of type `ty`, or its error.
    fn of_promise(&mut self, op: UnaryOp, arg: Value, ty: &Type) -> Parts {
        let promise = self.one(arg);
        match op {
            UnaryOp::PromiseState => vec![self.load(Ty::I32, (&promise, PROMISE_STATE), Memory::Promise)],
            UnaryOp::PromiseReason => vec![self.load(Ty::I64, (&promise, PROMISE_REASON), Memory::Promise)],
            _ => {
                let layout = self.layout(ty);
                self.load_value(&layout, (&promise, PROMISE_VALUE), Memory::Promise)
            }
        }
    }

    /// The value of an instruction that does not end its block; `ty` is its type.
    pub fn op(&mut self, op: &Op, ty: &Type) -> Codegen<Parts> {
        let value = match op {
            Op::Iconst { value, .. } => Val::int(self.scalar(ty), *value),
            Op::Fconst { ty, bits } => float(ty, *bits),
            Op::Strconst(text) => {
                let image = data::string(text).map_err(|message| self.error(message))?;
                self.constant(&image)
            }
            Op::Bigconst(digits) => match data::bigint(digits).map_err(|message| self.error(message))? {
                BigIntImage::Inline(word) => Val::int(Ty::I64, word.cast_signed()),
                BigIntImage::Limbs(image) => self.constant(&image),
            },
            Op::Bytesconst(bytes) => self.constant(&data::bytes(bytes)),
            Op::LoadConstant(id) => address_of(&self.cx.import(&constant_symbol(&self.cx.ir.name, *id))),
            Op::Null => Val::int(Ty::I64, NULL),
            Op::Undefined => Val::int(Ty::I64, UNDEFINED),
            Op::Int { op, overflow, unsigned, args } => {
                let checked = matches!(overflow, Overflow::Checked);
                self.arithmetic(Arithmetic { op: *op, checked, unsigned: *unsigned }, *args)?
            }
            Op::IntOrNull { op, unsigned, args, .. } => {
                let [a, b] = args.map(|arg| self.one(arg));
                let (value, overflow) = self.overflowing((*op, *unsigned), &a, &b);
                return Ok(vec![self.flag(&overflow), value]);
            }
            Op::Binary { op, args } => self.binary(*op, *args)?,
            Op::Unary { op: UnaryOp::UnionTag, arg } => self.union_tag(*arg)?,
            Op::Unary { op: op @ (UnaryOp::PromiseState | UnaryOp::PromiseReason | UnaryOp::PromiseValue), arg } => {
                return Ok(self.of_promise(*op, *arg, ty));
            }
            Op::Unary { op, arg } => self.unary(*op, *arg)?,
            Op::Convert { op, ty, arg } => return self.convert(*op, ty, *arg),
            Op::Icmp { cond, args } => {
                let [a, b] = args.map(|arg| self.one(arg));
                let test = self.compare(int_condition(*cond), &a, &b);
                self.flag(&test)
            }
            Op::Fcmp { cond, args } => {
                let [a, b] = args.map(|arg| self.one(arg));
                let test = self.give(Ty::I1, format_args!("fcmp {} {a}, {}", float_condition(*cond), b.bare()));
                self.flag(&test)
            }
            // `debugger` stops development builds only. The collector runs only inside calls and scans the frames, so a
            // safepoint needs no code.
            Op::Breakpoint | Op::Safepoint => return Ok(Vec::new()),
            op => return self.memory(op, ty),
        };
        Ok(vec![value])
    }

    /// `arg` as a `ty`. A closure is two words, its code and its environment: as an integer or a pointer it is one.
    fn cast_value(&self, ty: &Type, arg: Value) -> Parts {
        let parts = self.parts(arg);
        match (ty, parts.as_slice()) {
            (Type::I64, [code, _]) => vec![code.clone()],
            (Type::Ptr, [_, environment]) => vec![environment.clone()],
            _ => parts,
        }
    }

    /// The type in LLVM of a type with one scalar.
    pub fn scalar(&self, ty: &Type) -> Ty {
        self.layout(ty).parts.first().map_or(Ty::I64, |part| Ty::of(part.scalar))
    }

    fn constant(&mut self, image: &[u8]) -> Val {
        address_of(&self.cx.constant(image))
    }

    fn arithmetic(&mut self, op: Arithmetic, args: [Value; 2]) -> Codegen<Val> {
        let [a, b] = args.map(|arg| self.one(arg));
        if matches!(op.op, IntOp::Div | IntOp::Rem) {
            let zero = self.compare_with("eq", &b, 0);
            self.when(&zero, |f| f.fail(Runtime::DivZeroFail))?;
            return self.divide(op, &a, &b);
        }
        if op.checked {
            let (value, overflow) = self.overflowing((op.op, op.unsigned), &a, &b);
            self.when(&overflow, |f| f.fail(Runtime::OverflowFail))?;
            return Ok(value);
        }
        let name = match op.op {
            IntOp::Add => "add",
            IntOp::Sub => "sub",
            _ => "mul",
        };
        Ok(self.binary_op(name, &a, &b))
    }

    /// The low bits of a sum, a difference or a product, and whether its result does not fit.
    fn overflowing(&mut self, (op, unsigned): (IntOp, bool), a: &Val, b: &Val) -> (Val, Val) {
        let name = match op {
            IntOp::Add => "add",
            IntOp::Sub => "sub",
            _ => "mul",
        };
        let (ty, sign) = (a.ty, if unsigned { 'u' } else { 's' });
        let full = format!("llvm.{sign}{name}.with.overflow.{ty}");
        let both = format!("{{ {ty}, i1 }}");
        let function = self.cx.intrinsic(&full, || format!("{both} @{full}({ty}, {ty})"));
        let result = self.give_all(format_args!("call {both} {function}({a}, {b})"));
        (self.part_of(ty, (&both, &result), 0), self.part_of(Ty::I1, (&both, &result), 1))
    }

    /// A division by a divisor that is not zero. LLVM gives no result when the least integer is divided by −1, so that
    /// divisor never reaches it.
    fn divide(&mut self, op: Arithmetic, a: &Val, b: &Val) -> Codegen<Val> {
        if op.unsigned {
            return Ok(self.binary_op(if op.op == IntOp::Div { "udiv" } else { "urem" }, a, b));
        }
        let minus_one = self.compare_with("eq", b, -1);
        let divisor = self.select(&minus_one, &Val::int(a.ty, 1), b);
        if op.op == IntOp::Rem {
            // The remainder by 1 is the one by −1: zero.
            return Ok(self.binary_op("srem", a, &divisor));
        }
        if op.checked {
            let is_least = self.compare_with("eq", a, i64::MIN >> (i64::BITS - a.ty.bits()));
            let overflow = self.binary_op("and", &minus_one, &is_least);
            self.when(&overflow, |f| f.fail(Runtime::OverflowFail))?;
        }
        let quotient = self.binary_op("sdiv", a, &divisor);
        let negated = self.binary_op("sub", &Val::int(a.ty, 0), a);
        Ok(self.select(&minus_one, &negated, &quotient))
    }

    fn binary(&mut self, op: BinaryOp, args: [Value; 2]) -> Codegen<Val> {
        let [a, b] = args.map(|arg| self.one(arg));
        let name = match op {
            BinaryOp::Fadd => "fadd",
            BinaryOp::Fsub => "fsub",
            BinaryOp::Fmul => "fmul",
            BinaryOp::Fdiv => "fdiv",
            BinaryOp::Band => "and",
            BinaryOp::Bor => "or",
            BinaryOp::Bxor => "xor",
            BinaryOp::Ishl => return Ok(self.shift("shl", &a, &b)),
            BinaryOp::Sshr => return Ok(self.shift("ashr", &a, &b)),
            BinaryOp::Ushr => return Ok(self.shift("lshr", &a, &b)),
            BinaryOp::Rotl => return Ok(self.intrinsic("llvm.fshl", &[&a, &a, &b])),
            BinaryOp::Fmin => return Ok(self.intrinsic("llvm.minimum", &[&a, &b])),
            BinaryOp::Fmax => return Ok(self.intrinsic("llvm.maximum", &[&a, &b])),
            BinaryOp::Frem => return self.by_runtime(Runtime::NumberRemainder, &a, &b),
            BinaryOp::Fpow => return self.by_runtime(Runtime::NumberPower, &a, &b),
            BinaryOp::Strcmp => return self.runtime_value(Runtime::StringCompare, &[a, b]),
            BinaryOp::Streq => return self.runtime_value(Runtime::StringEquals, &[a, b]),
        };
        Ok(self.binary_op(name, &a, &b))
    }

    /// A shift, whose count is taken modulo the width: LLVM gives no result for a greater one.
    fn shift(&mut self, name: &str, value: &Val, count: &Val) -> Val {
        let most = Val::int(count.ty, i64::from(value.ty.bits()) - 1);
        let count = self.binary_op("and", count, &most);
        self.binary_op(name, value, &count)
    }

    /// An operation of the runtime on two `f64`.
    fn by_runtime(&mut self, function: Runtime, a: &Val, b: &Val) -> Codegen<Val> {
        if a.ty == Ty::F64 {
            return self.runtime_value(function, &[a.clone(), b.clone()]);
        }
        let args = [a, b].map(|value| self.cast("fpext", value, Ty::F64));
        let value = self.runtime_value(function, &args)?;
        Ok(self.cast("fptrunc", &value, Ty::F32))
    }

    fn unary(&mut self, op: UnaryOp, arg: Value) -> Codegen<Val> {
        let value = self.one(arg);
        let all = |ty| Val::int(ty, -1);
        Ok(match op {
            UnaryOp::Fneg => self.give(value.ty, format_args!("fneg {value}")),
            UnaryOp::Fabs => self.intrinsic("llvm.fabs", &[&value]),
            UnaryOp::Fsqrt => self.intrinsic("llvm.sqrt", &[&value]),
            UnaryOp::Ffloor => self.intrinsic("llvm.floor", &[&value]),
            UnaryOp::Fceil => self.intrinsic("llvm.ceil", &[&value]),
            UnaryOp::Fwhole => self.intrinsic("llvm.trunc", &[&value]),
            UnaryOp::Bnot if self.ty(arg)? == Type::I1 => self.binary_op("xor", &value, &Val::int(value.ty, 1)),
            UnaryOp::Bnot => self.binary_op("xor", &value, &all(value.ty)),
            UnaryOp::Popcnt => self.intrinsic("llvm.ctpop", &[&value]),
            // A zero has as many as its width.
            UnaryOp::Clz => self.intrinsic("llvm.ctlz", &[&value, &Val::new(Ty::I1, "false")]),
            UnaryOp::Ctz => self.intrinsic("llvm.cttz", &[&value, &Val::new(Ty::I1, "false")]),
            UnaryOp::Bswap => self.swap(&value),
            _ => self.array_length(&value),
        })
    }

    /// The bytes of an integer in the opposite order.
    pub fn swap(&mut self, value: &Val) -> Val {
        if value.ty.bits() == 8 { value.clone() } else { self.intrinsic("llvm.bswap", &[value]) }
    }

    fn convert(&mut self, op: ConvertOp, ty: &Type, arg: Value) -> Codegen<Parts> {
        let to = self.scalar(ty);
        let value = match op {
            ConvertOp::Cast => return Ok(self.cast_value(ty, arg)),
            _ => self.parts(arg)[0].clone(),
        };
        let name = match op {
            ConvertOp::ToInt => return Ok(vec![self.int32_of(&value)?]),
            ConvertOp::Ftosi => return Ok(vec![self.intrinsic_to("llvm.fptosi.sat", to, &[&value])]),
            ConvertOp::Ftoui => return Ok(vec![self.intrinsic_to("llvm.fptoui.sat", to, &[&value])]),
            _ if value.ty == to => return Ok(vec![value]),
            ConvertOp::Sext => "sext",
            ConvertOp::Uext => "zext",
            ConvertOp::Trunc => "trunc",
            ConvertOp::Sitof => "sitofp",
            ConvertOp::Uitof => "uitofp",
            ConvertOp::Fext => "fpext",
            ConvertOp::Cast | ConvertOp::Ftrunc => "fptrunc",
        };
        Ok(vec![self.cast(name, &value, to)])
    }

    /// The `ToInt32` of ECMAScript: the low bits of the integer when an `i64` holds it, and else a call.
    fn int32_of(&mut self, value: &Val) -> Codegen<Val> {
        let integer = self.intrinsic_to("llvm.fptosi.sat", Ty::I64, &[value]);
        let low = self.cast("trunc", &integer, Ty::I32);
        // The conversion gives the greatest or the least integer for what is outside: 0 and 1 once the greatest is taken
        // away.
        let from_greatest = self.binary_op("add", &integer, &Val::int(Ty::I64, i64::MIN + 1));
        let outside = self.compare_with("ult", &from_greatest, 2);
        let (slow, fast, done) = (self.block(), self.block(), self.block());
        let result = self.param(done, Ty::I32);
        self.branch(&outside, slow, fast, true);
        self.go_on_in(slow);
        let exact = self.runtime_value(Runtime::NumberToInt32, std::slice::from_ref(value))?;
        self.go(done, vec![exact]);
        self.go_on_in(fast);
        self.go(done, vec![low]);
        self.go_on_in(done);
        Ok(result)
    }
}

fn int_condition(cond: IntCond) -> &'static str {
    match cond {
        IntCond::Eq => "eq",
        IntCond::Ne => "ne",
        IntCond::Slt => "slt",
        IntCond::Sle => "sle",
        IntCond::Sgt => "sgt",
        IntCond::Sge => "sge",
        IntCond::Ult => "ult",
        IntCond::Ule => "ule",
        IntCond::Ugt => "ugt",
        IntCond::Uge => "uge",
    }
}

/// Only `!=` holds when one of the two is a NaN.
fn float_condition(cond: FloatCond) -> &'static str {
    match cond {
        FloatCond::Eq => "oeq",
        FloatCond::Ne => "une",
        FloatCond::Lt => "olt",
        FloatCond::Le => "ole",
        FloatCond::Gt => "ogt",
        FloatCond::Ge => "oge",
    }
}
