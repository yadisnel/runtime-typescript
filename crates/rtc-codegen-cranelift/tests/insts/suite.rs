//! What compiled code does: the functions of each `.ir` file of this folder, whose first lines say what
//! some calls give, and the programs of `crates/rtc-tests/lower` and `crates/rtc-tests/std`, which give what they give
//! in Node, those of `crates/rtc-tests/overflow`, lowered for each build, those of `crates/rtc-tests/differential` and
//! those that `crates/rtc-tests/strict` and `crates/rtc-tests/lang` accept; the ones
//! of its folder `numbers` also run with every `number` in a double. Each file runs in a process of its own,
//! this same executable with its path, on the architecture of the machine; both architectures compile it. The programs
//! of `aborts` end the process, with the message their first line says, and those of `stacks` give stacks in the form
//! of `contracts/stack-format.md`. `// @tz: <zone>` in the first line is the time zone of the process, which is UTC in
//! the others, `process.rs` says how a program gets arguments, an environment and an input, and `// @http` and
//! `// @smtp` ask for the servers of `http_server.rs` and `smtp_server.rs`. The examples of the comments of `std/` run
//! too.

mod cases;
mod covered;
mod covered_library;
mod examples;
mod http_server;
mod printing;
mod process;
mod programs;
mod scripts;
mod smtp_server;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};

use rt_abi::log_entry;
use rtc_codegen_common::backend::{Backend, BuildMode, CodegenOptions, ObjectFile, Target};
use rtc_codegen_harness::Program;
use rtc_ir::Initializers;

pub use programs::Build;

/// What a test runs: the IR of a program, and the text that each of its functions `@case.<N>` gives.
pub struct Test {
    /// Its modules, the cases among them.
    pub program: rtc_ir::Program,
    /// What each function checks, for messages, and what it gives.
    pub expected: Vec<(String, String)>,
    /// The places that its code counts, by their numbers.
    pub places: Vec<(String, u32)>,
}

/// The files beside the programs of a module that declare what it does not have yet.
const DECLARATIONS: [&str; 2] = ["mod.ts", "jsx-runtime.ts"];

const TARGETS: [Target; 2] = [Target::X64, Target::Arm64];
/// The architecture of this machine.
const HOST: Target = if cfg!(target_arch = "x86_64") { Target::X64 } else { Target::Arm64 };

fn compile(backend: &dyn Backend, program: &rtc_ir::Program, target: Target, build: Build) -> Vec<ObjectFile> {
    let mode = if build == Build::Release { BuildMode::Release } else { BuildMode::Development };
    let options = CodegenOptions::new(target, mode);
    let compiled = backend.compile_program(program, &options);
    compiled.unwrap_or_else(|error| panic!("{target:?}: {error}"))
}

/// The data of the locales of the programs: all of it, with the locale that Node has for the texts expected.
const LOCALES: rt_std_lang::intl::service::Data<'static> = rt_std_lang::intl::service::Data {
    bundles: rt_cldr::BUNDLES,
    collation_root: rt_cldr::COLLATION_ROOT,
    collation_locales: rt_cldr::COLLATION_LOCALES,
    usual: "en-US",
};

/// The clock of the programs, which have no reactor.
fn clock() -> i64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("a time after the epoch");
    i64::try_from(since.as_millis()).expect("milliseconds")
}

/// The clock of `rt:time` starts at 2026-12-22T17:45:06.123456789Z. It and the one that never goes back go with the
/// timers.
const CLOCKS: rt_abi::time_entry::Clocks = rt_abi::time_entry::Clocks {
    now: || 1_797_961_506_123_456_789 + rtc_codegen_harness::timer_time(),
    monotonic: || 1_000_000_000 + LOADING.load(Ordering::Relaxed) + rtc_codegen_harness::timer_time(),
};
/// The nanoseconds between the start of the core and that of the program, once it is loaded.
static LOADING: AtomicI64 = AtomicI64::new(0);
const LOADING_TIME: i64 = 1_000_000;

thread_local! {
    /// What the program wrote with `console`.
    static WRITTEN: RefCell<String> = const { RefCell::new(String::new()) };
}

/// Keeps the lines of `console`, those of the standard error after a `!`, without what is never the same twice: the
/// frames of a trace and the times.
fn keep_written(text: &str, to_error: bool) {
    let mark = if to_error { "!" } else { "" };
    WRITTEN.with_borrow_mut(|written| written.push_str(&comparable(text, mark)));
}

/// The lines of `text` that are the same every time, after `mark`.
fn comparable(text: &str, mark: &str) -> String {
    let is_time = |word: &str| {
        let number = word.strip_suffix("ms").or_else(|| word.strip_suffix('s'));
        number.is_some_and(|number| number.parse::<f64>().is_ok())
    };
    let line = |line: &str| {
        let words: Vec<&str> = line.split(' ').map(|word| if is_time(word) { "<time>" } else { word }).collect();
        format!("{mark}{}\n", words.join(" "))
    };
    text.lines().filter(|line| !line.trim_start().starts_with("at ")).map(line).collect()
}

/// What the program at `path` wrote: a suite only says what goes to the standard output.
fn written(path: &Path) -> String {
    let all = WRITTEN.take();
    if !scripts::is_script(path) {
        return all;
    }
    all.split_inclusive('\n').filter(|line| !line.starts_with('!')).collect()
}

/// The text of the test at `path`.
fn source(path: &Path) -> String {
    if scripts::is_script(path) { scripts::text(path) } else { std::fs::read_to_string(path).expect("a test") }
}

/// The same with the servers that it asks for, which start here, and with its folder.
fn placed(path: &Path) -> String {
    process::with_folder(&smtp_server::with_server(http_server::with_server(source(path))))
}

/// The start of the line that says as how many requests a program runs, one after another.
const REQUESTS: &str = "// @requests: ";

/// As how many requests the program of `source` runs.
fn requests(source: &str) -> usize {
    let asked = source.lines().find_map(|line| line.strip_prefix(REQUESTS));
    asked.map_or(1, |count| count.parse().expect("a number of requests"))
}

/// Runs the test of the file at `path`, whose text is `source`, in this process and gives how many calls it checked.
fn run(backend: &dyn Backend, (path, source): (&Path, &str), build: Build) -> usize {
    let test = if path.extension().is_some_and(|e| e == "ir") {
        cases::read(source)
    } else {
        programs::read(source, path, build)
    };
    for module in &test.program.modules {
        assert_eq!(rtc_ir::verify::verify(module), Ok(()), "{}", rtc_ir::printer::print(module));
    }
    let objects = TARGETS.map(|target| (target, compile(backend, &test.program, target, build)));
    let (_, own) = objects.into_iter().find(|(target, _)| *target == HOST).expect("this architecture");
    let files: Vec<&[u8]> = own.iter().map(|object| &*object.bytes).collect();
    let program = Program::load(&files);
    LOADING.store(LOADING_TIME, Ordering::Relaxed);
    rt_abi::stack::use_thread_stack();
    let is_program = test.program.modules.iter().any(|module| module.signature_of("main.ts#run").is_some());
    let failed = match test.program.initializers {
        Initializers::Waiting(_) => {
            program.start();
            String::new()
        }
        Initializers::Each(_) if is_program => program.initialize(cases::START),
        Initializers::Each(_) => String::new(),
    };
    let mut wrong = Vec::new();
    for (at, (what, expected)) in test.expected.iter().enumerate() {
        let settled = format!("case.{at}.settled");
        let is_async = test.program.modules.iter().any(|module| module.signature_of(&settled).is_some());
        let case = format!("case.{at}");
        let call = || if is_async { program.call_async(&case, &settled) } else { program.call(&case) };
        let given = if failed.is_empty() {
            let mut given = vec![call()];
            for _ in 1..requests(source) {
                program.collect();
                given.push(call());
            }
            given.join("\n")
        } else {
            failed.clone()
        };
        let given = given + &written(path) + &covered::counted(&test.places);
        if given != *expected {
            wrong.push(format!("{what} gives {given:?}, expected {expected:?}"));
        }
    }
    covered::check_limit(source);
    covered_library::write();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    test.expected.len()
}

/// The programs of the modules that `std/` has, each in the folder of its module, without the declarations of one that
/// is not whole.
fn of_modules(folder: &Path) -> Vec<PathBuf> {
    let is_there = |path: &PathBuf| path.file_name().is_some_and(|name| programs::has_module(&name.to_string_lossy()));
    folders_of(folder)
        .iter()
        .filter(|path| is_there(path))
        .flat_map(|folder| files(folder, "ts"))
        .filter(|path| !DECLARATIONS.iter().any(|name| path.ends_with(name)))
        .collect()
}

/// The folders of a folder, in the order of their names.
fn folders_of(dir: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(dir).expect("a folder").map(|entry| entry.expect("an entry").path());
    let mut out: Vec<PathBuf> = entries.filter(|path| path.is_dir()).collect();
    out.sort();
    out
}

/// The files with an extension in a folder, in the order of their names.
fn files(dir: &Path, extension: &str) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(dir).expect("a folder of tests").map(|entry| entry.expect("an entry").path());
    let mut out: Vec<PathBuf> = entries.filter(|path| path.extension().is_some_and(|e| e == extension)).collect();
    out.sort();
    out
}

/// The log goes with what `console` writes. A file in a folder that is not there does not open, and `fatal` does not
/// end the test.
const LOG: log_entry::Host =
    log_entry::Host { write: keep_line, open: open_log, end: keep_line, setting: process::setting, dropped: || 0 };

fn keep_line(line: &str) {
    keep_written(line, false);
}

fn open_log(to: log_entry::Destination, _: bool) -> Result<(), String> {
    match to {
        log_entry::Destination::File { path, .. } if path.starts_with("/none/") => Err("no such folder".to_owned()),
        _ => Ok(()),
    }
}

/// Gives this process what a program finds around it: the clocks, the zones, the locales, `log`, the timers, and the
/// process that `source` says.
fn host(log: log_entry::Host, source: &str) {
    rt_abi::date_entry::set_clock(clock);
    rt_abi::time_entry::set_clocks(CLOCKS);
    let zones: Vec<&str> = rt_tz::names().collect();
    rt_abi::time_entry::set_zones(rt_tz::pack(&zones).expect("the zones of the database").leak());
    log_entry::set_host(log);
    rtc_codegen_harness::use_timers();
    rtc_codegen_harness::use_jobs();
    rtc_codegen_harness::use_cores();
    rt_abi::intl_entry::set_data(LOCALES);
    process::install(source);
}

/// The build that the argument at `position` names.
fn build_at(position: usize) -> Build {
    let named = std::env::args().nth(position).unwrap_or_default();
    Build::ALL.into_iter().find(|build| build.name() == named).expect("a build")
}

/// Runs with `backend` the files that the arguments name, or all of them. `usual` is how the programs are lowered.
pub fn main(backend: &dyn Backend, usual: Build) {
    let argument = std::env::args().nth(1).unwrap_or_default();
    if argument == printing::PRINT {
        let path = std::env::args().nth(2).expect("the program");
        return printing::main(backend, Path::new(&path), build_at(3));
    }
    if argument == printing::LOWER {
        let path = std::env::args().nth(2).expect("the program");
        printing::lowered(Path::new(&path), build_at(3));
        return;
    }
    if Path::new(&argument).is_file() {
        let build = build_at(2);
        let source = placed(Path::new(&argument));
        host(LOG, &source);
        // What ends the process never gives what is kept: its lines go to the streams.
        if !process::ends(&source) {
            rt_abi::console_entry::set_writer(keep_written);
        }
        println!("{} calls", run(backend, (Path::new(&argument), &source), build));
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rtc-codegen-cranelift");
    let all = files(&root.join("tests/insts"), "ir").into_iter();
    let folders =
        ["../rtc-tests/lower", "../rtc-tests/std", "../rtc-tests/overflow", "tests/insts/aborts", "tests/insts/stacks"];
    let programs = folders.map(|folder| files(&root.join(folder), "ts"));
    let builds =
        |path: PathBuf| programs::builds(&path, usual).into_iter().map(move |build| (path.clone(), build.name()));
    let areas = folders_of(&root.join("../rtc-tests/differential"));
    let areas = areas.iter().flat_map(|folder| files(folder, "ts")).filter(|path| !programs::is_refused(path));
    let modules = of_modules(&root.join("../rtc-tests/std"));
    let accepted = scripts::FOLDERS.into_iter().flat_map(|folder| scripts::all(&root.join(folder)));
    let names: Vec<String> = std::env::args().skip(1).filter(|argument| !argument.starts_with('-')).collect();
    let examples = if examples::are_asked(&names) { examples::files(&root) } else { Vec::new() };
    let programs = programs.into_iter().flatten().chain(areas).chain(modules).chain(accepted).chain(examples);
    let all = all.chain(programs).flat_map(builds);
    let is_asked =
        |path: &Path| names.is_empty() || names.iter().any(|name| path.to_string_lossy().contains(name.as_str()));
    let asked: Vec<(PathBuf, &str)> = all.filter(|(path, _)| is_asked(path)).collect();
    let failed = run_each(&asked);
    covered_library::write_others(&root.join("../../std"));
    assert_eq!(failed, 0, "{failed} files failed");
}

/// Runs each file with its build in a process of its own, several at a time, and gives how many fail.
fn run_each(asked: &[(PathBuf, &str)]) -> usize {
    let threads = std::env::var("RUST_TEST_THREADS").ok().and_then(|threads| threads.parse().ok());
    let threads = threads.unwrap_or_else(|| std::thread::available_parallelism().map_or(1, usize::from));
    let next = AtomicUsize::new(0);
    let failed = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads.min(asked.len()) {
            scope.spawn(|| {
                while let Some((path, build)) = asked.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if !passes(path, build) {
                        failed.fetch_add(1, Ordering::Relaxed);
                    }
                }
            });
        }
    });
    failed.into_inner()
}

/// Whether a file gives what it says with a build; it prints which.
fn passes(path: &Path, build: &str) -> bool {
    let name = format!("{}{build}", path.file_name().unwrap_or_default().to_string_lossy());
    let source = source(path);
    let zone = source.lines().next().and_then(|line| line.strip_prefix("// @tz: ")).unwrap_or("UTC");
    let this = std::env::current_exe().expect("this executable");
    let mut command = Command::new(this);
    command.arg(path).arg(build).env("TZ", zone);
    let output = process::output(command, &source, path).expect("the test runs");
    if let Some(end) = process::end(&source, path, &output) {
        println!(
            "test {name} ... {}",
            end.as_ref().map_or_else(|wrong| format!("FAILED: {wrong}"), |()| "ok".to_owned())
        );
        return end.is_ok();
    }
    let errors = String::from_utf8_lossy(&output.stderr);
    let aborted = programs::abort(&source).map(|end| !output.status.success() && errors.contains(end));
    if aborted == Some(true) {
        println!("test {name} ... ok (ends the process)");
        return true;
    }
    if aborted.is_none() && output.status.success() {
        let calls = String::from_utf8_lossy(&output.stdout);
        let is_compared = calls.trim_end().ends_with(" calls");
        let end = if is_compared { "ok" } else { "FAILED: it ends the process and has no `@exits`" };
        println!("test {name} ... {end} ({})", calls.trim());
        return is_compared;
    }
    println!("test {name} ... FAILED: {}\n{errors}", output.status);
    false
}
