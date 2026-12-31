//! Story 2 with the real tools: an unformatted file, a Clippy warning and a shell script with a `shellcheck`
//! finding each make their gate fail; the fixed versions pass.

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
    assert!(gate(&gates::fmt(&bad).expect("steps")).is_err());
    let good = fixture("fmt-good", "pub fn f() -> u8 {\n    1\n}\n");
    assert_eq!(gate(&gates::fmt(&good).expect("steps")), Ok(()));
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
    fs::remove_file(clean.join("scripts/bad.sh")).expect("script");
    fs::create_dir_all(clean.join("tests/fixtures")).expect("dir");
    fs::write(clean.join("tests/fixtures/data.sh"), "#!/bin/sh\necho $1\n").expect("script");
    assert_eq!(gate(&gates::lint(&clean).expect("steps")), Ok(()), "a fixture is the data of a test");
    fs::create_dir_all(clean.join("other/deep")).expect("dir");
    fs::write(clean.join("other/deep/bad.sh"), "#!/bin/sh\necho $1\n").expect("script");
    assert!(gate(&gates::lint(&clean).expect("steps")).is_err(), "a script in any folder");
    cleanup(&warn);
    cleanup(&clean);
}

#[test]
fn the_programs_of_the_repository_are_formatted_and_linted() {
    let root = fixture("programs", "pub fn f() {}\n");
    let app = root.join("examples/app");
    fs::create_dir_all(app.join("src")).expect("dir");
    fs::write(app.join("rt.toml"), "[package]\nname = \"app\"\nversion = \"1.0.0\"\n").expect("manifest");
    let main = |text: &str| fs::write(app.join("src/main.ts"), text).expect("program");
    main("const a = 1;\nexport { a };\n");
    assert_eq!(gate(&gates::fmt(&root).expect("steps")), Ok(()));
    assert_eq!(gate(&gates::lint(&root).expect("steps")), Ok(()));
    // The library is the one of this tree.
    main("import { env } from \"rt:config\";\nexport const home = env.get(\"HOME\");\n");
    assert_eq!(gate(&gates::lint(&root).expect("steps")), Ok(()));
    main("const a=1;\nexport { a };\n");
    assert!(gate(&gates::fmt(&root).expect("steps")).is_err());
    // A warning fails the gate too.
    main("export function at(index: number): number {\n  return index;\n}\n");
    assert_eq!(gate(&gates::fmt(&root).expect("steps")), Ok(()));
    assert!(gate(&gates::lint(&root).expect("steps")).is_err());
    main("const a = 1;\nexport { a };\n");
    // The programs of the system tests and the templates of `rt new` have the format, and no rules of their own.
    for dir in ["e2e/programs/app/src", "crates/rt-project/templates/api"] {
        let file = root.join(dir).join("main.ts");
        fs::create_dir_all(root.join(dir)).expect("dir");
        fs::write(&file, "const a=1;\nexport { a };\n").expect("program");
        assert!(gate(&gates::fmt(&root).expect("steps")).is_err(), "{dir}");
        fs::write(&file, "const a = 1;\nexport { a };\n").expect("program");
        assert_eq!(gate(&gates::fmt(&root).expect("steps")), Ok(()), "{dir}");
    }
    assert_eq!(gate(&gates::lint(&root).expect("steps")), Ok(()));
    // A program that no project has is not left without its rules.
    fs::create_dir_all(root.join("std")).expect("dir");
    fs::write(root.join("std/loose.ts"), "export {};\n").expect("program");
    assert_eq!(gate(&gates::fmt(&root).expect("steps")), Ok(()));
    assert!(gate(&gates::lint(&root).expect("steps")).is_err());
    cleanup(&root);
}
