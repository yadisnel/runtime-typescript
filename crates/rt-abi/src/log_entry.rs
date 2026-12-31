//! What `rt:log` asks of the runtime: to write its entries, to say where they go and what the program was set to.
//!
//! # Safety
//!
//! As in [`crate::entry`].

use std::cell::RefCell;
use std::sync::OnceLock;

use crate::alloc::region;
use crate::entry::{EntryPoint, named, object, or_throw};
use crate::fail::string_error;
use crate::string::utf8_of;
use crate::string_object::{self, bytes};
use crate::unwind::throwing;

/// Where the entries go from a call on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Destination {
    /// The standard output.
    Stdout,
    /// The standard error.
    Stderr,
    /// The file at a path.
    File {
        /// Its path.
        path: String,
        /// The most bytes that it has before a new one takes its place. It grows without a limit when there is none.
        max_bytes: Option<u64>,
        /// How many of the files that were replaced stay.
        keep: u32,
    },
}

/// What writes the log of the program.
#[derive(Clone, Copy, Debug)]
pub struct Host {
    /// Gives an entry, a whole line, to the thread that writes.
    pub write: fn(&str),
    /// Writes the entries of now, and sends the next ones somewhere else. The text of the error when it cannot. The one of
    /// the project says `false`: it does not go before one that the program said.
    pub open: fn(Destination, bool) -> Result<(), String>,
    /// Writes an entry and all those before it, and ends the process with the code 1.
    pub end: fn(&str),
    /// The value of a variable of the environment or of a key of `rt.toml`.
    pub setting: fn(&str) -> Option<String>,
    /// How many entries of the program were lost.
    pub dropped: fn() -> u64,
}

static HOST: OnceLock<Host> = OnceLock::new();

/// Sets what writes the log, before the cores start.
///
/// # Panics
///
/// When it is set already.
pub fn set_host(host: Host) {
    assert!(HOST.set(host).is_ok(), "the host of the log is set twice");
}

fn host() -> &'static Host {
    HOST.get().expect("the runtime sets the host of the log")
}

thread_local! {
    /// What `configureLog` has changed for the entries of the runtime, until who writes them takes it.
    static CHANGES: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// What `configureLog` has changed on this core since the last call: lines `name=value`.
#[must_use]
pub fn take_changes() -> Option<String> {
    CHANGES.take()
}

/// Gives an entry of the runtime, a whole line, to the thread that writes the log.
///
/// # Panics
///
/// When nothing has set the host of the log.
pub fn write(line: &str) {
    (host().write)(line);
}

/// The text of a string of the program.
///
/// # Safety
///
/// `text` is a live string.
unsafe fn text_of(text: *mut u8) -> String {
    // SAFETY: the caller's contract.
    utf8_of(unsafe { bytes(object(text)) }).into_owned()
}

/// Gives `line`, an entry with the end of its line, to the thread that writes the log.
///
/// # Safety
///
/// `line` is a live string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_log_write(line: *mut u8) {
    // SAFETY: the contract of this function.
    (host().write)(&utf8_of(unsafe { bytes(object(line)) }));
}

/// Writes `line` and every entry before it, and ends the process with the code 1.
///
/// # Safety
///
/// `line` is a live string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_log_fatal(line: *mut u8) {
    // SAFETY: the contract of this function.
    (host().end)(&utf8_of(unsafe { bytes(object(line)) }));
}

/// Changes the entries that the runtime writes itself: `options` has the changes, lines `name=value`.
///
/// # Safety
///
/// `options` is a live string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_log_change(options: *mut u8) {
    // SAFETY: the contract of this function.
    let options = unsafe { text_of(options) };
    // Those that nobody has taken yet stay, and the later ones win.
    CHANGES.with_borrow_mut(|changes| {
        let changes = changes.get_or_insert_default();
        changes.push_str(&options);
        changes.push('\n');
    });
}

/// How many entries of the program found a full buffer or did not go to their output.
#[unsafe(no_mangle)]
pub extern "C" fn rt_log_dropped() -> i64 {
    (host().dropped)().cast_signed()
}

fn string(made: &str, to: u8) -> *mut u8 {
    or_throw(string_object::from_utf8(made.as_bytes(), region(to)), string_error)
}

unsafe extern "C" fn log_open(output: *mut u8, is_file: u8, max_bytes: i64, keep: i32, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_log_open`.
    let name = unsafe { text_of(output) };
    let destination = match name.as_str() {
        _ if is_file != 0 => Destination::File {
            path: name,
            max_bytes: u64::try_from(max_bytes).ok().filter(|&bytes| bytes > 0),
            keep: u32::try_from(keep).unwrap_or(0),
        },
        "stderr" => Destination::Stderr,
        _ => Destination::Stdout,
    };
    string(&(host().open)(destination, max_bytes >= 0).err().unwrap_or_default(), to)
}

unsafe extern "C" fn program_setting(name: *mut u8, to: u8) -> *mut u8 {
    // SAFETY: the contract of `rt_program_setting`.
    let name = unsafe { text_of(name) };
    string(&(host().setting)(&name).unwrap_or_default(), to)
}

throwing! {
    /// Sends the next entries to the file `output` when `is_file` is not 0, and else to the standard error or output, by
    /// its name. A file is replaced at `max_bytes`, when that is over 0, and `keep` of the old ones stay. With `max_bytes`
    /// under 0 nothing changes when a call before said where. It gives the text of the error, empty without one.
    fn rt_log_open(output: *mut u8, is_file: u8, max_bytes: i64, keep: i32, region: u8) -> *mut u8 = log_open;
}

throwing! {
    /// What the environment or `rt.toml` says of `name`, empty when they say nothing.
    fn rt_program_setting(name: *mut u8, region: u8) -> *mut u8 = program_setting;
}

/// The functions of this module.
pub(crate) fn log_entry_points() -> impl Iterator<Item = EntryPoint> {
    named![rt_log_change, rt_log_dropped, rt_log_fatal, rt_log_open, rt_log_write, rt_program_setting].into_iter()
}
