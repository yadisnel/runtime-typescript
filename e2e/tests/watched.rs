//! A program that watches a folder on the engine.

#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::Command;

use rt_e2e::toolchain::{Toolchain, done};

#[test]
fn a_watch_tells_what_changes_and_ends_with_its_signal() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = Toolchain::install(folder).program("watched", &folder.join("watched"));
    let output = done(Command::new(&program).env_clear().env("RT_CORES", "1"));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "create true\nenough\n");
}
