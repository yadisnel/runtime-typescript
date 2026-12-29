//! The program `rt`: it gives the arguments to the command and prints what it returns.

#![forbid(unsafe_code)]

use std::process::ExitCode;

fn main() -> ExitCode {
    let given: Vec<String> = std::env::args_os().skip(1).map(|word| word.to_string_lossy().into_owned()).collect();
    if let Some((rt_cli::sandbox::WORKER, limits)) = given.split_first().map(|(first, rest)| (&**first, rest)) {
        rt_cli::sandbox::work(limits);
    }
    let output = rt_cli::commands::run(&given);
    // A reader that closes the pipe early (`rt explain --list | head`) is not an error of rt.
    let _ = output.print();
    ExitCode::from(output.code)
}
