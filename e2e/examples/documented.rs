//! The examples of the documentation of the standard library, which `rt test --doc` compiles and runs.

#![cfg(target_os = "linux")]

use std::path::Path;

use rt_e2e::toolchain::{Toolchain, done};

#[test]
fn every_example_of_the_library_compiles_and_runs() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    // The command writes in the folder of its project, which is that of the library.
    let toolchain = Toolchain::install(folder).copied(&folder.join("documented"));
    done(toolchain.rt().args(["test", "--doc", "-C"]).arg(folder.join("documented/std")));
}
