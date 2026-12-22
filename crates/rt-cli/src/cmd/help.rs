//! `rt help` and `--help`.

use crate::args::{Invocation, command};
use crate::commands::{COMMANDS, CommandSpec, Output, global_lines, option_lines};

/// Prints the help of a command, or the list of commands.
pub fn run(invocation: &Invocation) -> Output {
    match invocation.arguments.first().map(|name| command(name)) {
        None => Output::text(general()),
        Some(Ok(spec)) => Output::text(of(spec)),
        Some(Err(error)) => Output::usage(&error),
    }
}

fn general() -> String {
    let width = COMMANDS.iter().map(|spec| spec.name.len()).max().unwrap_or(0);
    let commands: String =
        COMMANDS.iter().map(|spec| format!("  {:width$}  {}\n", spec.name, spec.summary)).collect::<Vec<_>>().concat();
    format!("Usage: rt <command> [options]\n\nCommands:\n{commands}\nOptions of every command:\n{}", global_lines())
}

fn of(spec: &CommandSpec) -> String {
    let usage = format!("rt {} {}", spec.name, spec.usage);
    let own =
        if spec.options.is_empty() { String::new() } else { format!("Options:\n{}\n", option_lines(spec.options)) };
    format!("{}\n\nUsage: {}\n\n{own}Options of every command:\n{}", spec.summary, usage.trim_end(), global_lines())
}
