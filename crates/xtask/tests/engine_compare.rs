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
}
