//! With the real tools, a fixture crate whose tests skip one branch fails the coverage gate, naming the crate
//! and the metric; the summary file is written.

use std::fs;
use std::path::PathBuf;

/// A repository with the crate `cov-fixture`, whose `sign` has a branch, and the test `test` for it.
fn fixture(name: &str, test: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("rt-coverage-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("crates/cov-fixture/src")).expect("dir");
    fs::write(root.join("Cargo.toml"), "[workspace]\nresolver = \"3\"\nmembers = [\"crates/*\"]\n").expect("ws");
    fs::write(
        root.join("crates/cov-fixture/Cargo.toml"),
        "[package]\nname = \"cov-fixture\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .expect("toml");
    let code = "pub fn sign(x: i32) -> i32 {\n    if x > 0 { 1 } else { -1 }\n}\n";
    fs::write(root.join("crates/cov-fixture/src/lib.rs"), format!("{code}\n{test}")).expect("lib");
    root
}

#[test]
fn a_red_test_fails_the_gate_and_the_others_still_count() {
    let test = "#[test]\nfn right() {\n    assert_eq!(sign(3), 1);\n    assert_eq!(sign(-3), -1);\n}\n\n\
                #[test]\nfn wrong() {\n    assert_eq!(sign(3), 2);\n}\n";
    let root = fixture("red", test);
    let error = xtask::coverage::run(&root, 50.0, None).expect_err("a test is red");
    assert!(error.contains("test wrong ... FAILED") && !error.contains("below"), "{error}");
    assert!(fs::read_to_string(root.join("target/coverage/summary.json")).expect("summary").contains("cov-fixture"));
    let _ = fs::remove_dir_all(root);
}

#[test]
fn an_untested_branch_fails_with_crate_and_metric_named() {
    let test = "#[cfg(test)]\nmod tests {\n    #[test]\n    fn positive() {\n        assert_eq!(super::sign(3), 1);\n    }\n}\n";
    let root = fixture("low", test);
    let error = xtask::coverage::run(&root, 95.0, None).expect_err("a branch is not covered");
    assert!(error.contains("crate `cov-fixture`: branches"), "{error}");
    let gaps = fs::read_to_string(root.join("target/coverage/gaps.txt")).expect("the gaps");
    assert_eq!(gaps, "gaps crates/cov-fixture/src/lib.rs\n  branches: 2:8 never false\n");
    let summary = fs::read_to_string(root.join("target/coverage/summary.json")).expect("summary");
    assert!(summary.contains("\"cov-fixture\""));
    assert!(root.join("target/coverage/html/index.html").is_file());
    let _ = fs::remove_dir_all(root);
}
