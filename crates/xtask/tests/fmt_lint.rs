//! Story 2 of 001 with the real tools: an unformatted file, a Clippy warning and a shell script with a `shellcheck`
//! finding each make their gate fail; the fixed versions pass (FR-006, FR-007).

use std::fs;
use std::path::{Path, PathBuf};

use xtask::gates::{self, System};

fn fixture(tag: &str, lib: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("rt-fmt-lint-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("src")).expect("dir");
    fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"fixture\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[workspace]\n",
    )
    .expect("toml");
    fs::write(root.join("src/lib.rs"), lib).expect("lib");
    root
}

fn gate(steps: &[gates::Step]) -> Result<(), String> {
    gates::run_all(&mut System, steps)
}

fn cleanup(root: &Path) {
    let _ = fs::remove_dir_all(root);
}

#[test]
fn unformatted_code_fails_and_formatted_code_passes() {
    let bad = fixture("fmt-bad", "pub fn f( )->u8{1}\n");
    assert!(gate(&gates::fmt(&bad)).is_err());
    let good = fixture("fmt-good", "pub fn f() -> u8 {\n    1\n}\n");
    assert_eq!(gate(&gates::fmt(&good)), Ok(()));
    cleanup(&bad);
    cleanup(&good);
}

#[test]
fn a_clippy_warning_and_a_shellcheck_finding_fail() {
    let warn = fixture("clippy", "pub fn empty(v: &[u8]) -> bool {\n    v.len() == 0\n}\n");
    assert!(gate(&gates::lint(&warn).expect("steps")).is_err());
    let clean = fixture("clean", "pub fn empty(v: &[u8]) -> bool {\n    v.is_empty()\n}\n");
    fs::create_dir_all(clean.join("scripts")).expect("dir");
    fs::write(clean.join("scripts/ok.sh"), "#!/bin/sh\necho \"$1\"\n").expect("script");
    assert_eq!(gate(&gates::lint(&clean).expect("steps")), Ok(()));
    fs::write(clean.join("scripts/bad.sh"), "#!/bin/sh\necho $1\n").expect("script");
    assert!(gate(&gates::lint(&clean).expect("steps")).is_err());
    cleanup(&warn);
    cleanup(&clean);
}
