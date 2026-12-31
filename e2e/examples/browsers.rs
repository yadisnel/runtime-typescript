//! The tests of `examples/fullstack` in the browsers end soon enough to run them after each change.

#![cfg(target_os = "linux")]

use std::path::Path;

use rt_e2e::toolchain::{Toolchain, done};

/// The seconds that they may take, once the program of the tests is built.
const LIMIT: f64 = 60.0;

/// What `rt test` says in its last line: how many tests passed and the seconds that they took.
fn summary(said: &str) -> Option<(usize, f64)> {
    let line = said.lines().find(|line| line.contains(" passed, 0 failed in "))?;
    let (passed, rest) = line.split_once(" passed, 0 failed in ")?;
    Some((passed.parse().ok()?, rest.split_once(" s;")?.0.parse().ok()?))
}

#[test]
fn the_tests_of_the_application_in_the_browsers_take_less_than_a_minute() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let toolchain = Toolchain::install(folder);
    let program = toolchain.example("fullstack", &folder.join("browsers"));
    let project = program.ancestors().nth(2).expect("the folder of the project");
    let output = done(toolchain.rt().args(["test", "tests/browser.test.ts"]).current_dir(project));
    let said = String::from_utf8_lossy(&output.stdout);
    let (passed, seconds) = summary(&said).unwrap_or_else(|| panic!("no summary in {said}"));
    assert!(passed > 0 && seconds < LIMIT, "{said}");
}
