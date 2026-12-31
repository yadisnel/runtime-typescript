//! `cargo xtask test262`: how a test is read, rewritten, chosen and run. The official compiler, the
//! reference engine and `rt` are scripts that behave as the real ones do with the texts of these tests.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use xtask::strict_suite::Compiler;
use xtask::temp::TempDir;
use xtask::test262::{
    FOLDER, Options, Test, Tools, Types, command, kept, members, options, parse, pinned, rewrite, selection, tests,
    unlisted, write_selection,
};

fn temp(tag: &str) -> TempDir {
    TempDir::new(&format!("test262-tests-{tag}")).expect("a folder")
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("folder");
    std::fs::write(path, text).expect("write");
}

fn script(path: &Path, text: &str) -> PathBuf {
    write(path, text);
    assert!(std::process::Command::new("chmod").arg("+x").arg(path).status().expect("chmod").success());
    path.to_path_buf()
}

fn listed(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn types(pairs: &[(&str, &str)]) -> Types {
    pairs.iter().map(|(name, ty)| ((*name).to_owned(), (*ty).to_owned())).collect()
}

/// A module without the lines that the rewrite puts around the test.
fn body(text: &str, types: &Types) -> String {
    let module = rewrite(text, "./harness", types);
    let lines = module.lines().filter(|line| !line.starts_with("import {") && *line != "export {};");
    lines.collect::<Vec<_>>().join("\n")
}

fn plain(text: &str) -> String {
    body(text, &Vec::new())
}

#[test]
fn the_front_matter_gives_the_harness_the_flags_and_whether_it_fails() {
    let text = "// license\n/*---\ndescription: x\nincludes: [a.js, b.js]\nflags:\n  - async\n  - raw\nfeatures: [Symbol, Set]\n---*/\nf();\n";
    let expected = Test {
        name: "built-ins/A/b".to_owned(),
        body: "// license\n\nf();\n".to_owned(),
        includes: vec!["a.js".to_owned(), "b.js".to_owned()],
        features: vec!["Symbol".to_owned(), "Set".to_owned()],
        flags: vec!["async".to_owned(), "raw".to_owned()],
        negative: false,
    };
    assert_eq!(parse("built-ins/A/b", text), Some(expected));
    let negative = parse("n", "/*---\nnegative:\n  phase: parse\n  type: SyntaxError\n---*/\n").expect("a test");
    assert!(negative.negative && negative.includes.is_empty() && negative.flags.is_empty());
    assert_eq!(parse("none", "f();\n"), None);
    assert_eq!(parse("open", "/*---\nf();\n"), None);
}

#[test]
fn variables_and_comparisons_are_those_of_the_subset() {
    assert_eq!(
        plain("var a = 1; // var\nif (a == 1 || a != b.var) \"a == b\";"),
        "let a = 1; // var\nif (a === 1 || a !== b.var) \"a == b\";"
    );
    assert_eq!(
        plain("a === b; a !== b; /* a == b */ x = /[/]=='/g; y = a / b == c / d;"),
        "a === b; a !== b; /* a == b */ x = /[/]=='/g; y = a / b === c / d;"
    );
    assert_eq!(plain("s = 'it\\'s == '; t = `==`; return /==/; /*"), "s = 'it\\'s == '; t = `==`; return /==/; /*");
}

#[test]
fn a_collection_that_says_nothing_of_what_it_holds_takes_its_types() {
    assert_eq!(
        plain("a = [new Map(), new Array(), new Array(3), new WeakMap()];"),
        "a = [new Map<unknown, unknown>(), new Array<unknown>(), new Array<unknown>(3), \
         new WeakMap<WeakKey, unknown>()];"
    );
    let said = "new Set(); new WeakSet(); new Map(entries); new Array(n); new Array(1, 2); new Array(\"a\"); new Other(); o.Set(); Map(); \
                let held = new Array(); held[0] = 1;";
    assert_eq!(plain(said), said);
}

#[test]
fn the_functions_of_the_harness_are_imported_when_the_test_uses_them() {
    let module =
        rewrite("assert(a);\nassert.throws(TypeError, f);\nthrow new Test262Error();", "../harness", &Vec::new());
    assert_eq!(
        module,
        "import { Test262Error, assert } from \"../harness\";\nassert.ok(a);\nassert.throws(\"TypeError\", f);\nthrow new Test262Error();\nexport {};\n"
    );
    assert_eq!(rewrite("f();", "./harness", &Vec::new()), "f();\nexport {};\n");
    assert_eq!(
        plain("assert.throws(errors[0], f); assert.throwsAsync(RangeError, g); assert.throws(expected, f);"),
        "assert.throws(errors[0], f); assert.throwsAsync(\"RangeError\", g); assert.throws(expected, f);"
    );
    let waits = rewrite("p.then($DONE, $DONE);", "./harness", &Vec::new());
    assert_eq!(waits, "import { $DONE, finished } from \"./harness\";\np.then($DONE, $DONE);\nawait finished;\n");
    assert_eq!(plain("asyncTest(async function () {});"), "await asyncTest(async function () {});");
}

#[test]
fn a_test_over_the_classes_of_typed_arrays_is_a_block_for_each_class() {
    let big = plain(
        "testWithBigIntTypedArrayConstructors(function(TA, makeCtorArg) {\n  new TA(makeCtorArg([1n])).TA;\n}, null, [\"passthrough\"]);",
    );
    let block = |class: &str| format!("{{\nnew {class}(arrayArgument([1n])).TA;\n}}\n");
    assert_eq!(big, format!("{}{};", block("BigInt64Array"), block("BigUint64Array")));
    let count = |text: &str| plain(text).matches("new ").count();
    assert_eq!(count("testWithTypedArrayConstructors(TA => { new TA(); });"), 10);
    assert_eq!(count("testWithTypedArrayConstructors((TA) => { new TA(); });"), 10);
    assert_eq!(count("testWithTypedArrayConstructors(function(TA) { new TA(); }, floatArrayConstructors);"), 3);
    assert_eq!(count("testWithTypedArrayConstructors(function(TA) { new TA(); }, null, null, [\"immutable\"]);"), 10);
    assert_eq!(count("testWithTypedArrayConstructors(function(TA) {}, null);"), 0);
    for left in [
        "testWithTypedArrayConstructors(run);",
        "testWithTypedArrayConstructors;",
        "testWithTypedArrayConstructors(function(TA) { new TA(); }, [Int8Array]);",
        "testWithTypedArrayConstructors(function(TA) { new TA(); }, null, [\"arraybuffer\"]);",
        "testWithTypedArrayConstructors(function(TA) { new TA(); }, null, null, [\"passthrough\"]);",
        "testWithTypedArrayConstructors(function(TA, a, b) { new TA(); });",
        "testWithTypedArrayConstructors(function(TA) { new TA(); }",
    ] {
        assert_eq!(plain(left), left);
    }
}

#[test]
fn a_name_takes_its_type_where_it_is_declared() {
    let names = types(&[("val", "number"), ("x", "string")]);
    assert_eq!(
        body("function f(val, x) { return val + o.val; }", &names),
        "function f(val: number, x: string) { return val + o.val; }"
    );
    assert_eq!(
        body("a.map(val => val); a.map((val) => g(val));", &names),
        "a.map((val: number) => val); a.map((val: number) => g(val));"
    );
    assert_eq!(body("var x; let val = 1; g(val, x);", &names), "let x: string | undefined; let val = 1; g(val, x);");
    assert_eq!(
        body("a.map(function(val) { return (val); }); if (h(val)) {}", &names),
        "a.map(function(val: number) { return (val); }); if (h(val)) {}"
    );
}

#[test]
fn a_member_that_the_contracts_do_not_have_is_named() {
    let members = listed(&["Object.keys", "Array.prototype.map", "Array.from"]);
    let found = |text: &str| unlisted(text, &members);
    assert_eq!(found("; Object.keys(a); Array.prototype.map; a.Object.create;"), None);
    assert_eq!(found("Object.create(b);"), Some("Object.create".to_owned()));
    assert_eq!(found("; Object.keys(a); Object.create(b);"), Some("Object.create".to_owned()));
    assert_eq!(found("; Other.create(b); Arr.from(c);"), None);
}

const CONTRACT: &str = "# Contract\n\n### `Array.prototype.map`\n\ntext\n\n### `Array.from`\n\n### `RegExp.escape`\n\n### `Intl.Collator.prototype.compare`\n\n### `Intl.getCanonicalLocales`\n\n### `String.prototype.at`\n";

/// The official compiler: `BAD` is an error, a parameter `(val)` has no type, and one of `NUMBER` wants a number.
const FAKE_TSC: &str = r#"#!/bin/bash
[ "$1 $2 $5" = "-p . --noEmit" ] || { echo "arguments $*"; exit 9; }
[ -f tsconfig.json ] && [ -f src/harness.ts ] || { echo "no project"; exit 9; }
code=0
for file in $(find src -name '*.ts' | sort); do
  grep -q BAD "$file" && { echo "$file(1,1): error TS2345: bad"; code=2; }
  place=$(awk 'at = index($0, "function(val)") { print NR "," at + 9; exit }' "$file")
  [ -n "$place" ] && { echo "$file($place): error TS7006: Parameter 'val' implicitly has an 'any' type."; code=2; }
  grep -q 'NUMBER' "$file" && ! grep -q 'val: number' "$file" && { echo "$file(1,1): error TS2322: bad"; code=2; }
done
exit $code
"#;
/// The reference engine: `node --no-warnings -e <program> <files>` fails for a module with `FAILS`, and for the files of
/// an original test when the last one, the test, has `ENGINE`.
const FAKE_NODE: &str = "#!/bin/bash\n[ \"$2\" = \"-e\" ] || exit 9\n[ \"$TZ\" = UTC ] || exit 9\n[ $# = 4 ] && { ! grep -q FAILS \"$4\"; exit; }\n! grep -q ENGINE \"${@: -1}\"\n";

/// A repository with the contract, the harness and a suite of `files`, and the tools that judge it.
fn repository(tag: &str, files: &[(&str, &str)]) -> (TempDir, Tools) {
    let root = temp(tag);
    write(&root.join("contracts/language/api-array.md"), CONTRACT);
    write(&root.join("contracts/language/notes.md"), "### `Object.create`\n");
    write(&root.join(FOLDER).join("harness.ts"), "export const assert = 1;\n");
    for area in ["built-ins", "intl402"] {
        std::fs::create_dir_all(root.join("suite/test").join(area)).expect("folder");
    }
    for (name, text) in files {
        write(&root.join("suite/test").join(name), text);
    }
    let features = "# Features\n## Proposed language features\n# https://example.com\nlater # note\n\n## Standard language features\nSet\n";
    write(&root.join("suite/features.txt"), features);
    let tools = Tools { tsc: script(&root.join("tsc"), FAKE_TSC), node: script(&root.join("node"), FAKE_NODE) };
    (root, tools)
}

#[test]
fn the_tests_are_those_of_the_objects_of_the_contracts() {
    let test = "/*---\n---*/\n";
    let names = [
        "built-ins/Array/length.js",
        "built-ins/Array/prototype/map/a.js",
        "built-ins/Array/prototype/map/a_FIXTURE.js",
        "built-ins/Array/prototype/map/README.md",
        "built-ins/Proxy/a.js",
        "intl402/Collator/prototype/compare/a.js",
        "intl402/Intl/getCanonicalLocales/a.js",
        "intl402/Locale/a.js",
        "intl402/String/prototype/at/a.js",
        "intl402/taint.js",
        "language/a.js",
    ];
    let files: Vec<(&str, &str)> = names.iter().map(|name| (*name, test)).collect();
    let (root, _) = repository("suite", &files);
    let members = members(&root.join("contracts/language")).expect("the contracts");
    assert_eq!(members.len(), 6, "{members:?}");
    let found: Vec<String> =
        tests(&root.join("suite"), &members).expect("the suite").into_iter().map(|test| test.name).collect();
    assert_eq!(
        found,
        [
            "built-ins/Array/length",
            "built-ins/Array/prototype/map/a",
            "intl402/Collator/prototype/compare/a",
            "intl402/Intl/getCanonicalLocales/a",
            "intl402/String/prototype/at/a",
            "intl402/taint",
        ]
    );
    write(&root.join("suite/test/built-ins/Array/bad.js"), "f();\n");
    assert_eq!(tests(&root.join("suite"), &members), Err("built-ins/Array/bad.js: no front matter".to_owned()));
    assert!(tests(&root.join("absent"), &members).unwrap_err().contains("absent"));
}

#[test]
fn a_selection_keeps_what_both_checkers_and_the_engine_accept() {
    let test = |front: &str, body: &str| format!("/*---\n{front}---*/\n{body}\n");
    let map = "built-ins/Array/prototype/map";
    let texts = [
        (format!("{map}/bad.js"), test("", "BAD();")),
        (format!("{map}/engine.js"), test("features: [Set]\n", "FAILS(ENGINE);")),
        (format!("{map}/fails.js"), test("features: [later]\n", "FAILS();")),
        (format!("{map}/flag.js"), test("flags: [module]\n", "")),
        (format!("{map}/good.js"), test("", "[1].map((n) => n);")),
        (format!("{map}/harness.js"), test("includes: [other.js]\n", "")),
        (format!("{map}/negative.js"), test("negative:\n  type: Error\n", "")),
        (format!("{map}/number.js"), test("", "NUMBER = function(val) {};")),
        (format!("{map}/proposed.js"), test("features: [Set, later]\n", "FAILS(ENGINE);")),
        (format!("{map}/rule.js"), test("", "eval(\"1\");")),
        (format!("{map}/typed.js"), test("", "let f = 1;\nlet g = function(val) {};")),
        (format!("{map}/untyped.js"), test("", "let BAD = function(val) {};")),
        (format!("{map}/uses.js"), test("", "Array.of(1);")),
        ("built-ins/Array/of/a.js".to_owned(), test("", "")),
        ("built-ins/RegExp/unicodeSets/a.js".to_owned(), test("", "/a/v;")),
        ("built-ins/Array/Symbol.species/a.js".to_owned(), test("", "f();")),
    ];
    let files: Vec<(&str, &str)> = texts.iter().map(|(name, text)| (name.as_str(), text.as_str())).collect();
    let (root, tools) = repository("select", &files);
    let summary = write_selection(&root, &root.join("suite"), &tools, 2);
    assert_eq!(summary, Ok("test262: 6 of 16 tests kept, 1 refused by design\n".to_owned()));
    let written = std::fs::read_to_string(root.join(FOLDER).join("selection.tsv")).expect("the selection");
    let expected = "built-ins/Array/Symbol.species/a\n\
        built-ins/Array/of/\t1 left out\t1 Array.of is not in the contracts\n\
        built-ins/Array/prototype/map/\t9 left out\t2 TS2345, 1 Array.of is not in the contracts, 1 flag module, \
        1 harness other.js, 1 negative, 1 proposal later, 1 strict::eval, 1 the rewrite changes it\n\
        built-ins/Array/prototype/map/engine\n\
        built-ins/Array/prototype/map/good\n\
        built-ins/Array/prototype/map/number\tval: number\n\
        built-ins/Array/prototype/map/typed\tval: unknown\n\
        built-ins/RegExp/unicodeSets/a\n";
    assert_eq!(written, expected);
    let refused = std::fs::read_to_string(root.join(FOLDER).join("refused.tsv")).expect("the refused tests");
    assert_eq!(refused, "built-ins/Array/prototype/map/rule\tstrict::eval\n");
    std::fs::remove_file(root.join("suite/features.txt")).expect("the features");
    assert!(write_selection(&root, &root.join("suite"), &tools, 2).unwrap_err().contains("features.txt"));
}

#[test]
fn a_tool_that_does_not_run_stops_the_selection() {
    let (root, tools) = repository("tools", &[("built-ins/Array/a.js", "/*---\n---*/\nf();\n")]);
    let run = |tools: &Tools| write_selection(&root, &root.join("suite"), tools, 1).unwrap_err();
    assert!(run(&Tools { tsc: root.join("no-tsc"), node: tools.node.clone() }).contains("no-tsc"));
    assert!(run(&Tools { tsc: tools.tsc.clone(), node: root.join("no-node") }).contains("no-node"));
    let broken = script(&root.join("broken"), "#!/bin/bash\necho lost\nexit 3\n");
    assert!(run(&Tools { tsc: broken, node: tools.node.clone() }).contains("lost"));
}

#[test]
fn a_selection_is_read_back() {
    let judged = vec![
        ("a/b/one".to_owned(), Ok(types(&[("i", "number"), ("obj", "readonly unknown[]")]))),
        ("a/b/two".to_owned(), Ok(Vec::new())),
        ("a/three".to_owned(), Err("negative".to_owned())),
    ];
    let text = selection(&judged);
    assert_eq!(text, "a/\t1 left out\t1 negative\na/b/one\ti: number, obj: readonly unknown[]\na/b/two\n");
    let one = ("a/b/one".to_owned(), types(&[("i", "number"), ("obj", "readonly unknown[]")]));
    let two = ("a/b/two".to_owned(), Vec::new());
    assert_eq!(kept(&text, ""), vec![one, two.clone()]);
    assert_eq!(kept(&text, "two"), vec![two]);
}

/// `rt`: a program is a script that fails when the module has `FAILS`; one with `BAD` does not compile.
struct FakeRt;

impl Compiler for FakeRt {
    fn build(&self, source: &Path, out_dir: &Path, release: bool) -> Result<PathBuf, String> {
        let text = std::fs::read_to_string(source).map_err(|error| error.to_string())?;
        assert!(source.with_file_name("harness.ts").is_file(), "the harness is beside the test");
        if text.contains("BAD") {
            return Err("type::mismatch".to_owned());
        }
        let code = i32::from(text.contains("FAILS") || release);
        Ok(script(&out_dir.join("program"), &format!("#!/bin/bash\necho wrong >&2\nexit {code}\n")))
    }
}

/// A repository `name` with three tests kept, of which `a/good` passes, and its empty tables.
fn with_tables(name: &str) -> TempDir {
    let test = |body: &str| format!("/*---\n---*/\n{body}\n");
    let (good, bad, fails) = (test("f();"), test("BAD();"), test("FAILS();"));
    let files = [("a/good.js", good.as_str()), ("a/bad.js", bad.as_str()), ("a/fails.js", fails.as_str())];
    let (root, _) = repository(name, &files);
    table(&root, "selection.tsv", "a/\t1 left out\t1 negative\na/bad\na/fails\na/good\n");
    for name in ["divergences.tsv", "failing.tsv", "refused.tsv"] {
        table(&root, name, "");
    }
    root
}

fn table(root: &Path, name: &str, text: &str) {
    write(&root.join(FOLDER).join(name), text);
}

fn run(root: &Path, filter: &str, release: bool) -> Result<String, String> {
    let options = Options { release, filter: filter.to_owned(), ..Options::default() };
    command(root, &root.join("suite"), &options, &FakeRt, 2)
}

/// The last line of a report.
fn counts(passed: usize, failed: usize, [divergences, known, refused]: [usize; 3]) -> String {
    format!(
        "test262: {passed} passed, {failed} failed; {divergences} divergences, {known} known failures, {refused} refused \
         by design\n"
    )
}

#[test]
fn the_tests_kept_are_built_and_run() {
    let root = with_tables("run");
    assert_eq!(run(&root, "good", false), Ok(counts(1, 0, [0, 0, 0])));
    assert!(run(&root, "good", true).unwrap_err().ends_with(&counts(0, 1, [0, 0, 0])));
    let report = run(&root, "", false).unwrap_err();
    assert!(report.starts_with("test262: a/bad FAILED: type::mismatch\ntest262: a/fails FAILED: "), "{report}");
    assert!(report.ends_with(&format!(": wrong\n{}", counts(1, 2, [0, 0, 0]))), "{report}");
    assert!(run(&root, "absent", false).unwrap_err().contains("`absent`"));
    for name in ["selection.tsv", "divergences.tsv", "failing.tsv", "refused.tsv"] {
        let path = root.join(FOLDER).join(name);
        let text = std::fs::read_to_string(&path).expect("the table");
        std::fs::remove_file(&path).expect("the table");
        assert!(run(&root, "", false).unwrap_err().contains(name));
        write(&path, &text);
    }
}

#[test]
fn a_test_of_a_table_has_to_fail() {
    let root = with_tables("tables");
    table(&root, "divergences.tsv", "a/bad\tJD-1\na/fails\tJD-2\n");
    assert_eq!(run(&root, "", false), Ok(counts(1, 0, [2, 0, 0])));
    table(&root, "divergences.tsv", "a/bad\tJD-1\na/fails\tJD-2\na/good\tJD-3\n");
    let report = run(&root, "", false).unwrap_err();
    assert!(report.starts_with("test262: a/good passes and is in divergences.tsv\n"), "{report}");
    table(&root, "divergences.tsv", "a/bad\tJD-1\n");
    table(&root, "failing.tsv", "a/fails\ta defect\n");
    assert_eq!(run(&root, "", false), Ok(counts(1, 0, [1, 1, 0])));
    table(&root, "failing.tsv", "a/fails\ta defect\na/good\ta defect\n");
    let report = run(&root, "", false).unwrap_err();
    assert!(report.starts_with("test262: a/good passes and is in failing.tsv\n"), "{report}");
}

#[test]
fn the_known_failures_of_a_cause_run_alone() {
    let root = with_tables("cause");
    table(&root, "failing.tsv", "a/bad\tno type\na/fails\ta wrong text\na/good\ta wrong number\n");
    let run = |cause: &str| {
        let options = Options { cause: cause.to_owned(), ..Options::default() };
        command(&root, &root.join("suite"), &options, &FakeRt, 2)
    };
    assert_eq!(run("number"), Ok("test262: 1 of 1 known failures pass\n".to_owned()));
    let report = run("wrong").unwrap_err();
    assert!(report.starts_with("test262: a/fails FAILED: "), "{report}");
    assert!(report.ends_with("test262: 1 of 2 known failures pass\n"), "{report}");
    assert_eq!(run("other"), Err("test262: no known failure has `other` in its cause\n".trim_end().to_owned()));
}

#[test]
fn a_refused_test_has_to_break_its_rule() {
    let root = with_tables("refused");
    table(&root, "refused.tsv", "a/good\tstrict::eval\n");
    let report = run(&root, "good", false).unwrap_err();
    let problem = "test262: a/good: no strict rule refuses it, and refused.tsv says strict::eval\n";
    assert!(report.starts_with(problem), "{report}");
    assert!(report.ends_with(&counts(1, 1, [0, 0, 1])), "{report}");
}

#[test]
fn the_options_of_the_command() {
    let read = |args: &[&str]| options("test262", &args.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>());
    assert_eq!(read(&[]), Ok(Options::default()));
    let all = Options { select: true, release: true, filter: "Array".to_owned(), cause: "shape".to_owned() };
    assert_eq!(read(&["--select", "--release", "--filter", "Array", "--cause", "shape"]), Ok(all));
    assert_eq!(read(&["--cause"]), Err("--cause needs a text".to_owned()));
    let other = options("wpt", &["--cause".to_owned(), "shape".to_owned()]);
    assert_eq!(other, Err("wpt: unknown argument `--cause`".to_owned()));
    assert_eq!(read(&["--filter"]), Err("--filter needs a text".to_owned()));
    assert_eq!(read(&["--all"]), Err("test262: unknown argument `--all`".to_owned()));
}

#[test]
fn the_pinned_suite_is_extracted_once() {
    let root = temp("pinned");
    write(&root.join("source/test262-0/test/a.js"), "/*---\n---*/\n");
    let fetch = "#!/bin/bash\n[ \"$1\" = test262 ] || exit 9\ntar -czf \"$2/archive\" -C source test262-0 && echo \"$2/archive\"\n";
    write(&root.join("scripts/fetch-pinned.sh"), fetch);
    let suite = pinned(&root).expect("the suite");
    assert!(suite.join("test/a.js").is_file());
    write(&root.join("scripts/fetch-pinned.sh"), "#!/bin/bash\nexit 1\n");
    assert_eq!(pinned(&root), Ok(suite), "it is not downloaded again");
    let empty = temp("pinned-bad");
    write(&empty.join("scripts/fetch-pinned.sh"), "#!/bin/bash\necho text > \"$2/archive\"; echo \"$2/archive\"\n");
    assert!(pinned(&empty).unwrap_err().contains("could not be extracted"));
}
