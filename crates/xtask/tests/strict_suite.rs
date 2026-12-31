//! The runner of `cargo xtask strict-suite` on a fixture suite, with a compiler that stands in for
//! `rt`: a source with a `// diagnostic: <text>` line fails with that text, any other builds a program that prints the
//! text of its `// prints: <text>` lines. The fixture has one passing and one failing program of each kind, and a
//! program of a milestone the compiler has not reached.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use xtask::strict_suite::{Compiler, OfficialChecker, Options, Reference, declare_library, options, record, run};

/// The stand-in compiler: it reads the source and writes a shell program, or fails with the source's diagnostic.
struct FakeCompiler;

impl Compiler for FakeCompiler {
    fn build(&self, source: &Path, out_dir: &Path, release: bool) -> Result<PathBuf, String> {
        let text = std::fs::read_to_string(source).map_err(|e| e.to_string())?;
        if let Some(diagnostic) = text.lines().find_map(|line| line.strip_prefix("// diagnostic: ")) {
            return Err(format!("{diagnostic}\n"));
        }
        let mut script = String::from("#!/bin/sh\n");
        if release && text.contains("// fails in release") {
            script.push_str("exit 3\n");
        }
        for line in text.lines().filter_map(|line| line.strip_prefix("// prints: ")) {
            let _ = writeln!(script, "printf '%s\\n' '{line}'");
        }
        let exe = out_dir.join("program");
        std::fs::write(&exe, script).map_err(|e| e.to_string())?;
        let status = std::process::Command::new("chmod").arg("+x").arg(&exe).status().map_err(|e| e.to_string())?;
        if status.success() { Ok(exe) } else { Err("chmod failed".to_owned()) }
    }
}

/// The stand-in official compiler: it rejects a project whose `src/main.ts` has a `// tsc rejects` line, and checks
/// that the project has the `rt new` templates.
struct FakeTsc;

impl OfficialChecker for FakeTsc {
    fn check(&self, project: &Path) -> Result<(), String> {
        for template in ["tsconfig.json", "rt-env.d.ts"] {
            if !project.join(template).is_file() {
                return Err(format!("no {template}"));
            }
        }
        let main = std::fs::read_to_string(project.join("src/main.ts")).map_err(|e| e.to_string())?;
        if main.contains("// tsc rejects") { Err("error TS2322: rejected".to_owned()) } else { Ok(()) }
    }
}

/// A fresh fixture suite under the system's temporary directory.
fn fixture(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("rt-strict-suite-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let file = |path: &str, text: &str| {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("folder");
        std::fs::write(path, text).expect("write");
    };
    file("MILESTONE", "M0\n");
    file("accepted/accepted-good.ts", "// milestone: M0\n// prints: 3\n// fails in release\n");
    file("accepted/accepted-good.out", "3\n");
    file("accepted/accepted-wrong-output.ts", "// milestone: M0\n// prints: 4\n");
    file("accepted/accepted-wrong-output.out", "5\n");
    file("accepted/accepted-later.ts", "// milestone: M1\n// prints: 1\n");
    file("accepted/accepted-later.out", "1\n");
    file("rejected/dynamic-key.ts", "// milestone: M0\n// diagnostic: error[strict::dynamic-key]: a key\n");
    file("rejected/dynamic-key.expected", "error[strict::dynamic-key]: a key\n");
    file("rejected/dynamic-key.fixed.ts", "// milestone: M0\n// prints: ok\n");
    file("rejected/eval.ts", "// milestone: M0\n// diagnostic: error[strict::eval]: other text\n");
    file("rejected/eval.expected", "error[strict::eval]: eval\n");
    file("rejected/eval.fixed.ts", "// milestone: M0\n// diagnostic: error[strict::eval]: still rejected\n");
    root
}

fn names(list: &[(String, String)]) -> Vec<&str> {
    list.iter().map(|(name, _)| name.as_str()).collect()
}

#[test]
fn each_kind_passes_and_fails_on_its_own_terms() {
    let suite = fixture("all");
    let outcome = run(&suite, &FakeCompiler, None, &Options::default()).expect("the suite runs");
    assert_eq!(outcome.passed, vec!["accepted-good".to_owned(), "strict::dynamic-key".to_owned()]);
    assert_eq!(names(&outcome.failed), vec!["accepted-wrong-output", "strict::eval", "strict::eval (fixed)"]);
    assert!(outcome.failed[0].1.contains("expected \"5\\n\", got \"4\\n\""), "{:?}", outcome.failed[0]);
    assert!(outcome.failed[1].1.contains("error[strict::eval]: other text"), "{:?}", outcome.failed[1]);
    assert!(outcome.failed[2].1.contains("still rejected"), "{:?}", outcome.failed[2]);
    assert_eq!(outcome.not_due, vec![("accepted-later".to_owned(), "M1".to_owned())]);
    let _ = std::fs::remove_dir_all(&suite);
}

#[test]
fn a_row_or_a_code_runs_alone_and_release_reaches_the_compiler() {
    let suite = fixture("filters");
    let row = Options { row: Some("accepted-good".to_owned()), ..Options::default() };
    let outcome = run(&suite, &FakeCompiler, None, &row).expect("the row runs");
    assert_eq!((outcome.passed.len(), outcome.failed.len()), (1, 0));
    let code = Options { code: Some("strict::dynamic-key".to_owned()), ..Options::default() };
    let outcome = run(&suite, &FakeCompiler, None, &code).expect("the code runs");
    assert_eq!(outcome.passed, vec!["strict::dynamic-key".to_owned()]);
    let release = Options { release: true, row: Some("accepted-good".to_owned()), ..Options::default() };
    let outcome = run(&suite, &FakeCompiler, None, &release).expect("the row runs");
    assert!(outcome.failed[0].1.contains("exit"), "{:?}", outcome.failed);
    assert!(run(&suite, &FakeCompiler, None, &Options { row: Some("nope".to_owned()), ..Options::default() }).is_err());
    let _ = std::fs::remove_dir_all(&suite);
}

#[test]
fn a_program_without_its_companion_files_is_a_failure() {
    let suite = fixture("companions");
    std::fs::remove_file(suite.join("accepted/accepted-good.out")).expect("remove");
    std::fs::remove_file(suite.join("rejected/dynamic-key.fixed.ts")).expect("remove");
    let outcome = run(&suite, &FakeCompiler, None, &Options::default()).expect("the suite runs");
    let failed = names(&outcome.failed);
    assert!(failed.contains(&"accepted-good"), "{failed:?}");
    assert!(failed.contains(&"strict::dynamic-key"), "{failed:?}");
    let _ = std::fs::remove_dir_all(&suite);
}

#[test]
fn the_official_compiler_checks_accepted_and_fixed_programs() {
    let suite = fixture("tsc");
    std::fs::write(suite.join("accepted/accepted-good.ts"), "// milestone: M0\n// prints: 3\n// tsc rejects\n")
        .expect("write");
    std::fs::write(suite.join("rejected/dynamic-key.fixed.ts"), "// milestone: M0\n// tsc rejects\n").expect("write");
    let outcome = run(&suite, &FakeCompiler, Some(&FakeTsc), &Options::default()).expect("the suite runs");
    let failed = names(&outcome.failed);
    assert!(failed.contains(&"accepted-good (tsc)"), "{failed:?}");
    assert!(failed.contains(&"strict::dynamic-key (fixed, tsc)"), "{failed:?}");
    assert!(!outcome.passed.contains(&"accepted-good".to_owned()), "{:?}", outcome.passed);
    assert!(!failed.contains(&"accepted-wrong-output (tsc)"), "{failed:?}");
    let _ = std::fs::remove_dir_all(&suite);
}

/// A compiler that must not be called.
struct NoCompiler;

impl Compiler for NoCompiler {
    fn build(&self, source: &Path, _: &Path, _: bool) -> Result<PathBuf, String> {
        panic!("rt was called on {} before the compiler reached M0", source.display());
    }
}

#[test]
fn before_m0_only_the_official_compiler_runs() {
    let suite = fixture("none");
    std::fs::write(suite.join("MILESTONE"), "none\n").expect("write");
    std::fs::write(suite.join("rejected/eval.fixed.ts"), "// milestone: M0\n// tsc rejects\n").expect("write");
    let outcome = run(&suite, &NoCompiler, Some(&FakeTsc), &Options::default()).expect("the suite runs");
    assert!(outcome.passed.is_empty(), "{:?}", outcome.passed);
    assert_eq!(names(&outcome.failed), vec!["strict::eval (fixed, tsc)"]);
    assert_eq!(names(&outcome.not_due).len(), 5, "{:?}", outcome.not_due);
    std::fs::write(suite.join("MILESTONE"), "soon\n").expect("write");
    assert!(run(&suite, &NoCompiler, None, &Options::default()).unwrap_err().contains("neither"));
    let _ = std::fs::remove_dir_all(&suite);
}

/// The stand-in reference engine: the output of a project is the `// prints:` lines of its `src/main.ts`.
struct FakeReference;

impl Reference for FakeReference {
    fn output(&self, project: &Path, _: &Path) -> Result<String, String> {
        let main = std::fs::read_to_string(project.join("src/main.ts")).map_err(|e| e.to_string())?;
        if main.contains("// throws") {
            return Err("exit status 1".to_owned());
        }
        let mut out = String::new();
        for line in main.lines().filter_map(|l| l.strip_prefix("// prints: ")) {
            out.push_str(line);
            out.push('\n');
        }
        Ok(out)
    }
}

#[test]
fn record_writes_the_reference_output_of_every_accepted_program() {
    let suite = fixture("record");
    std::fs::remove_file(suite.join("accepted/accepted-good.out")).expect("remove");
    let written = record(&suite, &FakeReference).expect("the outputs are written");
    assert_eq!(written, vec!["accepted-good", "accepted-later", "accepted-wrong-output"]);
    let read = |row: &str| std::fs::read_to_string(suite.join(format!("accepted/{row}.out"))).expect("an output");
    assert_eq!(read("accepted-good"), "3\n");
    assert_eq!(read("accepted-wrong-output"), "4\n");
    std::fs::write(suite.join("accepted/accepted-good.ts"), "// milestone: M0\n// throws\n").expect("write");
    assert!(record(&suite, &FakeReference).unwrap_err().contains("accepted-good"));
    let _ = std::fs::remove_dir_all(&suite);
}

#[test]
fn a_program_that_imports_the_library_gets_its_types_and_keeps_its_output() {
    let suite = fixture("library");
    let row = suite.join("accepted/accepted-library");
    std::fs::create_dir_all(&row).expect("folder");
    std::fs::write(row.join("main.ts"), "// milestone: M0\nimport { half } from \"./half\";\n").expect("write");
    std::fs::write(row.join("half.ts"), "import { idiv } from \"rt:num\";\n").expect("write");
    let out = suite.join("accepted/accepted-library.out");
    std::fs::write(&out, "by hand\n").expect("write");
    let written = record(&suite, &FakeReference).expect("the outputs are written");
    assert_eq!(written, ["accepted-good", "accepted-later", "accepted-wrong-output"]);
    assert_eq!(std::fs::read_to_string(&out).expect("the output"), "by hand\n");

    let project = suite.join("project");
    let types = project.join(".rt/types/rt/num.d.ts");
    std::fs::create_dir_all(project.join("src")).expect("folder");
    std::fs::copy(suite.join("accepted/accepted-good.ts"), project.join("src/main.ts")).expect("copy");
    declare_library(&project).expect("nothing to write");
    assert!(!types.exists());
    std::fs::copy(row.join("half.ts"), project.join("src/half.ts")).expect("copy");
    declare_library(&project).expect("the types");
    assert!(types.is_file());
    let _ = std::fs::remove_dir_all(&suite);
}

/// A stand-in official compiler that also wants the module `other.ts` next to `main.ts`.
struct NeedsOther;

impl OfficialChecker for NeedsOther {
    fn check(&self, project: &Path) -> Result<(), String> {
        if project.join("src/other.ts").is_file() { Ok(()) } else { Err("no src/other.ts".to_owned()) }
    }
}

#[test]
fn a_row_of_several_modules_is_a_folder_with_its_main() {
    let suite = fixture("folder");
    let row = suite.join("accepted/accepted-modules");
    std::fs::create_dir_all(&row).expect("folder");
    std::fs::write(row.join("main.ts"), "// milestone: M0\n// prints: 9\n").expect("write");
    std::fs::write(row.join("other.ts"), "export const nine = 9;\n").expect("write");
    std::fs::write(suite.join("accepted/accepted-modules.out"), "9\n").expect("write");
    let only = Options { row: Some("accepted-modules".to_owned()), ..Options::default() };
    let outcome = run(&suite, &FakeCompiler, Some(&NeedsOther), &only).expect("the row runs");
    assert_eq!(outcome.passed, vec!["accepted-modules".to_owned()], "{:?}", outcome.failed);
    let _ = std::fs::remove_dir_all(&suite);
}

#[test]
fn a_divergent_row_keeps_its_rt_output_and_records_the_engine_one_apart() {
    let suite = fixture("divergence");
    let source = "// milestone: M0\n// divergence: JD-006\n// prints: engine\n";
    std::fs::write(suite.join("accepted/accepted-gap.ts"), source).expect("write");
    std::fs::write(suite.join("accepted/accepted-gap.out"), "rt\n").expect("write");
    let only = Options { row: Some("accepted-gap".to_owned()), ..Options::default() };
    let before = run(&suite, &FakeCompiler, None, &only).expect("the row runs");
    assert!(before.failed.iter().any(|(_, why)| why.contains("no accepted-gap.js.out")), "{:?}", before.failed);
    record(&suite, &FakeReference).expect("recorded");
    let read = |name: &str| std::fs::read_to_string(suite.join(format!("accepted/{name}"))).expect("a file");
    assert_eq!(read("accepted-gap.out"), "rt\n");
    assert_eq!(read("accepted-gap.js.out"), "engine\n");
    let outcome = run(&suite, &FakeCompiler, None, &only).expect("the row runs");
    assert!(
        outcome.failed.iter().any(|(_, why)| why.contains("expected \"rt\\n\", got \"engine\\n\"")),
        "{:?}",
        outcome.failed
    );
    std::fs::write(suite.join("accepted/accepted-gap.out"), "engine\n").expect("write");
    let same = run(&suite, &FakeCompiler, None, &only).expect("the row runs");
    assert!(same.failed.iter().any(|(_, why)| why.contains("does not differ")), "{:?}", same.failed);
    let _ = std::fs::remove_dir_all(&suite);
}

#[test]
fn a_rewrite_of_several_modules_is_a_folder() {
    let suite = fixture("fixed-folder");
    std::fs::remove_file(suite.join("rejected/dynamic-key.fixed.ts")).expect("remove");
    let fixed = suite.join("rejected/dynamic-key.fixed");
    std::fs::create_dir_all(&fixed).expect("folder");
    std::fs::write(fixed.join("main.ts"), "// milestone: M0\n// prints: ok\n").expect("write");
    std::fs::write(fixed.join("other.ts"), "export const ok = 1;\n").expect("write");
    let only = Options { code: Some("strict::dynamic-key".to_owned()), ..Options::default() };
    let outcome = run(&suite, &FakeCompiler, Some(&NeedsOther), &only).expect("the code runs");
    assert_eq!(outcome.passed, vec!["strict::dynamic-key".to_owned()], "{:?}", outcome.failed);
    let _ = std::fs::remove_dir_all(&suite);
}

/// A compiler whose programs do not exist.
struct GhostCompiler;

impl Compiler for GhostCompiler {
    fn build(&self, _: &Path, _: &Path, _: bool) -> Result<PathBuf, String> {
        Ok(PathBuf::from("/no/such/program"))
    }
}

#[test]
fn every_way_a_program_can_fail_is_reported() {
    let suite = fixture("failures");
    let file = |path: &str, text: &str| std::fs::write(suite.join(path), text).expect("write");
    file("accepted/accepted-broken.ts", "// milestone: M0\n// diagnostic: error: does not build\n");
    file("accepted/accepted-broken.out", "");
    file("accepted/accepted-nameless.ts", "// prints: 1\n");
    file("rejected/compiles.ts", "// milestone: M0\n// prints: fine\n");
    file("rejected/compiles.expected", "error[strict::compiles]: x\n");
    file("rejected/compiles.fixed.ts", "// milestone: M0\n");
    file("rejected/no-expected.ts", "// milestone: M0\n// diagnostic: x\n");
    file("rejected/nameless.ts", "// diagnostic: x\n");
    file("accepted/accepted-divergent.ts", "// milestone: M0\n// divergence: JD-006\n// prints: x\n");
    file("accepted/accepted-divergent.js.out", "y\n");
    let outcome = run(&suite, &FakeCompiler, None, &Options::default()).expect("the suite runs");
    let reason = |name: &str| {
        outcome
            .failed
            .iter()
            .find(|(n, _)| n == name)
            .map_or_else(|| panic!("{name}: {:?}", outcome.failed), |(_, r)| r.clone())
    };
    assert!(reason("accepted-broken").contains("does not compile"));
    assert!(reason("accepted-nameless").contains("milestone"));
    assert!(reason("strict::compiles").contains("must be rejected"));
    assert!(reason("strict::no-expected").contains("no no-expected.expected"));
    assert!(reason("strict::nameless").contains("milestone"));
    assert!(reason("accepted-divergent (divergence)").contains("no accepted-divergent.out"));
    let ghost =
        run(&suite, &GhostCompiler, None, &Options { row: Some("accepted-good".to_owned()), ..Options::default() });
    assert!(ghost.expect("the row runs").failed[0].1.contains("/no/such/program"));
    std::fs::remove_file(suite.join("MILESTONE")).expect("remove");
    assert!(run(&suite, &FakeCompiler, None, &Options::default()).unwrap_err().contains("MILESTONE"));
    let _ = std::fs::remove_dir_all(&suite);
}

#[test]
fn a_suite_without_accepted_programs_runs_its_rejected_ones() {
    let suite = fixture("rejected-only");
    std::fs::remove_dir_all(suite.join("accepted")).expect("remove");
    let outcome = run(&suite, &FakeCompiler, None, &Options::default()).expect("the suite runs");
    assert_eq!(outcome.passed, vec!["strict::dynamic-key".to_owned()]);
    let _ = std::fs::remove_dir_all(&suite);
}

#[test]
fn options_are_read_from_the_command_line() {
    let args = |list: &[&str]| list.iter().map(|a| (*a).to_owned()).collect::<Vec<_>>();
    assert_eq!(options(&args(&[])), Ok(Options::default()));
    assert_eq!(
        options(&args(&["--release", "--row", "accepted-good", "--code", "strict::eval"])),
        Ok(Options {
            release: true,
            row: Some("accepted-good".to_owned()),
            code: Some("strict::eval".to_owned()),
            ..Options::default()
        })
    );
    let lang = Options { suite: Some("lang".to_owned()), ..Options::default() };
    assert_eq!(options(&args(&["--suite", "lang"])), Ok(lang));
    assert_eq!(options(&args(&["--suite", "other"])), Err("strict-suite has no suite `other`".to_owned()));
    assert_eq!(options(&args(&["--record"])), Ok(Options { record: true, ..Options::default() }));
    assert!(options(&args(&["--row"])).is_err());
    assert!(options(&args(&["--code"])).is_err());
    assert!(options(&args(&["--fast"])).is_err());
}

#[test]
fn a_run_needs_a_compiler_and_a_record_the_reference_engine() {
    assert_eq!(Options::default().tools(), ["RT_TSC", "RT_COMPILER"]);
    assert_eq!(Options { record: true, ..Options::default() }.tools(), ["RT_TSC", "RT_NODE"]);
}
