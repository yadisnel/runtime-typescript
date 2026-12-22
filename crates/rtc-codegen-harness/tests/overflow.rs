//! A recursion without end in compiled code (005 T016, FR-018): it throws a `RangeError` that the program catches, and
//! the thread goes on.

use std::ptr::NonNull;

use rt_abi::entry::{rt_error_stack, rt_error_stack_limit};
use rt_abi::string_object;
use rtc_codegen_common::backend::{Backend as _, BuildMode, CodegenOptions, Target};
use rtc_codegen_cranelift::Cranelift;
use rtc_codegen_harness::Program;
use rtc_lower::stack_check;

const HOST: Target = if cfg!(target_arch = "x86_64") { Target::X64 } else { Target::Arm64 };
const STACK: usize = 1 << 20;

const APP: &str = r#"module "src/app.ts"
file "src/app.ts"

fn @src/app.ts#sum(v0: i64) -> i64 span(src/app.ts:1:1) {
block0:
    v1 = iconst.i64 0
    v2 = icmp.eq v0, v1
    branch v2, block1, block2
block1:
    return v0
block2:
    v3 = iconst.i64 1
    v4 = isub.wrapping v0, v3
    v5 = call @src/app.ts#sum(v4) span(src/app.ts:2:10)
    v6 = iadd.wrapping v5, v0
    return v6
}

fn @src/app.ts#caught(v0: i64, v1: ptr) -> ptr span(src/app.ts:5:1) {
block0:
    v2 = call @src/app.ts#sum(v0) unwind block1 span(src/app.ts:6:3)
    return v1
block1(v3: ptr):
    return v3
}
"#;

fn load() -> Program {
    let module = rtc_ir::parser::parse(APP).expect("the IR");
    let mut program = rtc_ir::Program { modules: vec![module], ..rtc_ir::Program::default() };
    stack_check::add(&mut program);
    assert_eq!(rtc_ir::verify::verify(&program.modules[0]), Ok(()));
    let objects = Cranelift.compile_program(&program, &CodegenOptions::new(HOST, BuildMode::Release));
    let objects = objects.unwrap_or_else(|error| panic!("{error}"));
    let files: Vec<&[u8]> = objects.iter().map(|object| &*object.bytes).collect();
    Program::load(&files)
}

fn overflows() {
    let program = load();
    rt_abi::stack::use_thread_stack();
    // SAFETY: a function of the program with this type.
    let caught = unsafe {
        std::mem::transmute::<*const (), extern "C-unwind" fn(i64, *mut u8) -> *mut u8>(
            program.function("src/app.ts::caught"),
        )
    };
    let caught = |depth| caught(depth, std::ptr::null_mut());
    program.run(|| {
        assert!(caught(100).is_null(), "a recursion that fits");
        for _ in 0..3 {
            let error = NonNull::new(caught(i64::MAX)).expect("an error");
            // SAFETY: a live error, whose stack is a string.
            let stack = unsafe {
                let string = NonNull::new(rt_error_stack(error.as_ptr())).expect("a string");
                String::from_utf8(string_object::bytes(string).to_vec()).expect("a text")
            };
            let lines: Vec<&str> = stack.lines().collect();
            assert_eq!(lines[0], "RangeError: Maximum call stack size exceeded");
            assert_eq!(lines[1], "    at sum (src/app.ts:1:1)");
            assert_eq!(lines[2], "    at sum (src/app.ts:2:10)");
            assert_eq!(lines.len(), 1 + usize::try_from(rt_error_stack_limit()).expect("a limit"));
        }
        assert!(caught(100).is_null(), "the stack is free again");
    });
}

#[test]
fn a_recursion_without_end_throws() {
    let thread = std::thread::Builder::new().stack_size(STACK).spawn(overflows);
    thread.expect("a thread").join().expect("the recursion ends in an error");
}
