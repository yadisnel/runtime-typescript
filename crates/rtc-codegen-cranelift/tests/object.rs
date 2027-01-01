//! What the objects have, on both architectures: the code of each function starts with its frame, `debugger` stops only
//! where it should, the tables are in their sections, and the bytes depend only on the IR and the options.

use std::fmt::Write as _;
use std::num::NonZeroUsize;

use rtc_codegen_common::backend::{Backend as _, BuildMode, CodegenError, CodegenOptions, ObjectFile, Target};
use rtc_codegen_common::rt_lines::Row;
use rtc_codegen_cranelift::{Cranelift, clif, write_clif};
use rtc_codegen_harness::elf::Object;
use rtc_ir::parser::parse;
use rtc_ir::{Module, Program};

const TARGETS: [Target; 2] = [Target::X64, Target::Arm64];
/// `EM_X86_64` and `EM_AARCH64`.
const MACHINES: [u16; 2] = [62, 183];
/// `push rbp; mov rbp, rsp`.
const FRAME_X64: [u8; 4] = [0x55, 0x48, 0x89, 0xE5];
/// `stp x29, x30, [sp, #-16]!; mov x29, sp`.
const FRAME_ARM64: [u8; 8] = [0xFD, 0x7B, 0xBF, 0xA9, 0xFD, 0x03, 0x00, 0x91];
/// `int3`.
const TRAP_X64: u8 = 0xCC;
/// `movz x8, #130`, the number of `tkill`, with which the thread sends itself the signal of a breakpoint.
const TRAP_ARM64: [u8; 4] = 0xD280_1048_u32.to_le_bytes();

const MODULE: &str = r#"module "m.ts"
file "m.ts"
shape 0 Animal vtable 0 { age: i32 }
shape 1 Dog extends 0 vtable 1 { age: i32, name: str }
vtable 0 { sound(struct<0>) -> str = @sound }
vtable 1 extends 0 { sound(struct<0>) -> str = @sound }
global 0 @count: i32
global 1 @held: str
declare @other.ts#risky(i32) -> i32

fn @sound(v0: struct<0>) -> str span(m.ts:3:1) {
block0:
    v1 = strconst "sound"
    return v1
}

fn @leaf(v0: f64, v1: f64) -> f64 span(m.ts:5:1) {
block0:
    v2 = fadd v0, v1
    return v2
}

fn @stops() -> void span(m.ts:7:1) {
block0:
    breakpoint
    return
}

fn @catches(v0: i32) -> i32 span(m.ts:9:1) {
block0:
    v1 = call @other.ts#risky(v0) unwind block1 span(m.ts:10:5)
    store_global 0, v1 span(m.ts:11:5)
    return v1
block1(v2: ptr):
    v3 = iconst.i32 0 span(m.ts:13:5)
    return v3
}
"#;

fn module(text: &str) -> Module {
    let module = parse(text).unwrap_or_else(|error| panic!("{error:?}"));
    assert_eq!(rtc_ir::verify::verify(&module), Ok(()));
    module
}

fn compile(text: &str, options: &CodegenOptions) -> Result<ObjectFile, CodegenError> {
    Cranelift.compile_module(&module(text), options)
}

fn object(target: Target, mode: BuildMode) -> Object {
    let file = compile(MODULE, &CodegenOptions::new(target, mode)).expect("the module compiles");
    Object::read(&file.bytes)
}

/// The code of a function.
fn code<'a>(object: &'a Object, function: &str) -> &'a [u8] {
    &object.section_of(function).unwrap_or_else(|| panic!("there is no {function}")).data
}

/// `sub rsp, 4096`.
const PROBE_X64: [u8; 7] = [0x48, 0x81, 0xEC, 0, 0x10, 0, 0];
/// `sub sp, sp, #1, lsl #12`.
const PROBE_ARM64: [u8; 4] = [0xFF, 0x07, 0x40, 0xD1];

/// A function that keeps `count` numbers across its calls, each in eight bytes of its frame.
fn keeps(count: usize) -> String {
    let mut text = "module \"m.ts\"\nfile \"m.ts\"\ndeclare @other.ts#next() -> i64\n\n\
        fn @keeps() -> i64 span(m.ts:3:1) {\nblock0:\n"
        .to_owned();
    for value in 0..count {
        let _ = writeln!(text, "    v{value} = call @other.ts#next()");
    }
    let mut sum = 0;
    for value in 1..count {
        let to = count + value;
        let _ = writeln!(text, "    v{to} = iadd.wrapping v{sum}, v{value}");
        sum = to;
    }
    let _ = writeln!(text, "    return v{sum}\n}}");
    text
}

/// An overflow has to find the guard page, which has 4 KiB.
#[test]
fn a_frame_of_several_pages_touches_each_of_them() {
    for (target, probe) in [(Target::X64, &PROBE_X64[..]), (Target::Arm64, &PROBE_ARM64[..])] {
        let probes = |count: usize| {
            let file = compile(&keeps(count), &CodegenOptions::new(target, BuildMode::Release)).expect("it compiles");
            let object = Object::read(&file.bytes);
            code(&object, "keeps").windows(probe.len()).filter(|bytes| *bytes == probe).count()
        };
        assert_eq!(probes(100), 0, "{target:?}");
        assert!(probes(1100) >= 2, "{target:?}");
    }
}

#[test]
fn every_function_has_a_frame() {
    for (target, machine) in TARGETS.into_iter().zip(MACHINES) {
        let object = object(target, BuildMode::Release);
        assert_eq!(object.machine, machine);
        for function in ["sound", "leaf", "stops", "catches"] {
            let frame: &[u8] = if target == Target::X64 { &FRAME_X64 } else { &FRAME_ARM64 };
            assert!(code(&object, function).starts_with(frame), "{function} on {target:?}");
        }
    }
}

#[test]
fn debugger_stops_only_outside_release() {
    for (mode, stops) in [(BuildMode::Development, true), (BuildMode::Test, true), (BuildMode::Release, false)] {
        let [x64, arm64] = TARGETS.map(|target| object(target, mode));
        assert_eq!(code(&x64, "stops").contains(&TRAP_X64), stops, "{mode:?}");
        let (words, _) = code(&arm64, "stops").as_chunks::<4>();
        assert_eq!(words.contains(&TRAP_ARM64), stops, "{mode:?}");
        for object in [x64, arm64] {
            let asks = object.symbols.iter().any(|symbol| symbol.name == "rt_debugger_attached");
            assert_eq!(asks, stops, "it asks for the debugger first: {mode:?}");
        }
    }
}

#[test]
fn the_tables_are_in_their_sections() {
    for target in TARGETS {
        let object = object(target, BuildMode::Development);
        let sections = |name: &str| object.sections.iter().filter(|s| s.name.starts_with(name)).collect::<Vec<_>>();
        let [frames] = sections(".eh_frame")[..] else { panic!("one table of frames") };
        let names: Vec<&str> = frames.relocations.iter().map(|r| &*object.symbols[r.symbol].name).collect();
        // Two kinds of functions, and only those of one name the personality.
        assert_eq!(names.iter().filter(|name| **name == "rt_personality").count(), 1);
        for function in ["sound", "leaf", "stops", "catches"] {
            assert!(names.contains(&function), "{function} on {target:?}");
        }
        let [exceptions] = sections(".gcc_except_table")[..] else { panic!("only one function catches") };
        assert!(exceptions.relocations.is_empty());
        let count = object.section_of("count").expect("a module binding");
        assert!(count.tls);
        assert_eq!((count.data.len(), count.align), (4, 4));
        assert_eq!(object.section_of("held").map(|s| (s.data.len(), s.align)), Some((8, 8)));
        assert!(sections(".rodata").iter().any(|s| s.data.windows(5).any(|bytes| bytes == b"sound")));
        let undefined = |name: &str| object.symbols.iter().any(|s| s.name == name && s.section == 0);
        assert!(undefined("other.ts::risky") && undefined("rt_catch"));
    }
}

#[test]
fn the_lines_follow_the_code() {
    for target in TARGETS {
        let file = compile(MODULE, &CodegenOptions::new(target, BuildMode::Development)).expect("the module compiles");
        assert_eq!(file.name, "m.ts");
        assert_eq!(file.lines.files, ["m.ts"]);
        let object = Object::read(&file.bytes);
        for function in &file.lines.functions {
            assert!(function.size as usize <= code(&object, &function.symbol).len());
            assert!(function.rows.is_sorted_by(|a, b| a.offset < b.offset));
            assert!(function.rows.iter().all(|row| row.offset < function.size));
        }
        let catches = file.lines.functions.iter().find(|f| f.symbol == "catches").expect("its lines");
        assert_eq!(catches.rows.first(), Some(&Row { offset: 0, file: 0, line: 9, column: 1, call: 0 }));
        for line in [10, 11, 13] {
            assert!(catches.rows.iter().any(|row| row.line == line), "the line {line} on {target:?}");
        }
    }
}

#[test]
fn the_program_object_has_the_function_that_answers_a_request() {
    for (handler, expected) in [(Some("stops"), vec!["stops"]), (None, vec![])] {
        let handler = handler.map(str::to_owned);
        let program = Program { modules: vec![module(MODULE)], handler, ..Program::default() };
        for target in TARGETS {
            let options = CodegenOptions::new(target, BuildMode::Release);
            let objects = Cranelift.compile_program(&program, &options).expect("the program compiles");
            let object = Object::read(&objects[1].bytes);
            let section = object.section_of("rt_program_handler").expect("its constant");
            let named: Vec<&str> = section.relocations.iter().map(|r| &*object.symbols[r.symbol].name).collect();
            assert_eq!((section.data.len(), named), (8, expected.clone()), "{target:?}");
        }
    }
}

#[test]
fn the_program_object_has_the_settings_as_a_c_string() {
    for (settings, expected) in [("server.port=80\n", &b"server.port=80\n\0"[..]), ("", b"\0")] {
        let settings = settings.to_owned();
        let program = Program { modules: vec![module(MODULE)], settings, ..Program::default() };
        for target in TARGETS {
            let options = CodegenOptions::new(target, BuildMode::Release);
            let objects = Cranelift.compile_program(&program, &options).expect("the program compiles");
            let object = Object::read(&objects[1].bytes);
            let section = object.section_of("rt_program_settings").expect("its constant");
            assert_eq!(section.data, expected, "{target:?}");
        }
    }
}

#[test]
fn the_settings_have_the_names_of_the_types_when_the_program_shows_its_heap() {
    let of = |settings: &str| {
        let program = Program { modules: vec![module(MODULE)], settings: settings.to_owned(), ..Program::default() };
        let options = CodegenOptions::new(TARGETS[0], BuildMode::Release);
        let objects = Cranelift.compile_program(&program, &options).expect("the program compiles");
        let object = Object::read(&objects[1].bytes);
        let section = object.section_of("rt_program_settings").expect("its constant");
        String::from_utf8(section.data.clone()).expect("a text")
    };
    let shown = of("observability.profiling=true\n");
    for name in ["=Animal{i32}\n", "=Dog{i32,str}\n"] {
        assert!(shown.contains(name), "no {name:?} in {shown:?}");
    }
    assert!(shown.starts_with("observability.profiling=true\ntype.") && shown.ends_with("\n\0"), "{shown:?}");
    assert_eq!(of("observability.profiling=false\n"), "observability.profiling=false\n\0");
}

#[test]
fn the_program_object_has_the_types() {
    let program = Program { modules: vec![module(MODULE)], ..Program::default() };
    for target in TARGETS {
        let options = CodegenOptions::new(target, BuildMode::Development);
        let objects = Cranelift.compile_program(&program, &options).expect("the program compiles");
        let [_, types, lines] = &objects[..] else { panic!("three objects") };
        assert_eq!((&*types.name, &*lines.name), ("@program", "@lines"));
        let object = Object::read(&types.bytes);
        assert_eq!(object.section_of("rt_program_types").map(|s| &*s.name), Some(".rt_types"));
        for name in ["rt.type.Animal{i32}", "rt.type.Dog{i32,str}", "rt_program_init", "rt_program_roots"] {
            assert!(object.section_of(name).is_some(), "{name} on {target:?}");
        }
        let vtable = object.section_of("rt.vtable.Dog{i32,str}").expect("a vtable");
        let names: Vec<&str> = vtable.relocations.iter().map(|r| &*object.symbols[r.symbol].name).collect();
        assert_eq!(names, ["sound", "rt.vtable.Animal{i32}"]);
    }
}

#[test]
fn the_table_of_lines_has_the_distance_to_each_function() {
    let program = Program { modules: vec![module(MODULE)], ..Program::default() };
    for (target, relative) in TARGETS.into_iter().zip([2, 261]) {
        let options = CodegenOptions::new(target, BuildMode::Release);
        let objects = Cranelift.compile_program(&program, &options).expect("the program compiles");
        let lines = Object::read(&objects[2].bytes);
        let table = lines.section_of("rt_program_lines").expect("the table");
        assert_eq!(&*table.name, ".rt_lines");
        let functions = objects[0].lines.functions.iter().map(|f| f.symbol.replacen('#', "::", 1));
        let named = table.relocations.iter().map(|r| lines.symbols[r.symbol].name.clone());
        assert!(functions.eq(named), "{target:?}");
        for relocation in &table.relocations {
            assert_eq!(relocation.kind, relative);
            assert_eq!(relocation.addend, i64::try_from(relocation.offset).expect("an offset"));
        }
    }
}

#[test]
fn two_modules_that_disagree_about_a_class_are_an_error() {
    let other = "module \"n.ts\"\nfile \"n.ts\"\nshape 0 Animal { age: i32 }\n\n\
        fn @made() -> struct<0> span(n.ts:1:1) {\nblock0:\n    v0 = alloc_heap struct<0>\n    return v0\n}\n";
    let program = Program { modules: vec![module(MODULE), module(other)], ..Program::default() };
    let options = CodegenOptions::new(Target::X64, BuildMode::Development);
    let error = Cranelift.compile_program(&program, &options).map(|objects| objects.len()).expect_err("one class");
    assert_eq!(error.place, "@program");
    assert!(error.message.contains("Animal"), "{error}");
}

#[test]
fn the_level_of_the_machine_is_an_option() {
    let with = |target, cpu: &str| {
        let options = CodegenOptions { cpu: cpu.to_owned(), ..CodegenOptions::new(target, BuildMode::Release) };
        compile(MODULE, &options).map(|file| code(&Object::read(&file.bytes), "leaf").to_vec())
    };
    // `addsd` takes two operands and `vaddsd`, of AVX, starts with a VEX prefix.
    let vex = |code: &[u8]| code.contains(&0xC5);
    assert!(!vex(&with(Target::X64, "baseline").expect("the baseline")));
    assert!(vex(&with(Target::X64, "x86-64-v3").expect("a level")));
    let (host, other) =
        if cfg!(target_arch = "x86_64") { (Target::X64, Target::Arm64) } else { (Target::Arm64, Target::X64) };
    with(host, "native").expect("the level of this machine");
    let processor = |cpu: &str| {
        Cranelift.processor(&CodegenOptions { cpu: cpu.to_owned(), ..CodegenOptions::new(host, BuildMode::Release) })
    };
    assert_eq!(processor("baseline"), "", "its code is for any machine");
    assert!(!processor("native").is_empty(), "its code is only for machines like this one");
    for (target, cpu) in [(other, "native"), (Target::X64, "x86-64-v9"), (Target::Arm64, "x86-64-v3")] {
        let error = with(target, cpu).expect_err("a level the target does not have");
        assert_eq!(error.place, "build.cpu");
        assert!(error.message.contains(cpu), "{error}");
    }
}

#[test]
fn the_bytes_depend_only_on_the_program_and_the_options() {
    const MODULES: usize = 12;
    let named = |n: usize| {
        let names = ["m.ts", "sound", "leaf", "stops", "catches", "count", "held"];
        names.into_iter().fold(MODULE.to_owned(), |text, name| {
            let text = text.replace(&format!("@{name}"), &format!("@{name}{n}"));
            text.replace(&format!("module \"{name}\""), &format!("module \"{n}{name}\""))
        })
    };
    let program = Program { modules: (0..MODULES).map(|n| module(&named(n))).collect(), ..Program::default() };
    // Each copy of a method has its name, so the modules would disagree about the vtables.
    let program = Program {
        modules: program
            .modules
            .into_iter()
            .map(|m| Module { vtables: Vec::new(), shapes: plain(m.shapes), ..m })
            .collect(),
        ..program
    };
    for target in TARGETS {
        let compile = |workers| {
            let workers = NonZeroUsize::new(workers).expect("some workers");
            let options = CodegenOptions { workers, ..CodegenOptions::new(target, BuildMode::Development) };
            Cranelift.compile_program(&program, &options).expect("the program compiles")
        };
        let first = compile(1);
        assert_eq!(first.len(), MODULES + 2);
        for workers in [1, 3, 32] {
            assert!(compile(workers) == first, "{workers} workers on {target:?}");
        }
    }
}

fn plain(shapes: Vec<rtc_ir::Shape>) -> Vec<rtc_ir::Shape> {
    shapes.into_iter().map(|shape| rtc_ir::Shape { vtable: None, ..shape }).collect()
}

#[test]
fn a_function_of_ten_thousand_blocks_compiles() {
    const BLOCKS: usize = 10_500;
    let mut text = "module \"t.ts\"\nfile \"t.ts\"\n\nfn @table(v0: i32) -> i32 span(t.ts:1:1) {\nblock0:\n".to_owned();
    let cases: Vec<String> = (1..BLOCKS).map(|n| format!("{n}: block{n}")).collect();
    let _ = writeln!(text, "    switch v0, block{BLOCKS} [{}]", cases.join(", "));
    for n in 1..=BLOCKS {
        let _ = writeln!(text, "block{n}:\n    v{n} = iconst.i32 {}\n    return v{n}", n * 7);
    }
    text.push_str("}\n");
    for target in TARGETS {
        let file = compile(&text, &CodegenOptions::new(target, BuildMode::Development)).expect("it compiles");
        assert_eq!(file.lines.functions.len(), 1);
    }
}

#[test]
fn an_async_function_needs_its_state_machine_first() {
    let text = "module \"a.ts\"\nfile \"a.ts\"\n\n\
        fn @wait(v0: promise<i32>) -> promise<i32> async.heap.heap span(a.ts:1:1) {\nblock0:\n    suspend v0, block1\n\
        block1(v1: i32):\n    return v1\n}\n";
    let error = compile(text, &CodegenOptions::new(Target::X64, BuildMode::Development)).expect_err("a suspension");
    assert_eq!(error.place, "wait");
}

#[test]
fn the_cranelift_ir_goes_to_a_file_per_module() {
    let options = CodegenOptions::new(Target::Arm64, BuildMode::Development);
    let functions = clif(&module(MODULE), &options).expect("the module compiles");
    let names: Vec<&str> = functions.iter().map(|f| &*f.function).collect();
    assert_eq!(names, ["sound", "leaf", "stops", "catches"]);
    assert!(functions[1].text.contains("fadd") && functions[3].text.contains("try_call"));
    let dir = std::env::temp_dir().join(format!("rt-clif-{}", std::process::id())).join("clif");
    let path = write_clif(&dir, "src/a%b.ts", &functions).expect("the file is written");
    let text = std::fs::read_to_string(&path).expect("the file");
    std::fs::remove_dir_all(dir.parent().expect("its folder")).expect("the folder is removed");
    assert_eq!(path, dir.join("src%2Fa%25b.ts.clif"));
    assert!(text.starts_with("; @sound\nfunction") && text.contains("\n; @catches\nfunction"), "{text}");
}
