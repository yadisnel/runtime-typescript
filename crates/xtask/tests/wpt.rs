//! `cargo xtask wpt`: how a file of the Web Platform Tests is split, rewritten, chosen and run. The
//! official compiler, the reference engine and `rt` are scripts that behave as the real ones do with these texts.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use xtask::strict_suite::Compiler;
use xtask::temp::TempDir;
use xtask::wpt::{
    FOLDER, File, Group, Options, Tools, command, exported, file, groups, is_whole, module, names, pinned, rewrite,
    scripts, split, write_selection,
};

const HARNESS: &str = "export function assert_true(): void {}\nexport async function finished(): Promise<void> {}\n\
    export function later<T>(): T | undefined {}\nexport class Test {}\nexport function test(run: (value: unknown) => unknown): void {}\nfunction own() {}\n";

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("folder");
    std::fs::write(path, text).expect("write");
}

fn script(path: &Path, text: &str) -> PathBuf {
    write(path, text);
    assert!(std::process::Command::new("chmod").arg("+x").arg(path).status().expect("chmod").success());
    path.to_path_buf()
}

fn of(text: &str) -> File {
    File::new("a", &[], text)
}

/// The text `text` as a module, without its import and its end.
fn body(text: &str, types: &[(&str, &str)]) -> String {
    let types = types.iter().map(|(name, ty)| ((*name).to_owned(), (*ty).to_owned())).collect();
    let module = rewrite(text, "./harness", &exported(HARNESS), &types);
    let lines: Vec<&str> = module.lines().collect();
    lines[1..lines.len() - 1].join("\n")
}

#[test]
fn a_file_is_split_in_its_tests() {
    let text = "// META: x\n'use strict';\n\nconst a = 1;\nlet b;\ntest(() => {\n  a;\n}, 'one');\n\nfor (const x of [1]) {\n  promise_test(async () => x);\n}\ntest(() => b, 'two')\nb = 2;\nother();\n";
    let file = of(text);
    assert_eq!(file.count(), 3);
    assert_eq!(file.part(&[0]), "const a = 1;\ntest(() => {\n  a;\n}, 'one');");
    assert_eq!(file.part(&[1]), "for (const x of [1]) {\n  promise_test(async () => x);\n}");
    assert_eq!(file.part(&[2]), "let b;\ntest(() => b, 'two')\nb = 2;");
    assert_eq!(file.part(&[0, 2]).matches("test(").count(), 2);
    assert_eq!(file.own_part(1).matches("test(").count(), 1);
    assert!(file.own_part(1).contains("other();"));
}

#[test]
fn a_call_of_a_function_that_defines_tests_is_a_test() {
    let text = "function check(x) {\n  test(() => x);\n}\nfunction twice(x) {\n  check(x);\n}\ntwice(1);\nplain(2);\n";
    let file = of(text);
    assert_eq!(file.count(), 1);
    assert_eq!(file.part(&[0]), text.trim_end().trim_end_matches("\nplain(2);"));
    let with_script = File::new("a", &["const n = 1;\ntest(() => 2);".to_owned()], "test(() => n);\n");
    assert_eq!(with_script.count(), 1, "the tests of a script are not those of the file");
    assert_eq!(with_script.part(&[0]), "const n = 1;\ntest(() => n);");
    assert_eq!(with_script.own_part(0), "test(() => n);");
}

#[test]
fn a_statement_that_goes_on_in_the_next_line_is_one() {
    let text = "const f = async () => {\n}\n, g = 1;\nif (g) {\n}\nelse {\n}\nclass A {\n}\nasync function h() {\n}\nfunction* i() {\n}\nconst { j, k } = f;\ntest(() => { f; g; new A(); h(); i(); j; });\n";
    let part = of(text).part(&[0]);
    assert!(part.starts_with("const f = async () => {\n}\n, g = 1;\nclass A {"), "{part}");
    assert!(part.contains("const { j, k } = f;") && part.contains("function* i()") && !part.contains("else"), "{part}");
}

#[test]
fn the_module_imports_what_it_uses_of_the_harness() {
    let all = exported(HARNESS);
    let names: Vec<&str> = all.iter().map(String::as_str).collect();
    assert_eq!(names, ["Test", "assert_true", "finished", "later", "test"]);
    let module = rewrite("function test() {}\nassert_true(own());", "../harness", &all, &Vec::new());
    assert_eq!(
        module,
        "import { assert_true, finished } from \"../harness\";\nfunction test() {}\nassert_true(own());\nawait finished();\n"
    );
}

#[test]
fn the_text_is_that_of_the_subset() {
    assert_eq!(body("var a = b == c != d.var;", &[]), "let a = b === c !== d.var;");
    assert_eq!(body("self.f(a.self.b, self);", &[]), "f(a.self.b, self);");
    assert_eq!(body("assert_throws_js(TypeError, f);", &[]), "assert_throws_js(\"TypeError\", f);");
    assert_eq!(body("promise_rejects_js(t, RangeError, p);", &[]), "promise_rejects_js(t, \"RangeError\", p);");
    assert_eq!(body("f(TypeError, g); new TypeError(a, b);", &[]), "f(TypeError, g); new TypeError(a, b);");
}

#[test]
fn an_address_without_a_scheme_is_that_of_a_page() {
    let page = |path: &str| format!("new Request(\"https://web-platform.test/{path}\", a);");
    assert_eq!(body("new Request('', a);", &[]), page(""));
    assert_eq!(body("new Request(\"./b/c?d\", a);", &[]), page("b/c?d"));
    assert_eq!(body("new Request('/', a);", &[]), page(""));
    assert_eq!(body("Response.redirect('/a');", &[]), "Response.redirect(\"https://web-platform.test/a\");");
    for same in ["new Request('about:blank');", "new Request(a, '');", "f('/');", "new Request('http://:bad');"] {
        assert_eq!(body(same, &[]), same);
    }
}

#[test]
fn a_name_without_a_type_takes_the_one_given() {
    let types = [("c", "C"), ("d", "D")];
    assert_eq!(body("x => 1; c => c.d;", &types), "x => 1; (c: C) => c.d;");
    assert_eq!(body("function f(c, x) { c.d(); }", &types), "function f(c: C, x) { c.d(); }");
    assert_eq!(
        body("let c, d;\nf({ start(x) { c = x; } });\nc.d(d);\n({ c: 1 });", &types),
        "let c = later<C>(), d = later<D>();\nf({ start(x) { c = x; } });\nc!.d(d!);\n({ c: 1 });"
    );
    assert_eq!(body("const c = 1;\nf(c);", &types), "const c = 1;\nf(c);");
    assert_eq!(body("const c = [];\nc.push(1);", &types), "const c: C[] = [];\nc.push(1);");
    assert_eq!(body("const s = { start(c) { c.d(); } };", &types), "const s = { start(c: C) { c.d(); } };");
    // The one of the method has the type that its caller gives it.
    assert_eq!(
        body("let c;\nf({ start(c) { c.d(); } });\ng(c);", &types),
        "let c = later<C>();\nf({ start(c) { c!.d(); } });\ng(c!);"
    );
    assert_eq!(body("let c;\nif (c) { g(); }", &types), "let c = later<C>();\nif (c!) { g(); }");
}

#[test]
fn brackets_that_do_not_close_are_seen() {
    assert!(is_whole("f({ a: [1] }); // ("));
    assert!(!is_whole("f({ a: [1] ;"));
}

const FAKE_TSC: &str = r#"#!/bin/bash
[ "$1 $2 $5" = "-p . --noEmit" ] || { echo "arguments $*"; exit 9; }
[ -f tsconfig.json ] && [ -f src/harness.ts ] || { echo "no project"; exit 9; }
# With an error of syntax it checks no type.
grep -rl SYNTAX src | sed 's/$/(1,1): error TS1005: syntax/' | grep . && exit 2
code=0
for file in $(find src -name '*.ts' | sort); do
  grep -q BAD "$file" && { echo "$file(1,1): error TS2345: bad"; code=2; }
  place=$(awk 'at = index($0, "c => c") { print NR "," at; exit }' "$file")
  [ -n "$place" ] && { echo "$file($place): error TS7006: Parameter 'c' implicitly has an 'any' type."; code=2; }
  grep -q 'c: unknown' "$file" && { echo "$file(1,1): error TS2571: unknown"; code=2; }
done
exit $code
"#;
/// `node --no-warnings -e <program> <files>`: a module with `FAILS` fails, and an original test with `ENGINE`.
const FAKE_NODE: &str = "#!/bin/bash\n[ \"$2\" = \"-e\" ] || exit 9\n[ $# = 4 ] && { ! grep -q FAILS \"$4\"; exit; }\n\
    [[ \"$4\" = *resources/testharness.js ]] || exit 9\n! grep -q ENGINE \"${@: -1}\"\n";
const FOLDERS: [&str; 17] = [
    "FileAPI",
    "WebCryptoAPI",
    "compression",
    "dom/abort",
    "dom/events",
    "encoding",
    "fetch/api/headers",
    "fetch/api/request",
    "fetch/api/response",
    "hr-time",
    "html/webappapis/atob",
    "streams",
    "url",
    "urlpattern",
    "user-timing",
    "webidl/ecmascript-binding/es-exceptions",
    "xhr/formdata",
];

/// A repository with the harness and a suite of `files`, and the tools that judge it.
fn repository(tag: &str, files: &[(&str, &str)]) -> (TempDir, Tools) {
    let root = TempDir::new(&format!("wpt-tests-{tag}")).expect("a folder");
    write(&root.join(FOLDER).join("harness.ts"), HARNESS);
    for folder in FOLDERS {
        std::fs::create_dir_all(root.join("suite").join(folder)).expect("folder");
    }
    for (name, text) in files {
        write(&root.join("suite").join(name), text);
    }
    let tools = Tools { tsc: script(&root.join("tsc"), FAKE_TSC), node: script(&root.join("node"), FAKE_NODE) };
    (root, tools)
}

#[test]
fn the_files_are_those_of_the_folders_of_the_contracts() {
    let names_of = ["url/b.any.js", "url/deep/a.any.js", "url/a.window.js", "url/a.tentative.any.js", "dom/x.any.js"];
    let files: Vec<(&str, &str)> = names_of.iter().map(|name| (*name, "")).collect();
    let (root, _) = repository("names", &files);
    assert_eq!(names(&root.join("suite")), Ok(vec!["url/b.any".to_owned(), "url/deep/a.any".to_owned()]));
    assert!(names(&root.join("absent")).unwrap_err().contains("absent"));
}

#[test]
fn the_scripts_that_the_harness_does_not_have_come_first() {
    let text = "// META: script=../common/a.js\n// META: script=/common/b.js\n// META: script=./c.js\n\
        // META: script=/common/sab.js\n// META: title=x\ntest(() => a + b + c);\n";
    assert_eq!(scripts(text), ["../common/a.js", "/common/b.js", "./c.js", "/common/sab.js"]);
    let files = [
        ("url/t.any.js", text),
        ("common/a.js", "const a = 1;\n"),
        ("common/b.js", "const b = 1;\n"),
        ("url/c.js", "const c = 1;\n"),
    ];
    let (root, _) = repository("scripts", &files);
    let read = file(&root.join("suite"), "url/t.any").expect("the file");
    assert_eq!(read.part(&[0]), "const a = 1;\nconst b = 1;\nconst c = 1;\ntest(() => a + b + c);");
    std::fs::remove_file(root.join("suite/url/c.js")).expect("the script");
    assert!(file(&root.join("suite"), "url/t.any").unwrap_err().contains("c.js"));
}

#[test]
fn a_selection_keeps_what_both_checkers_and_the_engine_accept() {
    let text = "test(() => 1);\ntest(() => BAD);\ntest(() => FAILS);\ntest(() => { FAILS; ENGINE; });\n\
        test(() => fetch('x'));\ntest(() => { eval('1'); });\ntest(c => c.x);\n\
        test(() => SYNTAX);\ntest(c => SYNTAX);\ntest((;\n";
    let (root, tools) = repository("select", &[("url/a.any.js", text), ("url/b.any.js", "")]);
    let run = |tools: &Tools| write_selection(&root, &root.join("suite"), tools, 2);
    let said = run(&tools);
    let written = std::fs::read_to_string(root.join(FOLDER).join("selection.tsv")).expect("the selection");
    assert_eq!(
        written,
        "url/a.any/\t7 left out\t2 TS1005, 1 TS2345, 1 not whole, 1 strict::eval, 1 the rewrite changes it, 1 uses fetch\n\
         url/a.any/000\nurl/a.any/003\nurl/a.any/006\tc: ReadableStreamDefaultController<unknown>\n"
    );
    let refused = std::fs::read_to_string(root.join(FOLDER).join("refused.tsv")).expect("the refused tests");
    assert_eq!(refused, "url/a.any/005\tstrict::eval\n");
    assert_eq!(said, Ok("wpt: 3 of 10 tests kept, 1 refused by design\n".to_owned()));
    assert!(run(&Tools { tsc: root.join("no-tsc"), node: tools.node.clone() }).unwrap_err().contains("no-tsc"));
    assert!(run(&Tools { tsc: tools.tsc.clone(), node: root.join("no-node") }).unwrap_err().contains("no-node"));
}

#[test]
fn the_tests_of_a_file_with_the_same_types_go_in_one_program() {
    let selection = "url/a.any/\t1 left out\t1 TS1\nurl/a.any/000\nurl/a.any/001\tc: C\nurl/a.any/010\nurl/b.any/000\n";
    let group = |file: &str, places: &[usize], types: &[(&str, &str)]| Group {
        file: file.to_owned(),
        places: places.to_vec(),
        types: types.iter().map(|(name, ty)| ((*name).to_owned(), (*ty).to_owned())).collect(),
    };
    let a = group("url/a.any", &[0, 10], &[]);
    let b = group("url/b.any", &[0], &[]);
    assert_eq!(groups(selection, ""), [a, group("url/a.any", &[1], &[("c", "C")]), b]);
    assert_eq!(groups(selection, "b.any"), [group("url/b.any", &[0], &[])]);
    let (root, _) = repository("module", &[("url/b.any.js", "test(() => 1);\n")]);
    let suite = root.join("suite");
    let text = module(&suite, &group("url/b.any", &[0], &[]), HARNESS).expect("the module");
    assert!(text.starts_with("import { finished, test } from \"./harness\";\ntest(() => 1);"), "{text}");
    assert_eq!(module(&suite, &group("url/b.any", &[0, 1], &[]), HARNESS), Err("url/b.any: no test 1".to_owned()));
}

#[test]
fn a_divergence_has_its_own_program() {
    let selection = "url/a.any/000\nurl/a.any/001\tc: C\nurl/a.any/002\nurl/b.any/000\n";
    let names =
        |groups: &[Group]| groups.iter().map(|group| (group.file.clone(), group.places.clone())).collect::<Vec<_>>();
    let (together, apart) = split(selection, "url/a.any/001\tJD-1\nurl/a.any/002\tJD-2\n", "").expect("the groups");
    assert_eq!(names(&together), [("url/a.any".to_owned(), vec![0]), ("url/b.any".to_owned(), vec![0])]);
    assert_eq!(names(&apart), [("url/a.any".to_owned(), vec![1]), ("url/a.any".to_owned(), vec![2])]);
    assert_eq!(apart[0].types, [("c".to_owned(), "C".to_owned())]);
    assert_eq!(split(selection, "url/a.any/001\tJD-1\n", "b.any").expect("the groups").1, []);
    assert!(split(selection, "url/a.any/001\n", "").unwrap_err().contains("has no reason"));
    assert!(split(selection, "url/z.any/001\tJD-1\n", "").unwrap_err().contains("not in the selection"));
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

#[test]
fn the_tests_kept_are_built_and_run() {
    let files = [
        ("url/bad.any.js", "test(() => BAD);\n"),
        ("url/fails.any.js", "test(() => FAILS);\n"),
        ("url/good.any.js", "test(() => 1);\ntest(() => 2);\n"),
    ];
    let (root, _) = repository("run", &files);
    let run = |filter: &str, release: bool| {
        let options = Options { select: false, release, filter: filter.to_owned() };
        command(&root, &root.join("suite"), &options, &FakeRt, 2)
    };
    assert!(run("", false).unwrap_err().contains("selection.tsv"));
    let selection = "url/bad.any/000\nurl/fails.any/000\nurl/good.any/000\nurl/good.any/001\n";
    write(&root.join(FOLDER).join("selection.tsv"), selection);
    assert!(run("", false).unwrap_err().contains("divergences.tsv"));
    let diverge = |text: &str| write(&root.join(FOLDER).join("divergences.tsv"), text);
    diverge("");
    assert!(run("", false).unwrap_err().contains("refused.tsv"));
    write(&root.join(FOLDER).join("refused.tsv"), "");
    assert_eq!(
        run("good", false),
        Ok("wpt: 1 programs passed, 0 failed, with 2 tests; 0 divergences, 0 refused by design\n".to_owned())
    );
    assert!(run("good", true).is_err());
    let report = run("", false).unwrap_err();
    assert!(report.starts_with("wpt: url/bad.any FAILED: type::mismatch\nwpt: url/fails.any FAILED: "), "{report}");
    assert!(
        report
            .ends_with(": wrong\nwpt: 1 programs passed, 2 failed, with 4 tests; 0 divergences, 0 refused by design\n"),
        "{report}"
    );
    diverge("url/bad.any/000\tJD-1\nurl/fails.any/000\tJD-2\n");
    assert_eq!(
        run("", false),
        Ok("wpt: 1 programs passed, 0 failed, with 2 tests; 2 divergences, 0 refused by design\n".to_owned())
    );
    diverge("url/good.any/001\tJD-1\n");
    let report = run("good", false).unwrap_err();
    assert!(report.starts_with("wpt: url/good.any/001 passes and is in divergences.tsv\n"), "{report}");
    assert!(run("absent", false).unwrap_err().contains("`absent`"));
}

#[test]
fn a_test_refused_by_design_is_checked_in_each_run() {
    let files = [("url/a.any.js", "test(() => { eval('1'); });\ntest(() => 1);\ntest(c => { eval('2'); });\n")];
    let (root, _) = repository("refused", &files);
    write(&root.join(FOLDER).join("selection.tsv"), "");
    write(&root.join(FOLDER).join("divergences.tsv"), "");
    let run = |table: &str, filter: &str| {
        write(&root.join(FOLDER).join("refused.tsv"), table);
        let options = Options { select: false, release: false, filter: filter.to_owned() };
        command(&root, &root.join("suite"), &options, &FakeRt, 2)
    };
    let said = |failed, refused| {
        format!("wpt: 0 programs passed, {failed} failed, with 0 tests; 0 divergences, {refused} refused by design\n")
    };
    let both = "url/a.any/000\tstrict::eval\nurl/a.any/002\tstrict::eval\tc: unknown\n";
    assert_eq!(run(both, ""), Ok(said(0, 2)));
    assert_eq!(run(both, "002"), Ok(said(0, 1)));
    let accepted = "wpt: url/a.any/001: no strict rule refuses it, and refused.tsv says strict::eval\n";
    assert_eq!(run("url/a.any/001\tstrict::eval\n", ""), Err(accepted.to_owned() + &said(1, 1)));
    let other = "wpt: url/a.any/000: strict::eval refuses it, and refused.tsv says strict::any\n";
    assert_eq!(run("url/a.any/000\tstrict::any\n", ""), Err(other.to_owned() + &said(1, 1)));
    assert!(run("url/a.any/009\tstrict::eval\n", "").unwrap_err().contains("no test 9"));
    assert!(run("url/a.any/000\n", "").unwrap_err().contains("has no rule"));
}

#[test]
fn only_the_folders_of_the_contracts_are_extracted() {
    let root = TempDir::new("wpt-tests-pinned").expect("a folder");
    let kept: BTreeSet<&str> = FOLDERS.into_iter().chain(["common", "resources"]).collect();
    for folder in kept {
        write(&root.join("source/wpt-0").join(folder).join("testharness.js"), "");
    }
    write(&root.join("source/wpt-0/css/a.js"), "");
    write(&root.join("source/wpt-0/fetch/api/resources/utils.js"), "");
    let fetch =
        "#!/bin/bash\n[ \"$1\" = wpt ] || exit 9\ntar -czf \"$2/archive\" -C source wpt-0 && echo \"$2/archive\"\n";
    write(&root.join("scripts/fetch-pinned.sh"), fetch);
    let suite = pinned(&root).expect("the suite");
    assert!(suite.join("url/testharness.js").is_file() && suite.join("resources/testharness.js").is_file());
    assert!(suite.join("fetch/api/resources/utils.js").is_file());
    assert!(!suite.join("css").exists());
}
