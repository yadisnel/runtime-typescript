//! The runner of `cargo xtask strict-suite` (003 FR-027, SC-003) on a fixture suite, with a compiler that stands in for
//! `rt`: a source with a `// diagnostic: <text>` line fails with that text, any other builds a program that prints the
//! text of its `// prints: <text>` lines. The fixture has one passing and one failing program of each kind, and a
//! program of a milestone the compiler has not reached.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use xtask::strict_suite::{Compiler, OfficialChecker, Options, options, run};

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
    let release = Options { release: true, row: Some("accepted-good".to_owned()), code: None };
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

#[test]
fn options_are_read_from_the_command_line() {
    let args = |list: &[&str]| list.iter().map(|a| (*a).to_owned()).collect::<Vec<_>>();
    assert_eq!(options(&args(&[])), Ok(Options::default()));
    assert_eq!(
        options(&args(&["--release", "--row", "accepted-good", "--code", "strict::eval"])),
        Ok(Options { release: true, row: Some("accepted-good".to_owned()), code: Some("strict::eval".to_owned()) })
    );
    assert!(options(&args(&["--row"])).is_err());
    assert!(options(&args(&["--fast"])).is_err());
}
