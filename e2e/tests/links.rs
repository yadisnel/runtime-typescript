//! The sign-in with a link of an email, in the tests of a program: two browsers, and a clock that the test moves.

#![cfg(target_os = "linux")]

use std::path::Path;

use rt_e2e::toolchain::{Toolchain, done};

#[test]
fn a_link_works_once_in_its_browser_and_for_fifteen_minutes() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let toolchain = Toolchain::install(folder);
    let program = toolchain.program("linked", &folder.join("links"));
    let project = program.ancestors().nth(2).expect("the folder of the project");
    let output = done(toolchain.rt().arg("test").current_dir(project));
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(said.contains("3 passed, 0 failed"), "{said}");
}
