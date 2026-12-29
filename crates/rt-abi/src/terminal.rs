//! The terminal of the process (039 FR-006): whether a stream is one, how wide it is and whether it shows what a person
//! writes. The calls are those of the C library, whose types are written here for the systems of rt and for the Mac
//! where it is built.

use std::ffi::{c_int, c_ulong};
use std::io::{IsTerminal as _, stderr, stdin, stdout};
use std::sync::{Mutex, PoisonError};

/// The standard output, as a program names it.
pub const STDOUT: i64 = 1;
/// The standard error.
pub const STDERR: i64 = 2;

#[cfg(target_os = "linux")]
mod system {
    use std::ffi::{c_uint, c_ulong};

    pub type Flags = c_uint;
    pub const GET_SIZE: c_ulong = 0x5413;

    /// `struct termios` of `<termios.h>`.
    #[derive(Clone, Copy, Debug)]
    #[repr(C)]
    pub struct Termios {
        pub input: Flags,
        pub output: Flags,
        pub control: Flags,
        pub local: Flags,
        pub line: u8,
        pub characters: [u8; 32],
        pub speeds: [c_uint; 2],
    }
}

#[cfg(target_os = "macos")]
mod system {
    use std::ffi::c_ulong;

    pub type Flags = c_ulong;
    pub const GET_SIZE: c_ulong = 0x4008_7468;

    /// `struct termios` of `<sys/termios.h>`.
    #[derive(Clone, Copy, Debug)]
    #[repr(C)]
    pub struct Termios {
        pub input: Flags,
        pub output: Flags,
        pub control: Flags,
        pub local: Flags,
        pub characters: [u8; 20],
        pub speeds: [c_ulong; 2],
    }
}

use system::{Flags, GET_SIZE, Termios};

/// `ECHO`: the terminal shows what is written.
const ECHO: Flags = 0x8;
/// `TCSAFLUSH`: the change comes after the output that waits, and what was written before it is not read.
const AFTER_FLUSH: c_int = 2;
const STDIN: c_int = 0;

/// `struct winsize`.
#[derive(Clone, Copy, Debug, Default)]
#[repr(C)]
struct Size {
    rows: u16,
    columns: u16,
    pixels: [u16; 2],
}

unsafe extern "C" {
    fn ioctl(descriptor: c_int, request: c_ulong, ...) -> c_int;
    fn tcgetattr(descriptor: c_int, state: *mut Termios) -> c_int;
    fn tcsetattr(descriptor: c_int, when: c_int, state: *const Termios) -> c_int;
}

/// The state that the terminal had before it stopped showing what is written.
static SHOWN: Mutex<Option<Termios>> = Mutex::new(None);

/// Whether the stream `stream`, by its number in the system, is a terminal.
#[must_use]
pub fn is_terminal(stream: i64) -> bool {
    match stream {
        STDOUT => stdout().is_terminal(),
        STDERR => stderr().is_terminal(),
        0 => stdin().is_terminal(),
        _ => false,
    }
}

/// The columns of the terminal at `stream`; `None` for another thing, or for a terminal that does not say it.
#[must_use]
pub fn columns(stream: i64) -> Option<u16> {
    let descriptor = c_int::try_from(stream).ok()?;
    let mut size = Size::default();
    // SAFETY: the request writes a `struct winsize`, which `size` is, and fails for a descriptor that is no terminal.
    let given = unsafe { ioctl(descriptor, GET_SIZE, &raw mut size) };
    (given == 0 && size.columns > 0).then_some(size.columns)
}

/// Stops showing what is written to the standard input, until [`show`]. `false` when it is no terminal.
pub fn hide() -> bool {
    let mut state = std::mem::MaybeUninit::<Termios>::uninit();
    // SAFETY: the call writes the whole state, or fails.
    let state = unsafe {
        if tcgetattr(STDIN, state.as_mut_ptr()) != 0 {
            return false;
        }
        state.assume_init()
    };
    let hidden = Termios { local: state.local & !ECHO, ..state };
    let mut shown = SHOWN.lock().unwrap_or_else(PoisonError::into_inner);
    // SAFETY: a state that the terminal gave, with a flag less.
    let changed = unsafe { tcsetattr(STDIN, AFTER_FLUSH, &raw const hidden) } == 0;
    if changed && shown.is_none() {
        *shown = Some(state);
    }
    changed
}

/// Undoes [`hide`]. The runtime calls it before the process ends too, so that the shell shows what is written.
pub fn show() {
    if let Some(state) = SHOWN.lock().unwrap_or_else(PoisonError::into_inner).take() {
        // SAFETY: the state that the terminal had.
        unsafe { tcsetattr(STDIN, AFTER_FLUSH, &raw const state) };
    }
}
