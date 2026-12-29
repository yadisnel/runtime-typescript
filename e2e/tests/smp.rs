//! Calls and messages between the cores of an executable.

#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::Command;

use rt_e2e::toolchain::{Toolchain, done};

const OUTPUT: &str = "cores 0 1 2 3 of 4
where 0 1 2 3
sums 39800 39800 39800 39800
calls 200 200 200 200
heard 0:first 3:second
heard 0:first 3:second
heard 0:first 3:second
heard 0:first 3:second
the core 1 refuses (1)
";
/// How many times the program runs: the order between the cores changes from one to another.
const RUNS: usize = 20;

// covers 030/FR-002, 030/FR-005
#[test]
fn four_cores_answer_the_calls_and_hear_the_messages() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let program = Toolchain::install(folder).program("smp", &folder.join("smp"));
    for _ in 0..RUNS {
        let output = done(Command::new(&program).env("RT_CORES", "4"));
        assert_eq!(String::from_utf8_lossy(&output.stdout), OUTPUT);
    }
}
