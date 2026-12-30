//! `rt build` (040 FR-008, 018 FR-008, 012 FR-007): its options, its errors, and an executable linked with a runtime of
//! the test, which only has the names that the program needs.

mod support;
mod toolchain;

use rt_object::read::elf::ElfFile;
use support::{Project, Ran};
use toolchain::install;

const MAIN: &str =
    "import { total } from \"./total\";\nexport default { fetch(): number { return total(3) + total(4); } };\n";
const TOTAL: &str = "export function total(n: number): number {\n  let sum = 0;\n  \
    for (let i = 0; i < n; i++) {\n    sum += i * 2;\n  }\n  return sum;\n}\n";

fn app() -> Project {
    Project::app(&[("src/main.ts", MAIN), ("src/total.ts", TOTAL)])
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

#[test]
fn the_executable_and_its_descriptions_are_in_dist() {
    let project = app();
    install(&project);
    let ran = project.rt("build --target linux-arm64 --timings");
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert!(ran.err.contains("built `dist/app` for linux-arm64: "), "{}", ran.err);
    assert!(ran.err.contains("3 of 3 objects compiled, 0 % from the cache"), "{}", ran.err);
    let stages = ran.err.lines().filter_map(|line| line.split_once(" ms  ")).map(|(_, stage)| stage);
    let stages: Vec<&str> = stages.filter(|stage| !stage.starts_with(' ')).collect();
    assert_eq!(stages, ["parsing", "types", "analysis", "lowering", "code", "link"]);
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
fn the_cache_of_the_user_keeps_its_size() {
    let main = "export default { fetch(): string { return [1, 2].map((n) => n + 1).join(); } };\n";
    let project = Project::app(&[("src/main.ts", main)]);
    install(&project);
    let objects = || {
        let folder = project.0.join("user-cache/rt/std/v1/obj/cranelift/linux-arm64");
        std::fs::read_dir(folder).expect("the cache").count()
    };
    let ran = project.rt("build --target linux-arm64");
    assert_eq!(ran.code, 0, "{}", ran.err);
    assert!(objects() > 1);
    project.write("rt.toml", format!("{}\n[build]\ncache_size = \"1B\"\n", support::MANIFEST).as_bytes());
    project.write("src/main.ts", main.replace(".join()", ".sort().at(0) + \"\"").as_bytes());
    let ran = project.rt("build --target linux-arm64");
    assert_eq!((ran.code, objects()), (0, 0), "{}", ran.err);
}

#[test]
fn the_bill_has_the_packages_of_the_project() {
    let main = "import { two } from \"ui\";\nexport default { fetch(): number { return two(); } };\n";
    let project = Project::app(&[("src/main.ts", main)]);
    install(&project);
    let package =
        "[package]\nname = \"ui\"\nversion = \"3.0.1\"\nlicense = \"MIT\"\nexports = { \".\" = \"src/mod.ts\" }\n";
    project.write("ui/rt.toml", package.as_bytes());
    project.write("ui/src/mod.ts", b"export function two(): number { return 2; }\n");
    let manifest = format!("{}\n[dependencies]\nui = {{ path = \"ui\" }}\n", support::MANIFEST);
    project.write("rt.toml", manifest.as_bytes());
    let ran = project.rt("build --target linux-arm64");
    assert_eq!(ran.code, 0, "{}", ran.err);
    let found = std::fs::read_to_string(project.0.join("dist/app.cdx.json")).expect("the bill");
    let ui = r#""name":"ui","version":"3.0.1","licenses":[{"expression":"MIT"}],"externalReferences":[{"type":"distribution","url":"ui"}]"#;
    assert!(found.contains(ui), "{found}");
    let objects = project.0.join("user-cache/rt/deps/ui@3.0.1/v1/obj/cranelift/linux-arm64");
    assert_eq!(std::fs::read_dir(objects).expect("the cache of the package").count(), 1);

    project.write("rt.lock", b"version = 9\n");
    let ran = project.rt("build --target linux-arm64");
    assert!(ran.code == 78 && ran.err.contains("project::lock"), "{}", ran.err);
}

#[test]
fn a_locale_without_data_is_an_error() {
    let main = "export default { fetch(): string { return new Intl.NumberFormat(\"es\").format(1234.5); } };\n";
    let project = Project::app(&[("src/main.ts", main)]);
    install(&project);
    for (locales, said) in [
        ("[\"es\", \"zz\"]", "`i18n.locales` has `zz`, and rt has no data for it"),
        ("[\"en\"]", "`i18n.default` is `es`, which `i18n.locales` does not have"),
    ] {
        let manifest = format!("{}\n[i18n]\ndefault = \"es\"\nlocales = {locales}\n", support::MANIFEST);
        project.write("rt.toml", manifest.as_bytes());
        let ran = project.rt("build --target linux-arm64");
        assert!(ran.code == 1 && ran.err.contains(said), "{}", ran.err);
    }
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
    // In the same folder there is nothing to do, and no object is read.
    let ran = project.rt("build --target linux-arm64 --out other");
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
    for option in ["--target mips", "--libc uclibc", "--emit wat", "--lto fat", "--lto thin", "--pgo a.profdata"] {
        let ran = project.rt(&format!("build {option}"));
        assert!(ran.code == 2 && ran.err.contains(option.split(' ').next().expect("a name")), "{option}: {}", ran.err);
    }
    let ran = project.rt("build --cpu z80 --emit clif");
    assert!(ran.code == 1 && ran.err.contains("`z80` is not a level of the target"), "{}", ran.err);
}

#[test]
fn emit_writes_each_module_and_builds_nothing() {
    let project = app();
    for (form, extension, said) in [
        ("ir", "ir", "module \"src/total.ts\""),
        ("clif", "clif", "; @src/total.ts#total"),
        ("llvm", "ll", "define hidden"),
        ("asm", "s", ".cfi_startproc"),
    ] {
        let ran = project.rt(&format!("build --emit {form}"));
        assert_eq!((ran.code, &*ran.err), (0, ""));
        let mut paths: Vec<&str> = ran.out.lines().collect();
        paths.sort_unstable();
        assert_eq!(paths, ["main", "total"].map(|name| format!(".rt/{form}/src%2F{name}.ts.{extension}")));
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
fn a_program_that_answers_requests_is_lowered_with_the_library() {
    let project = Project::app(&[("src/main.ts", "export default { fetch: () => new Response(\"hello\") };\n")]);
    let ran = project.rt("build --emit ir");
    assert_eq!((ran.code, &*ran.err), (0, ""));
}

#[test]
fn what_a_request_makes_is_in_its_arena() {
    let bodies =
        ["fetch: () => new Response(`${[1].length}`)", "async fetch() { return new Response(`${[1].length}`); }"];
    for body in bodies {
        let project = Project::app(&[("src/main.ts", &format!("export default {{ {body} }};\n"))]);
        install_module(&project, "web");
        let ran = project.rt("build --explain src/main.ts:1");
        let array = ran.out.lines().find(|line| line.contains(": array ")).unwrap_or_default();
        assert!(array.contains(" in the arena: "), "{body}: {}{}", ran.out, ran.err);
    }
}

#[test]
fn what_is_not_compiled_yet_is_shown_at_its_place() {
    let read = "export default { fetch(): boolean { return rt.mode === \"test\"; } };\n";
    let held = "const get = () => rt;\nexport default { fetch(): boolean { return get() === rt; } };\n";
    let given = "const f = comptime;\nexport default { fetch(): boolean { return f === comptime; } };\n";
    for (main, name) in [(read, "rt"), (held, "rt"), (given, "comptime")] {
        let ran = Project::app(&[("src/main.ts", main)]).rt("build --emit ir");
        assert!(
            ran.code == 1
                && ran.err.contains("build::unsupported")
                && ran.err.contains("src/main.ts:")
                && ran.err.contains(&format!("rt does not compile the global `{name}` yet")),
            "{}",
            ran.err
        );
    }
}

#[test]
fn the_report_of_the_sizes_compares_with_the_build_before() {
    let project = app();
    install(&project);
    let read = || std::fs::read_to_string(project.0.join("dist/analyze.html")).expect("the report");
    let ran = project.rt("build --target linux-arm64");
    assert!(ran.code == 0 && !project.0.join("dist/analyze.html").exists(), "{}", ran.err);
    let ran = project.rt("build --target linux-arm64 --analyze");
    assert!(ran.code == 0 && ran.err.contains("its sizes are in `dist/analyze.html`"), "{}", ran.err);
    let first = read();
    for name in ["src/main.ts", "src/total.ts", ".text", "nothing is compared"] {
        assert!(first.contains(name), "no {name} in {first}");
    }

    let longer = TOTAL.replace("return sum;", "console.log(\"a text that takes some room\", n);\n  return sum;");
    project.write("src/total.ts", longer.as_bytes());
    let ran = project.rt("build --target linux-arm64 --analyze --quiet");
    assert!(ran.code == 0 && ran.err.is_empty(), "{}", ran.err);
    let change = |name: &str| {
        let page = read();
        let row = page.lines().find(|line| line.starts_with(&format!("<tr><td>{name}<"))).expect("its row").to_owned();
        row.rsplit("<td>").next().expect("a change").to_owned()
    };
    assert_eq!(change("src/main.ts"), "0");
    assert!(change("src/total.ts").starts_with('+'), "{}", read());
}

#[test]
fn a_release_build_is_made_by_llvm() {
    let project = app();
    install(&project);
    let build = |options: &str| project.rt(&format!("build --target linux-arm64 {options}"));
    let executable = || std::fs::read(project.0.join("dist/app")).expect("the program");
    let ran = build("");
    assert_eq!(ran.code, 0, "{}", ran.err);
    let development = executable();
    let ran = build("--release --timings --analyze");
    assert!(ran.code == 0 && ran.err.contains("@whole"), "{}", ran.err);
    let full = executable();
    assert_ne!(full, development);
    let report = std::fs::read_to_string(project.0.join("dist/analyze.html")).expect("the report");
    assert!(report.contains("src/main.ts") && !report.contains("@unit"), "{report}");
    assert!(build("--release").err.contains("is up to date"));

    let ran = build("--release --lto thin");
    assert!(ran.code == 0 && !ran.err.contains("is up to date"), "{}", ran.err);
    let ran = build("--release");
    assert!(ran.code == 0 && executable() == full, "{}", ran.err);

    let bitcode = "toolchain/lib/rt/linux-arm64-musl/librt_runtime.bc";
    std::fs::remove_file(project.0.join(bitcode)).expect("removed");
    let ran = build("--release");
    assert!(ran.code == 1 && ran.err.contains("build::target-missing") && ran.err.contains(bitcode), "{}", ran.err);
}

#[test]
fn the_options_of_a_release_build_need_one_and_a_profile_that_can_be_read() {
    let project = app();
    for (options, said) in [
        ("--pgo-generate", "`--pgo-generate` goes with `--release`"),
        ("--release --pgo a --pgo-generate", "are two builds"),
        ("--release --pgo none.profdata", "cannot read or write the profile"),
    ] {
        let ran = project.rt(&format!("build {options}"));
        assert!(ran.code == 2 && ran.err.contains(said), "{options}: {}", ran.err);
    }
    project.write("cut.profraw", b"\x81rforpl\xff");
    let ran = project.rt("build --release --pgo cut.profraw");
    assert!(ran.code == 2 && ran.err.contains("is not a whole profile"), "{}", ran.err);
}
