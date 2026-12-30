//! Every function that LLVM compiles keeps its frame pointer (052 FR-003): `perf record --call-graph fp` and the stacks of
//! the errors follow them. LLVM may put the start of the frame after a way out that needs none, so the test looks for it in
//! the whole function.

use std::collections::HashSet;
use std::path::Path;

use rtc_codegen_common::backend::{Backend as _, BuildMode, CodegenOptions, Target};
use rtc_codegen_harness::elf::Object;
use rtc_codegen_llvm::LlvmBackend;
use rtc_ir::parser::parse;
use rtc_ir::printer::print;
use rtc_ir::{Module, Program};
use rtc_lower::async_sm;

/// `mov rbp, rsp`.
const X64: [u8; 3] = [0x48, 0x89, 0xe5];
/// `add x29, sp, #n` without its number, of which `mov x29, sp` is the one with 0.
const ARM64: u32 = 0x9100_03fd;
/// The bits of that number.
const NUMBER: u32 = 0xfff << 10;
/// How many modules the test compiles, one of each so many: LLVM takes a second for the largest.
const STEP: usize = 7;

/// The modules of the corpus of 009 as the code generators take them. Many programs have the same module of the library,
/// which is here once.
fn modules() -> Vec<Module> {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rtc-tests/lower");
    let entries = std::fs::read_dir(corpus).expect("the corpus").map(|entry| entry.expect("an entry").path());
    let mut programs: Vec<_> = entries.filter(|path| path.extension().is_some_and(|name| name == "ir")).collect();
    programs.sort();
    let mut known = HashSet::new();
    let read = |path: &std::path::PathBuf| {
        let text = format!("\n{}", std::fs::read_to_string(path).expect("a program"));
        let module =
            |text: &str| parse(&format!("module {text}\n")).unwrap_or_else(|error| panic!("{error:?}\n{text}"));
        let mut program =
            Program { modules: text.split("\nmodule ").skip(1).map(module).collect(), ..Program::default() };
        async_sm::split(&mut program);
        program.modules
    };
    programs.iter().step_by(STEP).flat_map(read).filter(|module| known.insert(print(module))).collect()
}

/// Whether `code` starts a frame.
fn has_frame(target: Target, code: &[u8]) -> bool {
    match target {
        Target::X64 => code.windows(X64.len()).any(|bytes| bytes == X64),
        Target::Arm64 => code.as_chunks::<4>().0.iter().any(|bytes| u32::from_le_bytes(*bytes) & !NUMBER == ARM64),
    }
}

#[test]
fn every_function_starts_a_frame() {
    let modules = modules();
    for target in [Target::X64, Target::Arm64] {
        let options = CodegenOptions::new(target, BuildMode::Release);
        let mut count = 0;
        for module in &modules {
            let compiled = LlvmBackend::default().compile_module(module, &options);
            let compiled = compiled.unwrap_or_else(|error| panic!("{error}"));
            let object = Object::read(&compiled.bytes);
            for function in &compiled.lines.functions {
                let name = function.object_symbol();
                let symbol = object.symbols.iter().find(|symbol| symbol.name == name);
                let symbol = symbol.unwrap_or_else(|| panic!("{target:?} {}: no {name}", module.name));
                let section = object.sections.iter().find(|section| section.index == symbol.section);
                let start = usize::try_from(symbol.value).expect("64 bits");
                let code = &section.expect("its section").data[start..start + function.size as usize];
                assert!(has_frame(target, code), "{target:?} {}: {name} has no frame", module.name);
                count += 1;
            }
        }
        assert!(count > 100, "only {count} functions for {target:?}");
    }
}
