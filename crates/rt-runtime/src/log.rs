//! The log of the program: the lines of `rt:log` and those of `console` go to the buffer of their core, and one
//! thread outside the cores writes them.

use std::cell::RefCell;
use std::path::Path;
use std::sync::{Mutex, OnceLock, PoisonError};

use rt_abi::log_entry::{Destination, Host, set_host};
use rt_engine::engine::core::posix::exit_immediately;
use rt_std_log::flusher::{BUFFER, CoreLog, Flusher};
use rt_std_log::output::{LogFile, Output, Rotation};
use rt_std_log::ring::Stream;

use crate::settings::Settings;

/// The exit code of `fatal`.
const FATAL_EXIT_CODE: i32 = 1;

static SETTINGS: OnceLock<Settings> = OnceLock::new();

/// Where the log goes, once a core has said it. Every core says it when its modules start, and only the first one that
/// says it changes it.
static DESTINATION: Mutex<Option<Destination>> = Mutex::new(None);

thread_local! {
    static CORE: RefCell<Option<CoreLog>> = const { RefCell::new(None) };
}

/// The thread, from the first line on. `None` when the system gave none: the lines are written at once then.
static FLUSHER: OnceLock<Option<Flusher>> = OnceLock::new();

fn flusher() -> Option<&'static Flusher> {
    FLUSHER.get_or_init(|| Flusher::start(Output::Stdout).ok()).as_ref()
}

/// Gives the log and `console` what writes them, before the cores start.
pub(crate) fn install() {
    set_host(Host { write, open, end, setting, dropped });
    rt_abi::console_entry::set_writer(|text, to_error| {
        give(if to_error { Stream::Stderr } else { Stream::Stdout }, text);
    });
}

/// Keeps what `rt.toml` sets.
#[cfg(target_os = "linux")]
pub(crate) fn set_settings(settings: Settings) {
    let _ = SETTINGS.set(settings);
}

fn give(stream: Stream, text: &str) {
    let Some(flusher) = flusher() else {
        // A stream that is closed loses the text.
        let _ = Output::Stdout.write_to(stream, text.as_bytes());
        return;
    };
    CORE.with_borrow_mut(|core| {
        core.get_or_insert_with(|| flusher.core(BUFFER)).write_to(stream, text.as_bytes());
    });
}

fn write(line: &str) {
    give(Stream::Log, line);
}

/// Writes what the cores gave until now: before the process ends, and before a text that does not go through the log.
pub fn flush() {
    if let Some(Some(flusher)) = FLUSHER.get() {
        flusher.flush();
    }
}

/// Writes what the cores gave until now, at the end of the program, and says how many lines were lost.
#[cfg(target_os = "linux")]
pub(crate) fn finish() {
    flush();
    let lost = dropped();
    if lost > 0 {
        let failure = FLUSHER.get().and_then(Option::as_ref).and_then(Flusher::failure);
        let why = failure.unwrap_or_else(|| "the buffer of a core was full".to_owned());
        eprintln!("warning: {lost} lines of the log or of `console` were not written: {why}");
    }
}

fn end(line: &str) {
    match flusher() {
        Some(flusher) => flusher.end_with(line.as_bytes()),
        None => write(line),
    }
    exit_immediately(FATAL_EXIT_CODE);
}

fn open(destination: Destination, wins: bool) -> Result<(), String> {
    let mut current = DESTINATION.lock().unwrap_or_else(PoisonError::into_inner);
    if current.as_ref().is_some_and(|now| !wins || *now == destination) {
        return Ok(());
    }
    let output = match &destination {
        Destination::Stdout => Output::Stdout,
        Destination::Stderr => Output::Stderr,
        Destination::File { path, max_bytes, keep } => {
            let rotation = max_bytes.map(|max_bytes| Rotation { max_bytes, keep: *keep });
            Output::File(LogFile::open(Path::new(path), rotation).map_err(|error| error.to_string())?)
        }
    };
    let flusher = flusher().ok_or("the system gives no thread for the log")?;
    flusher.set_output(output);
    *current = Some(destination);
    Ok(())
}

fn dropped() -> u64 {
    FLUSHER.get().and_then(Option::as_ref).map_or(0, |flusher| flusher.dropped() + flusher.failed())
}

/// The key `name` of `rt.toml`, as `log.level`, or the variable `name` of the environment, which has no point.
fn setting(name: &str) -> Option<String> {
    if name.contains('.') { SETTINGS.get()?.text(name).map(str::to_owned) } else { std::env::var(name).ok() }
}
