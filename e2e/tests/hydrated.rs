//! The files that a program serves, in its tests: `testServer` and the browsers get its islands and its style sheets.

#![cfg(target_os = "linux")]

use std::fs;
use std::path::Path;

use rt_e2e::toolchain::Toolchain;

#[test]
fn the_tests_of_a_program_have_the_files_that_it_serves() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("hydrated");
    let _ = fs::remove_dir_all(&folder);
    let toolchain = Toolchain::install(&folder.join("toolchain"));
    let program = toolchain.program("hydrated", &folder);
    let project = program.ancestors().nth(2).expect("the folder of the project");
    // The program that counts what runs is another one, in a folder of its own.
    for options in [&["test"][..], &["test", "--coverage"]] {
        let output = toolchain.rt().args(options).current_dir(project).output().expect("rt runs");
        let out = [&output.stdout, &output.stderr].map(|bytes| String::from_utf8_lossy(bytes).into_owned()).concat();
        assert_eq!(output.status.code(), Some(0), "{options:?}: {out}");
        assert!(out.contains("3 passed, 0 failed"), "{options:?}: {out}");
    }
}
