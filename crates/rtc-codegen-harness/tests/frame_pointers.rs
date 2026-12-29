//! Every compiled function keeps its frame pointer (017 T009, FR-006): `perf record --call-graph fp` and the stacks of
//! the errors follow them. The functions of the programs of `crates/rtc-tests/lower` start by linking their frame to the
//! one of their caller, on both architectures.

use std::collections::HashSet;
use std::path::Path;

use rt_object::LittleEndian as LE;
use rt_object::elf::{SHT_SYMTAB, STT_FUNC};
use rt_object::read::elf::ElfFile;
use rtc_codegen_common::backend::{Backend as _, BuildMode, CodegenOptions, Target};
use rtc_codegen_cranelift::Cranelift;
use rtc_ir::parser::parse;
use rtc_ir::printer::print;
use rtc_ir::{Module, Program};
use rtc_lower::async_sm;

/// `push rbp; mov rbp, rsp`.
const X64: [u8; 4] = [0x55, 0x48, 0x89, 0xe5];
/// `stp x29, x30, [sp, #-16]!; mov x29, sp`.
const ARM64: [u8; 8] = [0xfd, 0x7b, 0xbf, 0xa9, 0xfd, 0x03, 0x00, 0x91];

/// A program of the corpus as the code generators take it, with the state machines of its `async` functions.
fn program(path: &Path) -> Program {
    let text = format!("\n{}", std::fs::read_to_string(path).expect("a program"));
    let module = |text: &str| parse(&format!("module {text}\n")).unwrap_or_else(|error| panic!("{error:?}\n{text}"));
    let mut program = Program { modules: text.split("\nmodule ").skip(1).map(module).collect(), ..Program::default() };
    async_sm::split(&mut program);
    program
}

/// The modules of the programs. Many programs have the same module of the library, which is here once.
fn modules() -> Vec<Module> {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rtc-tests/lower");
    let entries = std::fs::read_dir(corpus).expect("the corpus").map(|entry| entry.expect("an entry").path());
    let programs = entries.filter(|path| path.extension().is_some_and(|extension| extension == "ir"));
    let mut known = HashSet::new();
    programs.flat_map(|path| program(&path).modules).filter(|module| known.insert(print(module))).collect()
}

/// The functions of an object whose code does not start with `prologue`, and how many it has.
fn without(prologue: &[u8], object: &[u8]) -> (Vec<String>, usize) {
    let file = ElfFile::parse(object).expect("an object");
    let sections = file.sections();
    let symbols = sections.symbols(file.data(), SHT_SYMTAB).expect("the symbols");
    let (mut found, mut count) = (Vec::new(), 0);
    for (index, symbol) in symbols.enumerate() {
        let section = symbols.symbol_section(&symbol, index).expect("a section");
        let Some(section) = section.filter(|_| symbol.st_type() == STT_FUNC) else { continue };
        count += 1;
        let code = sections.section(section).expect("a section").data(file.data()).expect("its code");
        let start = usize::try_from(symbol.st_value.get(LE)).expect("64 bits");
        if !code[start..].starts_with(prologue) {
            found.push(String::from_utf8_lossy(symbols.symbol_name(&symbol).expect("a name")).into_owned());
        }
    }
    (found, count)
}

#[test]
fn every_function_links_its_frame_to_the_one_of_its_caller() {
    let modules = modules();
    for (target, prologue) in [(Target::X64, &X64[..]), (Target::Arm64, &ARM64[..])] {
        let options = CodegenOptions::new(target, BuildMode::Release);
        let mut functions = 0;
        for module in &modules {
            let object = Cranelift.compile_module(module, &options).unwrap_or_else(|error| panic!("{error}"));
            let (found, count) = without(prologue, &object.bytes);
            assert_eq!(found, Vec::<String>::new(), "{target:?} {}", module.name);
            functions += count;
        }
        assert!(functions > 500, "only {functions} functions for {target:?}");
    }
}
