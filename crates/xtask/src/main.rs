//! `cargo xtask`: the gates of the constitution as commands of the repository (001).

#![forbid(unsafe_code)]

use std::process::ExitCode;

/// Exit code for a usage error (040 FR-003).
const EXIT_USAGE: u8 = 2;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match xtask::run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(xtask::Error::Usage(message)) => {
            eprintln!("error: {message}\n\n{}", xtask::USAGE);
            ExitCode::from(EXIT_USAGE)
        }
        Err(xtask::Error::Failed(message)) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}
