//! A function of a loaded program that takes texts.

use rtc_codegen_common::backend::{Backend as _, BuildMode, CodegenOptions, Target};
use rtc_codegen_cranelift::Cranelift;
use rtc_codegen_harness::Program;
use rtc_ir::Initializers;
use rtc_ir::parser::parse;

const JOINED: &str = r#"module "src/app.ts"
file "src/app.ts"
runtime rt_string_concat(str, str, i8) -> str safepoint

fn @joined(v0: str, v1: str) -> str span(src/app.ts:1:1) {
block0:
    v2 = iconst.i8 0
    v3 = call_runtime rt_string_concat(v0, v1, v2)
    return v3
}
"#;

#[test]
fn a_function_takes_two_texts_every_time_it_is_called() {
    let modules = vec![parse(JOINED).expect("a module")];
    let program = rtc_ir::Program { modules, initializers: Initializers::default() };
    let target = if cfg!(target_arch = "x86_64") { Target::X64 } else { Target::Arm64 };
    let options = CodegenOptions::new(target, BuildMode::Development);
    let objects = Cranelift.compile_program(&program, &options).expect("the objects");
    let files: Vec<&[u8]> = objects.iter().map(|object| &*object.bytes).collect();
    let program = Program::load(&files);
    assert_eq!(program.call_with("joined", ["añ", "o"]), "año");
    assert_eq!(program.call_with("joined", ["", ""]), "");
}
