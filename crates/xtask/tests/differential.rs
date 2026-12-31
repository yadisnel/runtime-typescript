//! `cargo xtask differential`: the verdict on a program that is the same on both sides, on one that is not
//! and on a divergence, the options, the generated programs and how one is made smaller.

use std::collections::HashMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use xtask::differential::runner::{Engine, Failure, Program, Ran, Runner, Verdict, difference, programs};
use xtask::differential::{Options, generator, minimize, options, summary};
use xtask::strict_suite::Compiler;
use xtask::temp::TempDir;

/// A compiler whose executable prints what the program says after `// rt: `, and in a release build after `// release: `.
struct Fake;

impl Compiler for Fake {
    fn build(&self, source: &Path, out: &Path, release: bool) -> Result<PathBuf, String> {
        let text = std::fs::read_to_string(source).expect("the program");
        if text.contains("// rejected") {
            return Err("error[type::mismatch]: no".to_owned());
        }
        let line = |mark: &str| text.lines().find_map(|line| line.strip_prefix(mark)).map(str::to_owned);
        let printed = line("// release: ").filter(|_| release).or_else(|| line("// rt: ")).unwrap_or_default();
        let exe = out.join("program");
        std::fs::write(&exe, format!("#!/bin/sh\necho {printed}\n")).expect("written");
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).expect("executable");
        Ok(exe)
    }
}

/// An engine that prints what the program says after `// js: `, with the number of the run when it says `// changes`.
#[derive(Default)]
struct Script(AtomicUsize);

impl Engine for Script {
    fn run(&self, source: &Path, _: &Path) -> Result<Ran, String> {
        let text = std::fs::read_to_string(source).expect("the program");
        let printed = text.lines().find_map(|line| line.strip_prefix("// js: ")).unwrap_or_default();
        let run = self.0.fetch_add(1, Ordering::Relaxed);
        let end = if text.contains("// changes") { run.to_string() } else { String::new() };
        Ok(Ran { stdout: format!("{printed}{end}\n"), errors: String::new(), code: Some(0) })
    }

    fn check(&self, _: &[PathBuf]) -> Result<String, String> {
        Ok(String::new())
    }
}

/// The verdict on `files`, the first of which is the program.
fn verdict(files: &[(&str, &str)]) -> Verdict {
    let folder = TempDir::new("differential-test").expect("a folder");
    for (name, text) in files {
        std::fs::write(folder.join(name), text).expect("written");
    }
    let program = Program { area: "numbers".to_owned(), path: folder.join(files[0].0), seed: None };
    let engine = Script::default();
    let runner = Runner { compiler: &Fake, engine: &engine, release_only: false, keep: false };
    runner.run(&[program], 2).expect("it runs").remove(0).verdict
}

fn failure(files: &[(&str, &str)]) -> (Failure, String) {
    match verdict(files) {
        Verdict::Different(failure, why) => (failure, why),
        other => panic!("{other:?}"),
    }
}

#[test]
fn both_sides_must_print_the_same_in_each_build() {
    assert_eq!(verdict(&[("a.ts", "// rt: 1 2\n// js: 1 2\n")]), Verdict::Same);
    let (kind, why) = failure(&[("a.ts", "// rt: 1\n// js: 2\n")]);
    assert_eq!((kind, &*why), (Failure::Output, "development build: line 1\n  - \"2\"\n  + \"1\""));
    let (kind, why) = failure(&[("a.ts", "// rt: 1\n// js: 1\n// release: 3\n")]);
    assert!(kind == Failure::Output && why.starts_with("release build"), "{why}");
    let (kind, why) = failure(&[("a.ts", "// rejected\n")]);
    assert!(kind == Failure::Compilation && why.contains("type::mismatch"), "{why}");
}

#[test]
fn a_program_that_changes_between_two_runs_is_wrong() {
    let (kind, why) = failure(&[("a.ts", "// changes\n// js: 1\n")]);
    assert!(kind == Failure::Program && why.starts_with("a second run of the engine is another"), "{why}");
}

#[test]
fn a_divergence_must_show_as_its_files_say() {
    let program = "// divergence: JD-001\n// rt: 1\n// js: 2\n";
    let files = [("a.ts", program), ("a.rt.out", "1\n"), ("a.js.out", "2\n")];
    assert_eq!(verdict(&files), Verdict::Divergence("JD-001".to_owned()));
    let wrong = [
        ([("a.ts", program), ("a.rt.out", "3\n"), ("a.js.out", "2\n")], "development build: does not print its file"),
        ([("a.ts", program), ("a.rt.out", "1\n"), ("a.js.out", "3\n")], "JD-001: the engine does not print its file"),
        ([("a.ts", program), ("a.rt.out", "1\n"), ("other", "")], "JD-001: the engine has no "),
    ];
    for (files, start) in wrong {
        let (_, why) = failure(&files);
        assert!(why.starts_with(start), "{why}");
    }
    let same = "// divergence: JD-001\n// rt: 1\n// js: 1\n";
    let (_, why) = failure(&[("a.ts", program), ("a.rt.out", "1\n"), ("a.js.out", "2\n"), ("a.release.out", "3\n")]);
    assert!(why.contains("release build: does not print its file"), "{why}");
    let (kind, why) = failure(&[("a.ts", same), ("a.rt.out", "1\n"), ("a.js.out", "1\n")]);
    assert_eq!((kind, &*why), (Failure::Program, "development build: JD-001 does not show: both sides do the same"));
}

#[test]
fn a_divergence_may_be_an_error_of_compilation() {
    let program = "// divergence: JD-008\n// rejected\n// js: 2\n";
    let with = |errors| verdict(&[("a.ts", program), ("a.rt.out", errors), ("a.js.out", "2\n")]);
    assert_eq!(with("error[type::mismatch]\n"), Verdict::Divergence("JD-008".to_owned()));
    assert!(with("error[type::mismatch]\nerror[type::no-property]\n").is_failure());
    assert!(with("2\n").is_failure());
}

#[test]
fn the_last_place_of_a_number_may_differ_only_where_it_says_so() {
    let numbers = "// rt: x 0.30000000000000004\n// js: x 0.3\n";
    assert!(verdict(&[("a.ts", numbers)]).is_failure());
    assert_eq!(verdict(&[("a.ts", &format!("// float-tolerance\n{numbers}"))]), Verdict::Same);
    for far in ["// rt: 0.31\n// js: 0.3\n", "// rt: x\n// js: 0.3\n", "// rt: 1 2\n// js: 1\n"] {
        assert!(verdict(&[("a.ts", &format!("// float-tolerance\n{far}"))]).is_failure(), "{far}");
    }
}

#[test]
fn the_error_stream_and_the_exit_code_count() {
    let ran = |errors: &str, code| Ran { stdout: "a".to_owned(), errors: errors.to_owned(), code };
    assert_eq!(difference(&ran("Error: b\n    at c", Some(1)), &ran("Error: b\n    at c", Some(1)), false), None);
    let code = difference(&ran("", Some(0)), &ran("", None), false);
    assert_eq!(code.as_deref(), Some("the exit code is None, not Some(0)"));
    let writes = difference(&ran("", Some(0)), &ran("Error: b\n    at c", Some(0)), false);
    assert_eq!(writes.as_deref(), Some("it writes in the error stream: Error: b"));
    let silent = difference(&ran("Error: b\n    at c", Some(0)), &ran("", Some(0)), false);
    assert_eq!(silent.as_deref(), Some("it does not write in the error stream, and the engine does: Error: b"));
}

#[test]
fn the_programs_of_an_area_are_its_files_and_its_folders_with_a_main() {
    let folder = TempDir::new("differential-programs").expect("a folder");
    for name in ["b.ts", "a.ts", "a.out"] {
        std::fs::write(folder.join(name), "").expect("written");
    }
    std::fs::create_dir(folder.join("c")).expect("made");
    std::fs::write(folder.join("c/main.ts"), "").expect("written");
    let found: Vec<PathBuf> = programs(&folder, "modules").into_iter().map(|program| program.path).collect();
    assert_eq!(found, ["a.ts", "b.ts", "c/main.ts"].map(|name| folder.join(name)));
    assert_eq!(programs(&folder.join("none"), "modules"), []);
}

fn read(args: &[&str]) -> Result<Options, String> {
    options(&args.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>())
}

#[test]
fn the_options_are_those_of_the_contract() {
    assert_eq!(read(&[]), Ok(Options { seed: 1, ..Options::default() }));
    let all = read(&["--corpus", "strings,numbers", "--generate", "9", "--seed", "4", "--release-only", "--keep"]);
    let corpus = ["strings", "numbers"].map(str::to_owned).to_vec();
    assert_eq!(all, Ok(Options { corpus, generate: 9, seed: 4, release_only: true, keep: true }));
    for wrong in [vec!["--corpus", "nothing"], vec!["--seed"], vec!["--generate", "x"], vec!["other"]] {
        assert!(read(&wrong).is_err(), "{wrong:?}");
    }
}

#[test]
fn a_report_says_how_to_run_each_program_that_differs() {
    let folder = TempDir::new("differential-report").expect("a folder");
    let mut made = HashMap::new();
    for (name, text, seed) in
        [("a.ts", "// rt: 1\n// js: 2\n", None), ("b.ts", "// rt: 1\n", Some(7)), ("c.ts", "", None)]
    {
        std::fs::write(folder.join(name), text).expect("written");
        made.insert(name, Program { area: "json".to_owned(), path: folder.join(name), seed });
    }
    let engine = Script::default();
    let runner = Runner { compiler: &Fake, engine: &engine, release_only: true, keep: false };
    let list = ["a.ts", "b.ts", "c.ts"].map(|name| made[name].clone());
    let text = summary(&runner.run(&list, 1).expect("it runs"));
    assert!(text.contains("cargo xtask differential --corpus json\n"), "{text}");
    assert!(text.contains("cargo xtask differential --generate 1 --seed 7\n"), "{text}");
    assert!(text.ends_with("differential: 1 the same, 0 divergences, 2 different\n"), "{text}");
    let outputs = runner.outputs(&list[0]).expect("it runs");
    assert_eq!(outputs, [("rt.out", "1\n".to_owned()), ("js.out", "2\n".to_owned())]);
}

#[test]
fn a_seed_gives_always_the_same_program() {
    assert_eq!(generator::program(3), generator::program(3));
    assert_ne!(generator::program(3), generator::program(4));
    for seed in 0..200 {
        let text = generator::program(seed);
        assert!(text.ends_with("await main();\n") && text.contains("async function main()"), "{seed}");
        let balance = |open: char, close: char| text.matches(open).count() == text.matches(close).count();
        assert!(balance('{', '}') && balance('(', ')') && balance('[', ']'), "{seed}");
    }
}

#[test]
fn the_programs_have_every_type_of_the_grammar() {
    let all: String = (0..100).map(generator::program).collect();
    for kind in ["u8", "i32", "u32", "i64", "u64", "number", "[number, string]", "Map<string, number>", "Set<number>"] {
        assert!(all.contains(&format!(": {kind} = ")), "{kind}");
    }
}

#[test]
fn a_list_with_nan_is_sorted_with_a_comparator_that_has_one_order() {
    // With `x - y`, which gives NaN for NaN, ECMAScript leaves the order to each engine.
    let all: String = (0..100).map(generator::program).collect();
    assert!(all.contains(".sort(ascending)"));
    assert!(!all.contains(".sort((x, y) => x - y)"));
}

#[test]
fn a_program_is_made_as_small_as_it_can_be() {
    let text = concat!(
        "const a = 1;\nif (a > 0) {\n  const b = (a * n((2 + bad(a)) * 3));\n  print(b);\n} else {\n  print(2);\n}\n",
        "for (const x of [1, 2]) {\n  print(x);\n}\nprint(a);\n",
    );
    let small = minimize::smallest(text, &|text| text.contains("bad("));
    assert_eq!(small, "  const b = (bad());\n");
    assert_eq!(minimize::smallest("a (\n", &|_| false), "a (\n");
}
