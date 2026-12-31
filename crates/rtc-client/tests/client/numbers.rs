//! The native numbers and `rt:num` in an island: the programs that the tests of the server run give the same as
//! JavaScript, in a development build and in a release one.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use xtask::strict_suite::node_of_tests;

use rtc_client::{Client, NOT_IN_BROWSER, NoStubs, Settings, Wanted, write};
use rtc_types::intern::Type;

use crate::support::{checked, client, library_text};

const RUNNER: &str = include_str!("runner.mjs");
/// The programs of `crates/rtc-tests` whose `run` gives a text.
const FOLDERS: [&str; 3] = ["overflow", "lower/js", "std/num"];
/// The one of `std/num` that the server needs its own file for: it measures the library whole.
const OF_THE_SERVER: &str = "mod";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The line that `runner.mjs` prints of a program that gives `text`, or throws an error with the code `code`.
fn line(result: Result<&str, &str>) -> String {
    let (name, text) = match result {
        Ok(text) => ("gave", text),
        Err(code) => ("threw", code),
    };
    format!("{{\"{name}\":\"{}\"}}", text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))
}

/// A folder with `runner.mjs`.
fn folder(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("client-numbers-{name}"));
    fs::create_dir_all(&folder).expect("a folder");
    fs::write(folder.join("package.json"), "{\"type\":\"module\"}").expect("the package");
    fs::write(folder.join("runner.mjs"), RUNNER).expect("the runner");
    folder
}

/// What the function `name` of each of `programs`, given by a name and its code, gives in the build `is_release`.
fn printed(programs: &[(String, String)], name: &str, is_release: bool) -> Vec<String> {
    let folder = folder(&format!("{name}-{is_release}"));
    let mut places = Vec::new();
    for (program, code) in programs {
        places.push(placed(&folder, program, &client(&[("main.ts", code)], &[name], is_release)));
    }
    run(&folder, &places)
}

/// Writes the modules of `made` in the folder `program`, and gives the place of its function for `runner.mjs`.
fn placed(folder: &Path, program: &str, made: &Client) -> String {
    assert_eq!(made.problems, [], "{program}");
    let own = folder.join(program);
    fs::create_dir_all(&own).expect("a folder");
    for module in &made.modules {
        fs::write(own.join(&module.name), &module.text).expect("a module");
    }
    let (module, exported) = made.wanted[0].as_ref().expect("the function");
    format!("{program}/{}#{exported}", made.modules[*module].name)
}

/// The lines that `runner.mjs` of `folder` prints of the functions at `places`.
fn run(folder: &Path, places: &[String]) -> Vec<String> {
    let node = node_of_tests(&root()).expect("Node.js");
    let ran = Command::new(node).arg(folder.join("runner.mjs")).args(places).output().expect("Node.js runs");
    assert!(ran.status.success(), "{}", String::from_utf8_lossy(&ran.stderr));
    String::from_utf8(ran.stdout).expect("a text").lines().map(str::to_owned).collect()
}

fn is_program(path: &Path) -> bool {
    path.extension().is_some_and(|end| end == "ts") && path.file_stem().is_some_and(|name| name != OF_THE_SERVER)
}

/// The programs of a folder, each with its place.
fn programs(folder: &str) -> Vec<(PathBuf, String)> {
    let entries = fs::read_dir(root().join("crates/rtc-tests").join(folder)).expect("the programs");
    let paths = entries.map(|entry| entry.expect("an entry").path());
    let mut paths: Vec<PathBuf> = paths.filter(|path| is_program(path)).collect();
    paths.sort();
    paths.into_iter().map(|path| (path.clone(), fs::read_to_string(path).expect("a program"))).collect()
}

/// What the program at `path` gives on the server: its `.out`, or `// @throws: <code>` in a development build and its
/// `.release.out` in a release one.
fn expected(path: &Path, code: &str, is_release: bool) -> String {
    let read = |end: &str| fs::read_to_string(path.with_extension(end)).expect("the output");
    match code.lines().next().and_then(|first| first.strip_prefix("// @throws: ")) {
        Some(_) if is_release => line(Ok(&read("release.out"))),
        Some(thrown) => line(Err(thrown)),
        None => line(Ok(&read("out"))),
    }
}

#[test]
fn an_island_computes_with_integers_what_the_server_does() {
    let all: Vec<(PathBuf, String)> = FOLDERS.into_iter().flat_map(programs).collect();
    let name = |path: &Path| path.file_stem().expect("a name").to_string_lossy().into_owned();
    let named: Vec<(String, String)> = all.iter().map(|(path, code)| (name(path), code.clone())).collect();
    for is_release in [false, true] {
        let given = printed(&named, "run", is_release);
        let wanted = all.iter().map(|(path, code)| (name(path), expected(path, code, is_release)));
        let wrong: Vec<String> = wanted
            .zip(&given)
            .filter(|((_, wanted), given)| wanted != *given)
            .map(|((name, wanted), given)| format!("{name}, release={is_release}\n  {given}\n  {wanted}"))
            .collect();
        assert_eq!(given.len(), all.len());
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}

#[test]
fn an_operation_whose_integers_have_no_type_is_a_problem() {
    let code = "import { idiv, type IntType } from \"rt:num\";\n\
        function half<T extends IntType>(a: T, b: T): T {\n  return idiv(a, b);\n}\n\
        export function run(): string {\n  const two: i32 = 2;\n  return `${half(two, two)}`;\n}\n";
    let made = client(&[("main.ts", code)], &["run"], false);
    let found: Vec<(&str, &str)> = made.problems.iter().map(|one| (one.code, one.message.as_str())).collect();
    let message = "An island cannot use an operation of `rt:num` here, where the type of its integers is not known: \
                   name it in the call.";
    assert_eq!(found, [(NOT_IN_BROWSER, message)]);
}

#[test]
fn only_an_island_that_needs_a_result_of_the_build_is_wrong() {
    let code = "const table = comptime(() => [1, 2]);\n\
        export function run(): string {\n  return \"none\";\n}\n\
        export function wrong(): number {\n  return table.length;\n}\n";
    assert_eq!(client(&[("main.ts", code)], &["run"], false).problems, []);
    let made = client(&[("main.ts", code)], &["wrong"], false);
    let found: Vec<(&str, &str)> = made.problems.iter().map(|one| (one.code, one.message.as_str())).collect();
    let message = "An island cannot use `comptime`, which has no code for the browser.";
    assert_eq!(found, [(NOT_IN_BROWSER, message)]);
    assert_eq!(&code[made.problems[0].span.lo.0 as usize - 1..][..8], "comptime");
}

#[test]
fn an_island_has_only_the_conversions_that_it_uses() {
    let code = "import { u8 } from \"rt:num\";\nexport function run(): string {\n  return `${u8.MAX}`;\n}\n";
    let made = client(&[("main.ts", code)], &["run"], false);
    assert_eq!(made.problems, []);
    let all: String = made.modules.iter().map(|module| module.text.as_str()).collect();
    assert!(all.contains("u8.MAX") && !all.contains("i32.MAX") && !all.contains("i64.MAX"), "{all}");
}

/// `kind` is a `bigint`, and after the test its type is `0 | 1`, which are values of a `number`.
#[test]
fn an_integer_that_a_test_leaves_with_literals_is_a_number() {
    let code = "interface Of { kind: i64 }\n\
        function plain(kind: i64, of: Of): string {\n  \
        if ((kind !== 0 && kind !== 1) || of.kind !== 1) {\n    return \"other\";\n  }\n  \
        const held = { kind };\n  const next: number = kind;\n  const again: i64 = kind;\n  \
        return `${next + 0.5} ${held.kind === 1} ${of.kind + 0.5} ${typeof kind} ${again + 1}`;\n}\n\
        export function run(): string {\n  return plain(1, { kind: 1 }) + plain(2, { kind: 1 });\n}\n";
    let given = printed(&[("narrowed".to_owned(), code.to_owned())], "run", false);
    assert_eq!(given, [line(Ok("1.5 true 1.5 number 2other"))]);
}

#[test]
fn a_decimal_of_the_props_is_one_in_the_browser() {
    let code = "import { decimal } from \"rt:num\";\n\
        interface Props { price: decimal; more?: decimal; all: readonly (decimal | null)[]; mixed: decimal | number }\n\
        export function run({ price, more, all, mixed }: Props): string {\n  \
        const rest = all.map((one) => one === null ? \"none\" : one.neg().toString()).join();\n  \
        return `${price.add(decimal.ONE)} ${more === undefined} ${rest} ${mixed instanceof decimal}`;\n}\n";
    let checked = checked(&[("main.ts", code)]);
    let program = &checked.program;
    let symbol = program.symbols.iter().find(|symbol| symbol.name == "run" && symbol.file == 0).expect("the function");
    let Type::Object { calls, .. } = program.types.get(symbol.ty) else { panic!("a function") };
    let settings = Settings {
        is_release: false,
        is_hot: false,
        library: &library_text,
        messages: &HashMap::new(),
        stubs: &NoStubs,
        has_links: false,
        first: &[],
        served: &|name, _| format!("{name}.js"),
    };
    let wanted = Wanted { file: 0, export: "run".to_owned(), props: Some(calls[0].params[0].ty) };
    let folder = folder("props");
    let place = placed(&folder, "decimal", &write(program, &[wanted], &settings));
    let props = r#"{"price":"0.10","all":["2.5",null],"mixed":"3"}"#;
    assert_eq!(run(&folder, &[format!("{place}#{props}")]), [line(Ok("1.10 true -2.5,none true"))]);
}
