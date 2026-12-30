//! The host of the process (039 `contracts/api-process.md`): its arguments, its settings file, the lines of its
//! standard input, its reloads and its end.

use std::sync::{LazyLock, PoisonError};

use rt_abi::hash_entry::set_hash_seed;
use rt_abi::process_entry::{self, Host};
use rt_abi::terminal;
use rt_runtime::settings as runtime;
use rt_runtime::{run_microtasks, signals, spawn, spawn_blocking, start};
use rt_std_cli::input;
use rt_std_cli::settings::{Settings, Snapshots};

/// The exit code of a process that `SIGINT` ends (128 + `SIGINT`).
const INTERRUPTED_EXIT_CODE: i32 = 130;

static FILES: LazyLock<Snapshots> = LazyLock::new(Snapshots::default);

fn arguments() -> Vec<String> {
    start::arguments().iter().skip(1).map(|text| text.to_string_lossy().into_owned()).collect()
}

fn settings(path: &str, reloads: i64) -> String {
    match FILES.read(path, reloads) {
        Settings::Missing => String::new(),
        Settings::Json(json) => format!("={json}"),
        Settings::Wrong(problems) => format!("!{problems}"),
    }
}

/// Reads a line in a thread that may block, and gives it to the program in a task of its core.
fn read(is_hidden: bool) {
    let line = spawn_blocking(move || {
        // The prompts of every core share the standard input, and the terminal with it.
        static TERMINAL: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _one = TERMINAL.lock().unwrap_or_else(PoisonError::into_inner);
        if is_hidden {
            terminal::hide();
        }
        let line = input::line(&mut std::io::stdin().lock());
        terminal::show();
        line
    });
    spawn(async move {
        // An input that cannot be read has no more lines.
        let line = line.await.ok().and_then(Result::ok).unwrap_or_default();
        process_entry::has_read(line, run_microtasks);
    });
}

/// A program that waits for a person ends at the first signal, because nobody can end the read of its line.
fn stop_asking() {
    if process_entry::is_asking() {
        terminal::show();
        rt_runtime::exit(INTERRUPTED_EXIT_CODE);
    }
}

/// Makes the hashes of a program of tests those of its seed (055 FR-006), which is the second of its arguments. Its
/// modules make hashes when they start, so the program cannot say it itself.
fn seed_hashes(set: runtime::Settings) {
    let given = || start::arguments().get(2)?.to_str()?.parse().ok();
    if set.value("test.seeded") == Some(true)
        && let Some(seed) = given().filter(|seed| *seed > 0)
    {
        set_hash_seed(seed);
    }
}

/// Gives the program its process, before the cores start.
pub fn install(set: runtime::Settings) {
    seed_hashes(set);
    process_entry::set_host(Host {
        arguments,
        exit: rt_runtime::exit,
        flush: rt_runtime::log::flush,
        settings,
        is_terminal: terminal::is_terminal,
        columns: terminal::columns,
        read,
    });
    signals::on_shutdown(stop_asking);
    signals::on_reload(|| spawn(async { process_entry::reloaded(run_microtasks) }));
}
