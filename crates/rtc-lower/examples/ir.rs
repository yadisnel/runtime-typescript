//! Prints the IR of a one-file program: `cargo run -p rtc-lower --example ir -- <file.ts>`.

use std::process::ExitCode;

use rtc_lower::{Options, lower};
use rtc_types::{File, check};

fn main() -> ExitCode {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("usage: ir <file.ts>");
        return ExitCode::from(2);
    };
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("{path}: {error}");
            return ExitCode::FAILURE;
        }
    };
    let files = [File { name: "main.ts", text: &text }];
    let checked = check(&files);
    let lowered = lower(&checked.program, &files, Options::default());
    lowered.program.modules.iter().for_each(|module| print!("{}", rtc_ir::printer::print(module)));
    checked.diagnostics.iter().for_each(|d| eprintln!("{}: {}", d.code, d.message));
    lowered.unsupported.iter().for_each(|u| eprintln!("no rule for {} at {:?}", u.what, u.span));
    if lowered.unsupported.is_empty() && checked.diagnostics.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
