//! `error.stack` in compiled code: the frames, the causes and what a full stack adds.

use std::ptr::NonNull;

use rt_abi::dynamic::{Unknown, UnknownField};
use rt_abi::entry::{rt_error_set_stack_limit, rt_error_stack, rt_error_stack_limit};
use rt_abi::error::{ErrorObject, out_of_memory};
use rt_abi::{string_object, trace};
use rt_gc::{CollectKind, Heap};
use rtc_codegen_common::backend::{Backend as _, BuildMode, CodegenOptions, Target};
use rtc_codegen_cranelift::Cranelift;
use rtc_codegen_harness::Program;

const HOST: Target = if cfg!(target_arch = "x86_64") { Target::X64 } else { Target::Arm64 };

const APP: &str = r#"module "src/app.ts"
file "src/app.ts"
runtime rt_tdz_fail(str) -> void safepoint
declare @"rt:array/map.ts#map"(i64) -> void

fn @src/app.ts#fail() -> void span(src/app.ts:3:1) {
block0:
    v0 = strconst "x"
    call_runtime rt_tdz_fail(v0) span(src/app.ts:4:12)
    unreachable
}

fn @src/app.ts#Job.run.@arrow(v0: i64) -> void span(src/app.ts:10:3) {
block0:
    call @src/app.ts#fail() span(src/app.ts:11:20)
    return
}

fn @src/app.ts#Job.run.@arrow.@value(v0: i64) -> void span(src/app.ts:10:3) {
block0:
    call @src/app.ts#Job.run.@arrow(v0)
    return
}

fn @src/app.ts#GET() -> ptr span(src/app.ts:20:1) {
block0:
    v0 = iconst.i64 0
    call @"rt:array/map.ts#map"(v0) unwind block1 span(src/app.ts:21:8)
    unreachable
block1(v1: ptr):
    return v1
}

fn @src/app.ts#inlining() -> ptr span(src/app.ts:40:1) {
    inlined @src/app.ts#outer span(src/app.ts:50:1) at(src/app.ts:41:5)
    inlined @"rt:array/map.ts#map" span(src/app.ts:51:1) at(src/app.ts:52:3 in 1)
    inlined @src/app.ts#outer.@arrow span(src/app.ts:53:1) at(src/app.ts:54:7 in 2)
block0:
    v0 = strconst "x"
    call_runtime rt_tdz_fail(v0) unwind block1 span(55:9 in 3)
    unreachable
block1(v1: ptr):
    return v1
}

fn @src/app.ts#deep(v0: i64) -> ptr span(src/app.ts:30:1) {
block0:
    v1 = iconst.i64 0
    v2 = icmp.eq v0, v1
    branch v2, block1, block2
block1:
    v3 = call @src/app.ts#GET() span(src/app.ts:31:1)
    return v3
block2:
    v4 = iconst.i64 1
    v5 = isub.wrapping v0, v4
    v6 = call @src/app.ts#deep(v5) span(src/app.ts:32:9)
    return v6
}
"#;

const STANDARD: &str = r#"module "rt:array/map.ts"
file "rt:array/map.ts"
runtime rt_div_zero_fail() -> void safepoint
declare @src/app.ts#Job.run.@arrow.@value(i64) -> void

fn @"rt:array/map.ts#map"(v0: i64) -> void span("rt:array/map.ts":5:1) {
block0:
    call @src/app.ts#Job.run.@arrow.@value(v0) span("rt:array/map.ts":6:7)
    return
}

fn @"rt:array/map.ts#divide"() -> void span("rt:array/map.ts":8:1) {
block0:
    call_runtime rt_div_zero_fail() span("rt:array/map.ts":9:3)
    unreachable
}

fn @"rt:array/map.ts#outer"() -> ptr span("rt:array/map.ts":12:1) {
block0:
    call @"rt:array/map.ts#divide"() unwind block1 span("rt:array/map.ts":13:3)
    unreachable
block1(v1: ptr):
    return v1
}
"#;

const HEADER: &str = "ReferenceError: Cannot access 'x' before initialization";
const FRAMES: &str = "
    at fail (src/app.ts:4:12)
    at <anonymous> (src/app.ts:11:20)
    at GET (src/app.ts:21:8)";

struct App(Program);

impl App {
    fn load() -> Self {
        let modules = [APP, STANDARD].map(|text| rtc_ir::parser::parse(text).expect("the IR")).to_vec();
        for module in &modules {
            assert_eq!(rtc_ir::verify::verify(module), Ok(()));
        }
        let program = rtc_ir::Program { modules, ..rtc_ir::Program::default() };
        let objects = Cranelift.compile_program(&program, &CodegenOptions::new(HOST, BuildMode::Release));
        let objects = objects.unwrap_or_else(|error| panic!("{error}"));
        let files: Vec<&[u8]> = objects.iter().map(|object| &*object.bytes).collect();
        Self(Program::load(&files))
    }

    /// The error that a function gives, called with a number that it may not look at.
    fn error(&self, name: &str, argument: i64) -> NonNull<u8> {
        // SAFETY: the functions the tests name take a number or nothing and give an error.
        let function =
            unsafe { std::mem::transmute::<*const (), extern "C-unwind" fn(i64) -> *mut u8>(self.0.function(name)) };
        NonNull::new(function(argument)).expect("an error")
    }

    fn get(&self) -> NonNull<u8> {
        self.error("src/app.ts::GET", 0)
    }
}

fn stack(error: NonNull<u8>) -> String {
    // SAFETY: a live error, whose stack is a string.
    unsafe {
        let string = NonNull::new(rt_error_stack(error.as_ptr())).expect("a string");
        String::from_utf8(string_object::bytes(string).to_vec()).expect("a text")
    }
}

/// Makes `cause` the cause of `error`; both are new and in the heap.
fn set_cause(error: NonNull<u8>, cause: NonNull<u8>) {
    // SAFETY: two live errors.
    unsafe { (*error.cast::<ErrorObject>().as_ptr()).cause = UnknownField::new(Unknown::object(cause)) };
}

#[test]
fn a_stack_has_the_names_and_the_places_of_typescript() {
    let app = App::load();
    app.0.run(|| {
        frames(&app);
        limits(&app);
        causes(&app);
        full(&app);
    });
}

fn frames(app: &App) {
    let error = Heap::root(app.get());
    assert_eq!(stack(error.object()), format!("{HEADER}{FRAMES}"));
    // It is the same string from then on, also after a collection.
    // SAFETY: a live error.
    let again = || unsafe { rt_error_stack(error.object().as_ptr()) };
    let first = again();
    Heap::collect(CollectKind::Major);
    assert_eq!(again(), first);
    assert_eq!(stack(error.object()), format!("{HEADER}{FRAMES}"));
    // The function of the standard library that throws is in the stack, and the one that calls it is not.
    let thrown = app.error("rt:array/map.ts::outer", 0);
    assert_eq!(stack(thrown), "RangeError: Division by zero\n    at divide (rt:array/map.ts:9:3)");
    assert_eq!(stack(out_of_memory()), "RangeError: The core has no memory");
}

fn limits(app: &App) {
    let lines = |depth| stack(app.error("src/app.ts::deep", depth)).lines().count() - 1;
    assert_eq!((rt_error_stack_limit(), lines(3)), (32, 7));
    // An inlined call is a frame as the others, and counts for the limit.
    let inlined = |app: &App| stack(app.error("src/app.ts::inlining", 0));
    let four = "\n    at <anonymous> (src/app.ts:55:9)\n    at map (src/app.ts:54:7)\n    at outer (src/app.ts:52:3)";
    assert_eq!(inlined(app), format!("{HEADER}{four}\n    at inlining (src/app.ts:41:5)"));
    // Two of the 32 frames are not shown.
    assert_eq!(lines(100), 30);
    rt_error_set_stack_limit(3);
    assert_eq!(inlined(app), format!("{HEADER}{four}"));
    rt_error_set_stack_limit(1);
    assert_eq!(stack(app.get()), format!("{HEADER}\n    at fail (src/app.ts:4:12)"));
    for none in [0, -1] {
        rt_error_set_stack_limit(none);
        assert_eq!((stack(app.get()), rt_error_stack_limit()), (HEADER.to_owned(), 0));
    }
    rt_error_set_stack_limit(1000);
    assert_eq!(lines(500), 504);
    rt_error_set_stack_limit(32);
}

fn causes(app: &App) {
    let block = format!("{HEADER}{FRAMES}");
    let errors: Vec<_> = (0..12).map(|_| Heap::root(app.get())).collect();
    for pair in errors.windows(2) {
        set_cause(pair[0].object(), pair[1].object());
    }
    let chain = |levels: usize| vec![&*block; levels].join("\nCaused by: ");
    assert_eq!(stack(errors[10].object()), chain(2));
    // Its cause has its text already, and there are 8 of them at most in any order.
    assert_eq!(stack(errors[5].object()), chain(7));
    assert_eq!(stack(errors[0].object()), chain(9));
    // An error may be its own cause.
    let error = app.get();
    set_cause(error, error);
    assert_eq!(stack(error), chain(9));
}

fn full(app: &App) {
    trace::set_full(true);
    let text = stack(app.get());
    trace::set_full(false);
    let expected = format!(
        "{HEADER}
    at <native>
    at fail (src/app.ts:4:12)
    at <anonymous> (src/app.ts:11:20)
    at <anonymous> (src/app.ts:10:3)
    at map (rt:array/map.ts:6:7)
    at GET (src/app.ts:21:8)
    at <native>"
    );
    assert_eq!(text, expected);
}
