//! `rt-cldrgen [--check]`: writes the generated files of `crates/rt-cldr`, or says whether they are what it would write.
#![forbid(unsafe_code)]

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match rt_cldrgen::run(&args, &Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")) {
        Ok(said) => {
            println!("{said}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("rt-cldrgen: {e}");
            ExitCode::FAILURE
        }
    }
}
