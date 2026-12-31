//! The props that the server writes in the page, read by the code that the browser gets for them.

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use rtc_client::islands::found;
use rtc_client::{NoStubs, Settings, Wanted, write};
use xtask::strict_suite::node_of_tests;

use crate::support::{checked, library_text};

/// The program whose islands the server writes, and what it writes: a suite checks that one gives the other.
const PROGRAM: &str = include_str!("../../../rtc-tests/std/ui/islands.ts");
const WRITTEN: &str = include_str!("../../../rtc-tests/std/ui/islands.out");
/// Reads the props of a file with the island of a module, and prints them.
const RUNNER: &str = "import { readFileSync } from \"node:fs\";\nimport { inspect } from \"node:util\";\n\
    globalThis.document = { readyState: \"loading\", addEventListener() {} };\n\
    const [module, name, props] = process.argv.slice(2);\n\
    const { [name]: read } = await import(module);\n\
    console.log(inspect(read(JSON.parse(readFileSync(props, \"utf8\"))), { breakLength: Infinity, compact: true, depth: null }));\n";

/// The part of `text` between `start` and the first `end` after it.
fn between<'t>(text: &'t str, start: &str, end: &str) -> &'t str {
    let (_, rest) = text.split_once(start).unwrap_or_else(|| panic!("no `{start}`"));
    rest.split_once(end).unwrap_or_else(|| panic!("no `{end}`")).0
}

/// The JSON of the props of the island `Typed`, as an HTML parser gives it.
fn written() -> String {
    let props = between(WRITTEN, "#Typed\" data-p=\"", "\"");
    props.replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

#[test]
fn the_browser_reads_what_the_server_writes() {
    let data = between(PROGRAM, "interface Data {", "\n}");
    let read = "{ low: -0, none: NaN, long: 9007199254740993n, at: 1970-01-01T00:00:00.000Z, \
                bytes: Uint8Array(2) [ 1, 2 ], map: Map(1) { 'a' => 1 }, set: Set(2) { 1, 2 }, text: `<'\"&>` }";
    reads("typed", &format!("interface Data {{{data}\n}}"), &written(), read);
}

#[test]
fn a_list_gives_back_what_it_had_without_a_value() {
    let data = "interface Data {\n  texts: (string | undefined)[];\n  dates: (Date | undefined)[];\n\
                \x20 pair: [Date | undefined, i32];\n  map: Map<string, Date | undefined>;\n  set: Set<i32 | undefined>;\n\
                \x20 nulls: (Date | null)[];\n  wrong?: Date;\n}";
    let given = "{\"texts\":[\"a\",null],\"dates\":[\"1970-01-01T00:00:00.000Z\",null],\"pair\":[null,1],\
                 \"map\":[[\"a\",null]],\"set\":[1,null],\"nulls\":[null],\"wrong\":null}";
    let read = "{ texts: [ 'a', undefined ], dates: [ 1970-01-01T00:00:00.000Z, undefined ], pair: [ undefined, 1 ], \
                map: Map(1) { 'a' => undefined }, set: Set(2) { 1, undefined }, nulls: [ null ], wrong: Invalid Date }";
    reads("missing", data, given, read);
}

#[test]
fn a_type_that_names_itself_reads_each_of_its_levels() {
    let declared = "type Nested = Date | Nested[];\n\
                interface Tree { at: Date; all: Tree[] }\ninterface Line { size: i64; next: Line | null }\n\
                interface Data { nested: Nested; tree: Tree; line: Line; again: Tree }";
    let at = "\"1970-01-01T00:00:00.000Z\"";
    let tree = format!("{{\"at\":{at},\"all\":[{{\"at\":{at},\"all\":[]}}]}}");
    let given = format!(
        "{{\"nested\":[{at},[{at}]],\"tree\":{tree},\"line\":{{\"size\":1,\"next\":{{\"size\":2,\"next\":null}}}},\
         \"again\":{tree}}}"
    );
    let day = "1970-01-01T00:00:00.000Z";
    let tree = format!("{{ at: {day}, all: [ {{ at: {day}, all: [] }} ] }}");
    let read = format!(
        "{{ nested: [ {day}, [ {day} ] ], tree: {tree}, line: {{ size: 1n, next: {{ size: 2n, next: null }} }}, \
         again: {tree} }}"
    );
    reads("nested", declared, &given, &read);
}

/// Checks that an island with the props that `data` declares as `Data` reads `given`, in both builds, as `read`.
fn reads(name: &str, data: &str, given: &str, read: &str) {
    let code = format!(
        "import {{ island }} from \"rt:ui\";\n{data}\n\
         export const Typed = island((props: Data) => props === undefined, undefined, \"\");\n\
         export function read(props: Data): Data {{ return props; }}\n"
    );
    let checked = checked(&[("typed.tsx", &code)]);
    let mut types = checked.program.types.clone();
    let props = found(&checked.program, &mut types).remove(0).props;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (build, is_release) in [("development", false), ("release", true)] {
        let settings = Settings {
            is_release,
            is_hot: false,
            library: &library_text,
            messages: &HashMap::new(),
            stubs: &NoStubs,
            has_links: false,
            first: &[],
            served: &|name, _| format!("{name}.js"),
        };
        let made = write(&checked.program, &[Wanted { file: 0, export: "read".to_owned(), props }], &settings);
        assert_eq!(made.problems, []);
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("client-props-{name}-{build}"));
        fs::create_dir_all(&folder).expect("a folder");
        fs::write(folder.join("package.json"), "{\"type\":\"module\"}").expect("the package");
        fs::write(folder.join("run.mjs"), RUNNER).expect("the runner");
        fs::write(folder.join("props.json"), given).expect("the props");
        for module in &made.modules {
            fs::write(folder.join(&module.name), &module.text).expect("a module");
        }
        let (at, export) = made.wanted[0].as_ref().expect("the function");
        let mut node = Command::new(node_of_tests(&root).expect("Node.js"));
        node.current_dir(&folder).args(["run.mjs", &format!("./{}", made.modules[*at].name), export, "props.json"]);
        let ran = node.output().expect("Node.js runs");
        assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
        assert_eq!(String::from_utf8(ran.stdout).expect("a text").trim_end(), read, "{name} {build}");
    }
}
