//! `rt build` (040 FR-008, 018 FR-008, 012 FR-007): its options, its errors, and an executable linked with a runtime of
//! the test, which only has the names that the program needs.

mod support;

use rt_object::read::elf::ElfFile;
use rt_object::write::{Object, StandardSection, Symbol, SymbolSection};
use rt_object::{Architecture, BinaryFormat, Endianness, SymbolFlags, SymbolKind, SymbolScope};
use support::{Project, Ran};

const MAIN: &str = "import { total } from \"./total\";\nexport default { fetch(): number { return total(3); } };\n";
const TOTAL: &str = "export function total(n: number): number {\n  let sum = 0;\n  \
    for (let i = 0; i < n; i++) {\n    sum += i * 2;\n  }\n  return sum;\n}\n";

fn app() -> Project {
    Project::app(&[("src/main.ts", MAIN), ("src/total.ts", TOTAL)])
}

/// An object with `names`, all at the same place of its code.
fn object(names: &[&str]) -> Vec<u8> {
    let mut object = Object::new(BinaryFormat::Elf, Architecture::Aarch64, Endianness::Little);
    let text = object.section_id(StandardSection::Text);
    object.append_section_data(text, &[0; 16], 16);
    for name in names {
        object.add_symbol(Symbol {
            name: name.as_bytes().to_vec(),
            value: 0,
            size: 0,
            kind: SymbolKind::Text,
            scope: SymbolScope::Dynamic,
            weak: false,
            section: SymbolSection::Section(text),
            flags: SymbolFlags::None,
        });
    }
    object.write().expect("an object")
}

/// An archive with no member and its table of symbols.
fn empty_archive() -> Vec<u8> {
    format!("!<arch>\n{:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n\0\0\0\0", "/", 0, 0, 0, 0, 4).into_bytes()
}

/// Installs a toolchain that builds for `linux-arm64` in the folder where [`Project::rt`] looks for one.
fn install(project: &Project) {
    let rt = std::fs::read(env!("CARGO_BIN_EXE_rt")).expect("rt");
    project.write("toolchain/bin/rt", &rt);
    let permissions = std::fs::metadata(env!("CARGO_BIN_EXE_rt")).expect("rt").permissions();
    std::fs::set_permissions(project.0.join("toolchain/bin/rt"), permissions).expect("a program");
    let musl = "toolchain/sysroot/musl-linux-arm64/lib";
    project.write(&format!("{musl}/rcrt1.o"), &object(&["_start"]));
    project.write(&format!("{musl}/crti.o"), &object(RUNTIME));
    project.write(&format!("{musl}/crtn.o"), &object(&[]));
    for archive in
        [&format!("{musl}/libunwind.a"), &format!("{musl}/libc.a"), "toolchain/lib/rt/linux-arm64-musl/librt_runtime.a"]
    {
        project.write(archive, &empty_archive());
    }
}

/// Puts the module `name` of `std/` in the toolchain of `project`.
fn install_module(project: &Project, name: &str) {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../std/");
    for entry in std::fs::read_dir(format!("{folder}{name}")).expect("the module") {
        let path = entry.expect("an entry").path();
        let file = path.file_name().expect("a name").to_string_lossy();
        project.write(&format!("toolchain/std/{name}/{file}"), &std::fs::read(&path).expect("a file"));
    }
}

/// What the program of the test calls.
const RUNTIME: &[&str] = &["rt_preempt_yield", "rt_need_preempt"];

#[test]
fn the_executable_and_its_descriptions_are_in_dist() {
    let project = app();
    install(&project);
    let ran = project.rt("build --target linux-arm64 --timings");
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert!(ran.err.contains("built `dist/app` for linux-arm64: "), "{}", ran.err);
    assert!(ran.err.contains("3 of 3 objects compiled, 0 % from the cache"), "{}", ran.err);
    let executable = std::fs::read(project.0.join("dist/app")).expect("the executable");
    assert!(ElfFile::parse(&executable).is_ok());
    let manifest = std::fs::read_to_string(project.0.join("dist/build.json")).expect("the manifest");
    assert!(manifest.contains("\"linux-arm64\"") && manifest.contains("\"1.0.0\""), "{manifest}");
    assert!(project.0.join("dist/app.cdx.json").is_file());

    let ran = project.rt("build --target linux-arm64 --timings --out other --quiet");
    assert!(ran.err.contains("0 of 3 objects compiled, 100 % from the cache"), "{}", ran.err);
    assert!(!ran.err.contains("built"), "{}", ran.err);
    assert_eq!(std::fs::read(project.0.join("other/app")).expect("the executable"), executable, "the same bytes");

    let ran = project.rt("build --target linux-arm64 --split-debuginfo");
    assert!(ran.code == 0 && project.0.join("dist/app.debug").is_file(), "{}", ran.err);
}

#[test]
fn a_damaged_cache_is_told() {
    let project = app();
    install(&project);
    assert_eq!(project.rt("build --target linux-arm64").code, 0);
    let folder = project.0.join(".rt/cache/v1/obj/cranelift/linux-arm64");
    for entry in std::fs::read_dir(folder).expect("the cache") {
        std::fs::write(entry.expect("an entry").path(), "").expect("damaged");
    }
    let ran = project.rt("build --target linux-arm64");
    assert_eq!((ran.code, ran.err.matches("was damaged in the cache").count()), (0, 3), "{}", ran.err);
}

#[test]
fn a_toolchain_without_the_target_is_an_error() {
    let project = app();
    install(&project);
    let ran = project.rt("build --target linux-x64");
    assert_eq!(ran.code, 1);
    assert!(ran.err.contains("build::target-missing") && ran.err.contains("linux-x64"), "{}", ran.err);
    assert!(!project.0.join("dist").exists());
}

#[test]
fn a_program_with_errors_is_not_built() {
    let project = Project::app(&[("src/main.ts", "const n: number = \"a\";\nconsole.log(n);\n")]);
    let ran = project.rt("build");
    assert!(ran.code == 1 && ran.err.contains("type::"), "{}", ran.err);
    assert!(!project.0.join("dist").exists());
    assert_eq!(Project::new(&[("keep", "")]).rt("build").code, 78);
}

#[test]
fn values_that_do_not_exist_are_usage_errors() {
    let project = app();
    for option in ["--target mips", "--libc uclibc", "--emit asm", "--release"] {
        let ran = project.rt(&format!("build {option}"));
        assert!(ran.code == 2 && ran.err.contains(option.split(' ').next().expect("a name")), "{option}: {}", ran.err);
    }
    let ran = project.rt("build --cpu z80 --emit clif");
    assert!(ran.code == 1 && ran.err.contains("`z80` is not a level of the target"), "{}", ran.err);
}

#[test]
fn emit_writes_each_module_and_builds_nothing() {
    let project = app();
    for (form, said) in [("ir", "module \"src/total.ts\""), ("clif", "; @src/total.ts#total")] {
        let ran = project.rt(&format!("build --emit {form}"));
        assert_eq!((ran.code, &*ran.err), (0, ""));
        let mut paths: Vec<&str> = ran.out.lines().collect();
        paths.sort_unstable();
        assert_eq!(paths, ["main", "total"].map(|name| format!(".rt/{form}/src%2F{name}.ts.{form}")));
        let text = std::fs::read_to_string(project.0.join(paths[1])).expect("the module");
        assert!(text.contains(said), "{text}");
    }
    assert!(!project.0.join("dist").exists());
}

#[test]
fn a_module_of_the_library_is_compiled_with_the_program() {
    let main = "import { err, ok, type Result } from \"rt:result\";\n\
                function half(n: number): Result<number, string> { return n % 2 === 0 ? ok(n / 2) : err(`${n} is odd`); }\n\
                export default { fetch(): number { return half(4).unwrapOr(0) + half(3).unwrapOr(1); } };\n";
    let project = Project::app(&[("src/main.ts", main)]);
    install(&project);
    install_module(&project, "result");
    assert_eq!(project.rt("check").code, 0);
    let ran = project.rt("build --emit ir");
    assert_eq!((ran.code, &*ran.err), (0, ""));
    let written = ran.out.lines().find(|path| path.contains("result%2Fmod")).expect("the module of the library");
    let text = std::fs::read_to_string(project.0.join(written)).expect("the module");
    assert!(text.contains("Ok") && text.contains(".unwrapOr"), "{text}");
}

#[test]
fn explain_prints_the_decisions_of_a_place() {
    let project = app();
    let ran = project.rt("build --explain src/main.ts");
    assert!(ran.code == 0 && ran.out.contains("src/main.ts:2:"), "{}{}", ran.out, ran.err);
    assert_eq!(project.rt("build --explain src/main.ts:2"), ran);
    assert_eq!(project.rt("build --explain src/main.ts:1"), Ran::new(0, "", ""));
    assert_eq!(project.rt("build --explain src/none.ts").code, 2);
}

#[test]
fn what_is_not_compiled_yet_is_shown_at_its_place() {
    let main = "async function wait(): Promise<number> {\n  await Promise.resolve(1);\n  return 2;\n}\n\
                export default { fetch(): Promise<number> { return wait(); } };\n";
    let project = Project::app(&[("src/main.ts", main)]);
    let ran = project.rt("build --emit ir");
    assert!(ran.code == 1 && ran.err.contains("build::unsupported") && ran.err.contains("src/main.ts:"), "{}", ran.err);
}

#[test]
fn a_value_of_the_environment_is_not_compiled_yet() {
    let read = "export default { fetch(): boolean { return rt.mode === \"test\"; } };\n";
    let held = "const get = () => rt;\nexport default { fetch(): boolean { return get() === rt; } };\n";
    let called = "const one: i32 = comptime(() => 1);\nexport default { fetch(): number { return one; } };\n";
    for (main, name) in [(read, "rt"), (held, "rt"), (called, "comptime")] {
        let ran = Project::app(&[("src/main.ts", main)]).rt("build --emit ir");
        assert!(
            ran.code == 1 && ran.err.contains(&format!("rt does not compile the global `{name}` yet")),
            "{}",
            ran.err
        );
    }
}
