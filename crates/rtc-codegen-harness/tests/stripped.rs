//! An executable without symbols still knows its lines (005 T015, story 4): `.rt_lines` of a stripped release executable
//! gives the place of each function of the program, on both architectures.

use rt_abi::symbolize::Table;
use rt_link::{Debug, Input, Options, link};
use rt_object::LittleEndian as LE;
use rt_object::elf::{SHT_SYMTAB, SectionType};
use rt_object::read::elf::ElfFile;
use rtc_codegen_common::backend::{Backend as _, BuildMode, CodegenOptions, ObjectFile, Target};
use rtc_codegen_common::names::{frame, symbol};
use rtc_codegen_cranelift::Cranelift;

/// `_start` calls the program, and its `.rt_lines` stays because the start of the program gives it to the runtime.
const START: &str = r#"module "start"
file "start"
declare @src/app.ts#GET(i64) -> i64
runtime rt_program_lines() -> void nothrow

fn @_start() -> void span(start:1:1) {
block0:
    v0 = iconst.i64 1
    v1 = call @src/app.ts#GET(v0)
    call_runtime rt_program_lines()
    return
}
"#;
const APP: &str = r#"module "src/app.ts"
file "src/app.ts"
declare @src/db.ts#Pool.connect(i64) -> i64

fn @src/app.ts#GET(v0: i64) -> i64 span(src/app.ts:8:1) {
block0:
    v1 = call @src/app.ts#GET.@arrow(v0) span(src/app.ts:9:10)
    return v1
}

fn @src/app.ts#GET.@arrow(v0: i64) -> i64 span(src/app.ts:12:14) {
block0:
    v1 = call @src/db.ts#Pool.connect(v0) span(src/app.ts:13:5)
    return v1
}
"#;
const DATABASE: &str = r#"module "src/db.ts"
file "src/db.ts"

fn @src/db.ts#Pool.connect(v0: i64) -> i64 span(src/db.ts:100:3) {
block0:
    v1 = imul.wrapping v0, v0 span(src/db.ts:101:7)
    return v1
}
"#;

fn objects(target: Target) -> Vec<ObjectFile> {
    let parse = |text: &str| rtc_ir::parser::parse(text).expect("the IR");
    let program = rtc_ir::Program { modules: [START, APP, DATABASE].map(parse).to_vec(), ..rtc_ir::Program::default() };
    let options = CodegenOptions::new(target, BuildMode::Release);
    Cranelift.compile_program(&program, &options).unwrap_or_else(|error| panic!("{error}"))
}

fn linked(objects: &[ObjectFile], debug: Debug<'_>) -> Vec<u8> {
    let inputs: Vec<_> =
        objects.iter().map(|object| Input { name: &object.name, data: &object.bytes, exports: None }).collect();
    let options = Options { debug, ..Options::default() };
    link(&options, &inputs).unwrap_or_else(|error| panic!("{error}")).executable
}

fn has_section(file: &ElfFile<'_>, kind: SectionType) -> bool {
    file.sections().enumerate().any(|(_, section)| section.sh_type.get(LE) == kind)
}

/// The address of `.rt_lines` and its bytes.
fn lines<'data>(file: &ElfFile<'data>) -> (u64, &'data [u8]) {
    let (_, section) = file.sections().section_by_name(b".rt_lines").expect("the table of lines");
    (section.sh_addr.get(LE), section.data(file.data()).expect("its bytes"))
}

fn check(target: Target) {
    let objects = objects(target);
    let whole = linked(&objects, Debug::Keep);
    let whole = ElfFile::parse(&whole).expect("an executable");
    let stripped = linked(&objects, Debug::Strip);
    let stripped = ElfFile::parse(&stripped).expect("an executable");
    assert!(has_section(&whole, SHT_SYMTAB) && !has_section(&stripped, SHT_SYMTAB));
    let scripts = |file: &ElfFile<'_>| {
        let (_, section) = file.sections().section_by_name(b".debug_gdb_scripts")?;
        Some(section.data(file.data()).expect("its bytes").to_vec())
    };
    assert_eq!((scripts(&whole), scripts(&stripped)), (Some(b"\x01rt_gdb.py\0".to_vec()), None));
    assert_eq!(lines(&stripped), lines(&whole), "nothing moves without the symbols");

    let (address, bytes) = lines(&stripped);
    let table = Table::new(bytes).expect("a table");
    let symbols = whole.sections().symbols(whole.data(), SHT_SYMTAB).expect("the symbols");
    let mut found = Vec::new();
    for fragment in objects.iter().map(|object| &object.lines) {
        for function in &fragment.functions {
            let name = symbol(&function.symbol);
            let mut named = symbols.enumerate().map(|(_, one)| one);
            let start = named.find(|one| symbols.symbol_name(one).expect("a name") == name.as_bytes());
            let start = start.expect("a symbol").st_value.get(LE);
            for row in &function.rows {
                // The table looks for the distance from its own bytes.
                let distance = (start + u64::from(row.offset)).wrapping_sub(address);
                let at = bytes.as_ptr().addr().wrapping_add(usize::try_from(distance).expect("64 bits"));
                let mut frames = table.find(at).expect("a place");
                let place = frames.next().expect("a frame");
                assert_eq!(place.function, frame(&function.symbol).text);
                assert_eq!(
                    (place.file, place.line, place.column),
                    (&*fragment.files[row.file as usize], row.line, row.column)
                );
                found.push(place.line);
            }
        }
    }
    for line in [8, 9, 13, 101] {
        assert!(found.contains(&line), "line {line} in {found:?}");
    }
}

#[test]
fn a_stripped_executable_has_the_places_of_its_functions() {
    for target in [Target::X64, Target::Arm64] {
        check(target);
    }
}
