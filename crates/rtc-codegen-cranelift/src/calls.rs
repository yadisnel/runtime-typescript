//! Calls (012 FR-002): of functions, closures, methods and the runtime, with the C calling convention of each target.

use rtc_codegen_common::layout::{BuiltInLayout, ValueLayout};
use rtc_codegen_common::objects::{FIRST_SLOT, SLOT_SIZE, VTABLE, region_argument};
use rtc_codegen_common::runtime::Runtime;
use rtc_cranelift::ir::condcodes::IntCC;
use rtc_cranelift::ir::{self, FuncRef, InstBuilder, SigRef, types};
use rtc_cranelift::isa::CallConv;
use rtc_cranelift::module::Linkage;
use rtc_ir::{Op, Signature, Type, Value};

use crate::func::{Codegen, FunctionCx, Parts, WORD_PART};
use crate::object::{clif, param};

/// What a call goes to.
#[derive(Clone, Copy)]
pub(crate) enum Callee {
    /// A function.
    Direct(FuncRef),
    /// The code at an address, with its signature.
    Indirect(SigRef, ir::Value),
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
        let methods = self.load(WORD_PART, object, VTABLE);
        let code = self.load(WORD_PART, methods, FIRST_SLOT + slot * SLOT_SIZE);
        let args: Vec<ir::Value> = [object].into_iter().chain(self.arguments(args)).collect();
        self.call_address(code, signature, false, &args)
    }

    fn promise(&mut self, op: &Op) -> Codegen<Parts> {
        match op {
            Op::PromiseNew { region, ty } => {
                let key = BuiltInLayout::promise(self.cx.ir, ty).key;
                let id = self.type_id(&key)?;
                let region = self.int(types::I8, region_argument(*region));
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
