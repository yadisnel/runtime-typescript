//! `rt rtx list`: the experimental modules of the toolchain (040 SC-006).

use rt_names::EXPERIMENTAL_MODULE_PREFIX;
use rt_project::project::toolchain;
use rt_project::rtx::all;

use crate::args::{Invocation, UsageError};
use crate::commands::{Output, exit};

/// Prints each module with its entry date, its status and what it is for.
pub fn run(invocation: &Invocation) -> Output {
    if invocation.arguments != ["list"] {
        let message = "`rt rtx` does one thing: `rt rtx list`".to_owned();
        return Output::usage(&UsageError { message, command: Some(invocation.command.name) });
    }
    let modules = all(&toolchain());
    if modules.is_empty() {
        return Output::note("this toolchain has no experimental module\n".to_owned());
    }
    let shown = |name: &str| format!("{EXPERIMENTAL_MODULE_PREFIX}{name}");
    let width = modules.keys().map(|name| shown(name).len()).max().unwrap_or(0);
    let (mut lines, mut errors) = (Vec::new(), Vec::new());
    for (name, read) in &modules {
        match read {
            Ok(module) => {
                let status = module.status.to_string();
                lines.push(format!("{:width$}  {}  {status:14}  {}\n", shown(name), module.entered, module.summary));
            }
            Err(why) => errors.push(format!("error: the README.md of `{}` {why}\n", shown(name))),
        }
    }
    let code = if errors.is_empty() { exit::SUCCESS } else { exit::ENVIRONMENT };
    Output { out: lines.concat(), err: errors.concat(), code }
}
