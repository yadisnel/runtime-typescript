//! What `rt:comptime` reads with, set by the worker of a build (015 `contracts/api-rt-comptime.md`). It is of the whole
//! process, so its test has one of its own.

use std::ptr::NonNull;

use rt_abi::comptime_entry::{Form, rt_comptime_read, set_comptime_read};
use rt_abi::entry::rt_string_from_utf8;
use rt_abi::start_core;
use rt_abi::string_object::bytes;
use rt_gc::{GcParams, Heap};

const HEAP: u8 = 0;

fn read(path: &str, form: i32) -> String {
    // SAFETY: the bytes of a text, and the string made of them.
    let given = unsafe { rt_comptime_read(rt_string_from_utf8(path.as_ptr(), path.len(), HEAP), form, HEAP) };
    let given = NonNull::new(given).expect("a string");
    // SAFETY: the string that the function gave.
    String::from_utf8(unsafe { bytes(given) }.to_vec()).expect("a text")
}

#[test]
fn each_form_is_a_string() {
    Heap::init_core_with(0, 1 << 20, GcParams::default());
    start_core();
    set_comptime_read(|path, form| {
        Ok(match form {
            Form::Text => format!("text of {path}").into_bytes(),
            Form::Names => b"a/b".to_vec(),
            Form::Bytes => vec![0, 255, 16],
        })
    });
    assert_eq!(read("ñ.txt", 0), "text of ñ.txt");
    assert_eq!(read("folder", 1), "a/b");
    assert_eq!(read("data.bin", 2), "AP8Q");
}
