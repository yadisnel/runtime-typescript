//! A program with calls of `comptime` up to the IR, as `rt build` does.

use std::collections::HashMap;
use std::path::Path;

use rtc_analysis::analyze;
use rtc_analysis::model::Model;
use rtc_analysis::parallel::Here;
use rtc_comptime::find::find;
use rtc_comptime::trim::{Trimmed, trim};
use rtc_comptime::worker::Evaluation;
use rtc_ir::parser::parse;
use rtc_ir::{Module, Program};
use rtc_lower::{ComptimeCall, Evaluated, Options, PREPARE, async_sm, inline, lower_with, preempt, stack_check};
use rtc_syntax::parse::{FileKind, parse_file};
use rtc_types::{File, Linked, check_linked};

const ENVIRONMENT: &str = include_str!("../../../rt-project/templates/new/rt-env.d.ts");

/// A program ready to have its calls evaluated.
pub struct Compiled {
    /// All of it.
    pub whole: Program,
    /// What the calls need.
    pub trimmed: Trimmed,
    /// The functions of the calls.
    pub evaluations: Vec<Evaluation>,
}

pub fn compile(path: &Path) -> Compiled {
    let text = std::fs::read_to_string(path).expect("a program");
    let file = File { name: "main.ts", text: &text };
    let module = parse_file(text.as_bytes(), FileKind::Ts).program;
    let checked = check_linked(vec![Linked { file, module, imports: HashMap::new() }], ENVIRONMENT).link();
    assert_eq!(checked.diagnostics, [], "the program has type errors");
    let model = Model::new(&checked.program);
    let sites = find(&model);
    let calls: Vec<ComptimeCall> =
        sites.iter().map(|site| ComptimeCall { node: site.node, constant: site.constant }).collect();
    let handlers = vec![(0, "run".to_owned())];
    let options = rtc_analysis::Options { handlers, ..Default::default() };
    let analysis = analyze(&checked.program, &options, &Here);
    let lowered = lower_with(analysis, &[file], Options::default(), &calls);
    assert!(lowered.unsupported.is_empty(), "{:?}", lowered.unsupported);
    let mut whole = lowered.program;
    inline::run(&mut whole, &lowered.inlined);
    async_sm::split(&mut whole);
    preempt::add(&mut whole);
    stack_check::add(&mut whole);
    let evaluations: Vec<Evaluation> = lowered.evaluated.into_iter().map(evaluation).collect();
    let names: Vec<&str> = evaluations.iter().map(|evaluation| &*evaluation.function).collect();
    let trimmed = trim(&whole, &names, PREPARE);
    assert!(trimmed.unknown.is_empty(), "{:?}", trimmed.unknown);
    Compiled { whole, trimmed, evaluations }
}

fn evaluation(evaluated: Evaluated) -> Evaluation {
    Evaluation { function: evaluated.function, is_copied: evaluated.is_copied }
}

/// The module whose function `test` initializes the program and gives what its `run` gives.
pub fn runner() -> Module {
    let text = "module \"test\"\nfile \"test\"\ndeclare @main.ts#run() -> str\nruntime rt_program_init() -> ptr safepoint\n\n\
        fn @test() -> str span(test:1:1) {\nblock0:\n    v0 = call_runtime rt_program_init()\n    v1 = call @main.ts#run()\n    \
        return v1\n}\n";
    parse(text).unwrap_or_else(|error| panic!("{error:?}"))
}
