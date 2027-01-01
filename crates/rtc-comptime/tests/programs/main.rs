//! Programs with calls of `comptime`: those of `crates/rtc-tests/comptime` with an
//! output, which give it with the results in their place, and those with a first line `// @threw: `, whose build ends
//! with that error. A process runs one program, so this executable runs itself: once to evaluate the calls, which
//! writes the results, and once to run the program with them.

mod compile;
#[path = "../support/mod.rs"]
mod support;

use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use compile::{Compiled, compile};
use rt_abi::{log_entry, smp_entry};
use rt_std_lang::intl::service::Data;
use rtc_analysis::proto::parse;
use rtc_codegen_common::backend::{Backend as _, BuildMode, CodegenOptions};
use rtc_codegen_cranelift::Cranelift;
use rtc_codegen_harness::Program as Loaded;
use rtc_comptime::embed::{place, read_text, remove};
use rtc_comptime::wire::{Request, answer_of};
use rtc_comptime::worker::{Evaluation, Failure, HOST, Reason, give, run, with_results};
use rtc_comptime::world::{Denied, World};
use rtc_ir::printer::print;
use rtc_ir::verify::verify;

const EVALUATE: &str = "--evaluate";
const RUN: &str = "--run";
/// The error of a program whose heap has no room, as its first line has it.
const MEMORY: &str = "out of memory";
/// That of a program that asks for the time without a date, and the start of that of one that reads what is not
/// declared.
const CLOCK: &str = "no clock";
const DENIED: &str = "denied ";
/// Those of a program that changes a file, and of one that uses the network.
const WRITE: &str = "write";
const NETWORK: &str = "network";
/// The start of that of one that asks for what changes from one build to another.
const VARIES: &str = "varies ";
/// The memory of the objects of an evaluation.
const HEAP: u64 = 64 << 20;
/// The line of a program whose build has a date, and that date.
const DATED: &str = "// @dated";
const TIME: i64 = 1_767_225_600_000;

/// Every locale that rt has.
const LOCALES: Data<'static> = Data {
    bundles: rt_cldr::BUNDLES,
    collation_root: rt_cldr::COLLATION_ROOT,
    collation_locales: rt_cldr::COLLATION_LOCALES,
    usual: "en-US",
};

/// What the build asks for the program at `path`.
fn request(path: &Path) -> Request {
    let Compiled { trimmed, evaluations, .. } = compile(path);
    let world = World {
        root: path.with_file_name("files"),
        patterns: ["data.txt", "shop.proto", "names/*.csv", "absent.txt"].map(str::to_owned).to_vec(),
        time: std::fs::read_to_string(path).expect("a program").contains(DATED).then_some(TIME),
    };
    Request { program: trimmed.program, evaluations, heap: HEAP, world, locales: LOCALES.to_section() }
}

/// Writes the answer to the request that comes in the standard input.
fn evaluate() {
    let mut bytes = Vec::new();
    std::io::stdin().read_to_end(&mut bytes).expect("a request");
    let request = Request::decode(&bytes).expect("a request");
    for module in &with_results(request.program.clone(), &request.evaluations).modules {
        assert_eq!(verify(module), Ok(()), "{}", print(module));
    }
    give(&run(request, &Cranelift)).expect("a reader");
}

/// Gives this process the locales and the time zones that `rt build` puts in an executable.
fn use_sections() {
    let every: Vec<&str> = rt_tz::names().collect();
    rt_abi::intl_entry::set_section(LOCALES.to_section().leak());
    rt_abi::time_entry::set_zones(rt_tz::pack(&every).expect("the zones of rt").leak());
}

/// Gives this process one core, and a log without settings which writes nothing.
fn use_hosts() {
    let host = log_entry::Host { write: |_| {}, open: |_, _| Ok(()), end: |_| {}, setting: |_| None, dropped: || 0 };
    log_entry::set_host(host);
    smp_entry::set_host(smp_entry::Host { id: || 0, count: || 1, send: |_, _| {} });
}

/// Runs the program at `path` with `results`, an answer.
fn with(path: &Path, results: &[u8]) -> String {
    let Compiled { mut whole, trimmed, evaluations, schemas } = compile(path);
    let results = answer_of(results).expect("an answer");
    let mut results = results.expect("the results");
    // The first message of a file is the one of the call.
    let read = |text: &str| parse(text).map(|schema| schema.described(0));
    for module in results.modules.iter_mut().filter(|module| schemas.contains(&module.functions[0].name)) {
        read_text(module, read).expect("a schema");
    }
    place(&mut whole, &results.modules);
    remove(&mut whole, &trimmed.removable, &std::iter::once("main.ts#run".to_owned()).collect());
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
    use_sections();
    use_hosts();
    rt_abi::stack::use_thread_stack();
    loaded.call("test")
}

/// What this executable gives in `mode` for the program at `path`.
fn itself(mode: &str, path: &Path, input: &[u8]) -> Result<Vec<u8>, String> {
    let this = std::env::current_exe().expect("this executable");
    let mut command = Command::new(this);
    command.arg(mode).arg(path).env("TZ", "UTC").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().expect("the test runs");
    child.stdin.take().expect("an input").write_all(input).expect("the results");
    let output = child.wait_with_output().expect("the end of the test");
    let errors = String::from_utf8_lossy(&output.stderr);
    if output.status.success() { Ok(output.stdout) } else { Err(format!("{}\n{errors}", output.status)) }
}

/// Checks the program at `path`; none when it says nothing about what it gives.
fn check(path: &Path) -> Option<Result<(), String>> {
    let source = std::fs::read_to_string(path).expect("a program");
    if let Some(thrown) = source.lines().next().and_then(|line| line.strip_prefix("// @threw: ")) {
        let given = itself(EVALUATE, path, &request(path).encode());
        let answer = given.map(|given| answer_of(&given));
        let is_right = match &answer {
            Ok(Some(Err(Failure { reason, .. }))) => match reason {
                Reason::Threw(stack) => stack.starts_with(thrown) && stack.contains("main.ts:3:"),
                Reason::Memory => thrown == MEMORY,
                Reason::Denied(Denied::Clock) => thrown == CLOCK,
                Reason::Denied(Denied::Write) => thrown == WRITE,
                Reason::Denied(Denied::Network) => thrown == NETWORK,
                Reason::Denied(Denied::Varying(what)) => thrown.strip_prefix(VARIES) == Some(what),
                Reason::Denied(Denied::Read(path)) => thrown.strip_prefix(DENIED) == Some(path),
                _ => false,
            },
            _ => false,
        };
        return Some(if is_right { Ok(()) } else { Err(format!("{answer:?}")) });
    }
    let expected = std::fs::read_to_string(path.with_extension("out")).ok()?;
    let given = itself(EVALUATE, path, &request(path).encode()).and_then(|results| itself(RUN, path, &results));
    Some(given.and_then(|given| {
        let given = String::from_utf8_lossy(&given);
        if given == expected { Ok(()) } else { Err(format!("{given:?}, not {expected:?}")) }
    }))
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if let [mode, path] = arguments.as_slice() {
        if mode == EVALUATE {
            evaluate();
            return;
        }
        if mode == RUN {
            let mut results = Vec::new();
            std::io::stdin().read_to_end(&mut results).expect("the results");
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
