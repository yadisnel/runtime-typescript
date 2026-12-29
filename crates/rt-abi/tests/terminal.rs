//! The terminal of the process: the standard input of this test is one that it makes.

#![cfg(not(miri))]

use std::ffi::{c_char, c_int, c_void};
use std::fs::File;
use std::io::{Read as _, Write as _};
use std::os::fd::FromRawFd as _;
use std::ptr::{null, null_mut};

use rt_abi::terminal::{columns, hide, is_terminal, show};

unsafe extern "C" {
    fn openpty(
        main: *mut c_int,
        other: *mut c_int,
        name: *mut c_char,
        state: *const c_void,
        size: *const [u16; 4],
    ) -> c_int;
    fn dup2(from: c_int, to: c_int) -> c_int;
}

/// Makes a terminal of 100 columns the standard input, and gives what a person has: what is written there is read here.
fn terminal() -> (File, File) {
    let (mut main, mut other) = (0, 0);
    // SAFETY: both numbers are written, and each one is then of a file of its own.
    unsafe {
        assert_eq!(openpty(&raw mut main, &raw mut other, null_mut(), null(), &[30, 100, 0, 0]), 0);
        assert_eq!(dup2(other, 0), 0);
        (File::from_raw_fd(main), File::from_raw_fd(other))
    }
}

fn read(file: &mut File) -> String {
    let mut bytes = [0; 64];
    let count = file.read(&mut bytes).expect("a text");
    String::from_utf8_lossy(&bytes[..count]).into_owned()
}

#[test]
fn a_terminal_shows_what_is_written_but_a_password() {
    let (mut person, mut program) = terminal();
    assert!(is_terminal(0));
    assert_eq!(columns(0), Some(100));

    assert!(hide());
    assert!(hide(), "twice is as once");
    person.write_all(b"secret\n").expect("a line");
    assert_eq!(read(&mut program), "secret\n");
    show();
    person.write_all(b"seen\n").expect("a line");
    assert_eq!(read(&mut person), "seen\r\n");
    show();
}
