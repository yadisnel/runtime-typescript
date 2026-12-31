//! The dispatcher of `cargo xtask` with a recording shell: every command builds the steps of its requirement, usage
//! errors are reported, and `ci` runs the gates in order and stops at the first failure.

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
    std::fs::create_dir_all(dir.join("third-party")).expect("dir");
    std::fs::write(dir.join("third-party/files.md"), "# Origin\n").expect("origin");
    std::fs::write(dir.join("third-party/README.md"), "# Origin\n").expect("list");
    std::fs::write(dir.join("Cargo.lock"), "version = 4\n\n[[package]]\nname = \"one\"\nversion = \"0.1.0\"\n")
        .expect("lock");
    // A one-crate workspace whose single test program is run through a driver.
    std::fs::create_dir_all(dir.join("crates/one/src")).expect("dir");
    std::fs::create_dir_all(dir.join("crates/one/tests")).expect("dir");
    std::fs::write(dir.join("Cargo.toml"), "[workspace]\nresolver = \"3\"\nmembers = [\"crates/*\"]\n").expect("ws");
    std::fs::write(
        dir.join("crates/one/Cargo.toml"),
        "[package]\nname = \"one\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[[test]]\nname = \"served\"\nharness = false\n\n[package.metadata.rt.test-drivers]\nserved = [\"driver\", \"--bin\", \"{bin}\"]\n",
    )
    .expect("toml");
    std::fs::write(dir.join("crates/one/src/lib.rs"), "#![forbid(unsafe_code)]\n").expect("lib");
    std::fs::write(dir.join("crates/one/tests/served.rs"), "fn main() {}\n").expect("test");
    dir
}

/// Test drivers apply on Linux only (`test_runner`).
const DRIVERS_APPLY: bool = cfg!(target_os = "linux");

fn run(root: &Path, shell: &mut Recorder, list: &[&str]) -> Result<(), Error> {
    run_in(root, shell, &args(list))
}

#[test]
fn single_gates_build_their_steps() {
    let root = temp("gates");
    std::fs::create_dir_all(root.join("scripts")).expect("dir");
    std::fs::write(root.join("scripts/a.sh"), "#!/bin/sh\n").expect("script");
    let mut shell = Recorder::default();
    for command in [&["fmt"][..], &["lint"], &["test"], &["miri"]] {
        run(&root, &mut shell, command).expect("gate");
    }
    // The library's unit tests run as they are and the test program through its driver on Linux (by itself
    // elsewhere), in the order cargo lists the executables, which differs between hosts.
    let mut runs: Vec<String> = shell.lines.drain(3..5).collect();
    runs.sort();
    assert!(runs[0].contains("/deps/one-"), "{runs:?}");
    assert!(runs[1].contains("served-"), "{runs:?}");
    assert_eq!(runs[1].starts_with("driver --bin "), DRIVERS_APPLY, "{runs:?}");
    assert_eq!(
        shell.lines,
        [
            "cargo fmt --all --check",
            "cargo clippy --workspace --all-targets -- -D warnings",
            "shellcheck -x scripts/a.sh",
        ]
    );
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn the_programs_have_a_gate_of_their_own() {
    let root = temp("programs");
    let mut shell = Recorder::default();
    assert_eq!(run(&root, &mut shell, &["programs"]), Ok(()));
    let wanted = ["cargo clippy -p rt-cli --test programs -- -D warnings", "cargo test -p rt-cli --test programs"];
    assert_eq!(shell.lines, wanted);
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn miri_runs_on_the_crates_that_exist() {
    let root = temp("miri");
    std::fs::create_dir_all(root.join("crates/rt-gc")).expect("dir");
    std::fs::write(root.join("crates/rt-gc/Cargo.toml"), "[package]\nname = \"rt-gc\"\n").expect("toml");
    let mut shell = Recorder { fail_on: Some("miri"), ..Recorder::default() };
    assert!(matches!(run(&root, &mut shell, &["miri"]), Err(Error::Failed(_))));
    assert_eq!(shell.lines, ["cargo +nightly-2026-08-26 miri test --package rt-gc --lib --tests"]);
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
        (
            &["test", "--x"],
            "test takes [--target linux-x64|linux-arm64] [--musl] [--reactor-backend io_uring|epoll|linux-aio] \
             [-- <cargo test options>]",
        ),
        (&["test", "--reactor-backend", "pigeon"], "unknown reactor backend `pigeon`: use io_uring, epoll, linux-aio"),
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
    assert_eq!(shell.lines, ["bash bench/run.sh reference"]);
    let mut worse = Recorder { fail_on: Some("bench/run.sh"), ..Recorder::default() };
    assert!(matches!(run(&root, &mut worse, &["bench-reference"]), Err(Error::Failed(_))));
    assert!(matches!(run(&root, &mut shell, &["fuzz"]), Err(Error::Usage(_))));
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn ci_quick_runs_four_gates_and_writes_its_report() {
    let root = temp("quick");
    let mut shell = Recorder::default();
    run(&root, &mut shell, &["ci", "--quick"]).expect("ci quick");
    assert_eq!(shell.lines.first().map(String::as_str), Some("cargo fmt --all --check"));
    assert_eq!(
        shell.lines[2..].iter().any(|line| line.starts_with("driver --bin ")),
        DRIVERS_APPLY,
        "{:?}",
        shell.lines
    );
    assert_eq!(shell.lines.len(), 4, "fmt, lint, and the two test executables: {:?}", shell.lines);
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
    assert!(!shell.lines.iter().any(|line| line.starts_with("driver")));
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn ci_full_runs_every_gate_in_order() {
    let root = temp("coverage");
    let mut shell = Recorder::default();
    assert_eq!(run(&root, &mut shell, &["ci"]), Ok(()));
    let report = std::fs::read_to_string(root.join("target/xtask/ci.json")).expect("report");
    let names: Vec<&str> = xtask::ci::FULL.iter().map(|(name, _)| *name).collect();
    let mut at = 0;
    for name in names {
        let found = report[at..].find(&format!("\"name\":\"{name}\"")).expect("every gate in order");
        at += found;
    }
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn check_deps_passes_on_this_repository_and_counts_findings() {
    assert_eq!(xtask::run_check_deps(&xtask::repository_root()), Ok(()));
    assert!(
        matches!(xtask::run_check_deps(Path::new("/no/such/repo")), Err(Error::Failed(m)) if m.starts_with("check-deps: "))
    );
    let root = temp("deps");
    std::fs::write(root.join("Cargo.lock"), "[[package]]\nname = \"x\"\nsource = \"r\"\n").expect("lock");
    let lockless = temp("lockless");
    std::fs::remove_file(lockless.join("Cargo.lock")).expect("remove lock");
    assert!(xtask::run_check_deps(&lockless).is_err(), "a repository without Cargo.lock cannot be checked");
    std::fs::remove_dir_all(lockless).expect("cleanup");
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

#[test]
fn a_backend_runs_every_test_executable_with_its_home() {
    let root = temp("backend");
    let mut shell = Recorder::default();
    run(&root, &mut shell, &["test", "--reactor-backend", "epoll"]).expect("test");
    let home = root.join("target/xtask/home-epoll");
    assert_eq!(shell.lines.len(), 2, "{:?}", shell.lines);
    for line in &shell.lines {
        assert!(line.starts_with(&format!("HOME={} ", home.display())), "{line}");
    }
    let conf = std::fs::read_to_string(home.join(".config/engine/engine.conf")).expect("conf");
    assert_eq!(conf, "reactor-backend = epoll\n");
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn the_shell_tests_of_scripts_run_after_the_test_executables() {
    let root = temp("shell-tests");
    std::fs::create_dir_all(root.join("scripts/tests")).expect("dir");
    for name in ["b_test.sh", "a_test.sh", "notes.txt"] {
        std::fs::write(root.join("scripts/tests").join(name), "#!/usr/bin/env bash\n").expect("script");
    }
    let mut shell = Recorder::default();
    run(&root, &mut shell, &["test"]).expect("test");
    assert_eq!(shell.lines[2..], ["bash scripts/tests/a_test.sh", "bash scripts/tests/b_test.sh"], "{:?}", shell.lines);
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn a_toolchain_and_a_release_take_the_version_of_the_workspace() {
    let root = temp("toolchain");
    let own = env!("CARGO_PKG_VERSION");
    let mut shell = Recorder::default();
    let toolchain = "toolchain takes --version <v> and --host linux-x64 or linux-arm64";
    let wrong: [(&[&str], &str); 7] = [
        (&["toolchain"], toolchain),
        (&["toolchain", "--version", own, "--host", "darwin-arm64"], toolchain),
        (&["toolchain", "--host", own, "--host", own], toolchain),
        (&["release"], "release takes --version <v>"),
        (&["release", "--host", own], "release takes --version <v>"),
        (&["release-key", "one"], "release-key takes a name, a first day and a last day"),
        (&["release-key"], "release-key takes a name, a first day and a last day"),
    ];
    for (command, usage) in wrong {
        let done = run(&root, &mut shell, command);
        assert!(matches!(&done, Err(Error::Usage(why)) if why == usage), "{command:?}: {done:?}");
    }
    let other = format!("the workspace has the version {own}, not 99.0.0");
    let commands: [&[&str]; 3] = [
        &["toolchain", "--version", "99.0.0", "--host", "linux-x64"],
        &["toolchain", "--host", "linux-arm64", "--version", "99.0.0"],
        &["release", "--version", "99.0.0"],
    ];
    for command in commands {
        let done = run(&root, &mut shell, command);
        assert!(matches!(&done, Err(Error::Failed(why)) if *why == other), "{command:?}: {done:?}");
    }
    // Nothing starts before it is known where the key is.
    for command in [&["release", "--version", own][..], &["release-key", "one", "2026-01-01", "2026-12-31"]] {
        let done = run(&root, &mut shell, command);
        assert!(matches!(&done, Err(Error::Failed(why)) if why.starts_with("`RT_RELEASE_KEY` has to say")), "{done:?}");
    }
    assert_eq!(shell.lines, [] as [String; 0]);
}
