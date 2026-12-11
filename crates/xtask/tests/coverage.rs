//! FR-010 with the real tools: a fixture crate whose tests skip one branch fails the coverage gate, naming the crate
//! and the metric; the summary file is written.

use std::fs;

#[test]
fn an_untested_branch_fails_with_crate_and_metric_named() {
    let root = std::env::temp_dir().join(format!("rt-coverage-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("crates/cov-fixture/src")).expect("dir");
    fs::write(root.join("Cargo.toml"), "[workspace]\nresolver = \"3\"\nmembers = [\"crates/*\"]\n").expect("ws");
    fs::write(
        root.join("crates/cov-fixture/Cargo.toml"),
        "[package]\nname = \"cov-fixture\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .expect("toml");
    fs::write(
        root.join("crates/cov-fixture/src/lib.rs"),
        "pub fn sign(x: i32) -> i32 {\n    if x > 0 { 1 } else { -1 }\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn positive() {\n        assert_eq!(super::sign(3), 1);\n    }\n}\n",
    )
    .expect("lib");
    let error = xtask::coverage::run(&root, 95.0, None).expect_err("a branch is not covered");
    assert!(error.contains("crate `cov-fixture`: branches"), "{error}");
    let summary = fs::read_to_string(root.join("target/coverage/summary.json")).expect("summary");
    assert!(summary.contains("\"cov-fixture\""));
    assert!(root.join("target/coverage/html/index.html").is_file());
    let _ = fs::remove_dir_all(root);
}
