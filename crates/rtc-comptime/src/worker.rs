//! The program that evaluates the calls of `comptime` (015 FR-003): what they need of the program, compiled for the
//! machine of the build and run in this process, which has to be a new one.

use rt_abi::hash_entry::use_known_secret;
use rt_abi::stack::use_thread_stack;
use rtc_codegen_common::backend::{Backend, BuildMode, CodegenError, CodegenOptions, Target};
use rtc_codegen_common::names::symbol;
use rtc_codegen_harness::Program as Loaded;
use rtc_ir::inst::{ConvertOp, Region};
use rtc_ir::{
    Block, BlockId, Edge, Field, Function, Inst, Module, Op, Param, Program, RuntimeFunction, Shape, Signature, Span,
    Type, Value,
};

use crate::serialize::{Outcome, Reader};

/// The architecture of this machine.
pub const HOST: Target = if cfg!(target_arch = "x86_64") { Target::X64 } else { Target::Arm64 };
/// The function that runs the declarations.
const START: &str = "rt:comptime#@start";
/// The runtime function that runs the initializers of a program.
const INITIALIZE: &str = "rt_program_init";
/// The fields of what a function that keeps a result gives.
pub(crate) const VALUE: u32 = 0;
pub(crate) const ERROR: u32 = 1;

/// Why the calls have no results.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The code generator refuses the program.
    Codegen(CodegenError),
    /// A function threw an error, with the text of its stack.
    Threw {
        /// The function of the call; none when a declaration threw it.
        function: Option<String>,
        /// The name, the message and the stack of the error.
        stack: String,
    },
    /// A result has something that no constant can hold.
    Unfit {
        /// The function of the call.
        function: String,
        /// What it has.
        what: String,
    },
}

/// A function whose result the build needs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Evaluation {
    /// Its name.
    pub function: String,
    /// Whether its result is a copy of the constant that the program may write.
    pub is_copied: bool,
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
            .filter(|function| evaluations.iter().any(|evaluation| evaluation.function == function.name))
            .map(|function| (function.name.clone(), function.ret.clone()))
            .collect();
        for (function, ret) in own {
            kept(module, keeper(&function), Op::Call { function, args: Vec::new() }, &ret);
        }
    }
    let name = "rt:comptime".to_owned();
    let signature = Signature { params: Vec::new(), ret: Type::Ptr, rest: false };
    let initialize = RuntimeFunction { name: INITIALIZE.to_owned(), signature, safepoint: true, nothrow: false };
    let mut start = Module { files: vec![name.clone()], name, runtime: vec![initialize], ..Module::default() };
    let call = Op::CallRuntime { function: INITIALIZE.to_owned(), args: Vec::new() };
    kept(&mut start, START.to_owned(), call, &Type::Ptr);
    program.modules.push(start);
    program
}

/// Runs `evaluations` of `program`, which [`with_results`] gave, and gives a module for each one, whose only function has
/// its name and gives its result. The process has to be a new one, and runs nothing else afterwards.
///
/// # Errors
///
/// The first function without a result.
pub fn run(program: &Program, evaluations: &[Evaluation], backend: &dyn Backend) -> Result<Vec<Module>, Failure> {
    let options = CodegenOptions::new(HOST, BuildMode::Development);
    let objects = backend.compile_program(program, &options).map_err(Failure::Codegen)?;
    let files: Vec<&[u8]> = objects.iter().map(|object| &*object.bytes).collect();
    let loaded = Loaded::load(&files);
    use_thread_stack();
    use_known_secret();
    let reader = Reader::new(program, objects.iter().map(|object| &object.types), &loaded).map_err(Failure::Codegen)?;
    loaded.run(|| {
        if let Outcome::Threw(stack) = reader.started(loaded.give(&symbol(START))) {
            return Err(Failure::Threw { function: None, stack });
        }
        evaluations.iter().map(|evaluation| result(&loaded, &reader, evaluation)).collect()
    })
}

fn result(loaded: &Loaded, reader: &Reader<'_>, evaluation: &Evaluation) -> Result<Module, Failure> {
    let function = &evaluation.function;
    match reader.result(evaluation, loaded.give(&symbol(&keeper(function)))) {
        Outcome::Value(module) => Ok(*module),
        Outcome::Threw(stack) => Err(Failure::Threw { function: Some(function.clone()), stack }),
        Outcome::Unfit(what) => Err(Failure::Unfit { function: function.clone(), what }),
    }
}
