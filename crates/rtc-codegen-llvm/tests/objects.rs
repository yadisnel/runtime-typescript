//! What the objects of LLVM have, for both architectures: the same bytes with any number of
//! threads, a frame pointer in each function, and the places of the source, with the calls that LLVM inlined.

use std::num::NonZeroUsize;
use std::process::Command;

use rtc_codegen_common::backend::{Backend as _, BuildMode, CodegenOptions, ObjectFile, Target};
use rtc_codegen_harness::elf::Object;
use rtc_codegen_llvm::{LlvmBackend, Lto, Profile, Runtime, tool};
use rtc_ir::parser::parse;
use rtc_ir::{Initializers, Program};
use rtc_llvm_sys::{Context, Llvm};

const TARGETS: [Target; 2] = [Target::X64, Target::Arm64];
/// `EM_X86_64` and `EM_AARCH64`.
const MACHINES: [u16; 2] = [62, 183];

/// `half` is small and throws, so LLVM puts it in `total`, which another module calls.
const LIBRARY: &str = r#"module "lib.ts"
file "lib.ts"
declare @out.ts#risky(i32) -> i32

fn @lib.ts#half(v0: i32) -> i32 span(lib.ts:3:1) {
block0:
    v1 = call @out.ts#risky(v0) span(lib.ts:4:10)
    return v1 span(lib.ts:4:3)
}

fn @lib.ts#total(v0: i32) -> i32 span(lib.ts:7:1) {
block0:
    v1 = call @lib.ts#half(v0) span(lib.ts:8:10)
    v2 = iadd.wrapping v1, v0 span(lib.ts:8:20)
    return v2 span(lib.ts:8:3)
}
"#;

const MAIN: &str = r#"module "main.ts"
file "main.ts"
global 0 @main.ts#count: i32
declare @lib.ts#total(i32) -> i32

fn @main.ts#@init() -> void span(main.ts:1:1) {
block0:
    v0 = load_global 0 span(main.ts:2:5)
    v1 = call @lib.ts#total(v0) span(main.ts:2:9)
    store_global 0, v1 span(main.ts:2:5)
    return span(main.ts:2:1)
}
"#;

fn program() -> Program {
    let modules = [LIBRARY, MAIN].map(|text| {
        let module = parse(text).unwrap_or_else(|error| panic!("{error:?}"));
        assert_eq!(rtc_ir::verify::verify(&module), Ok(()));
        module
    });
    let initializers = Initializers::Each(vec!["main.ts#@init".to_owned()]);
    Program { modules: modules.to_vec(), initializers, ..Program::default() }
}

fn compile(target: Target, workers: usize) -> Vec<ObjectFile> {
    compile_with(&LlvmBackend::default(), &program(), target, workers)
}

fn compile_with(backend: &LlvmBackend, program: &Program, target: Target, workers: usize) -> Vec<ObjectFile> {
    let workers = NonZeroUsize::new(workers).expect("a thread");
    let options = CodegenOptions { workers, ..CodegenOptions::new(target, BuildMode::Release) };
    let compiled = backend.compile_program(program, &options);
    compiled.unwrap_or_else(|error| panic!("{target:?}: {error}"))
}

#[test]
fn the_objects_are_the_same_with_any_number_of_threads() {
    for (target, machine) in TARGETS.into_iter().zip(MACHINES) {
        let objects = compile(target, 1);
        assert_eq!(compile(target, 4), objects, "{target:?}");
        assert!(objects.iter().all(|object| Object::read(&object.bytes).machine == machine));
    }
}

#[test]
fn a_function_that_was_inlined_keeps_its_place_and_those_of_its_calls() {
    let thin = LlvmBackend { lto: Lto::Thin, ..LlvmBackend::default() };
    for (target, backend) in
        TARGETS.into_iter().flat_map(|target| [(target, LlvmBackend::default()), (target, thin.clone())])
    {
        let objects = compile_with(&backend, &program(), target, 2);
        let functions: Vec<_> =
            objects.iter().flat_map(|object| object.lines.functions.iter().map(|f| (&object.lines.files, f))).collect();
        // Only what the start of the program calls is left when it is optimized as one: the rest is inside it.
        assert_eq!(functions.len(), if backend.lto == Lto::Thin { 3 } else { 1 }, "{target:?}: {functions:?}");
        let start = functions.iter().find(|(_, function)| function.symbol == "main.ts#@init");
        let (files, start) = start.unwrap_or_else(|| panic!("{target:?}: {functions:?}"));
        let row = start.rows.iter().find(|row| files[row.file as usize] == "lib.ts" && row.line == 4);
        let row = row.unwrap_or_else(|| panic!("{target:?}: the call in `half` has no row in {start:?}"));
        let mut around = Vec::new();
        let mut call = row.call;
        while let Some(at) = call.checked_sub(1) {
            let inlined = &start.inlined[at as usize];
            around.push((&*inlined.function, &*files[inlined.at.file as usize], inlined.at.line, inlined.at.column));
            call = inlined.at.call;
        }
        assert_eq!(around, [("lib.ts#half", "lib.ts", 8, 10), ("lib.ts#total", "main.ts", 2, 9)], "{target:?}");
    }
}

/// A runtime whose Rust was compiled with its lines. The first places of the program have the same numbers.
const RUNTIME: &str = r#"define void @helper(ptr %at) noinline !dbg !4 {
  store volatile i64 1, ptr %at, align 8, !dbg !5
  ret void, !dbg !6
}
!llvm.dbg.cu = !{!0}
!llvm.module.flags = !{!2}
!0 = distinct !DICompileUnit(language: DW_LANG_Rust, file: !1, isOptimized: true, runtimeVersion: 0, emissionKind: LineTablesOnly)
!1 = !DIFile(filename: "helper.rs", directory: "/")
!2 = !{i32 2, !"Debug Info Version", i32 3}
!3 = !DISubroutineType(types: !{})
!4 = distinct !DISubprogram(name: "helper", scope: !1, file: !1, line: 1, scopeLine: 1, type: !3, spFlags: DISPFlagDefinition, unit: !0)
!5 = !DILocation(line: 1, scope: !4)
!6 = !DILocation(line: 2, scope: !4)
"#;

#[test]
fn the_lines_of_the_runtime_are_not_places_of_the_program() {
    let context = Context::new(Llvm::load().expect("LLVM"));
    let bitcode = context.parse("helper", RUNTIME).unwrap_or_else(|error| panic!("{error}")).bitcode();
    let runtime = Some(Runtime { bitcode, needed: vec!["helper".to_owned()] });
    let backend = LlvmBackend { runtime, ..LlvmBackend::default() };
    for target in TARGETS {
        let objects = compile_with(&backend, &program(), target, 1);
        let has = |object: &ObjectFile| {
            Object::read(&object.bytes).symbols.iter().any(|s| s.name == "helper" && s.section != 0)
        };
        let is_there = objects.iter().any(has);
        assert!(is_there, "{target:?}: the runtime is in the program");
        let functions = objects.iter().flat_map(|object| &object.lines.functions);
        assert_eq!(functions.map(|function| &*function.symbol).collect::<Vec<_>>(), ["main.ts#@init"], "{target:?}");
    }
}

#[test]
fn the_places_of_llvm_are_not_in_the_objects() {
    for object in compile(Target::Arm64, 1).iter().filter(|object| object.name.starts_with("@unit")) {
        let has = |name: &[u8]| object.bytes.windows(name.len()).any(|bytes| bytes == name);
        assert!(has(b".debug_line"), "the names of the sections stay");
        let object = Object::read(&object.bytes);
        assert!(object.sections.iter().all(|section| !section.name.starts_with(".debug")), "{object:?}");
    }
}

#[test]
fn a_level_that_the_target_does_not_have_is_an_error() {
    for (target, cpu) in [(Target::X64, "z80"), (Target::Arm64, "x86-64-v3")] {
        let options = CodegenOptions { cpu: cpu.to_owned(), ..CodegenOptions::new(target, BuildMode::Release) };
        let error = LlvmBackend::default().compile_program(&program(), &options).expect_err("no such level");
        assert_eq!(error.message, format!("`{cpu}` is not a level of the target"));
    }
}

/// A function with two ways, one of them with a call.
const WAYS: &str = r#"module "main.ts"
file "main.ts"
global 0 @main.ts#count: i32
declare @out.ts#risky(i32) -> i32

fn @main.ts#@init() -> void span(main.ts:1:1) {
block0:
    v0 = load_global 0 span(main.ts:2:5)
    v1 = iconst.i32 5 span(main.ts:2:9)
    v2 = icmp.slt v0, v1 span(main.ts:2:9)
    branch v2, block1, block2 span(main.ts:2:9)
block1:
    v3 = call @out.ts#risky(v0) span(main.ts:3:5)
    jump block3(v3) span(main.ts:3:5)
block2:
    v4 = iadd.wrapping v0, v1 span(main.ts:4:5)
    jump block3(v4) span(main.ts:4:5)
block3(v5: i32):
    store_global 0, v5 span(main.ts:5:5)
    return span(main.ts:5:1)
}
"#;

/// The hash that LLVM gave to the blocks of the only function with two counters. The start of the program has one.
fn hash(objects: &[ObjectFile]) -> u64 {
    /// The size of what `__llvm_prf_data` has of a function, and where the hash and the number of counters are in it.
    const RECORD: usize = 64;
    const HASH: usize = 8;
    const COUNTERS: usize = 48;
    let sections = objects.iter().flat_map(|object| Object::read(&object.bytes).sections);
    let data: Vec<u8> =
        sections.filter(|section| section.name == "__llvm_prf_data").flat_map(|section| section.data).collect();
    let (records, rest) = data.as_chunks::<RECORD>();
    assert!(rest.is_empty(), "{} bytes", data.len());
    let found: Vec<u64> = records
        .iter()
        .filter(|record| record[COUNTERS..COUNTERS + 4] == 2_u32.to_le_bytes())
        .map(|record| u64::from_le_bytes(record[HASH..HASH + 8].try_into().expect("a number")))
        .collect();
    assert_eq!(found.len(), 1, "{records:?}");
    found[0]
}

#[test]
fn a_profile_changes_the_code_and_an_instrumented_program_writes_one() {
    let program = Program {
        modules: vec![parse(WAYS).unwrap_or_else(|error| panic!("{error:?}"))],
        initializers: Initializers::Each(vec!["main.ts#@init".to_owned()]),
        ..Program::default()
    };
    let backend = |profile: Profile| LlvmBackend { profile, ..LlvmBackend::default() };
    let compile = |profile: Profile| compile_with(&backend(profile), &program, Target::X64, 1);
    let counted = compile(Profile::Generate);
    let needs = |name: &[u8]| counted.iter().any(|object| object.bytes.windows(name.len()).any(|bytes| bytes == name));
    assert!(needs(b"__llvm_profile_runtime"), "the runtime of the profiles writes the counts");

    let folder = std::env::temp_dir().join(format!("rt-pgo-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let (text, path) = (folder.join("runs.proftext"), folder.join("runs.profdata"));
    // The way with the call never ran.
    let counts = format!(":ir\nmain.ts::{{init}}\n{}\n2\n0\n100000\n\n", hash(&counted));
    std::fs::write(&text, counts).expect("the counts");
    let mut merge = Command::new(tool("llvm-profdata").expect("the tools of LLVM of the toolchain"));
    let ran = merge.args(["merge", "-o"]).args([&path, &text]).output().expect("llvm-profdata");
    assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
    let content = std::fs::read(&path).expect("a profile");
    let guided = backend(Profile::Use { path, content });
    let used = compile_with(&guided, &program, Target::X64, 1);
    std::fs::remove_dir_all(&folder).expect("removed");
    let (found, all) = guided.matches.counts();
    assert!(
        found == 1 && all > 1,
        "the profile has the only function of the module, and not those of the start: {found} of {all}"
    );
    assert!(used != compile(Profile::None), "the profile changes nothing");
}

#[test]
fn a_function_counts_its_runs_in_one_place() {
    /// Where the number of counters of a function is in its record of `__llvm_prf_data`, and how long a record is.
    const COUNTERS: usize = 48;
    const RECORD: usize = 64;
    for lto in [Lto::Full, Lto::Thin] {
        let backend = LlvmBackend { lto, profile: Profile::Generate, ..LlvmBackend::default() };
        let objects = compile_with(&backend, &program(), Target::X64, 1);
        let section = |name: &str| -> Vec<u8> {
            let sections = objects.iter().flat_map(|object| Object::read(&object.bytes).sections);
            sections.filter(|section| section.name == name).flat_map(|section| section.data).collect()
        };
        let data = section("__llvm_prf_data");
        let counters: u32 = data
            .as_chunks::<RECORD>()
            .0
            .iter()
            .map(|record| u32::from_le_bytes(record[COUNTERS..COUNTERS + 4].try_into().expect("a number")))
            .sum();
        assert!(counters >= 3, "{lto:?}: {counters}");
        assert_eq!(section("__llvm_prf_cnts").len(), counters as usize * 8, "{lto:?}: all of them have a record");
    }
}

#[test]
fn a_build_for_this_machine_says_which_one_it_is() {
    let of = |cpu: &str| {
        let options = CodegenOptions { cpu: cpu.to_owned(), ..CodegenOptions::new(Target::X64, BuildMode::Release) };
        LlvmBackend::default().processor(&options)
    };
    assert_eq!([of("baseline"), of("x86-64-v3")], ["", ""]);
    assert!(!of("native").is_empty());
}
