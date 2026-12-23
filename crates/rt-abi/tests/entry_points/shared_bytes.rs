//! The entry points of `rt:bytes` (024 T001 to T007).

use std::ptr::NonNull;

use rt_abi::bytes_entry::rt_bytes_resize;
use rt_abi::entry::{rt_alloc_array, rt_object_freeze, rt_string_from_utf8};
use rt_abi::error::ErrorObject;
use rt_abi::header::Region;
use rt_abi::object::{header, kind};
use rt_abi::shared_bytes::{
    rt_bytes_check, rt_bytes_compare, rt_bytes_in_text, rt_bytes_index_of, rt_bytes_index_of_byte, rt_bytes_put_text,
    rt_bytes_same, rt_bytes_to_text,
};
use rt_abi::string_object::{self, from_units};
use rt_gc::Arena;

use crate::common::Core;
use crate::frames::caught;

const HEAP: u8 = 0;
const ARENA: u8 = 1;
const FATAL: u8 = 1;
const LOSSY: u8 = 0;

fn live(pointer: *mut u8) -> NonNull<u8> {
    NonNull::new(pointer).expect("an object")
}

fn region_of(pointer: *mut u8) -> Region {
    // SAFETY: the tests ask about live objects.
    unsafe { header(live(pointer)) }.region()
}

fn length(of: &[u8]) -> i64 {
    i64::try_from(of.len()).expect("a length")
}

fn bytes(data: &[u8]) -> *mut u8 {
    // SAFETY: a type of the runtime, and a live array with that room.
    unsafe {
        let made = rt_alloc_array(kind::ARRAY, kind::RAW, 1, length(data), HEAP);
        rt_bytes_resize(made, length(data));
        rt_abi::bytes::bytes_of(live(made)).copy_from_slice(data);
        made
    }
}

fn read(bytes: *mut u8) -> Vec<u8> {
    // SAFETY: a live array of bytes.
    unsafe { rt_abi::bytes::bytes_of(live(bytes)) }.to_vec()
}

fn string(text: &str) -> *mut u8 {
    // SAFETY: the bytes of a text.
    unsafe { rt_string_from_utf8(text.as_ptr(), text.len(), HEAP) }
}

fn text(string: *mut u8) -> String {
    // SAFETY: a live string.
    let bytes = unsafe { string_object::bytes(live(string)) };
    String::from_utf8(bytes.to_vec()).expect("UTF-8")
}

/// The name and the code of the error that `work` throws.
fn thrown(mut work: impl FnMut()) -> (String, String) {
    let error = caught(&mut work).expect("it throws");
    // SAFETY: an error that was just thrown.
    let error = unsafe { error.cast::<ErrorObject>().as_ref() };
    (text(error.name), text(error.code))
}

#[test]
fn bytes_go_in_the_order_of_their_numbers() {
    let _core = Core::start();
    let made = bytes(&[9, 1, 2, 200, 1, 2]);
    // SAFETY: a live array and places inside it.
    let compared = |start, end, from, to| unsafe { rt_bytes_compare(made, start, end, made, from, to) };
    assert_eq!(compared(1, 3, 4, 6), 0);
    assert_eq!(compared(1, 4, 4, 6), 1);
    assert_eq!(compared(4, 6, 1, 4), -1);
    assert_eq!(compared(3, 4, 0, 1), 1, "200 is not negative");
    assert_eq!(compared(2, 2, 5, 5), 0);
}

#[test]
fn a_place_is_from_the_start_of_the_array() {
    let _core = Core::start();
    let made = bytes(b"abcabcabd");
    let needle = bytes(b"xabdx");
    // SAFETY: live arrays and places inside them.
    unsafe {
        assert_eq!(rt_bytes_index_of(made, 0, 9, needle, 1, 4), 6);
        assert_eq!(rt_bytes_index_of(made, 2, 9, needle, 1, 3), 3);
        assert_eq!(rt_bytes_index_of(made, 0, 8, needle, 1, 4), -1);
        assert_eq!(rt_bytes_index_of(made, 4, 9, needle, 2, 2), 4);
        assert_eq!(rt_bytes_index_of_byte(made, 1, 9, b'a'), 3);
        assert_eq!(rt_bytes_index_of_byte(made, 0, 8, b'd'), -1);
        assert_eq!(rt_bytes_index_of_byte(made, 9, 9, b'a'), -1);
    }
}

#[test]
fn some_bytes_are_the_same_or_not() {
    let _core = Core::start();
    let (one, other) = (bytes(b"-secret"), bytes(b"secret!Secret"));
    // SAFETY: live arrays and places inside them.
    unsafe {
        assert_eq!(rt_bytes_same(one, 1, other, 0, 6), 1);
        assert_eq!(rt_bytes_same(one, 1, other, 7, 6), 0);
        assert_eq!(rt_bytes_same(one, 0, other, 0, 0), 1);
    }
}

#[test]
fn the_text_of_wrong_bytes_has_a_mark_or_is_an_error() {
    let _core = Core::start();
    let _arena = Arena::enter();
    let made = bytes(b"-caf\xC3\xA9\xFF\xE2\x82-");
    for (to, region) in [(HEAP, Region::Heap), (ARENA, Region::Arena)] {
        // SAFETY: a live array and places inside it.
        unsafe {
            let right = rt_bytes_to_text(made, 1, 6, FATAL, to);
            assert_eq!((text(right).as_str(), region_of(right)), ("caf\u{E9}", region));
            assert_eq!(text(rt_bytes_to_text(made, 0, 10, LOSSY, to)), "-caf\u{E9}\u{FFFD}\u{FFFD}-");
            assert_eq!(text(rt_bytes_to_text(made, 3, 3, FATAL, to)), "");
            let error = thrown(|| {
                rt_bytes_to_text(made, 0, 7, FATAL, to);
            });
            assert_eq!(error, ("TypeError".to_owned(), "ERR_ENCODING_INVALID_DATA".to_owned()));
        }
    }
}

#[test]
fn the_bytes_of_a_text_have_a_mark_for_each_lone_surrogate() {
    let _core = Core::start();
    let units = [0x61, 0xD83D, 0x62, 0xDE00, 0xD83D, 0xDE00, 0xD7FF];
    let lone = from_units(&units, Region::Heap).expect("memory").as_ptr();
    for (given, expected) in
        [(string("h\u{E9}"), "h\u{E9}"), (lone, "a\u{FFFD}b\u{FFFD}\u{1F600}\u{D7FF}"), (string(""), "")]
    {
        let made = bytes(&[b'.'; 24]);
        // SAFETY: a live array with room for the text, and live strings.
        unsafe {
            assert_eq!(rt_bytes_in_text(given), length(expected.as_bytes()));
            rt_bytes_put_text(made, 2, given);
        }
        let mut whole = format!("..{expected}").into_bytes();
        whole.resize(24, b'.');
        assert_eq!(read(made), whole);
    }
}

#[test]
fn bytes_that_are_seen_cannot_be_written() {
    let _core = Core::start();
    let made = bytes(&[1]);
    // SAFETY: a live array, whose failure throws inside a `catch`.
    unsafe {
        rt_bytes_check(made);
        rt_object_freeze(made);
        assert_eq!(thrown(|| rt_bytes_check(made)), ("TypeError".to_owned(), "ERR_VIEW_MUTATED".to_owned()));
    }
}
