//! What `rt:cli` and `rt:config` ask of the process (`contracts/api-process.md`): its arguments, its environment, its
//! terminal, its settings file and its reloads. What touches files, threads or the end of the process belongs to the
//! [`Host`], which the runtime gives.
//!
//! # Safety
//!
//! As in [`crate::entry`].

use std::cell::RefCell;
use std::collections::VecDeque;
use std::io::Write as _;
use std::ptr::NonNull;
use std::sync::{Mutex, OnceLock, PoisonError};

use rt_gc::Roots;

use crate::alloc::region;
use crate::entry::{EntryPoint, named, object, or_throw};
use crate::fail::string_error;
use crate::promise::resolve;
use crate::string_methods::{list_of, new_string};
use crate::terminal;
use crate::timers::{hold, release};
use crate::unwind::throwing;
use crate::url_entry::text;

/// What the runtime does for a process.
#[derive(Clone, Copy, Debug)]
pub struct Host {
    /// The arguments of the process, without the name of the program.
    pub arguments: fn() -> Vec<String>,
    /// Ends the process with a code.
    pub exit: fn(i32) -> !,
    /// Writes the lines of `console` and of the log that wait in their buffers.
    pub flush: fn(),
    /// The settings file at a path, after so many reloads: nothing when there is none, `=` and its JSON, or `!` and what
    /// is wrong with it.
    pub settings: fn(&str, i64) -> String,
    /// Whether a stream is a terminal: [`terminal::is_terminal`], or what a test says.
    pub is_terminal: fn(i64) -> bool,
    /// The columns of the terminal at a stream: [`terminal::columns`], or what a test says.
    pub columns: fn(i64) -> Option<u16>,
    /// Reads a line of the standard input, without showing what is written when it is told so, and calls [`has_read`] on
    /// this core with it.
    pub read: fn(bool),
}

static HOST: OnceLock<Host> = OnceLock::new();

/// Sets the host, before the cores start.
///
/// # Panics
///
/// When it is set already.
pub fn set_host(host: Host) {
    assert!(HOST.set(host).is_ok(), "the host of the process is set twice");
}

fn host() -> Host {
    *HOST.get().expect("a host for the process")
}

/// A prompt that waits for its line.
struct Asked {
    promise: NonNull<u8>,
    is_hidden: bool,
}

#[derive(Default)]
struct State {
    /// The prompts that wait. The first one is being read.
    asked: VecDeque<Asked>,
    /// Whether the host reads a line that it has not given yet.
    is_reading: bool,
    /// The lines that no prompt has taken yet.
    lines: VecDeque<String>,
    reloads: i64,
    /// The promises that the next reload settles.
    watching: Vec<NonNull<u8>>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

pub(crate) fn roots(roots: &mut Roots<'_>) {
    STATE.with_borrow(|state| {
        for promise in state.asked.iter().map(|asked| &asked.promise).chain(&state.watching) {
            // SAFETY: a live promise when the program gave it, and kept alive since then.
            unsafe { roots.value(promise.as_ptr()) };
        }
    });
}

pub(crate) fn stop() {
    STATE.with_borrow_mut(|state| *state = State::default());
}

/// Settles a promise without a value that this module kept alive.
fn settle(promise: NonNull<u8>) {
    // SAFETY: it is alive, in the heap, and it has no value.
    let settled = unsafe { resolve(promise, promise.as_ptr()) };
    debug_assert!(settled.is_ok(), "a promise without a value");
}

/// Gives the prompt that waits first its line, whose end it has, or an empty text at the end of the input. Then
/// `run_microtasks` runs, and the next prompt is read.
pub fn has_read(line: String, run_microtasks: impl Fn()) {
    let Some(asked) = STATE.with_borrow_mut(|state| {
        state.is_reading = false;
        state.lines.push_back(line);
        state.asked.pop_front()
    }) else {
        return;
    };
    settle(asked.promise);
    release();
    run_microtasks();
    read_next();
}

/// Whether the program of this core waits for a line.
#[must_use]
pub fn is_asking() -> bool {
    STATE.with_borrow(|state| !state.asked.is_empty())
}

/// Reads the line of the prompt that waits first, unless one is being read. A line more would go to a later prompt, and
/// the terminal would show a password that was asked for after a text.
fn read_next() {
    let next = STATE.with_borrow_mut(|state| {
        let is_hidden = state.asked.front().filter(|_| !state.is_reading)?.is_hidden;
        state.is_reading = true;
        Some(is_hidden)
    });
    if let Some(is_hidden) = next {
        (host().read)(is_hidden);
    }
}

/// Tells the program of this core that its settings may have changed, and calls `run_microtasks`.
pub fn reloaded(run_microtasks: impl Fn()) {
    let watching = STATE.with_borrow_mut(|state| {
        state.reloads += 1;
        std::mem::take(&mut state.watching)
    });
    watching.into_iter().for_each(settle);
    run_microtasks();
}

/// The variables of the environment, the name and the value of each one, as they were when the first core asked.
fn variables() -> &'static [String] {
    static VARIABLES: OnceLock<Vec<String>> = OnceLock::new();
    VARIABLES.get_or_init(|| {
        let texts = std::env::vars_os().flat_map(|(name, value)| [name, value]);
        texts.map(|text| text.to_string_lossy().into_owned()).collect()
    })
}

extern "C" fn arguments(to: u8) -> *mut u8 {
    or_throw(list_of(&(host().arguments)(), region(to)), string_error)
}

extern "C" fn all_variables(to: u8) -> *mut u8 {
    or_throw(list_of(variables(), region(to)), string_error)
}

extern "C" fn folder(to: u8) -> *mut u8 {
    let executable = std::env::current_exe().ok();
    let folder = executable.as_deref().and_then(|path| path.parent()).map(|path| path.to_string_lossy().into_owned());
    or_throw(new_string(folder.unwrap_or_default().as_bytes(), region(to)), string_error)
}

unsafe extern "C" fn settings(path: *mut u8, reloads: i64, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_settings_read`.
    let path = unsafe { text(path) };
    or_throw(new_string((host().settings)(&path, reloads).as_bytes(), region(to)), string_error)
}

extern "C" fn next_line(to: u8) -> *mut u8 {
    let line = STATE.with_borrow_mut(|state| state.lines.pop_front()).unwrap_or_default();
    or_throw(new_string(line.as_bytes(), region(to)), string_error)
}

/// Ends the process with the code `code`. A terminal that did not show what was written shows it again.
///
/// # Panics
///
/// Without a host. It ends the process too.
#[unsafe(no_mangle)]
pub extern "C" fn rt_process_exit(code: i32) {
    terminal::show();
    (host().exit)(code)
}

/// Whether the stream `stream` of the process, 0, 1 or 2, is a terminal.
///
/// # Panics
///
/// Without a host. It ends the process.
#[unsafe(no_mangle)]
pub extern "C" fn rt_terminal_is(stream: i64) -> u8 {
    (host().is_terminal)(stream).into()
}

/// The columns of the terminal at `stream`, or 0.
///
/// # Panics
///
/// Without a host. It ends the process.
#[unsafe(no_mangle)]
pub extern "C" fn rt_terminal_columns(stream: i64) -> i64 {
    (host().columns)(stream).map_or(0, i64::from)
}

/// Writes `text` to the standard output, or to the standard error when `stream` is 2, at once, after the lines of
/// `console` and of the log that came before it. A stream that is closed loses it.
///
/// # Safety
///
/// `text` is a live string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_terminal_write(stream: i64, text: *mut u8) {
    // SAFETY: the caller's contract.
    let text = unsafe { self::text(text) };
    (host().flush)();
    let _ = if stream == terminal::STDERR {
        std::io::stderr().lock().write_all(text.as_bytes())
    } else {
        let mut output = std::io::stdout().lock();
        output.write_all(text.as_bytes()).and_then(|()| output.flush())
    };
}

/// Settles `promise` when the standard input has a line for it, which `rt_terminal_line` gives. The prompts of a core are
/// read one after the other.
///
/// # Safety
///
/// `promise` is a pending promise of the heap without a value.
///
/// # Panics
///
/// Without a host. It ends the process.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_terminal_wait(promise: *mut u8, is_hidden: u8) {
    let asked = Asked { promise: object(promise), is_hidden: is_hidden != 0 };
    STATE.with_borrow_mut(|state| state.asked.push_back(asked));
    hold();
    read_next();
}

/// Writes `text`, what a person has to know of the settings read after `reloads` reloads, to the standard error, and ends
/// the process with `code` when it is not 0. Every core reads the same settings, so the first one says it for all, and the
/// others wait here for the end of the process.
///
/// # Safety
///
/// `text` is a live string.
///
/// # Panics
///
/// Without a host. It ends the process.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_settings_tell(text: *mut u8, reloads: i64, code: i32) {
    /// The reloads whose settings no core has told of yet start here.
    static NEXT: Mutex<i64> = Mutex::new(0);
    // SAFETY: the caller's contract.
    let text = unsafe { self::text(text) };
    let mut next = NEXT.lock().unwrap_or_else(PoisonError::into_inner);
    if *next <= reloads {
        *next = reloads + 1;
        // A stream that is closed loses it.
        let _ = std::io::stderr().lock().write_all(text.as_bytes());
    }
    if code != 0 {
        rt_process_exit(code);
    }
}

/// How many times the settings of the process were reloaded, as this core has seen it.
#[unsafe(no_mangle)]
pub extern "C" fn rt_reload_count() -> i64 {
    STATE.with_borrow(|state| state.reloads)
}

/// Settles `promise` at the next reload, or at once when there have been others than the `seen` that the program knows of.
///
/// # Safety
///
/// `promise` is a pending promise of the heap without a value.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_reload_wait(promise: *mut u8, seen: i64) {
    let promise = object(promise);
    let waits = STATE.with_borrow_mut(|state| {
        let waits = state.reloads == seen;
        if waits {
            state.watching.push(promise);
        }
        waits
    });
    if !waits {
        settle(promise);
    }
}

throwing! {
    /// The arguments of the process, without the name of the program.
    fn rt_process_arguments(region: u8) -> *mut u8 = arguments;
}
throwing! {
    /// The name and the value of each variable of the environment, one after the other.
    fn rt_process_variables(region: u8) -> *mut u8 = all_variables;
}
throwing! {
    /// The folder of the executable; empty when the system does not say it.
    fn rt_process_folder(region: u8) -> *mut u8 = folder;
}
throwing! {
    /// The settings file at `path` after `reloads` reloads, as [`Host::settings`] writes it.
    fn rt_settings_read(path: *mut u8, reloads: i64, region: u8) -> *mut u8 = settings;
}
throwing! {
    /// The first line that no prompt has taken, with its end; empty at the end of the input.
    fn rt_terminal_line(region: u8) -> *mut u8 = next_line;
}

pub(crate) fn process_entry_points() -> [EntryPoint; 13] {
    named![
        rt_process_arguments,
        rt_process_exit,
        rt_process_folder,
        rt_process_variables,
        rt_reload_count,
        rt_reload_wait,
        rt_settings_read,
        rt_settings_tell,
        rt_terminal_columns,
        rt_terminal_is,
        rt_terminal_line,
        rt_terminal_wait,
        rt_terminal_write
    ]
}
