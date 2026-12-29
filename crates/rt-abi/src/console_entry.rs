//! What `console` asks of the runtime (019 FR-015): to write its lines, and the time of its timers.
//!
//! # Safety
//!
//! As in [`crate::entry`].

use std::io::Write;
use std::sync::OnceLock;
use std::time::Instant;

use crate::entry::{EntryPoint, named, object};
use crate::string::utf8_of;
use crate::string_object::bytes;

/// Writes a text of the core, whole lines, to the standard error when its second argument is true and to the standard
/// output otherwise.
pub type Writer = fn(&str, bool);

const MILLISECONDS: f64 = 1_000.0;

static WRITER: OnceLock<Writer> = OnceLock::new();

/// Sets what writes the lines of `console`, before the cores start: the log of the program (038). Without it each text
/// goes to its stream in one write.
///
/// # Panics
///
/// When it is set already.
pub fn set_writer(writer: Writer) {
    assert!(WRITER.set(writer).is_ok(), "the writer of the console is set twice");
}

/// The streams are locked while they are written, so the lines of two cores do not mix. A closed stream loses the text,
/// as in the reference engine: a program does not end because nobody reads it.
fn write_to_stream(text: &str, to_error: bool) {
    let _ = if to_error {
        std::io::stderr().lock().write_all(text.as_bytes())
    } else {
        let mut output = std::io::stdout().lock();
        output.write_all(text.as_bytes()).and_then(|()| output.flush())
    };
}

/// Writes `text`, whole lines, to the standard error when `to_error` is not 0 and to the standard output otherwise. A
/// lone surrogate is written as U+FFFD.
///
/// # Safety
///
/// `text` is a live string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_console_write(text: *mut u8, to_error: u8) {
    // SAFETY: the contract of this function.
    let text = utf8_of(unsafe { bytes(object(text)) });
    WRITER.get().unwrap_or(&(write_to_stream as Writer))(&text, to_error != 0);
}

/// The milliseconds, with their fraction, since the first call in the process, by a clock that never goes back.
#[unsafe(no_mangle)]
pub extern "C" fn rt_console_time() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64() * MILLISECONDS
}

/// The functions of this module.
pub(crate) fn console_entry_points() -> impl Iterator<Item = EntryPoint> {
    named![rt_console_write, rt_console_time].into_iter()
}
