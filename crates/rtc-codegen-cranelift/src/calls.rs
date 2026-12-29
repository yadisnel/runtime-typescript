//! Calls (012 FR-002): of functions, closures, methods and the runtime, with the C calling convention of each target.

use rtc_codegen_common::layout::{Scalar, ValueLayout};
use rtc_cranelift::ir::condcodes::IntCC;
use rtc_cranelift::ir::{self, FuncRef, InstBuilder, MemFlagsData, SigRef, types};
use rtc_cranelift::isa::CallConv;
use rtc_cranelift::module::Linkage;
use rtc_ir::{Op, Signature, Type, Value};

use crate::func::{Codegen, FunctionCx, Parts, WORD_PART};
use crate::object::{clif, param};

/// The offset of the vtable pointer in an object, and those of its slots.
const VTABLE: i32 = 8;
const FIRST_SLOT: u32 = 16;
const SLOT_SIZE: u32 = 8;

/// What a call goes to.
#[derive(Clone, Copy)]
pub(crate) enum Callee {
    /// A function.
    Direct(FuncRef),
    /// The code at an address, with its signature.
    Indirect(SigRef, ir::Value),
}

/// Declares the runtime functions (010) the back end calls by itself.
macro_rules! runtime {
    ($($variant:ident = $name:literal($($param:ident),*) $(-> $ret:ident)?,)*) => {
        /// A runtime function.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum Runtime { $($variant,)* }

        impl Runtime {
            #[cfg(test)]
            const ALL: &'static [Self] = &[$(Self::$variant,)*];

            const fn name(self) -> &'static str {
                match self { $(Self::$variant => $name,)* }
            }

            const fn params(self) -> &'static [Scalar] {
                match self { $(Self::$variant => &[$(Scalar::$param,)*],)* }
            }

            const fn result(self) -> &'static [Scalar] {
                match self { $(Self::$variant => &[$(Scalar::$ret)?],)* }
            }
        }
    };
}

runtime! {
    AllocHeap = "rt_alloc_heap"(I32, I32) -> I64,
    AllocArena = "rt_alloc_arena"(I32, I32) -> I64,
    AllocBeside = "rt_alloc_beside"(I32, I32, I64) -> I64,
    AllocArray = "rt_alloc_array"(I32, I32, I32, I64, I8) -> I64,
    ArrayGrow = "rt_array_grow"(I64, I32, I32, I64),
    WriteBarrier = "rt_write_barrier"(I64, I64, I64),
    StringCompare = "rt_string_compare"(I64, I64) -> I32,
    StringEquals = "rt_string_equals"(I64, I64) -> I8,
    NumberRemainder = "rt_number_remainder"(F64, F64) -> F64,
    NumberPower = "rt_number_power"(F64, F64) -> F64,
    NumberToInt32 = "rt_number_to_int32"(F64) -> I32,
    Throw = "rt_throw"(I64),
    CheckedCastFail = "rt_checked_cast_fail"(I32, I32),
    Catch = "rt_catch"(I64) -> I64,
    OverflowFail = "rt_overflow_fail"(),
    DivZeroFail = "rt_div_zero_fail"(),
    NeedPreempt = "rt_need_preempt"() -> I8,
    PreemptYield = "rt_preempt_yield"(),
    PromiseNew = "rt_promise_new"(I32, I8) -> I64,
    PromiseResolve = "rt_promise_resolve"(I64, I64),
    PromiseReject = "rt_promise_reject"(I64, I64),
    Await = "rt_await"(I64, I64, I64),
}

impl FunctionCx<'_, '_> {
    /// Calls a runtime function, whose errors go to the unwind edge of the instruction.
    pub fn runtime(&mut self, function: Runtime, args: &[ir::Value]) -> Codegen<Parts> {
        let mut signature = ir::Signature::new(CallConv::SystemV);
        signature.params.extend(function.params().iter().map(|scalar| param(clif(*scalar))));
        signature.returns.extend(function.result().iter().map(|scalar| ir::AbiParam::new(clif(*scalar))));
        let id = self.cx.declare(function.name(), Linkage::Import, &signature)?;
        let callee = self.callee(id);
        self.invoke(Callee::Direct(callee), args)
    }

    /// The result of a runtime function that has one.
    pub fn runtime_value(&mut self, function: Runtime, args: &[ir::Value]) -> Codegen<ir::Value> {
        Ok(self.runtime(function, args)?[0])
    }

    /// Calls a runtime function that throws.
    pub fn fail(&mut self, function: Runtime) -> Codegen<()> {
        self.runtime(function, &[])?;
        self.never();
        Ok(())
    }

    /// Throws `error` to the caller.
    pub fn throw(&mut self, error: ir::Value) -> Codegen<()> {
        self.runtime(Runtime::Throw, &[error])?;
        self.b.ins().trap(crate::func::unreachable());
        Ok(())
    }

    /// Calls `callee` and gives its result, from the registers or from the buffer.
    fn call(&mut self, callee: Callee, ret: &Type, args: &[ir::Value]) -> Codegen<Parts> {
        if !self.cx.returns_in_memory(ret) {
            return self.invoke(callee, args);
        }
        let layout = self.layout(ret);
        let buffer = self.buffer(layout.size);
        let args: Vec<ir::Value> = [buffer].into_iter().chain(args.iter().copied()).collect();
        self.invoke(callee, &args)?;
        Ok(self.load_value(&layout, buffer, 0))
    }

    fn arguments(&self, args: &[Value]) -> Parts {
        args.iter().flat_map(|arg| self.parts(*arg)).collect()
    }

    /// The instructions that call, and those the runtime does.
    pub fn calls(&mut self, op: &Op, ty: &Type) -> Codegen<Parts> {
        match op {
            Op::Call { function, args } => {
                let id = self.cx.function(function)?;
                let callee = self.callee(id);
                let args = self.arguments(args);
                self.call(Callee::Direct(callee), ty, &args)
            }
            Op::CallRuntime { function, args } => {
                let declared = self.cx.ir.runtime_function(function);
                let declared = declared.ok_or_else(|| self.error(format!("{function} is not declared")))?;
                let signature = self.cx.signature(&declared.signature, false);
                let id = self.cx.declare(function, Linkage::Import, &signature)?;
                let callee = self.callee(id);
                let args = self.arguments(args);
                self.call(Callee::Direct(callee), ty, &args)
            }
            Op::CallIndirect { closure, args } => {
                let Type::Closure(signature) = self.ty(*closure)? else {
                    return Err(self.error("a call of what is not a closure"));
                };
                let closure = self.parts(*closure);
                let args: Vec<ir::Value> = [closure[1]].into_iter().chain(self.arguments(args)).collect();
                self.call_address(closure[0], &signature, true, &args)
            }
            Op::CallVirtual { object, slot, args } => self.call_virtual(*object, *slot, args),
            Op::MakeClosure { function, env } => {
                let id = self.cx.function(function)?;
                let callee = self.callee(id);
                let code = self.b.ins().func_addr(types::I64, callee);
                let env = env.map(|env| self.one(env));
                let env = env.unwrap_or_else(|| self.int(types::I64, 0));
                Ok(vec![code, env])
            }
            Op::BindClosure { closure, object } => {
                let (closure, object) = (self.parts(*closure), self.one(*object));
                let has_none = self.b.ins().icmp_imm_u(IntCC::Equal, closure[1], 0);
                Ok(vec![closure[0], self.b.ins().select(has_none, object, closure[1])])
            }
            Op::PreemptCheck => {
                let asked = self.runtime_value(Runtime::NeedPreempt, &[])?;
                self.when(asked, |f| f.runtime(Runtime::PreemptYield, &[]).map(drop))?;
                Ok(Vec::new())
            }
            op => self.promise(op),
        }
    }

    fn call_address(
        &mut self,
        code: ir::Value,
        signature: &Signature,
        env: bool,
        args: &[ir::Value],
    ) -> Codegen<Parts> {
        let machine = self.cx.signature(signature, env);
        let machine = self.b.import_signature(machine);
        self.call(Callee::Indirect(machine, code), &signature.ret, args)
    }

    fn call_virtual(&mut self, object: Value, slot: u32, args: &[Value]) -> Codegen<Parts> {
        let Type::Struct(shape) = self.ty(object)? else { return Err(self.error("a method of what is not an object")) };
        let module = self.cx.ir;
        let vtable = module.shapes[shape as usize].vtable;
        let vtable = vtable.ok_or_else(|| self.error("the class has no vtable"))?;
        let signature = &module.vtables[vtable as usize].slots[slot as usize].signature;
        let object = self.one(object);
        let methods = self.b.ins().load(types::I64, MemFlagsData::trusted(), object, VTABLE);
        let code = self.load(WORD_PART, methods, FIRST_SLOT + slot * SLOT_SIZE);
        let args: Vec<ir::Value> = [object].into_iter().chain(self.arguments(args)).collect();
        self.call_address(code, signature, false, &args)
    }

    fn promise(&mut self, op: &Op) -> Codegen<Parts> {
        match op {
            Op::PromiseNew { region, ty } => {
                let key = rtc_codegen_common::layout::BuiltInLayout::promise(self.cx.ir, ty).key;
                let id = self.type_id(&key)?;
                let region = self.int(types::I8, crate::memory::region_argument(*region));
                self.runtime(Runtime::PromiseNew, &[id, region])
            }
            Op::PromiseWait { promise, state, resume } => {
                let resume = self.cx.function(resume)?;
                let resume = self.callee(resume);
                let resume = self.b.ins().func_addr(types::I64, resume);
                let args = [self.one(*state), self.one(*promise), resume];
                self.runtime(Runtime::Await, &args)
            }
            Op::PromiseResolve { promise, value } => {
                let promise = self.one(*promise);
                let address = match value {
                    Some(value) => self.spill(*value)?,
                    None => self.int(types::I64, 0),
                };
                self.runtime(Runtime::PromiseResolve, &[promise, address])
            }
            Op::PromiseReject { promise, error } => {
                let args = [self.one(*promise), self.one(*error)];
                self.runtime(Runtime::PromiseReject, &args)
            }
            _ => Err(self.error("the state machines of the `async` functions replace `suspend`")),
        }
    }

    /// The address of a copy of `value` in the frame.
    fn spill(&mut self, value: Value) -> Codegen<ir::Value> {
        let ty = self.ty(value)?;
        let layout: ValueLayout = self.layout(&ty);
        let buffer = self.buffer(layout.size);
        let parts = self.parts(value);
        self.store_value(&layout, &parts, buffer, 0);
        Ok(buffer)
    }
}

#[cfg(test)]
mod tests {
    use rtc_codegen_common::layout::Scalar;

    use super::Runtime;

    /// The scalar of a type of the contract.
    fn scalar(ty: &str) -> Scalar {
        match ty.trim() {
            "bool" | "u8" => Scalar::I8,
            "u32" | "i32" => Scalar::I32,
            "f64" => Scalar::F64,
            _ => Scalar::I64,
        }
    }

    #[test]
    fn the_signatures_are_those_of_the_contract() {
        let contracts = [
            include_str!("../../../specs/010-abi-and-values/contracts/api-rt-abi.md"),
            include_str!("../../../specs/010-abi-and-values/contracts/api-rt-abi-numbers.md"),
            include_str!("../../../specs/010-abi-and-values/contracts/api-rt-abi-strings.md"),
            include_str!("../../../specs/010-abi-and-values/contracts/api-rt-abi-turns.md"),
        ];
        for function in Runtime::ALL {
            let start = format!("fn {}(", function.name());
            let mut lines = contracts.iter().flat_map(|contract| contract.lines());
            let line = lines.find_map(|line| line.split_once(&start)).expect("a function of the contract").1;
            let (params, result) = line.rsplit_once(')').expect("its parameters");
            let params: Vec<Scalar> =
                params.split(", ").filter_map(|p| p.split_once(": ")).map(|(_, ty)| scalar(ty)).collect();
            let result = result.trim_end_matches(';').strip_prefix(" -> ").filter(|ty| *ty != "!").map(scalar);
            assert_eq!((function.params(), function.result()), (&*params, result.as_slice()), "{function:?}");
        }
    }
}
