//! Programs with calls of `comptime` (015 FR-003, FR-006 to FR-008): those of `crates/rtc-tests/comptime` with an
//! output, which give it with the results in their place, and those with a first line `// @threw: `, whose build ends
//! with that error. A process runs one program, so this executable runs itself: once to evaluate the calls, which writes
//! the results, and once to run the program with them.

mod compile;

use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use compile::{Compiled, compile};
use rtc_codegen_common::backend::{Backend as _, BuildMode, CodegenOptions};
use rtc_codegen_cranelift::Cranelift;
use rtc_codegen_harness::Program as Loaded;
use rtc_comptime::embed::embed;
use rtc_comptime::worker::{Evaluation, Failure, HOST, run, with_results};
use rtc_ir::Module;
use rtc_ir::parser::parse;
use rtc_ir::printer::print;
use rtc_ir::verify::verify;

const EVALUATE: &str = "--evaluate";
const RUN: &str = "--run";
/// What separates the modules of the results.
const NEXT: char = '\u{1}';

/// Writes the modules of the results of the program at `path`, or what it threw.
fn evaluate(path: &Path) -> String {
    let compiled = compile(path);
    let program = with_results(compiled.trimmed.program, &compiled.evaluations);
    for module in &program.modules {
        assert_eq!(verify(module), Ok(()), "{}", print(module));
    }
    match run(&program, &compiled.evaluations, &Cranelift) {
        Ok(results) => results.iter().map(print).collect::<Vec<_>>().join(&NEXT.to_string()),
        Err(Failure::Threw { stack, .. }) => stack,
        Err(failure) => panic!("{failure:?}"),
    }
}

/// Runs the program at `path` with `results`.
fn with(path: &Path, results: &str) -> String {
    let Compiled { mut whole, trimmed, evaluations } = compile(path);
    let results: Vec<Module> =
        results.split(NEXT).map(|text| parse(text).unwrap_or_else(|error| panic!("{error:?}\n{text}"))).collect();
    embed(&mut whole, &results, &trimmed.removable, &std::iter::once("main.ts#run".to_owned()).collect());
    let left: Vec<&str> = whole.modules.iter().flat_map(|m| &m.functions).map(|f| &*f.name).collect();
    for Evaluation { function, .. } in &evaluations {
        assert!(!left.contains(&&**function), "{function} stays");
    }
    let absent = std::fs::read_to_string(path).expect("a program");
    for name in absent.lines().filter_map(|line| line.strip_prefix("// @absent: ")) {
        assert!(!left.contains(&name), "{name} stays");
    }
    for module in &whole.modules {
        assert_eq!(verify(module), Ok(()), "{}", print(module));
    }
    whole.modules.push(compile::runner());
    let objects = Cranelift.compile_program(&whole, &CodegenOptions::new(HOST, BuildMode::Development));
    let objects = objects.unwrap_or_else(|error| panic!("{error}"));
    let files: Vec<&[u8]> = objects.iter().map(|object| &*object.bytes).collect();
    let loaded = Loaded::load(&files);
    rt_abi::stack::use_thread_stack();
    loaded.call("test")
}

/// What this executable gives in `mode` for the program at `path`.
fn itself(mode: &str, path: &Path, input: &str) -> Result<String, String> {
    let this = std::env::current_exe().expect("this executable");
    let mut command = Command::new(this);
    command.arg(mode).arg(path).env("TZ", "UTC").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().expect("the test runs");
    child.stdin.take().expect("an input").write_all(input.as_bytes()).expect("the results");
    let output = child.wait_with_output().expect("the end of the test");
    let (out, errors) = (String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    if output.status.success() { Ok(out.into_owned()) } else { Err(format!("{}\n{errors}", output.status)) }
}

/// Checks the program at `path`; none when it says nothing about what it gives.
fn check(path: &Path) -> Option<Result<(), String>> {
    let source = std::fs::read_to_string(path).expect("a program");
    if let Some(thrown) = source.lines().next().and_then(|line| line.strip_prefix("// @threw: ")) {
        let given = itself(EVALUATE, path, "");
        let is_right = given.as_ref().is_ok_and(|given| given.starts_with(thrown) && given.contains("main.ts:3:"));
        return Some(if is_right { Ok(()) } else { Err(format!("{given:?}")) });
    }
    let expected = std::fs::read_to_string(path.with_extension("out")).ok()?;
    let given = itself(EVALUATE, path, "").and_then(|results| itself(RUN, path, &results));
    Some(given.and_then(|given| if given == expected { Ok(()) } else { Err(format!("{given:?}, not {expected:?}")) }))
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if let [mode, path] = arguments.as_slice() {
        if mode == EVALUATE {
            print!("{}", evaluate(Path::new(path)));
            return;
        }
        if mode == RUN {
            let mut results = String::new();
            std::io::stdin().read_to_string(&mut results).expect("the results");
            print!("{}", with(Path::new(path), &results));
            return;
        }
    }
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rtc-tests/comptime");
    let entries = std::fs::read_dir(corpus).expect("the corpus").map(|entry| entry.expect("an entry").path());
    let mut programs: Vec<PathBuf> = entries.filter(|path| path.extension().is_some_and(|e| e == "ts")).collect();
    programs.sort();
    let asked: Vec<&String> = arguments.iter().filter(|argument| !argument.starts_with('-')).collect();
    let mut failed = 0;
    for path in programs {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if !asked.is_empty() && !asked.iter().any(|part| name.contains(part.as_str())) {
            continue;
        }
        match check(&path) {
            None => {}
            Some(Ok(())) => println!("test {name} ... ok"),
            Some(Err(message)) => {
                failed += 1;
                println!("test {name} ... FAILED: {message}");
            }
        }
    }
    assert_eq!(failed, 0, "{failed} programs failed");
}
