//! What the targets whose code is in TypeScript share: a program of `fuzz/programs/`, compiled in the process with the
//! library of the tree. It exports `run`, which takes two texts and gives one, and `fuzz` calls it.

use std::path::{Path, PathBuf};

use rt_abi::log_entry::Host;
use rt_abi::time_entry::Clocks;
use rtc_analysis::analyze;
use rtc_analysis::parallel::Here;
use rtc_codegen_common::backend::{Backend as _, BuildMode, CodegenOptions, Target};
use rtc_codegen_cranelift::Cranelift;
use rtc_codegen_harness::Program;
use rtc_lower::{Options, async_sm, inline, lower, preempt, stack_check};
use rtc_resolve::entries::{Entries, Entry, EntryKind};
use rtc_resolve::graph::build;
use rtc_resolve::provider::MemoryProvider;
use rtc_resolve::rules::{Context, Root};
use rtc_types::{File, Linked, check_linked};

const ENVIRONMENT: &str = include_str!("../../crates/rt-project/templates/new/rt-env.d.ts");
const HOST: Target = if cfg!(target_arch = "x86_64") { Target::X64 } else { Target::Arm64 };
/// Calls the program, whose modules start the first time.
const ENTRY: &str = "module \"@fuzz\"\nfile \"fuzz\"\ndeclare @main.ts#run(str, str) -> str\n\
    runtime rt_program_init() -> ptr safepoint\n\n\
    fn @fuzz(v0: str, v1: str) -> str span(fuzz:1:1) {\nblock0:\n    v2 = call_runtime rt_program_init()\n    \
    v3 = call @main.ts#run(v0, v1)\n    return v3\n}\n";

/// The folder of the repository, from the one that `xtask` writes the crate of the target in.
fn root() -> PathBuf {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    folder.ancestors().find(|folder| folder.join("std/rt.toml").is_file()).expect("the repository").to_owned()
}

/// Puts the files of a folder at `to`.
fn insert(files: &mut MemoryProvider, folder: &Path, to: &str) {
    for entry in std::fs::read_dir(folder).expect("a folder of the library") {
        let path = entry.expect("an entry").path();
        let to = format!("{to}/{}", path.file_name().expect("a name").to_string_lossy());
        if path.is_dir() {
            insert(files, &path, &to);
        } else {
            files.insert_file(&to, std::fs::read(&path).expect("a file of the library"));
        }
    }
}

/// The program as a development build has it, which checks what it can.
fn lowered(source: &str) -> rtc_ir::Program {
    let mut files = MemoryProvider::default();
    insert(&mut files, &root().join("std"), "/toolchain/std");
    files.insert_file("/project/main.ts", source.as_bytes().to_vec());
    let context = Context { project: "/project".to_owned(), toolchain: "/toolchain".to_owned(), ..Default::default() };
    let main = Entry { path: "main.ts".to_owned(), kind: EntryKind::Main, patterns: Vec::new() };
    let graph = build(&files, &context, &Entries { entries: vec![main], ..Default::default() });
    let name = |root: &Root, path: &String| if *root == Root::Std { format!("rt:{path}") } else { path.clone() };
    let texts = graph.modules.iter().map(|module| {
        let text = String::from_utf8(module.source.clone()).expect("a text");
        (name(&module.root, &module.path), text)
    });
    let texts: Vec<(String, String)> = texts.collect();
    let inputs: Vec<File<'_>> = texts.iter().map(|(name, text)| File { name, text }).collect();
    let linked = graph.modules.into_iter().zip(&inputs).map(|(module, file)| {
        let imports = module.imports.into_iter().filter_map(|edge| Some((edge.specifier, edge.target?)));
        Linked { file: *file, module: module.program, imports: imports.collect() }
    });
    let checked = check_linked(linked.collect(), ENVIRONMENT).link();
    assert_eq!(checked.diagnostics, []);
    let main = inputs.iter().position(|file| file.name == "main.ts").expect("a main.ts");
    let handlers = vec![(main, "run".to_owned())];
    let analysis = analyze(&checked.program, &rtc_analysis::Options { handlers, ..Default::default() }, &Here);
    let lowered = lower(analysis, &inputs, Options::default());
    assert!(lowered.unsupported.is_empty(), "{:?}", lowered.unsupported);
    let mut program = lowered.program;
    inline::run(&mut program, &lowered.inlined);
    async_sm::split(&mut program);
    preempt::add(&mut program);
    stack_check::add(&mut program);
    program.modules.push(rtc_ir::parser::parse(ENTRY).expect("the entry"));
    program
}

/// The time of the program in milliseconds, always the same: an input gives the same answer in every run.
const NOW: i64 = 1_767_225_600_000;
const NANOS: i64 = 1_000_000;

/// The log goes nowhere, and no setting has a value.
const LOG: Host =
    Host { write: |_| {}, open: |_, _| Ok(()), end: |line| panic!("{line}"), setting: |_| None, dropped: || 0 };

/// The program whose text is `source`, with clocks that stand still and every time zone. A process has one.
pub fn compiled(source: &str) -> Program {
    rt_abi::date_entry::set_clock(|| NOW);
    rt_abi::log_entry::set_host(LOG);
    rtc_codegen_harness::use_cores();
    rt_abi::time_entry::set_clocks(Clocks { now: || NOW * NANOS, monotonic: || 0 });
    let zones: Vec<&str> = rt_tz::names().collect();
    rt_abi::time_entry::set_zones(rt_tz::pack(&zones).expect("the zones of the database").leak());
    let options = CodegenOptions::new(HOST, BuildMode::Development);
    let objects = Cranelift.compile_program(&lowered(source), &options).expect("the program compiles");
    let files: Vec<&[u8]> = objects.iter().map(|object| &*object.bytes).collect();
    Program::load(&files)
}
