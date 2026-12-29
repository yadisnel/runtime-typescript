//! The functions of `URL` and `URLSearchParams` (010 T041).

use std::ptr::NonNull;

use crate::common::Core;
use rt_abi::array::Array;
use rt_abi::entry::{rt_string_concat, rt_string_from_code_point, rt_string_from_utf8};
use rt_abi::header::Region;
use rt_abi::object::header;
use rt_abi::string_object::bytes;
use rt_abi::url_entry::{rt_form_pairs, rt_form_text, rt_url_origin, rt_url_parse, rt_url_places, rt_url_set};
use rt_gc::Arena;

const HEAP: u8 = 0;
const ARENA: u8 = 1;
/// The place of each part, as `std/web/url.ts` counts them.
const PORT: i64 = 5;
const PATHNAME: i64 = 6;
const QUERY: i64 = 9;

fn live(pointer: *mut u8) -> NonNull<u8> {
    NonNull::new(pointer).expect("an object")
}

fn string(text: &[u8]) -> *mut u8 {
    // SAFETY: the bytes of a text.
    unsafe { rt_string_from_utf8(text.as_ptr(), text.len(), HEAP) }
}

fn text(string: *mut u8) -> String {
    // SAFETY: a live string.
    String::from_utf8(unsafe { bytes(live(string)) }.to_vec()).expect("no lone surrogate")
}

fn elements<T: Copy>(array: *mut u8) -> Vec<T> {
    // SAFETY: a live array of this type.
    let array: &Array = unsafe { live(array).cast().as_ref() };
    let first = array.elements.cast::<std::ffi::c_void>().cast::<T>();
    // SAFETY: an index under the length.
    (0..usize::try_from(array.length).expect("a length")).map(|at| unsafe { first.add(at).read() }).collect()
}

fn parse(s: &str, base: Option<&str>) -> String {
    let (has_base, base) = (u8::from(base.is_some()), base.unwrap_or_default());
    // SAFETY: live strings of this core.
    text(unsafe { rt_url_parse(string(s.as_bytes()), string(base.as_bytes()), has_base, HEAP) })
}

#[test]
fn a_url_is_its_text() {
    let _core = Core::start();
    assert_eq!(parse("HTTPS://Example.com:443/a/../b", None), "https://example.com/b");
    assert_eq!(parse("../c?d", Some("https://example.com/a/b/")), "https://example.com/a/c?d");
    assert_eq!(parse("/a", None), "");
    assert_eq!(parse("https://example.com/", Some("")), "", "a base that is no URL");
}

#[test]
fn a_lone_surrogate_is_the_character_of_replacement() {
    let _core = Core::start();
    // SAFETY: live strings of this core.
    let given = unsafe {
        let surrogate = rt_string_from_code_point(0xd800, HEAP);
        rt_url_parse(rt_string_concat(string(b"https://example.com/"), surrogate, HEAP), string(b""), 0, HEAP)
    };
    assert_eq!(text(given), "https://example.com/%EF%BF%BD");
}

#[test]
fn the_parts_are_in_the_text() {
    let _core = Core::start();
    let href = "https://u:p@example.com:81/a?b#c";
    // SAFETY: a live string of this core.
    let ends: Vec<f64> = elements(unsafe { rt_url_places(string(href.as_bytes()), HEAP) });
    let expected = [0, 6, 8, 9, 10, 11, 12, 26, 12, 23, 24, 26, 26, 28, 28, 30, 30, 32];
    assert_eq!(ends, expected.map(f64::from));
}

#[test]
fn a_part_changes() {
    let _core = Core::start();
    // SAFETY: live strings of this core.
    let set = |href: &str, part: i64, value: &str| unsafe {
        text(rt_url_set(string(href.as_bytes()), part, string(value.as_bytes()), HEAP))
    };
    assert_eq!(set("https://example.com/a?b", PORT, "81"), "https://example.com:81/a?b");
    assert_eq!(set("https://example.com/a?b", PATHNAME, "c d"), "https://example.com/c%20d?b");
    assert_eq!(set("https://example.com/a?b", QUERY, "c=d"), "https://example.com/a?c=d");
    assert_eq!(set("https://example.com/a?b", QUERY, ""), "https://example.com/a");
    assert_eq!(set("no URL", PORT, "81"), "no URL");
}

#[test]
fn a_url_has_an_origin() {
    let _core = Core::start();
    // SAFETY: a live string of this core.
    let origin = |href: &str| text(unsafe { rt_url_origin(string(href.as_bytes()), HEAP) });
    assert_eq!(origin("https://u@example.com:81/a"), "https://example.com:81");
    assert_eq!(origin("data:,a"), "null");
}

#[test]
fn a_form_is_read_and_written() {
    let _core = Core::start();
    // SAFETY: a live string of this core.
    let list = unsafe { rt_form_pairs(string(b"a=1+2&b=%C3%B1&c"), HEAP) };
    let texts: Vec<String> = elements(list).into_iter().map(text).collect();
    assert_eq!(texts, ["a", "1 2", "b", "\u{f1}", "c", ""]);
    // SAFETY: a live array of strings.
    assert_eq!(text(unsafe { rt_form_text(list, HEAP) }), "a=1+2&b=%C3%B1&c=");
    // SAFETY: a live string and a live array.
    assert_eq!(text(unsafe { rt_form_text(rt_form_pairs(string(b""), HEAP), HEAP) }), "");
}

#[test]
fn what_they_give_goes_to_the_arena_of_a_request() {
    let _core = Core::start();
    let _arena = Arena::enter();
    let href = string(b"https://example.com/a?b=c");
    // SAFETY: live strings of this core.
    let made = unsafe {
        [
            rt_url_parse(href, string(b""), 0, ARENA),
            rt_url_places(href, ARENA),
            rt_url_set(href, PORT, string(b"81"), ARENA),
            rt_url_origin(href, ARENA),
            rt_form_pairs(string(b"ab=cd"), ARENA),
            rt_form_text(rt_form_pairs(string(b"ab=cd"), ARENA), ARENA),
        ]
    };
    for object in made {
        // SAFETY: a live object.
        assert_eq!(unsafe { header(live(object)) }.region(), Region::Arena);
    }
}
