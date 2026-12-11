//! The pure parts of `cargo xtask engine-compare` (002 T032, SC-001): reading the medians of a benchmark, comparing
//! the rounds of both engines, the table, the staged manifest and the executables `cargo bench` reports.

use std::collections::BTreeMap;
use std::path::PathBuf;

use xtask::engine_compare::{BENCHES, Comparison, compare, executables, parse_medians, report, stage_manifest};

fn medians(pairs: &[(&str, f64)]) -> BTreeMap<String, f64> {
    pairs.iter().map(|(test, m)| ((*test).to_owned(), *m)).collect()
}

#[test]
fn nine_benchmarks_are_compared() {
    assert_eq!(BENCHES.len(), 9);
}

#[test]
fn medians_come_from_the_json_output() {
    let text = r#"{"results": {"smp.submit": {"runs": 5, "median": 812.5, "mad": 3.0}, "smp.chain": {"median": 90}}}"#;
    assert_eq!(parse_medians(text), Ok(medians(&[("smp.submit", 812.5), ("smp.chain", 90.0)])));
    assert!(parse_medians(r#"{"results": {"t": {"mad": 1}}}"#).unwrap_err().contains("no median"));
    assert!(parse_medians("{}").unwrap_err().contains("results"));
    assert!(parse_medians("not json").is_err());
}

#[test]
fn rt_is_slower_only_outside_the_spread() {
    let overlap = Comparison { test: "b/t".to_owned(), rt: vec![10.0, 12.0, 11.0], teseladb: vec![9.0, 10.5, 9.5] };
    assert!(!overlap.rt_is_slower());
    let slower = Comparison { test: "b/t".to_owned(), rt: vec![12.0, 13.0, 12.5], teseladb: vec![9.0, 10.5, 9.5] };
    assert!(slower.rt_is_slower());
    let faster = Comparison { test: "b/t".to_owned(), rt: vec![5.0, 6.0, 5.5], teseladb: vec![9.0, 10.5, 9.5] };
    assert!(!faster.rt_is_slower());
}

#[test]
fn rounds_are_matched_by_test() {
    let rt = [medians(&[("a", 1.0), ("b", 2.0)]), medians(&[("a", 1.5), ("b", 2.5)])];
    let teseladb = [medians(&[("a", 1.2), ("b", 2.2)]), medians(&[("a", 1.3), ("b", 2.3)])];
    let comparisons = compare("bench", &rt, &teseladb).expect("same tests");
    assert_eq!(comparisons.len(), 2);
    assert_eq!(comparisons[0], Comparison { test: "bench/a".to_owned(), rt: vec![1.0, 1.5], teseladb: vec![1.2, 1.3] });
    let missing = [medians(&[("a", 1.0)])];
    assert!(compare("bench", &rt, &missing).unwrap_err().contains("bench/b"));
    let extra = [medians(&[("a", 1.0), ("b", 1.0), ("c", 1.0)])];
    assert!(compare("bench", &rt[..1], &extra).unwrap_err().contains("bench/c"));
    assert!(compare("bench", &[], &teseladb).unwrap_err().contains("no round"));
    let rt_missing = [medians(&[("a", 1.0), ("b", 2.0)]), medians(&[("a", 1.5)])];
    assert!(compare("bench", &rt_missing, &teseladb).unwrap_err().contains("a round of rt lacks it"));
}

#[test]
fn the_table_marks_the_slower_tests() {
    let table = report(&[
        Comparison { test: "b/fast".to_owned(), rt: vec![1.0, 2.0], teseladb: vec![1.5, 3.0] },
        Comparison { test: "b/slow".to_owned(), rt: vec![5.0, 6.0], teseladb: vec![1.0, 2.0] },
    ]);
    assert!(table.contains("b/fast | 1.0-2.0 | 1.5-3.0 | ok"), "{table}");
    assert!(table.contains("b/slow | 5.0-6.0 | 1.0-2.0 | rt slower"), "{table}");
}

#[test]
fn the_staged_workspace_keeps_the_profiles_of_rt() {
    let manifest = "[workspace]\nmembers = [\"crates/*\"]\n\n[profile.release]\nlto = \"fat\"\npanic = \"abort\"\n\n[workspace.lints.rust]\nunsafe_code = \"deny\"\n[profile.test]\ndebug = 1\n";
    let staged = stage_manifest(manifest);
    assert!(staged.starts_with("[workspace]\nmembers = [\"crates/teseladb-engine\", \"plaintext\"]"), "{staged}");
    assert!(staged.contains("[profile.release]\nlto = \"fat\"\npanic = \"abort\"\n"), "{staged}");
    assert!(staged.contains("[profile.test]\ndebug = 1\n"), "{staged}");
    assert!(!staged.contains("unsafe_code"), "{staged}");
}

#[test]
fn executables_are_read_from_cargo() {
    let stderr = "   Compiling rt-engine v0.1.0\n    Finished `bench` profile\n  Executable benches/entry/allocator_perf.rs (target/release/deps/allocator_perf-1a2b)\n  Executable unittests src/lib.rs (target/release/deps/rt_engine-9f)\n";
    let found = executables(stderr);
    assert_eq!(found.get("allocator_perf"), Some(&PathBuf::from("target/release/deps/allocator_perf-1a2b")));
    assert_eq!(found.get("lib"), Some(&PathBuf::from("target/release/deps/rt_engine-9f")));
    assert!(
        executables("  Executable benches/x.rs\n  Executable  (target/x)\n").is_empty(),
        "lines without a path or a name"
    );
}

/// A fresh folder under the system's temporary directory.
fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rt-engine-compare-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("folder");
    dir
}

fn write(path: &std::path::Path, text: &str) {
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("folder");
    std::fs::write(path, text).expect("write");
}

fn git(dir: &std::path::Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=rt", "-c", "user.email=rt@localhost", "-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// A repository root with the files `stage` reads: the manifest and the plaintext server.
fn rt_root(tag: &str) -> PathBuf {
    let root = temp(tag);
    write(&root.join("Cargo.toml"), "[workspace]\n\n[profile.release]\nlto = \"fat\"\n");
    write(&root.join(xtask::engine_compare::PLAINTEXT_SERVER), "fn main() {}\n");
    root
}

#[test]
fn stage_takes_the_engine_at_a_commit_and_adds_the_plaintext_crate() {
    let teseladb = temp("teseladb");
    git(&teseladb, &["init", "-q"]);
    write(&teseladb.join("crates/teseladb-engine/Cargo.toml"), "[package]\nname = \"teseladb\"\n");
    write(&teseladb.join("crates/teseladb-engine/src/lib.rs"), "// at the commit\n");
    git(&teseladb, &["add", "-A"]);
    git(&teseladb, &["commit", "-q", "-m", "engine"]);
    let commit = git(&teseladb, &["rev-parse", "HEAD"]);
    write(&teseladb.join("crates/teseladb-engine/src/lib.rs"), "// after the commit\n");
    let root = rt_root("stage");
    let stage = xtask::engine_compare::stage_at(&root, &teseladb, &commit).expect("staged");
    let read = |path: &str| std::fs::read_to_string(stage.join(path)).expect(path);
    assert_eq!(read("crates/teseladb-engine/src/lib.rs"), "// at the commit\n");
    assert!(read("Cargo.toml").contains("lto = \"fat\""));
    assert!(read("plaintext/Cargo.toml").contains("teseladb = { path"));
    assert_eq!(read("plaintext/src/main.rs"), "fn main() {}\n");
    assert!(
        xtask::engine_compare::stage_at(&root, &teseladb, "no-such-commit").unwrap_err().contains("no-such-commit")
    );
    std::fs::rename(root.join("Cargo.toml"), root.join("Cargo.toml.away")).expect("rename");
    assert!(xtask::engine_compare::stage_at(&root, &teseladb, &commit).unwrap_err().contains("Cargo.toml"));
    std::fs::rename(root.join("Cargo.toml.away"), root.join("Cargo.toml")).expect("rename");
    std::fs::remove_file(root.join(xtask::engine_compare::PLAINTEXT_SERVER)).expect("remove");
    assert!(xtask::engine_compare::stage_at(&root, &teseladb, &commit).unwrap_err().contains("teseladb_server.rs"));
    let _ = std::fs::remove_dir_all(&teseladb);
    let _ = std::fs::remove_dir_all(&root);
}

/// A stand-in `cargo`: it writes one benchmark program per name into `CARGO_TARGET_DIR` and reports them as cargo
/// does. Each program writes, at its `--json-output`, one test whose median is the content of the file `median` of
/// that target folder. In the working folder, a file `fail-build` makes the build fail, `skip` names a benchmark to
/// leave out, `ghost` reports programs that do not exist and `silent` makes them write nothing.
const FAKE_CARGO: &str = r#"#!/bin/bash
[ -f fail-build ] && { echo "error: could not compile" >&2; exit 101; }
[ -f fail-teseladb ] && [[ "$CARGO_TARGET_DIR" == *engine-compare* ]] && { echo "error: teseladb" >&2; exit 101; }
SKIP=$(cat skip 2>/dev/null)
mkdir -p "$CARGO_TARGET_DIR/benches"
while [ $# -gt 0 ]; do
  if [ "$1" = "--bench" ]; then
    name=$2
    if [ "$name" != "$SKIP" ]; then
      exe="$CARGO_TARGET_DIR/benches/$name"
      printf '#!/bin/bash\n[ -f %s/../fail-run ] && exit 1\nwhile [ $# -gt 0 ]; do [ "$1" = "--json-output" ] && out=$2; shift; done\nprintf "{\\"results\\": {\\"t\\": {\\"median\\": %%s}}}" "$(cat %s/median)" > "$out"\n' "$CARGO_TARGET_DIR" "$CARGO_TARGET_DIR" > "$exe"
      chmod +x "$exe"
      [ -f ghost ] && exe=/no/such/bench
      [ -f silent ] && printf '#!/bin/bash\nexit 0\n' > "$exe"
      echo "  Executable benches/entry/$name.rs ($exe)" >&2
    fi
    shift
  fi
  shift
done
"#;

#[test]
fn run_builds_both_engines_compares_the_rounds_and_reports() {
    let root = rt_root("run");
    let stage = root.join(xtask::engine_compare::STAGE_DIR);
    write(&stage.join("Cargo.toml"), "[workspace]\n");
    let cargo = root.join("fake-cargo");
    write(&cargo, FAKE_CARGO);
    std::process::Command::new("chmod").arg("+x").arg(&cargo).status().expect("chmod");
    write(&root.join("target/median"), "10");
    write(&root.join("target/engine-compare/median"), "20");
    assert_eq!(xtask::engine_compare::run_with(&cargo, &root, &stage), Ok(()));
    write(&root.join("target/median"), "30");
    assert!(xtask::engine_compare::run_with(&cargo, &root, &stage).unwrap_err().contains("slower outside the spread"));
    write(&root.join("target/fail-run"), "");
    assert!(xtask::engine_compare::run_with(&cargo, &root, &stage).unwrap_err().contains("failed"));
    std::fs::remove_file(root.join("target/fail-run")).expect("remove");
    write(&root.join("fail-teseladb"), "");
    assert!(xtask::engine_compare::run_with(&cargo, &root, &stage).unwrap_err().contains("teseladb"));
    std::fs::remove_file(root.join("fail-teseladb")).expect("remove");
    assert!(
        xtask::engine_compare::run_with(&root.join("no-cargo"), &root, &stage).unwrap_err().contains("cargo bench")
    );
    write(&root.join("ghost"), "");
    assert!(xtask::engine_compare::run_with(&cargo, &root, &stage).unwrap_err().contains("/no/such/bench"));
    std::fs::remove_file(root.join("ghost")).expect("remove");
    write(&root.join("silent"), "");
    assert!(xtask::engine_compare::run_with(&cargo, &root, &stage).unwrap_err().contains("result.json"));
    std::fs::remove_file(root.join("silent")).expect("remove");
    write(&root.join("skip"), "fstream_perf");
    assert!(xtask::engine_compare::run_with(&cargo, &root, &stage).unwrap_err().contains("no benchmark fstream_perf"));
    write(&root.join("fail-build"), "");
    assert!(xtask::engine_compare::run_with(&cargo, &root, &stage).unwrap_err().contains("did not build"));
    let _ = std::fs::remove_dir_all(&root);
}
