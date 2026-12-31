//! What `console` writes, with a writer that keeps it.

use std::cell::RefCell;
use std::sync::Once;

use rt_abi::console_entry::{rt_console_time, rt_console_write, set_writer};
use rt_abi::entry::rt_string_from_utf8;

use crate::common::Core;

/// The region of the strings.
const HEAP: u8 = 0;

thread_local! {
    static WRITTEN: RefCell<Vec<(String, bool)>> = const { RefCell::new(Vec::new()) };
}

fn keep(text: &str, to_error: bool) {
    WRITTEN.with_borrow_mut(|written| written.push((text.to_owned(), to_error)));
}

fn start_console() -> Core {
    static WRITER: Once = Once::new();
    WRITER.call_once(|| set_writer(keep));
    Core::start()
}

fn string(text: &str) -> *mut u8 {
    // SAFETY: the bytes of a text.
    unsafe { rt_string_from_utf8(text.as_ptr(), text.len(), HEAP) }
}

#[test]
fn each_call_writes_its_text_once_to_its_stream() {
    let _core = start_console();
    // SAFETY: two live strings.
    unsafe {
        rt_console_write(string("día\n  two\n"), 0);
        rt_console_write(string("wrong\n"), 1);
    }
    let expected = [("día\n  two\n".to_owned(), false), ("wrong\n".to_owned(), true)];
    assert_eq!(WRITTEN.take(), expected);
}

#[test]
fn the_time_starts_with_the_core_and_never_goes_back() {
    let _core = Core::start();
    std::thread::sleep(std::time::Duration::from_millis(2));
    let first = rt_console_time();
    std::thread::sleep(std::time::Duration::from_millis(2));
    let second = rt_console_time();
    assert!(first >= 2.0 && second - first >= 2.0, "{first} {second}");
}
