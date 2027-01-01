//! A copy of `rt` in the toolchain of a test.

use std::path::Path;
use std::process::Command;

/// Copies `rt` to `place`. Another program does it, because a test that starts a process while this one has the copy open
/// for writing gives it that file, and Linux does not run a program that somebody may write (`ETXTBSY`).
pub fn put(place: &Path) {
    let status = Command::new("cp").arg(env!("CARGO_BIN_EXE_rt")).arg(place).status();
    assert!(status.expect("cp runs").success(), "{}", place.display());
}
