//! Calls: of functions, closures, methods and the runtime, with the C calling convention of each target.
//! A call that may throw to a block of the function has a landing pad of its own, which takes the error out of the
//! exception and goes to the block of the unwind edge.

use rtc_codegen_common::layout::BuiltInLayout;
use rtc_codegen_common::objects::{FIRST_SLOT, SLOT_SIZE, VTABLE, region_argument};
use rtc_codegen_common::runtime::Runtime;
use rtc_ir::{Op, Signature, Type, Value};

use crate::func::{Codegen, FunctionCx, Parts};
use crate::insts::address_of;
use crate::module::{INVARIANT, Machine, Memory, machine};
use crate::text::{Ty, Val};

/// What a landing pad gives: the exception and what its `catch` is told by.
const LANDING: &str = "{ ptr, i32 }";

/// What a call goes to: the name of a function or a value with its address, and its signature.
#[derive(Clone, Debug)]
pub(crate) struct Callee {
    code: String,
    machine: Machine,
}

/// What LLVM may take for granted of a function of the runtime.
const fn attributes(function: Runtime) -> &'static str {
    match function {
        Runtime::Throw | Runtime::CheckedCastFail | Runtime::OverflowFail | Runtime::DivZeroFail => "cold noreturn",
        Runtime::NumberRemainder | Runtime::NumberPower | Runtime::NumberToInt32 => "nounwind willreturn memory(none)",
        Runtime::PreemptYield => "cold",
        // So that a loop asks once, before its first turn.
        Runtime::PreemptMonitor => "nounwind willreturn speculatable memory(none)",
        _ => "",
    }
}

impl FunctionCx<'_, '_> {
    /// Calls a runtime function, whose errors go to the unwind edge of the instruction.
    pub fn runtime(&mut self, function: Runtime, args: &[Val]) -> Codegen<Parts> {
        let types = |scalars: &[_]| scalars.iter().map(|scalar| Ty::of(*scalar)).collect();
        let machine = Machine { params: types(function.params()), results: types(function.result()) };
        let code = self.cx.declare(function.name(), &machine, attributes(function));
        self.invoke(&Callee { code, machine }, args)
    }

    /// The result of a runtime function that has one.
    pub fn runtime_value(&mut self, function: Runtime, args: &[Val]) -> Codegen<Val> {
        let result = self.runtime(function, args)?.pop();
        result.ok_or_else(|| self.error(format!("{} gives nothing", function.name())))
    }

    /// Calls a runtime function that throws.
    pub fn fail(&mut self, function: Runtime) -> Codegen<()> {
        self.runtime(function, &[])?;
        self.never();
        Ok(())
    }

    /// Throws `error` to the caller.
    pub fn throw(&mut self, error: &Val) -> Codegen<()> {
        self.runtime(Runtime::Throw, std::slice::from_ref(error))?;
        self.run(format_args!("unreachable"));
        Ok(())
    }

    /// Calls `callee` and gives what it returns in registers.
    fn invoke(&mut self, callee: &Callee, args: &[Val]) -> Codegen<Parts> {
        let result = callee.machine.result();
        let args: Vec<String> = args.iter().map(|arg| format!("{} {}", arg.ty.param(), arg.bare())).collect();
        // Two calls keep their own places in the source, which a trace shows. A function of a program may have the name of
        // one of the C library, as `pow`, and do something else.
        let call = format!("{result} {}({}) nomerge nobuiltin", callee.code, args.join(", "));
        let Some(edge) = self.unwind.take() else {
            return Ok(self.results(&callee.machine, &format!("call {call}")));
        };
        let (next, pad) = (self.block(), self.block());
        let call = format!("invoke {call} to label %{next} unwind label %{pad}");
        let several = callee.machine.results.len() > 1;
        let first = match callee.machine.results.as_slice() {
            [] => {
                self.run(format_args!("{call}"));
                None
            }
            [one] => Some(self.give(*one, format_args!("{call}")).bare().to_owned()),
            _ => Some(self.give_all(format_args!("{call}"))),
        };
        self.go_on_in(pad);
        self.landing(&edge)?;
        self.go_on_in(next);
        self.unwind = Some(edge);
        Ok(match first {
            Some(given) if several => self.split(&callee.machine, &given),
            Some(given) => vec![Val::new(callee.machine.results[0], given)],
            None => Vec::new(),
        })
    }

    /// The code of a landing pad: any error of rt stops there and goes to the block of `edge`.
    fn landing(&mut self, edge: &rtc_ir::Edge) -> Codegen<()> {
        let landed = self.give_all(format_args!("landingpad {LANDING} catch ptr null"));
        let exception = self.part_of(Ty::Ptr, (LANDING, &landed), 0);
        let exception = self.word(&exception);
        let error = self.runtime_value(Runtime::Catch, &[exception])?;
        self.jump(edge, Some(error));
        Ok(())
    }

    fn results(&mut self, machine: &Machine, call: &str) -> Parts {
        match machine.results.as_slice() {
            [] => {
                self.run(format_args!("{call}"));
                Vec::new()
            }
            [one] => vec![self.give(*one, format_args!("{call}"))],
            _ => {
                let given = self.give_all(format_args!("{call}"));
                self.split(machine, &given)
            }
        }
    }

    /// The values of a result of several.
    fn split(&mut self, machine: &Machine, given: &str) -> Parts {
        let all = machine.result();
        machine.results.iter().enumerate().map(|(at, ty)| self.part_of(*ty, (&all, given), at)).collect()
    }

    /// Calls `callee` and gives its result, from the registers or from the buffer.
    fn call(&mut self, callee: &Callee, ret: &Type, args: Parts) -> Codegen<Parts> {
        if !self.cx.returns_in_memory(ret) {
            return self.invoke(callee, &args);
        }
        let layout = self.layout(ret);
        let buffer = self.buffer(layout.size);
        let args: Parts = [self.word(&buffer)].into_iter().chain(args).collect();
        self.invoke(callee, &args)?;
        Ok(self.load_value(&layout, (&buffer, 0), Memory::Frame))
    }

    /// The word with the address of the function `name`.
    fn code_of(&mut self, name: &str) -> Codegen<Val> {
        let (code, _) = self.cx.function(name)?;
        Ok(address_of(&code))
    }

    /// The instructions that call, and those the runtime does.
    pub fn calls(&mut self, op: &Op, ty: &Type) -> Codegen<Parts> {
        match op {
            Op::Call { function, args } => {
                let (code, machine) = self.cx.function(function)?;
                let args = self.arguments(args);
                self.call(&Callee { code, machine }, ty, args)
            }
            Op::CallRuntime { function, args } => {
                let declared = self.cx.ir.runtime_function(function);
                let declared = declared.ok_or_else(|| self.error(format!("{function} is not declared")))?;
                let machine = machine(self.cx.ir, &declared.signature, false);
                let code = self.cx.declare(function, &machine, "");
                let args = self.arguments(args);
                self.call(&Callee { code, machine }, ty, args)
            }
            Op::CallIndirect { closure, args } => {
                let Type::Closure(signature) = self.ty(*closure)? else {
                    return Err(self.error("a call of what is not a closure"));
                };
                let closure = self.parts(*closure);
                let args = [closure[1].clone()].into_iter().chain(self.arguments(args)).collect();
                self.call_address(&closure[0], (&signature, true), args)
            }
            Op::CallVirtual { object, slot, args } => self.call_virtual(*object, *slot, args),
            Op::MakeClosure { function, env } => {
                let code = self.code_of(function)?;
                Ok(vec![code, env.map_or_else(|| Val::int(Ty::I64, 0), |env| self.one(env))])
            }
            Op::BindClosure { closure, object } => {
                let (closure, object) = (self.parts(*closure), self.one(*object));
                let has_none = self.compare_with("eq", &closure[1], 0);
                Ok(vec![closure[0].clone(), self.select(&has_none, &object, &closure[1])])
            }
            Op::PreemptCheck => {
                let monitor = self.runtime_value(Runtime::PreemptMonitor, &[])?;
                // Its two halves differ when the turn has to yield.
                let address = self.at(&monitor, 0);
                let both = self.give(Ty::I64, format_args!("load atomic i64, {address} monotonic, align 8"));
                let first = self.cast("trunc", &both, Ty::I32);
                let second = self.give(Ty::I64, format_args!("lshr {both}, 32"));
                let second = self.cast("trunc", &second, Ty::I32);
                let asked = self.compare("ne", &first, &second);
                self.when(&asked, |f| f.runtime(Runtime::PreemptYield, &[]).map(drop))?;
                Ok(Vec::new())
            }
            op => self.promise(op),
        }
    }

    /// Calls the code at an address; the environment of a closure goes before the arguments of its signature.
    fn call_address(&mut self, code: &Val, (signature, env): (&Signature, bool), args: Parts) -> Codegen<Parts> {
        let machine = machine(self.cx.ir, signature, env);
        let code = self.pointer(code).bare().to_owned();
        self.call(&Callee { code, machine }, &signature.ret, args)
    }

    fn call_virtual(&mut self, object: Value, slot: u32, args: &[Value]) -> Codegen<Parts> {
        let Type::Struct(shape) = self.ty(object)? else { return Err(self.error("a method of what is not an object")) };
        let module = self.cx.ir;
        let vtable = module.shapes[shape as usize].vtable;
        let vtable = vtable.ok_or_else(|| self.error("the class has no vtable"))?;
        let signature = &module.vtables[vtable as usize].slots[slot as usize].signature;
        let object = self.one(object);
        let methods = self.load(Ty::I64, (&object, VTABLE), Memory::Field);
        let code = self.load_fixed(Ty::Ptr, (&methods, FIRST_SLOT + slot * SLOT_SIZE));
        let args = [object].into_iter().chain(self.arguments(args)).collect();
        self.call_address(&code, (signature, false), args)
    }

    /// Loads from data that never changes.
    pub fn load_fixed(&mut self, ty: Ty, (base, offset): (&Val, u32)) -> Val {
        let address = self.at(base, offset);
        self.give(ty, format_args!("load {ty}, {address}, align {}, {INVARIANT}", ty.bits() / 8))
    }

    fn promise(&mut self, op: &Op) -> Codegen<Parts> {
        match op {
            Op::PromiseNew { region, ty } => {
                let key = BuiltInLayout::promise(self.cx.ir, ty).key;
                let args = [self.type_id(&key), Val::int(Ty::I8, region_argument(*region))];
                self.runtime(Runtime::PromiseNew, &args)
            }
            Op::PromiseWait { promise, state, resume } => {
                let args = [self.one(*state), self.one(*promise), self.code_of(resume)?];
                self.runtime(Runtime::Await, &args)
            }
            Op::PromiseResolve { promise, value } => {
                let promise = self.one(*promise);
                let address = match value {
                    Some(value) => self.spill(*value)?,
                    None => Val::int(Ty::I64, 0),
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

    /// The word with the address of a copy of `value` in the frame.
    fn spill(&mut self, value: Value) -> Codegen<Val> {
        let ty = self.ty(value)?;
        let layout = self.layout(&ty);
        let buffer = self.buffer(layout.size);
        let parts = self.parts(value);
        self.store_value(&layout, &parts, (&buffer, 0), Memory::Frame);
        Ok(self.word(&buffer))
    }
}
