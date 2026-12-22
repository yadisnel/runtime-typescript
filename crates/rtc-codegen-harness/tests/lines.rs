//! `.rt_lines` round trip (017 T006): the places that the back end gives to the code of a program are the ones that the
//! runtime finds at its addresses.

use rt_abi::backtrace::note;
use rt_abi::symbolize::{locate, locate_in_signal};
use rtc_codegen_common::backend::{Backend as _, BuildMode, CodegenOptions, Target};
use rtc_codegen_common::names::frame;
use rtc_codegen_cranelift::Cranelift;
use rtc_codegen_harness::Program;

const HOST: Target = if cfg!(target_arch = "x86_64") { Target::X64 } else { Target::Arm64 };

const MODULES: [&str; 2] = [
    r#"module "src/a.ts"
file "src/a.ts"
file "rt:array/map.ts"
declare @src/b.ts#step(i64) -> i64

fn @src/a.ts#Job.run(v0: i64) -> i64 span(src/a.ts:10:3) {
block0:
    v1 = call @src/b.ts#step(v0) span(src/a.ts:11:20)
    v2 = call @src/b.ts#step(v1) span("rt:array/map.ts":300:7)
    v3 = iadd.wrapping v1, v2 span(src/a.ts:9:1)
    return v3
}

fn @src/a.ts#Job.run.@arrow(v0: i64) -> i64 span(src/a.ts:12:5) {
block0:
    v1 = call @src/a.ts#Job.run(v0) span(src/a.ts:12:9)
    return v1
}
"#,
    r#"module "src/b.ts"
file "src/b.ts"

fn @src/b.ts#step(v0: i64) -> i64 span(src/b.ts:1:8) {
block0:
    v1 = iconst.i64 1 span(src/b.ts:2:10)
    v2 = iadd.wrapping v0, v1 span(src/b.ts:2:12)
    return v2
}

fn @src/b.ts#step.@value(v0: ptr, v1: i64) -> i64 span(src/b.ts:1:8) {
block0:
    v2 = call @src/b.ts#step(v1)
    return v2
}
"#,
];

#[test]
fn an_address_has_the_place_the_back_end_gave_it() {
    let modules = MODULES.map(|text| rtc_ir::parser::parse(text).expect("the IR")).to_vec();
    let program = rtc_ir::Program { modules, ..rtc_ir::Program::default() };
    let objects = Cranelift.compile_program(&program, &CodegenOptions::new(HOST, BuildMode::Development));
    let objects = objects.unwrap_or_else(|error| panic!("{error}"));
    let files: Vec<&[u8]> = objects.iter().map(|object| &*object.bytes).collect();
    let program = Program::load(&files);

    let mut places = Vec::new();
    for fragment in objects.iter().map(|object| &object.lines) {
        for function in &fragment.functions {
            let start = program.function(&rtc_codegen_common::names::symbol(&function.symbol)).addr();
            let frame = frame(&function.symbol);
            for offset in 0..function.size {
                let row = function.rows.iter().rev().find(|row| row.offset <= offset).expect("a row");
                let mut frames = locate(start + offset as usize).expect("a place");
                let in_signal = locate_in_signal(start + offset as usize).expect("a place");
                assert!(in_signal.eq(frames.clone()));
                let last = frames.clone().last().expect("a frame");
                assert_eq!((last.function, last.hidden), (&*frame.text, frame.hidden));
                let found = frames.next().expect("a frame");
                let file = &*fragment.files[row.file as usize];
                assert_eq!((found.file, found.line, found.column), (file, row.line, row.column));
                assert_eq!(found.is_standard(), file.starts_with("rt:"));
                places.push((found.line, found.column));
            }
            // The code of a function is followed by the one of another or by nothing.
            let after = locate(start + function.size as usize).and_then(Iterator::last);
            let after = after.map(|place| (place.function, place.hidden));
            assert_ne!(after, Some((&*frame.text, frame.hidden)));
        }
    }
    for place in [(11, 20), (300, 7), (9, 1), (12, 9), (2, 12)] {
        assert!(places.contains(&place), "{place:?}");
    }
    let mut text = String::new();
    note(program.function("src/a.ts::Job.run").addr(), &mut |piece| text.push_str(piece));
    note(0, &mut |piece| text.push_str(piece));
    assert_eq!(text, " (Job.run src/a.ts:10:3)");
    assert!(locate_in_signal(0).is_none());
    assert!(locate(an_address_has_the_place_the_back_end_gave_it as *const () as usize).is_none());
}
