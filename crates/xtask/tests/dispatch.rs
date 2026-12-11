//! The dispatcher of `cargo xtask` with a recording shell: every command builds the steps of its requirement, usage
//! errors are reported, and `ci` runs the gates in order and stops at the first failure (001 FR-006 to FR-012,
//! FR-020, FR-021).

use std::path::{Path, PathBuf};

use xtask::gates::{Shell, Step};
use xtask::{Error, run_in};

#[derive(Default)]
struct Recorder {
    lines: Vec<String>,
    fail_on: Option<&'static str>,
}

impl Shell for Recorder {
    fn run(&mut self, step: &Step) -> Result<bool, String> {
        let line = step.line();
        let ok = self.fail_on.is_none_or(|needle| !line.contains(needle));
        self.lines.push(line);
        Ok(ok)
    }
}

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|a| (*a).to_owned()).collect()
}

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rt-dispatch-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("docs")).expect("dir");
    std::fs::write(dir.join("Cargo.lock"), "version = 4\n").expect("lock");
    std::fs::write(dir.join("docs/origin.md"), "# Origin\n").expect("origin");
    dir
}

fn run(root: &Path, shell: &mut Recorder, list: &[&str]) -> Result<(), Error> {
    run_in(root, shell, &args(list))
}

#[test]
fn single_gates_build_their_steps() {
    let root = temp("gates");
    std::fs::create_dir_all(root.join("scripts")).expect("dir");
    std::fs::write(root.join("scripts/a.sh"), "#!/bin/sh\n").expect("script");
    let mut shell = Recorder::default();
    for command in [&["fmt"][..], &["lint"], &["test"], &["test", "--target", "linux-arm64"], &["specs"], &["miri"]] {
        run(&root, &mut shell, command).expect("gate");
    }
    assert_eq!(
        shell.lines,
        [
            "cargo fmt --all --check",
            "cargo clippy --workspace --all-targets -- -D warnings",
            "shellcheck scripts/a.sh",
            "cargo test --workspace",
            "cargo test --workspace --target aarch64-unknown-linux-gnu",
            "bash scripts/check-traceability.sh",
            "bash scripts/check-api.sh",
            "bash scripts/check-prose.sh",
        ]
    );
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn miri_runs_on_the_crates_that_exist() {
    let root = temp("miri");
    std::fs::create_dir_all(root.join("crates/rt-gc")).expect("dir");
    std::fs::write(root.join("crates/rt-gc/Cargo.toml"), "[package]\nname = \"rt-gc\"\n").expect("toml");
    let mut shell = Recorder { fail_on: Some("miri"), ..Recorder::default() };
    assert!(matches!(run(&root, &mut shell, &["miri"]), Err(Error::Failed(_))));
    assert_eq!(shell.lines, ["cargo +nightly-2026-08-26 miri test --package rt-gc --lib"]);
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn usage_errors() {
    let root = temp("usage");
    let mut shell = Recorder::default();
    for (list, expected) in [
        (&[][..], "no command given"),
        (&["deploy"], "unknown command `deploy`"),
        (&["test", "--target", "windows-x64"], "unknown target `windows-x64`: use linux-x64 or linux-arm64"),
        (&["test", "--x"], "test takes [--target linux-x64|linux-arm64]"),
        (&["ci", "--slow"], "ci takes [--quick]"),
    ] {
        assert_eq!(run(&root, &mut shell, list), Err(Error::Usage(expected.to_owned())));
    }
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn suites_pass_without_a_folder_and_pending_gates_fail() {
    let root = temp("suites");
    let mut shell = Recorder::default();
    for suite in ["strict-suite", "differential", "bench-reference"] {
        assert_eq!(run(&root, &mut shell, &[suite]), Ok(()));
    }
    std::fs::create_dir_all(root.join("bench/scenarios/reference")).expect("dir");
    run(&root, &mut shell, &["bench-reference"]).expect("bench");
    assert_eq!(shell.lines, ["bash bench/run.sh --scenario reference"]);
    assert!(matches!(run(&root, &mut shell, &["check-pinned"]), Err(Error::Failed(_))));
    assert!(matches!(run(&root, &mut shell, &["fuzz"]), Err(Error::Failed(_))));
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn ci_quick_runs_four_gates_and_writes_its_report() {
    let root = temp("quick");
    let mut shell = Recorder::default();
    run(&root, &mut shell, &["ci", "--quick"]).expect("ci quick");
    assert_eq!(shell.lines.first().map(String::as_str), Some("cargo fmt --all --check"));
    assert_eq!(shell.lines.last().map(String::as_str), Some("cargo test --workspace"));
    let report = std::fs::read_to_string(root.join("target/xtask/ci.json")).expect("report");
    assert!(report.starts_with("{\"ok\":true"));
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn ci_stops_at_the_first_failing_gate() {
    let root = temp("full");
    let mut shell = Recorder { fail_on: Some("clippy"), ..Recorder::default() };
    let error = run(&root, &mut shell, &["ci"]).expect_err("lint fails");
    assert!(matches!(&error, Error::Failed(m) if m.starts_with("ci: gate `lint` failed")), "{error:?}");
    assert!(!shell.lines.iter().any(|line| line.contains("cargo test")));
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn ci_full_reaches_the_pending_coverage_gate() {
    let root = temp("coverage");
    let mut shell = Recorder::default();
    let error = run(&root, &mut shell, &["ci"]).expect_err("coverage is not built yet");
    assert!(matches!(&error, Error::Failed(m) if m.contains("`coverage`")), "{error:?}");
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn check_deps_passes_on_this_repository_and_counts_findings() {
    assert_eq!(xtask::run_check_deps(&xtask::repository_root()), Ok(()));
    assert!(
        matches!(xtask::run_check_deps(Path::new("/no/such/repo")), Err(Error::Failed(m)) if m.starts_with("check-deps: "))
    );
    let root = temp("deps");
    std::fs::write(root.join("Cargo.lock"), "[[package]]\nname = \"x\"\nsource = \"r\"\n").expect("lock");
    assert_eq!(xtask::run_check_deps(&root), Err(Error::Failed("check-deps: 1 findings".to_owned())));
    let mut shell = Recorder::default();
    assert!(run(&root, &mut shell, &["check-deps"]).is_err());
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn origin_and_import_usage_and_failures() {
    let root = xtask::repository_root();
    let mut shell = Recorder::default();
    assert!(matches!(run(&root, &mut shell, &["origin"]), Err(Error::Usage(_))));
    assert!(matches!(run(&root, &mut shell, &["import", "x"]), Err(Error::Usage(_))));
    assert!(matches!(run(&root, &mut shell, &["import", "s", "--sha", "c", "--into", "n"]), Err(Error::Usage(_))));
    let missing = ["import", "/no/such", "--commit", "c", "--into", "rt-none"];
    assert!(matches!(run(&root, &mut shell, &missing), Err(Error::Failed(_))));
    assert_eq!(run(&root, &mut shell, &["origin", "--check"]), Ok(()));
}
