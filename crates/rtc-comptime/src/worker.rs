//! The program that evaluates the calls of `comptime`: what they need of the program, compiled for the
//! machine of the build and run in this process, which has to be a new one.

use std::io::{self, Write as _};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use rt_abi::fail::{EXIT_OUT_OF_MEMORY, set_end};
use rt_abi::hash_entry::use_known_secret;
use rt_abi::intl_entry::set_section;
use rt_abi::stack::use_thread_stack;
use rt_abi::time_entry::set_zones;
use rt_gc::GcParams;
use rtc_codegen_common::backend::{Backend, BuildMode, CodegenError, CodegenOptions, Target};
use rtc_codegen_common::names::symbol;
use rtc_codegen_harness::{Program as Loaded, use_jobs, use_timers};
use rtc_ir::inst::{ConvertOp, Region};
use rtc_ir::{
    Block, BlockId, Edge, Field, Function, Inst, Module, Op, Param, Program, RuntimeFunction, Shape, Signature, Span,
    Type, Value,
};

use crate::serialize::Reader;
use crate::wire::{Request, framed};
use crate::world::{Denied, Read, enter, reads, seed};

/// The architecture of this machine.
pub const HOST: Target = if cfg!(target_arch = "x86_64") { Target::X64 } else { Target::Arm64 };
/// The function that runs the declarations.
const START: &str = "rt:comptime#@start";
/// The runtime function that runs the initializers of a program.
const INITIALIZE: &str = "rt_program_init";
/// The start of the names of the functions of the runtime that use the locales, and of those that use the time zones.
pub(crate) const INTL: &str = "rt_intl_";
const ZONES: &str = "rt_zone_";
/// The fields of what a function that keeps a result gives.
pub(crate) const VALUE: u32 = 0;
pub(crate) const ERROR: u32 = 1;

/// Why the calls have no results.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    /// The function of the call; none when the failure is of none of them, such as that of a declaration.
    pub function: Option<String>,
    /// What happened.
    pub reason: Reason,
}

/// What stopped a worker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason {
    /// The code generator refuses the program.
    Codegen(CodegenError),
    /// The name, the message and the stack of the error that was thrown.
    Threw(String),
    /// What the result has that no constant can hold.
    Unfit(String),
    /// The objects of the functions do not fit in the memory of the worker.
    Memory,
    /// It asked for something that it does not have.
    Denied(Denied),
    /// The kernel cannot confine the worker, with what it lacks.
    Unconfined(String),
    /// The worker did not end in the time that it has.
    TimedOut(Duration),
    /// The worker ended without an answer, with how.
    Broken(String),
}

/// What the calls gave.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Results {
    /// A module for each evaluation, in their order, whose only function has its name and gives its result.
    pub modules: Vec<Module>,
    /// What the functions read.
    pub reads: Vec<Read>,
}

/// The results, or the first failure.
pub type Answer = Result<Results, Failure>;

/// A function whose result the build needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Evaluation {
    /// Its name.
    pub function: String,
    /// Whether the program gets a copy of the result that it may write, and not the constant.
    pub is_copied: bool,
    /// The function that gives a promise, which is settled before the other one runs.
    pub start: Option<String>,
}

/// The function that runs now.
static RUNNING: Mutex<Option<String>> = Mutex::new(None);

fn running() -> Option<String> {
    RUNNING.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// Notes that `function` runs from now on.
fn begin(function: &str) {
    *RUNNING.lock().unwrap_or_else(PoisonError::into_inner) = Some(function.to_owned());
    seed();
}

/// Gives the build `answer`, after what the functions printed.
///
/// # Errors
///
/// When the build does not read any more.
pub fn give(answer: &Answer) -> io::Result<()> {
    let mut out = io::stdout().lock();
    out.write_all(&framed(answer))?;
    out.flush()
}

/// Ends the worker, which tells the build why.
pub fn stop(reason: Reason) -> ! {
    // Without a build that reads there is nobody to tell.
    let _ = give(&Err(Failure { function: running(), reason }));
    std::process::exit(0)
}

/// Why the worker stops when its runtime ends the process with `message` and `code`, as it does when a list cannot grow.
#[must_use]
pub fn reason_of_end(message: &str, code: i32) -> Reason {
    if code == EXIT_OUT_OF_MEMORY { Reason::Memory } else { Reason::Broken(message.to_owned()) }
}

/// The name of the function that keeps the result of `function`.
fn keeper(function: &str) -> String {
    format!("{function}.@kept")
}

/// A function that calls `call`, which gives a `ret`, and gives an object with the result or with the error.
fn kept(module: &mut Module, name: String, call: Op, ret: &Type) {
    let shape = u32::try_from(module.shapes.len()).unwrap_or(u32::MAX);
    let field = |name: &str, ty: &Type| Field { name: name.to_owned(), ty: ty.clone(), optional: true };
    let fields = vec![field("value", ret), field("error", &Type::Ptr)];
    module.shapes.push(Shape { name: format!("{name}.@result"), extends: None, vtable: None, fields });
    let span = Span { file: 0, line: 1, column: 1, call: 0 };
    let inst = |result: Option<u32>, op| Inst { result: result.map(Value), op, unwind: None, js: None, span };
    let is_collected = [module.is_collected(ret), true];
    let made = |object: u32, value: u32, field: u32| {
        let barrier = is_collected[field as usize];
        vec![
            inst(Some(object), Op::Alloc { region: Region::Heap, ty: Type::Struct(shape), capacity: None }),
            inst(None, Op::StoreField { object: Value(object), field, value: Value(value), barrier }),
            inst(Some(object + 1), Op::Convert { op: ConvertOp::Cast, ty: Type::Ptr, arg: Value(object) }),
            inst(None, Op::Return(Some(Value(object + 1)))),
        ]
    };
    let unwind = Some(Edge { block: BlockId(1), args: Vec::new() });
    let mut entry = vec![Inst { unwind, ..inst(Some(0), call) }];
    entry.extend(made(1, 0, VALUE));
    let caught = Block { params: vec![Param { value: Value(3), ty: Type::Ptr }], insts: made(4, 3, ERROR) };
    module.functions.push(Function {
        name,
        params: Vec::new(),
        ret: Type::Ptr,
        suspends: None,
        span,
        inlined: Vec::new(),
        locals: Vec::new(),
        blocks: vec![Block { params: Vec::new(), insts: entry }, caught],
    });
}

/// `program` with a function that keeps the result of each of `evaluations`, and another one that runs the declarations.
#[must_use]
pub fn with_results(mut program: Program, evaluations: &[Evaluation]) -> Program {
    for module in &mut program.modules {
        let own: Vec<(String, Type)> = module
            .functions
            .iter()
            .filter(|function| {
                let names =
                    |one: &Evaluation| one.function == function.name || one.start.as_ref() == Some(&function.name);
                evaluations.iter().any(names)
            })
            .map(|function| (function.name.clone(), function.ret.clone()))
            .collect();
        for (function, ret) in own {
            kept(module, keeper(&function), Op::Call { function, args: Vec::new() }, &ret);
        }
    }
    let name = "rt:comptime".to_owned();
    let signature = Signature::new(Vec::new(), Type::Ptr);
    let initialize = RuntimeFunction { name: INITIALIZE.to_owned(), signature, safepoint: true, nothrow: false };
    let mut start = Module { files: vec![name.clone()], name, runtime: vec![initialize], ..Module::default() };
    let call = Op::CallRuntime { function: INITIALIZE.to_owned(), args: Vec::new() };
    kept(&mut start, START.to_owned(), call, &Type::Ptr);
    program.modules.push(start);
    program
}

/// Whether `program` calls a function of the runtime whose name starts with `start`.
pub(crate) fn calls(program: &Program, start: &str) -> bool {
    program.modules.iter().flat_map(|module| &module.runtime).any(|function| function.name.starts_with(start))
}

/// Runs what `request` asks. The process has to be a new one, and runs nothing else afterwards.
///
/// # Errors
///
/// The first function without a result.
pub fn run(request: Request, backend: &dyn Backend) -> Answer {
    let of_none = |reason| Failure { function: None, reason };
    let codegen = |error| of_none(Reason::Codegen(error));
    let Request { program, evaluations, heap, world, locales } = request;
    if !locales.is_empty() {
        set_section(locales.leak());
    }
    if calls(&program, ZONES) {
        let every: Vec<&str> = rt_tz::names().collect();
        let zones = rt_tz::pack(&every).map_err(|name| of_none(Reason::Broken(format!("no time zone `{name}`"))))?;
        set_zones(zones.leak());
    }
    let program = &with_results(program, &evaluations);
    let options = CodegenOptions::new(HOST, BuildMode::Development);
    let objects = backend.compile_program(program, &options).map_err(codegen)?;
    let files: Vec<&[u8]> = objects.iter().map(|object| &*object.bytes).collect();
    if evaluations.iter().any(|evaluation| evaluation.start.is_some()) {
        use_timers();
        use_jobs();
    }
    let loaded = Loaded::load_with(&files, usize::try_from(heap).unwrap_or(usize::MAX), GcParams::default());
    use_thread_stack();
    use_known_secret();
    enter(world);
    set_end(|message, code| stop(reason_of_end(message, code)));
    let reader = Reader::new(program, objects.iter().map(|object| &object.types), &loaded).map_err(codegen)?;
    let modules = loaded.run(|| {
        seed();
        if let Err(reason) = reader.started(loaded.give(&symbol(START))) {
            return Err(of_none(reason));
        }
        let result = |evaluation: &Evaluation| {
            let function = &evaluation.function;
            begin(function);
            let failed = |reason| Failure { function: Some(function.clone()), reason };
            if let Some(start) = &evaluation.start {
                let promise = reader.promise(loaded.give(&symbol(&keeper(start)))).map_err(failed)?;
                // The function says what a page that never ends waits for.
                loaded.settle(promise);
            }
            let kept = loaded.give(&symbol(&keeper(function)));
            reader.result(evaluation, kept).map_err(failed)
        };
        evaluations.iter().map(result).collect::<Result<Vec<_>, _>>()
    })?;
    Ok(Results { modules, reads: reads() })
}
