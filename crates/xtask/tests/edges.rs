//! The edge cases of each gate that the story tests do not reach: every finding's message, the variants of FR-008,
//! malformed inventory sections, the remaining argument shapes, the `xtask` binary itself and a passing coverage run.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use xtask::check_deps::{Finding, check};
use xtask::gates::{Shell, Step};
use xtask::{Error, origin, run_in};

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn repo(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "rt-edges-{tag}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&root);
    write(&root, "Cargo.lock", "version = 4\n");
    write(&root, "third-party/files.md", "# Files\n");
    write(
        &root,
        "third-party/README.md",
        "# Origin\n\n## Imported code\n\n| Original | rt crate |\n| --- | --- |\n| `x` | `rt-engine` |\n",
    );
    root
}

fn write(root: &Path, rel: &str, text: &str) {
    let full = root.join(rel);
    fs::create_dir_all(full.parent().expect("parent")).expect("dir");
    fs::write(full, text).expect("write");
}

fn kinds(root: &Path) -> Vec<&'static str> {
    check(root).expect("check").iter().map(Finding::kind).collect()
}

struct Ok;

impl Shell for Ok {
    fn run(&mut self, _: &Step) -> Result<bool, String> {
        Result::Ok(true)
    }
}

fn run(root: &Path, list: &[&str]) -> Result<(), Error> {
    run_in(root, &mut Ok, &list.iter().map(|a| (*a).to_owned()).collect::<Vec<_>>())
}

#[test]
fn every_finding_has_a_message_naming_its_subject() {
    let all = [
        (Finding::ForeignPackage("serde".into()), "serde"),
        (Finding::EngineDependency, "rt-engine"),
        (Finding::MissingOriginRow("a/b".into()), "a/b"),
        (Finding::ChangedKeptFile("c/d".into()), "c/d"),
        (Finding::LicenseNotAllowed("k".into(), "GPL".into()), "GPL"),
        (Finding::MissingLicenseFile("m".into()), "crates/m"),
        (Finding::MissingNotice("n".into()), "NOTICE"),
        (Finding::IoInPureCrate("p.rs".into(), "std::net"), "std::net"),
        (Finding::NpmReference("q.json".into()), "q.json"),
        (Finding::UnsafeNotForbidden("r/lib.rs".into()), "forbid(unsafe_code)"),
    ];
    for (finding, needle) in all {
        assert!(finding.to_string().contains(needle), "{finding}");
    }
}

#[test]
fn engine_without_dependencies_and_parenthesised_licenses_pass() {
    let root = repo("engine");
    write(&root, "crates/rt-engine/Cargo.toml", "[package]\nname = \"rt-engine\"\nlicense = \"(MIT OR Apache-2.0)\"\n");
    write(&root, "crates/rt-engine/LICENSE", "MIT\n");
    write(&root, "crates/rt-engine/NOTICE", "x\n");
    let row = "| `x` | `crates/rt-engine/` | `00` | adapted | rename |";
    let doc = fs::read_to_string(root.join("third-party/files.md")).expect("doc");
    write(
        &root,
        "third-party/files.md",
        &format!(
            "{doc}\n| Source file | Destination file | SHA-256 at copy | State | Changes |\n| --- | --- | --- | --- | --- |\n{row}\n"
        ),
    );
    assert_eq!(kinds(&root), Vec::<&str>::new());
    let _ = fs::remove_dir_all(root);
}

#[test]
fn lock_entries_in_any_order_and_pure_crates_with_data_files() {
    let root = repo("lock");
    write(&root, "Cargo.lock", "[[package]]\nsource = \"registry\"\nname = \"left\"\n\n[[package]]\nsource = \"x\"\n");
    write(&root, "crates/rt-pure/Cargo.toml", "[package]\nname = \"rt-pure\"\n\n[package.metadata.rt]\nio = false\n");
    write(&root, "crates/rt-pure/src/data.txt", "std::fs is only text here\n");
    write(&root, "crates/rt-pure/src/lib.rs", "//! pure\n#![forbid(unsafe_code)]\n");
    assert_eq!(kinds(&root), ["foreign-package"]);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn npm_imports_and_node_modules_are_found_and_plain_scripts_pass() {
    let root = repo("npm");
    write(&root, "std/a/plain.ts", "export const a = 1;\n");
    write(&root, "std/a/double.ts", "import x from \"npm:left-pad\";\n");
    write(&root, "std/a/single.ts", "import x from 'npm:left-pad';\n");
    write(&root, "examples/e/node_modules/x/index.txt", "x\n");
    assert_eq!(kinds(&root), ["npm-reference", "npm-reference", "npm-reference"]);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn malformed_inventory_sections_are_ignored() {
    let start = origin::START;
    let end = origin::END;
    assert!(origin::parse_blocks(&format!("{end}\n{start}")).is_empty());
    let doc = format!(
        "{start}\n| `x` | `y` | `z` | kept | |\n### `only-one`\n### `crates/a` from `b` at `c`\n| `x` | `y` |\n{end}"
    );
    let blocks = origin::parse_blocks(&doc);
    assert_eq!(blocks.len(), 1);
    assert!(blocks[0].rows.is_empty());
}

#[test]
fn origin_write_on_a_repository_sorts_blocks_and_reports_a_missing_file() {
    let root = repo("origin");
    let src = root.join("srcs");
    for name in ["b", "a"] {
        write(&src, &format!("{name}/Cargo.toml"), &format!("[package]\nname = \"{name}\"\n"));
        xtask::import::import(&root, &src.join(name), "c", &format!("rt-{name}")).expect("import");
    }
    assert_eq!(run(&root, &["origin", "--write"]), Result::Ok(()));
    let doc = fs::read_to_string(root.join("third-party/files.md")).expect("doc");
    assert!(doc.find("`crates/rt-a`").expect("a") < doc.find("`crates/rt-b`").expect("b"));
    fs::remove_file(root.join("third-party/files.md")).expect("remove");
    assert!(matches!(run(&root, &["origin", "--check"]), Err(Error::Failed(m)) if m.contains("files.md")));
    let _ = fs::remove_dir_all(root);
}

#[test]
fn remaining_argument_shapes() {
    let root = repo("args");
    for list in [
        &["test", "--x", "y"][..],
        &["origin", "--x"],
        &["import", "s", "--commit", "c", "--x", "n"],
        &["coverage"],
        &["coverage", "--x", "1"],
        &["coverage", "--min", "lots"],
        &["coverage", "--min", "1", "--x", "y"],
        &["coverage", "--x", "1", "--unit", "y"],
        &["fuzz"],
        &["fuzz", "x", "--time", "soon"],
        &["fuzz", "x", "--y", "1"],
    ] {
        assert!(matches!(run(&root, list), Err(Error::Usage(_))), "{list:?}");
    }
    assert_eq!(run(&root, &["fuzz", "--all", "--time", "1"]), Result::Ok(()));
    assert!(matches!(run(&root, &["fuzz", "absent"]), Err(Error::Failed(_))));
    write(&root, "scripts/notes.txt", "not a script\n");
    assert_eq!(run(&root, &["lint"]), Result::Ok(()));
    let _ = fs::remove_dir_all(root);
}

#[test]
fn the_ctx_helper_names_its_context() {
    let failed: Result<(), std::io::Error> = Err(std::io::Error::other("disk full"));
    assert_eq!(xtask::ctx(failed, "origin"), Err("origin: disk full".to_owned()));
    assert_eq!(xtask::ctx(Result::<u8, String>::Ok(3), "x"), Result::Ok(3));
}

#[test]
fn the_binary_returns_the_exit_codes_of_the_cli_contract() {
    let bin = env!("CARGO_BIN_EXE_xtask");
    let code = |args: &[&str]| Command::new(bin).args(args).output().expect("run").status.code();
    assert_eq!(code(&[]), Some(2));
    assert_eq!(code(&["check-deps"]), Some(0));
    assert_eq!(code(&["differential", "--corpus", "absent"]), Some(2));
    assert_eq!(code(&["import", "/no/such/crate", "--commit", "c", "--into", "rt-none"]), Some(1));
}

#[test]
fn a_fully_tested_crate_passes_coverage_through_the_dispatcher() {
    let root = repo("cov");
    write(&root, "Cargo.toml", "[workspace]\nresolver = \"3\"\nmembers = [\"crates/*\"]\n");
    write(&root, "crates/full/Cargo.toml", "[package]\nname = \"full\"\nversion = \"0.1.0\"\nedition = \"2024\"\n");
    write(
        &root,
        "crates/full/src/lib.rs",
        "pub fn sign(x: i32) -> i32 {\n    if x > 0 { 1 } else { -1 }\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn both() {\n        assert_eq!(super::sign(3), 1);\n        assert_eq!(super::sign(-3), -1);\n    }\n}\n",
    );
    write(&root, "crates/other/Cargo.toml", "[package]\nname = \"other\"\nversion = \"0.1.0\"\nedition = \"2024\"\n");
    write(
        &root,
        "crates/other/src/lib.rs",
        "pub fn one() -> u8 {\n    1\n}\n\n#[test]\nfn one_is_one() {\n    assert_eq!(one(), 1);\n}\n",
    );
    assert_eq!(run(&root, &["coverage", "--min", "95", "--unit", "full"]), Result::Ok(()));
    let summaries = xtask::coverage::run(&root, 95.0, None).expect("both crates pass");
    assert_eq!(summaries.len(), 2);
    let _ = fs::remove_dir_all(root);
}
