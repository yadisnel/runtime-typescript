//! Runs one program and leaves what it writes in the streams of the process: with `--print <file> [<build>]`
//! the suite is what a program compiled by rt is, on a machine that is not Linux, and with `--lower <file> [<build>]` it
//! says what the build cannot compile. `scripts/rt-insts.sh` calls both.

use std::io::Write as _;
use std::path::Path;
use std::process::exit;
use std::sync::atomic::Ordering;

use rt_abi::log_entry;
use rtc_codegen_common::backend::Backend;
use rtc_codegen_harness::Program;
use rtc_ir::Initializers;

use super::programs::Kind;
use super::{Build, HOST, cases, compile, host, programs, scripts};

/// The first argument that runs a program.
pub const PRINT: &str = "--print";
/// The first argument that only looks at it.
pub const LOWER: &str = "--lower";
/// The code of the errors of `rt build` for what it cannot compile.
const UNSUPPORTED: &str = "build::unsupported";
/// The exit code of a program that an error ends.
const FAILED: i32 = 1;
/// What the program is.
const SCRIPT: Kind = Kind { is_script: true, is_native: true };

/// The log goes to the standard error, where a server has it apart from what the program prints.
const LOG: log_entry::Host = log_entry::Host {
    write: |line| eprintln!("{line}"),
    open: |_, _| Ok(()),
    end: |line| eprintln!("{line}"),
    setting: |_| None,
    dropped: || 0,
};

fn write(text: &str, to_error: bool) {
    let written = if to_error {
        std::io::stderr().write_all(text.as_bytes())
    } else {
        std::io::stdout().write_all(text.as_bytes())
    };
    written.expect("a stream that takes the text");
}

/// The program at `path`. One that the build cannot compile ends the process with the errors of `rt build`.
pub fn lowered(path: &Path, build: Build) -> rtc_ir::Program {
    let (program, _) = programs::lowered(&scripts::text(path), build, SCRIPT).unwrap_or_else(|parts| {
        for part in parts {
            eprintln!("error[{UNSUPPORTED}]: {part}");
        }
        exit(FAILED)
    });
    program
}

/// Compiles the program at `path` and runs it until nothing is left to do.
pub fn main(backend: &dyn Backend, path: &Path, build: Build) {
    host(LOG, "");
    rt_abi::console_entry::set_writer(write);
    let program = lowered(path, build);
    let objects = compile(backend, &program, HOST, build);
    let files: Vec<&[u8]> = objects.iter().map(|object| &*object.bytes).collect();
    let loaded = Program::load(&files);
    super::LOADING.store(super::LOADING_TIME, Ordering::Relaxed);
    rt_abi::stack::use_thread_stack();
    if matches!(program.initializers, Initializers::Waiting(_)) {
        // The harness panics when the promise of the modules is rejected.
        std::panic::set_hook(Box::new(|why| {
            eprintln!("{why}");
            exit(FAILED);
        }));
        loaded.start();
    } else {
        let failed = loaded.initialize(cases::START);
        if !failed.is_empty() {
            eprintln!("Uncaught {failed}");
            exit(FAILED);
        }
    }
    let settled = "case.0.settled";
    let is_async = program.modules.iter().any(|module| module.signature_of(settled).is_some());
    // What the modules left for later runs before the `run` of the program ends.
    let _ = if is_async { loaded.call_async("case.0", settled) } else { loaded.call("case.0") };
}
