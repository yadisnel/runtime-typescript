//! The program `rt`: it gives the arguments to the command and prints what it returns.

#![forbid(unsafe_code)]

use std::io::Write as _;
use std::process::ExitCode;

fn main() -> ExitCode {
    let given: Vec<String> = std::env::args_os().skip(1).map(|word| word.to_string_lossy().into_owned()).collect();
    let output = rt_cli::commands::run(&given);
    // A reader that closes the pipe early (`rt explain --list | head`) is not an error of rt.
    let _ = std::io::stderr().write_all(output.err.as_bytes());
    let _ = std::io::stdout().write_all(output.out.as_bytes());
    ExitCode::from(output.code)
}
