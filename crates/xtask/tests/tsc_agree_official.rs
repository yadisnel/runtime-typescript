//! The pinned official compiler on a case (007 FR-010). The pinned `tsc` is a Linux program: this file runs where it
//! runs, under `scripts/test-linux.sh`.
#![cfg(target_os = "linux")]

use std::path::Path;

use xtask::strict_suite::pinned_tsc;
use xtask::tsc_agree::{Finding, Tsc, split_harness};

fn tsc() -> Tsc {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    Tsc { exe: pinned_tsc(&root).expect("the pinned tsc") }
}

fn work(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("rt-tsc-agree-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a work folder");
    dir
}

#[test]
fn the_official_compiler_reports_an_error_where_the_program_has_one() {
    let case = split_harness("wrong", "const n: number = \"x\";\nexport { n };\n");
    let findings = tsc().findings(&case, &work("wrong")).expect("checked");
    assert_eq!(findings, vec![Finding { file: "wrong.ts".to_owned(), line: 1, column: 7, code: 2322 }]);
}

#[test]
fn the_official_compiler_accepts_a_correct_program_of_two_files() {
    let text = "// @filename: a.ts\nexport const n: number = 1;\n// @filename: b.ts\nimport { n } from \"./a\";\nexport const m = n + 1;\n";
    let findings = tsc().findings(&split_harness("right", text), &work("right")).expect("checked");
    assert!(findings.is_empty(), "{findings:?}");
}
