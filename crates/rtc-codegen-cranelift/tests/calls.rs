//! What calls cost, read in the code of both architectures: a call to the runtime is a C call (010 SC-003), and a `try`
//! adds nothing to the path that does not throw (005 FR-006).

use rtc_codegen_common::backend::{Backend as _, BuildMode, CodegenOptions, Target};
use rtc_codegen_cranelift::Cranelift;
use rtc_codegen_harness::elf::Object;

const TARGETS: [Target; 2] = [Target::X64, Target::Arm64];
/// `call rel32` and `R_X86_64_PLT32`, the relocation of a call to a name.
const CALL_X64: u8 = 0xE8;
const RELOCATION_X64: u32 = 4;
/// The high 6 bits of `bl` and `R_AARCH64_CALL26`.
const CALL_ARM64: u8 = 0b10_0101;
const RELOCATION_ARM64: u32 = 283;

/// The bytes of the end of a function that are compared: the caller's frame pointer and the return.
const RETURN: usize = 5;

const MODULE: &str = r#"module "m.ts"
file "m.ts"
declare @plain(str, i64) -> i64
declare @risky(i64) -> i64
runtime rt_string_utf16_index(str, i64) -> i64 nothrow

fn @to_function(v0: str, v1: i64) -> i64 span(m.ts:1:1) {
block0:
    v2 = call @plain(v0, v1)
    return v2
}

fn @to_runtime(v0: str, v1: i64) -> i64 span(m.ts:1:1) {
block0:
    v2 = call_runtime rt_string_utf16_index(v0, v1)
    return v2
}

fn @without_try(v0: i64, v1: i64) -> i64 span(m.ts:2:1) {
block0:
    v2 = call @risky(v0)
    v3 = call @risky(v2)
    v4 = iadd.wrapping v3, v1
    return v4
}

fn @with_try(v0: i64, v1: i64) -> i64 span(m.ts:2:1) {
block0:
    v2 = call @risky(v0) unwind block1
    v3 = call @risky(v2) unwind block1
    v4 = iadd.wrapping v3, v1
    return v4
block1(v5: ptr):
    v6 = iconst.i64 -1
    return v6
}

fn @with_finally(v0: i64, v1: i64) -> i64 span(m.ts:2:1) {
block0:
    v2 = call @risky(v0) unwind block1
    v3 = call @risky(v2) unwind block1
    v4 = iadd.wrapping v3, v1
    return v4
block1(v5: ptr):
    v6 = call @risky(v1)
    throw v5
}
"#;

fn object(target: Target, mode: BuildMode) -> Object {
    let module = rtc_ir::parser::parse(MODULE).expect("the IR");
    assert_eq!(rtc_ir::verify::verify(&module), Ok(()));
    let file = Cranelift.compile_module(&module, &CodegenOptions::new(target, mode)).expect("the module compiles");
    Object::read(&file.bytes)
}

/// The places of the calls of a function to `callee`, each of them checked to be the direct call of the architecture.
fn calls(object: &Object, target: Target, function: &str, callee: &str) -> Vec<usize> {
    let section = object.section_of(function).expect("a function");
    let to = section.relocations.iter().filter(|r| object.symbols[r.symbol].name == callee);
    let check = |relocation: &rtc_codegen_harness::elf::Relocation| {
        let at = relocation.offset;
        let (code, kind) = match target {
            Target::X64 => (section.data[at - 1] == CALL_X64, RELOCATION_X64),
            Target::Arm64 => (section.data[at + 3] >> 2 == CALL_ARM64, RELOCATION_ARM64),
        };
        assert!(code && relocation.kind == kind, "{function} on {target:?}: {relocation:?}");
        at
    };
    to.map(check).collect()
}

#[test]
fn a_call_to_the_runtime_is_a_plain_c_call() {
    for target in TARGETS {
        for mode in [BuildMode::Development, BuildMode::Release] {
            let object = object(target, mode);
            let runtime = calls(&object, target, "to_runtime", "rt_string_utf16_index");
            assert_eq!(runtime.len(), 1);
            assert_eq!(runtime, calls(&object, target, "to_function", "plain"));
            let [runtime, function] =
                ["to_runtime", "to_function"].map(|name| &object.section_of(name).expect("a function").data);
            assert_eq!(runtime, function, "the same instructions on {target:?}");
        }
    }
}

#[test]
fn a_try_adds_nothing_to_the_path_that_does_not_throw() {
    for target in TARGETS {
        for mode in [BuildMode::Development, BuildMode::Release] {
            let object = object(target, mode);
            let code = |name: &str| &object.section_of(name).expect("a function").data;
            let plain = code("without_try");
            let places = |name| calls(&object, target, name, "risky");
            let (caught, expected) = (code("with_try"), places("without_try"));
            // The registers may be others, so what is compared is where each thing is: with one more instruction the
            // calls or the return would be further on.
            assert_eq!(places("with_try"), expected, "{target:?}");
            let end = plain.len();
            assert!(caught.len() > end, "the landing pads come after");
            assert!(caught[..end].ends_with(&plain[end - RETURN..]), "{target:?}:\n{caught:02x?}\n{plain:02x?}");
            // The handler of a `finally` keeps the error during its calls, in a register that the function saves at
            // its start. From there on there is nothing else.
            let places = places("with_finally");
            assert_eq!(places[1] - places[0], expected[1] - expected[0], "{target:?}");
        }
    }
}
