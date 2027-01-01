//! `rt build`: its options, its errors, and an executable linked with a runtime of
//! the test, which only has the names that the program needs.

mod program;
mod support;
mod toolchain;

use std::collections::BTreeSet;

use program::{install_start, undefined};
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
        if path.is_dir() {
            install_module(project, &format!("{name}/{file}"));
            continue;
        }
        project.write(&format!("toolchain/std/{name}/{file}"), &std::fs::read(&path).expect("a file"));
    }
}

/// Puts the whole of `std/` there, since the modules of the pages import those of other folders.
fn install_library(project: &Project) {
    for entry in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../std")).expect("the library") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            install_module(project, &path.file_name().expect("a name").to_string_lossy());
        }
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

    let ran = project.rt("build --target linux-arm64 --split-debuginfo --verbose");
    assert!(ran.code == 0 && project.0.join("dist/app.debug").is_file(), "{}", ran.err);
    let link = ran.err.lines().find(|line| line.starts_with("-static -pie ")).expect("the link");
    assert!(link.contains(" --build-id=0x") && link.contains("/dist/app ") && link.contains("/2.o "), "{link}");
}

/// Where `rt build --explain` says that each thing made in the lines of `src/list.tsx` that have `mark` is.
fn places(list: &str, mark: &str) -> Vec<String> {
    let main = "import { renderToString } from \"rt:ui\";\nimport { List } from \"./list.tsx\";\n\
                export default { async fetch() { return new Response(await renderToString(List())); } };\n";
    let project = Project::app(&[("src/main.ts", main), ("src/list.tsx", list)]);
    install(&project);
    install_library(&project);
    let mut found = Vec::new();
    for (line, _) in list.lines().enumerate().filter(|(_, text)| text.contains(mark)) {
        let ran = project.rt(&format!("build --explain src/list.tsx:{}", line + 1));
        assert_eq!(ran.code, 0, "{}", ran.err);
        let made = ran.out.lines().filter(|one| one.contains(" in the ") || one.contains(" on the "));
        found.extend(made.map(str::to_owned));
    }
    assert!(!found.is_empty(), "nothing is made");
    found
}

const LIST: &str = "import { ErrorBoundary, For, type JSX, Match, Show, Suspense, Switch, Title } from \"rt:ui\";\n\
    export function List(): JSX.Element {\n\
    \x20 const names = [\"a\", \"b\"]; // here\n\
    \x20 return <ul><Title>Names</Title><Show when={names.length > 1}><li>{names[0]}</li></Show> {/* here */}\n\
    \x20   <For each={names}>{(name) => <li>{name}</li>}</For> {/* here */}\n\
    \x20   <Switch fallback=\"none\"><Match when={names.length}>some</Match></Switch> {/* here */}\n\
    \x20   <ErrorBoundary fallback={(error) => error.message}><Suspense fallback=\"\">{names}</Suspense></ErrorBoundary> {/* here */}\n\
    \x20 </ul>;\n}\n";

#[test]
fn a_page_that_waits_for_nothing_is_in_the_arena_of_its_request() {
    let wrong: Vec<String> = places(LIST, "// here").into_iter().chain(places(LIST, "/* here")).collect();
    let wrong: Vec<&String> =
        wrong.iter().filter(|one| !one.contains(" in the arena: ") && !one.contains(" on the stack: ")).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The analysis does not follow the functions of a page with so many: it may not say that something ends with the
/// request.
#[test]
fn a_page_of_more_parts_than_the_analysis_follows_is_on_the_heap() {
    let page = |parts: usize| {
        let shown = "<Show when={size > 1}><b>{size}</b></Show>".repeat(parts);
        let list = format!(
            "import {{ type JSX, Show }} from \"rt:ui\";\nexport function List(): JSX.Element {{\n\
             \x20 const size = 2;\n  return <p>{shown}</p>; // here\n}}\n"
        );
        places(&list, "// here")
    };
    let few = page(10);
    assert!(few.iter().all(|one| !one.contains(" on the heap")), "{few:#?}");
    let many = page(20);
    assert!(many.iter().all(|one| !one.contains(" in the arena")), "{many:#?}");
}

#[test]
fn a_component_that_waits_has_on_the_heap_what_its_promise_holds() {
    let list = "import type { JSX } from \"rt:ui\";\n\
        async function Late(props: { name: string }): Promise<JSX.Element> {\n\
        \x20 await Promise.resolve();\n\
        \x20 return <li>{props.name}</li>;\n}\n\
        export function List(): JSX.Element {\n\
        \x20 const sizes = [1, 2, 3]; // around\n\
        \x20 return <ul>{sizes.length}<Late name=\"a\" /></ul>;\n}\n";
    let around = places(list, "// around");
    assert!(around.iter().all(|one| !one.contains(" on the heap")), "{around:#?}");
    let page = places(list, "<Late");
    assert!(page.iter().any(|one| one.contains(" on the heap: nothing waits for the promise")), "{page:#?}");
}

/// A variable of the module of the contexts holds it while the children are written.
#[test]
fn what_a_provider_gives_is_on_the_heap() {
    let list = "import { createContext, type JSX, useContext } from \"rt:ui\";\n\
        const Size = createContext({ width: 1 });\n\
        function Shown(): JSX.Element { return <b>{useContext(Size).width}</b>; }\n\
        export function List(): JSX.Element {\n\
        \x20 const size = { width: 2 }; // given\n\
        \x20 return <Size.Provider value={size}><Shown /></Size.Provider>;\n}\n";
    let given = places(list, "// given");
    assert!(given.iter().any(|one| one.contains(" on the heap")), "{given:#?}");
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
fn a_project_that_names_no_locale_has_that_of_english() {
    let main = "export default { fetch(): string { return (1234.5).toLocaleString(); } };\n";
    let project = Project::app(&[("src/main.ts", main)]);
    install(&project);
    let ran = project.rt("build --target linux-arm64");
    assert_eq!(ran.code, 0, "{}", ran.err);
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
fn a_date_of_the_build_that_is_no_number_of_seconds_is_an_error() {
    let project = app();
    install(&project);
    let build = |date: &str| {
        let mut command = project.command(".", "build --target linux-arm64");
        Ran::of(&command.env("SOURCE_DATE_EPOCH", date).output().expect("rt runs"))
    };
    for wrong in ["", "yesterday", "-1", "1.5", "2026-01-01", "253402300800"] {
        let ran = build(wrong);
        assert!(ran.code == 1 && ran.err.contains("`SOURCE_DATE_EPOCH`"), "{wrong}: {}", ran.err);
        assert!(!project.0.join("dist").exists(), "{wrong}");
    }
    let ran = build("1767225600");
    assert_eq!(ran.code, 0, "{}", ran.err);
    let bill = std::fs::read_to_string(project.0.join("dist/app.cdx.json")).expect("the bill");
    assert!(bill.contains("2026-01-01T00:00:00Z"), "{bill}");
    // It is wrong also when nothing else has changed.
    assert_eq!(build("yesterday").code, 1);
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
fn an_application_made_with_routes_is_lowered_as_the_default_export_and_in_a_server_of_the_code() {
    let list = "import { route, router, serve } from \"rt:http\";\n\
                const app = router([route(\"/users/:id\", { GET: (ctx) => ctx.text(ctx.params.id) })]);\n";
    for end in ["export default app;", "serve(app, { port: 0 });"] {
        let project = Project::app(&[("src/main.ts", &format!("{list}{end}\n"))]);
        install(&project);
        install_library(&project);
        let ran = project.rt("build --emit ir");
        assert_eq!((ran.code, &*ran.err), (0, ""), "{end}");
    }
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
    for main in [read, held] {
        let ran = Project::app(&[("src/main.ts", main)]).rt("build --emit ir");
        assert!(
            ran.code == 1
                && ran.err.contains("build::unsupported")
                && ran.err.contains("src/main.ts:")
                && ran.err.contains("rt does not compile the global `rt` yet"),
            "{}",
            ran.err
        );
    }
}

#[test]
fn the_report_of_the_sizes_compares_with_the_build_before() {
    // With more code than the calls of `src/main.ts` take in, so that a change of `total` is only in its module.
    let with_lines = |count: usize| {
        let lines = "console.log(\"a text that takes some room\", n);\n  ".repeat(count);
        TOTAL.replace("return sum;", &format!("{lines}return sum;"))
    };
    let (shorter, longer) = (with_lines(8), with_lines(12));
    let island = |text: &str| {
        format!(
            "import {{ island, renderToString }} from \"rt:ui\";\n\nexport const Likes = island(() => <p>{text}</p>);\n\
             export function page(): Promise<string> {{\n  return renderToString(<Likes />);\n}}\n"
        )
    };
    let main = "import { page } from \"./likes.tsx\";\nimport { total } from \"./total\";\n\
                export default {\n  async fetch(): Promise<Response> {\n    \
                return new Response((await page()) + String(total(3) + total(4)));\n  },\n};\n";
    let (few, many) = (island("few"), island("many more"));
    let project = Project::app(&[("src/main.ts", main), ("src/total.ts", &shorter), ("src/likes.tsx", &few)]);
    install_library(&project);
    install(&project);
    install_start(&project, &BTreeSet::new());
    let missing = undefined(&project.rt("build --target linux-arm64"));
    install_start(&project, &missing);
    let read = || std::fs::read_to_string(project.0.join("dist/analyze.html")).expect("the report");
    let ran = project.rt("build --target linux-arm64");
    assert!(ran.code == 0 && !project.0.join("dist/analyze.html").exists(), "{}", ran.err);
    let ran = project.rt("build --target linux-arm64 --analyze");
    assert!(ran.code == 0 && ran.err.contains("its sizes are in `dist/analyze.html`"), "{}", ran.err);
    let first = read();
    for name in ["src/main.ts", "src/total.ts", "likes.js", "rt.js", ".text", "nothing is compared"] {
        assert!(first.contains(name), "no {name} in {first}");
    }

    project.write("src/total.ts", longer.as_bytes());
    project.write("src/likes.tsx", many.as_bytes());
    let ran = project.rt("build --target linux-arm64 --analyze --quiet");
    assert!(ran.code == 0 && ran.err.is_empty(), "{}", ran.err);
    let change = |name: &str| {
        let page = read();
        let row = page.lines().find(|line| line.starts_with(&format!("<tr><td>{name}<"))).expect("its row").to_owned();
        row.rsplit("<td>").next().expect("a change").to_owned()
    };
    assert_eq!(["src/main.ts", "rt.js"].map(change), ["0", "0"]);
    assert!(change("likes.js").starts_with('+'), "{}", read());
    assert!(change("src/total.ts").starts_with('+'), "{}", read());
}

#[test]
fn a_release_build_is_made_by_llvm() {
    let project = app();
    install(&project);
    let build = |options: &str| project.rt(&format!("build --target linux-arm64 {options}"));
    install_start(&project, &BTreeSet::new());
    let missing = ["", "--release", "--release --lto thin"].iter().flat_map(|options| undefined(&build(options)));
    install_start(&project, &missing.collect());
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
    project.write("notes.profdata", b"no profile");
    let ran = project.rt("build --release --pgo notes.profdata");
    assert!(ran.code == 2 && ran.err.contains("notes.profdata` is not a profile"), "{}", ran.err);
}
