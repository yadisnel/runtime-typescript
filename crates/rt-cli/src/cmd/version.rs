//! `rt --version`.

use crate::args::Invocation;
use crate::commands::Output;

/// Prints the version of the toolchain.
pub fn run(_: &Invocation) -> Output {
    Output::text(format!("rt {}\n", env!("CARGO_PKG_VERSION")))
}
