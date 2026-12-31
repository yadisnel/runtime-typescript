//! The process of a program of the tests: what the lines after its first comment say it has.
//!
//! - `// @arg: <text>`: an argument.
//! - `// @env: <NAME>=<value>`: a variable of the environment.
//! - `// @setting: <key>=<value>`: what `rt.toml` says, as `jobs.catch_up=all`.
//! - `// @input: <text>`: a line of the standard input.
//! - `// @terminal: <columns>`: its three streams are a terminal, which shows nothing of what is written.
//! - `// @reloads: <count>`: how many times it is told to reload its settings, each time that it has nothing else to do.
//!   After the reload `N` the settings file `<path>` is `<path>.<N>`.
//! - `// @exits: <code>`: it ends the process with this code, and its `.out` has what it wrote, the standard error after a
//!   line `--- stderr` when there is any.
//!
//! The folder of the program is the current one. `/tmp/rt-program` is in each run another folder, which the program
//! makes and removes.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::OnceLock;

use rt_abi::microtasks;
use rt_abi::process_entry::{self, Host};
use rt_std_cli::input::line;
use rt_std_cli::settings::{Settings, of_file};

static ARGUMENTS: OnceLock<Vec<String>> = OnceLock::new();
static SETTINGS: OnceLock<HashMap<String, String>> = OnceLock::new();
/// The folder that a program writes for the one of its own.
const FOLDER: &str = "/tmp/rt-program";

thread_local! {
    static IS_ASKED: Cell<bool> = const { Cell::new(false) };
    static COLUMNS: Cell<Option<u16>> = const { Cell::new(None) };
    static RELOADS: Cell<usize> = const { Cell::new(0) };
    /// The standard input, whose buffer lives from one line to the next.
    static INPUT: RefCell<std::io::StdinLock<'static>> = RefCell::new(std::io::stdin().lock());
}

fn all<'a>(source: &'a str, directive: &str) -> Vec<&'a str> {
    let of_line = |line: &'a str| line.strip_prefix("// @")?.strip_prefix(directive)?.strip_prefix(':');
    source.lines().filter_map(of_line).map(|text| text.strip_prefix(' ').unwrap_or(text)).collect()
}

fn number(source: &str, directive: &str) -> Option<i32> {
    all(source, directive).first().map(|text| text.parse().expect("a number"))
}

fn settings(path: &str, reloads: i64) -> String {
    let path = if reloads == 0 { path.to_owned() } else { format!("{path}.{reloads}") };
    match of_file(Path::new(&path)) {
        Settings::Missing => String::new(),
        Settings::Json(json) => format!("={json}"),
        Settings::Wrong(problems) => format!("!{problems}"),
    }
}

fn run_microtasks() {
    microtasks::run();
}

/// Gives the program that waits for the world what it waits for; `false` when there is nothing more.
fn happen() -> bool {
    if IS_ASKED.replace(false) {
        let line = INPUT.with_borrow_mut(line).expect("a line");
        process_entry::has_read(line, run_microtasks);
        return true;
    }
    let left = RELOADS.get();
    if left > 0 {
        RELOADS.set(left - 1);
        process_entry::reloaded(run_microtasks);
    }
    left > 0
}

/// The program with a folder that no other process has.
pub fn with_folder(source: &str) -> String {
    let own = std::env::temp_dir().join(format!("rt-program-{}", std::process::id()));
    source.replace(FOLDER, &own.to_string_lossy())
}

/// What a key of `rt.toml` says.
pub fn setting(key: &str) -> Option<String> {
    SETTINGS.get()?.get(key).cloned()
}

/// Whether a program ends the process.
pub fn ends(source: &str) -> bool {
    number(source, "exits").is_some()
}

/// Makes this process the one that `source` says.
pub fn install(source: &str) {
    ARGUMENTS.get_or_init(|| all(source, "arg").into_iter().map(str::to_owned).collect());
    let given = all(source, "setting").into_iter().filter_map(|setting| setting.split_once('='));
    SETTINGS.get_or_init(|| given.map(|(key, value)| (key.to_owned(), value.to_owned())).collect());
    RELOADS.set(number(source, "reloads").and_then(|count| usize::try_from(count).ok()).unwrap_or(0));
    COLUMNS.set(number(source, "terminal").and_then(|count| u16::try_from(count).ok()));
    process_entry::set_host(Host {
        arguments: || ARGUMENTS.get().cloned().unwrap_or_default(),
        exit: |code| {
            super::covered_library::write();
            std::process::exit(code)
        },
        flush: || {},
        settings,
        is_terminal: |stream| COLUMNS.get().is_some() && (0..3).contains(&stream),
        columns: |_| COLUMNS.get(),
        read: |_| IS_ASKED.set(true),
    });
    rtc_codegen_harness::set_world(happen);
}

/// Runs `command` with the environment and the input that `source` says, in the folder of the program at `path`.
pub fn output(mut command: Command, source: &str, path: &Path) -> std::io::Result<Output> {
    command.current_dir(path.parent().unwrap_or(path)).env_remove("NO_COLOR").env_remove("RT_CONFIG");
    command.envs(all(source, "env").into_iter().filter_map(|variable| variable.split_once('=')));
    let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let input: String = all(source, "input").iter().map(|line| [*line, "\n"].concat()).collect();
    if let Some(mut stdin) = child.stdin.take() {
        // A program that ends without reading its input closes it.
        let _ = stdin.write_all(input.as_bytes());
    }
    child.wait_with_output()
}

/// What is wrong with the end of a program that says how it ends; `None` for one that does not say it.
pub fn end(source: &str, path: &Path, output: &Output) -> Option<Result<(), String>> {
    let code = number(source, "exits")?;
    let mut written = String::from_utf8_lossy(&output.stdout).into_owned();
    if !output.stderr.is_empty() {
        written = format!("{written}--- stderr\n{}", String::from_utf8_lossy(&output.stderr));
    }
    let expected = std::fs::read_to_string(path.with_extension("out")).unwrap_or_default();
    if output.status.code() == Some(code) && written == expected {
        return Some(Ok(()));
    }
    Some(Err(format!("{}, expected {code}\n{written}", output.status)))
}
