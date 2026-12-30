//! A start of the test that calls the program: without it, the linker leaves out the code of the program.

use std::collections::BTreeSet;

use crate::support::{Project, Ran};
use crate::toolchain::runtime;

/// What the start of a program calls.
pub const PROGRAM: &[&str] = &["rt_program_init", "rt_program_handler"];

/// The names that a link says that nobody defines.
pub fn undefined(ran: &Ran) -> BTreeSet<String> {
    let names = ran.err.lines().filter_map(|line| line.split_once(" is not defined"));
    names.filter_map(|(before, _)| before.rsplit(' ').next()).map(|name| name.trim_matches('`').to_owned()).collect()
}

/// Installs a runtime with `names` whose start calls the program.
pub fn install_start(project: &Project, names: &BTreeSet<String>) {
    runtime(project, &names.iter().map(String::as_str).collect::<Vec<_>>(), PROGRAM);
}
