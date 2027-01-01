//! A program whose handlers run in the arena of a request each, with a collection that checks the heap once the arena
//! ends.

use std::collections::HashMap;
use std::iter;

use rt_gc::{Arena, CollectKind, GcParams, Heap};
use rtc_analysis::analyze;
use rtc_analysis::parallel::Here;
use rtc_codegen_common::backend::{Backend as _, BuildMode, CodegenOptions, Target};
use rtc_codegen_cranelift::Cranelift;
use rtc_codegen_harness::Program;
use rtc_lower::{Options, async_sm, inline, lower, preempt, stack_check};
use rtc_syntax::parse::{FileKind, parse_file};
use rtc_types::{File, Linked, check_linked};

const ENVIRONMENT: &str = include_str!("../../../rt-project/templates/new/rt-env.d.ts");
const HEAP: usize = 64 << 20;
const HOST: Target = if cfg!(target_arch = "x86_64") { Target::X64 } else { Target::Arm64 };

/// A file of the library that a program needs: what imports write, its name and its text.
pub type Module = (&'static str, &'static str, &'static str);

/// The program `text` with the files of `library`, whose exports `handlers` the server calls, as a build of `mode` makes
/// it.
pub fn compiled(text: &str, library: &[Module], handlers: &[&str], debugger: bool, mode: BuildMode) -> rtc_ir::Program {
    let modules = library.iter().map(|&(_, name, text)| File { name, text });
    let files: Vec<File<'_>> = iter::once(File { name: "main.ts", text }).chain(modules).collect();
    let imports: HashMap<String, usize> =
        library.iter().zip(1..).map(|((specifier, ..), at)| ((*specifier).to_owned(), at)).collect();
    let linked = files.iter().map(|file| {
        let module = parse_file(file.text.as_bytes(), FileKind::Ts).program;
        Linked { file: *file, module, imports: imports.clone() }
    });
    let checked = check_linked(linked.collect(), ENVIRONMENT).link();
    assert_eq!(checked.diagnostics, []);
    let handlers = handlers.iter().map(|name| (0, (*name).to_owned())).collect();
    let analysis =
        analyze(&checked.program, &rtc_analysis::Options { handlers, debugger, ..Default::default() }, &Here);
    let release = mode == BuildMode::Release;
    let mut lowered = lower(analysis, &files, Options { release, ..Options::default() });
    assert!(lowered.unsupported.is_empty(), "{:?}", lowered.unsupported);
    if release {
        inline::run(&mut lowered.program, &lowered.inlined);
    }
    lowered.program
}

/// What the export `last` gives after `times` rounds of requests to each of `handlers`, with a collection after each
/// one.
pub fn answer(mut program: rtc_ir::Program, mode: BuildMode, handlers: &[&str], times: usize, last: &str) -> String {
    async_sm::split(&mut program);
    preempt::add(&mut program);
    stack_check::add(&mut program);
    let objects = Cranelift.compile_program(&program, &CodegenOptions::new(HOST, mode));
    let objects = objects.expect("it compiles");
    let files: Vec<&[u8]> = objects.iter().map(|object| &*object.bytes).collect();
    let loaded = Program::load_with(&files, HEAP, GcParams { verify: true, ..GcParams::default() });
    loaded.effect("rt_program_init");
    for _ in 0..times {
        for handler in handlers {
            let arena = loaded.run(Arena::enter);
            loaded.effect(&format!("main.ts::{handler}"));
            loaded.run(|| {
                drop(arena);
                Heap::collect(CollectKind::Minor);
                Heap::collect(CollectKind::Major);
            });
        }
    }
    loaded.call(&format!("main.ts::{last}"))
}
