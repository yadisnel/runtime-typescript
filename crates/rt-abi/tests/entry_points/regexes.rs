//! The functions of `Regex` of `rt:text` (010 T032).

use std::ptr::NonNull;

use crate::common::Core;
use crate::frames::caught;
use rt_abi::array::Array;
use rt_abi::entry::{
    rt_group_place, rt_match_list, rt_match_record, rt_regex_escape, rt_regex_known, rt_regex_matches, rt_regex_names,
    rt_regex_replace, rt_regex_source, rt_regex_split, rt_regex_test, rt_string_from_utf8, rt_value_is_array,
};
use rt_abi::error::ErrorObject;
use rt_abi::header::Region;
use rt_abi::image;
use rt_abi::json_entry::rt_list_length;
use rt_abi::object::header;
use rt_abi::string_object::bytes;
use rt_gc::{Arena, CollectKind, Heap};

const HEAP: u8 = 0;
const ARENA: u8 = 1;
const ALL: i64 = -1;
/// More patterns than a core keeps.
const MANY: usize = 300;

fn live(pointer: *mut u8) -> NonNull<u8> {
    NonNull::new(pointer).expect("an object")
}

fn string(text: &str) -> *mut u8 {
    // SAFETY: the bytes of a text.
    unsafe { rt_string_from_utf8(text.as_ptr(), text.len(), HEAP) }
}

fn text(string: *mut u8) -> String {
    // SAFETY: a live string.
    String::from_utf8(unsafe { bytes(live(string)) }.to_vec()).expect("no lone surrogate")
}

/// The elements of an array, of the type of the array.
fn elements<T: Copy>(array: *mut u8) -> Vec<T> {
    // SAFETY: a live array of this type.
    let array: &Array = unsafe { live(array).cast().as_ref() };
    let first = array.elements.cast::<std::ffi::c_void>().cast::<T>();
    // SAFETY: an index under the length.
    (0..usize::try_from(array.length).expect("a length")).map(|at| unsafe { first.add(at).read() }).collect()
}

fn region_of(pointer: *mut u8) -> Region {
    // SAFETY: the tests ask about live objects.
    unsafe { header(live(pointer)) }.region()
}

fn matches(pattern: (&str, &str), s: &str, from: i64, most: i64) -> Vec<f64> {
    // SAFETY: live strings of this core.
    elements(unsafe { rt_regex_matches(string(pattern.0), string(pattern.1), string(s), from, most, HEAP) })
}

fn split(pattern: (&str, &str), s: &str, limit: i64) -> Vec<f64> {
    // SAFETY: live strings of this core.
    elements(unsafe { rt_regex_split(string(pattern.0), string(pattern.1), string(s), limit, HEAP) })
}

fn replace(source: &str, s: &str, by: &str, all: u8) -> String {
    // SAFETY: live strings of this core.
    text(unsafe { rt_regex_replace(string(source), string(""), string(s), string(by), 0, all, HEAP) })
}

fn test(source: &str, s: &str) -> i64 {
    // SAFETY: live strings of this core.
    unsafe { rt_regex_test(string(source), string(""), string(s)) }
}

/// The `code` of the error `f` throws.
fn code<T>(mut f: impl FnMut() -> T) -> String {
    let error = caught(|| {
        f();
    });
    // SAFETY: an error that was just thrown.
    text(unsafe { error.expect("it throws").cast::<ErrorObject>().as_ref() }.code)
}

#[test]
fn a_match_is_its_ends_and_those_of_its_groups() {
    let _core = Core::start();
    assert_eq!(
        matches((r"(\d)(x)?", ""), "é1x 2", 0, ALL),
        [1.0, 3.0, 1.0, 2.0, 2.0, 3.0, 4.0, 5.0, 4.0, 5.0, -1.0, -1.0]
    );
    assert_eq!(matches((r"\d", ""), "1 2 3", 1, 1), [2.0, 3.0]);
    assert_eq!(matches((r"\d", "y"), "1 2", -5, ALL), [0.0, 1.0], "a place before the text is its start");
    assert!(matches((r"\d", ""), "1", 9, ALL).is_empty());
    assert_eq!([test("b+", "abba"), test("^b", "abba")], [2, 1]);
}

#[test]
fn the_names_and_the_replaced_text_are_strings_of_the_region() {
    let _core = Core::start();
    let _arena = Arena::enter();
    for (to, region) in [(HEAP, Region::Heap), (ARENA, Region::Arena)] {
        // SAFETY: live strings of this core.
        let (names, replaced, found) = unsafe {
            let source = string("(?<year>a)(b)");
            (
                rt_regex_names(source, string(""), to),
                rt_regex_replace(source, string(""), string("ab ab"), string("$2$<year>"), 0, 1, to),
                rt_regex_matches(source, string(""), string("ab"), 0, 1, to),
            )
        };
        assert_eq!(elements(names).into_iter().map(text).collect::<Vec<_>>(), ["year", ""]);
        assert_eq!(text(replaced), "ba ba");
        assert_eq!([names, replaced, found].map(region_of), [region; 3]);
    }
    assert_eq!(replace("a", "aaa", "b", 0), "baa");
}

#[test]
fn the_pieces_of_a_text_are_places() {
    let _core = Core::start();
    assert_eq!(split((",", ""), "a,b", ALL), [0.0, 1.0, 2.0, 3.0]);
    assert_eq!(split((",(x)?", "y"), "a,b", 2), [0.0, 1.0, -1.0, -1.0]);
    assert!(split((",", ""), "a,b", 0).is_empty());
}

#[test]
fn a_pattern_used_after_many_others_is_compiled_again() {
    let _core = Core::start();
    for round in 0..2 {
        for number in 0..MANY {
            let source = format!("^a{{{number}}}$");
            assert_eq!(test(&source, &"a".repeat(number)), 2, "{source} in round {round}");
        }
    }
}

#[test]
fn what_is_no_pattern_and_what_takes_too_long_throw() {
    let _core = Core::start();
    let slow = r"^(?:(a+)+\1)+$b";
    let text = "a".repeat(64);
    assert_eq!(code(|| test("(a", "a")), "ERR_REGEX_SYNTAX");
    assert_eq!(code(|| matches(("a", "gg"), "a", 0, ALL)), "ERR_REGEX_SYNTAX");
    // SAFETY: live strings of this core.
    assert_eq!(code(|| unsafe { rt_regex_names(string("["), string(""), HEAP) }), "ERR_REGEX_SYNTAX");
    assert_eq!(code(|| test(slow, &text)), "ERR_REGEX_STEPS");
    assert_eq!(code(|| matches((slow, ""), &text, 0, ALL)), "ERR_REGEX_STEPS");
    assert_eq!(code(|| split((slow, ""), &text, ALL)), "ERR_REGEX_STEPS");
    assert_eq!(code(|| replace(slow, &text, "", 1)), "ERR_REGEX_STEPS");
}

#[test]
fn a_replaced_text_past_the_limit_throws() {
    let _core = Core::start();
    let text = "a".repeat(1 << 16);
    assert_eq!(code(|| replace("a", &text, &"$`".repeat(8), 1)), "ERR_STRING_TOO_LONG");
}

/// The object of these tables, for as long as the process runs.
fn constant(tables: &[u8]) -> *mut u8 {
    let mut words = vec![0_u64; tables.len() / size_of::<u64>() + 3];
    for (word, chunk) in words.iter_mut().zip(image::bytes(tables).chunks(size_of::<u64>())) {
        let mut bytes = [0; size_of::<u64>()];
        bytes[..chunk.len()].copy_from_slice(chunk);
        *word = u64::from_ne_bytes(bytes);
    }
    words.leak().as_mut_ptr().cast()
}

#[test]
fn a_pattern_of_the_program_uses_the_tables_of_the_program() {
    let _core = Core::start();
    let tables = rt_std_text::dfa::compile(b"b", b"").expect("a pattern").expect("an automaton");
    // The tables of another pattern show which ones the search reads.
    let known = |source: &str, tables: *mut u8| {
        // SAFETY: two live strings and a constant.
        unsafe { rt_regex_known(string(source), string(""), tables) };
    };
    known("x", constant(&tables));
    known("x", constant(b"others"));
    known("y", constant(b"no tables"));
    assert_eq!([test("x", "b"), test("x", "x"), test("y", "y")], [2, 1, 2]);
}

#[test]
fn a_pattern_is_replaced_from_a_place_and_written_as_a_literal() {
    let _core = Core::start();
    let from = |from: i64, flags: &str| {
        // SAFETY: live strings of this core.
        text(unsafe { rt_regex_replace(string("b"), string(flags), string("bbb"), string("<$&>"), from, 0, HEAP) })
    };
    assert_eq!([from(1, "y"), from(2, ""), from(3, "")], ["b<b>b", "bb<b>", "bbb"]);
    // SAFETY: as above.
    let source = |pattern: &str| text(unsafe { rt_regex_source(string(pattern), HEAP) });
    assert_eq!([source("a/b\n"), source("")], ["a\\/b\\n", "(?:)"]);
    // SAFETY: as above.
    assert_eq!(text(unsafe { rt_regex_escape(string("1+a"), HEAP) }), "\\x31\\+a");
}

#[test]
fn a_match_is_a_list_with_an_object_behind() {
    let _core = Core::start();
    let _arena = Arena::enter();
    for (to, region) in [(HEAP, Region::Heap), (ARENA, Region::Arena)] {
        // SAFETY: live objects of this core.
        unsafe {
            let names = rt_regex_names(string("(?<a>x)(?<b>y)"), string(""), to);
            let behind = rt_regex_names(string("(z)"), string(""), to);
            assert!(rt_match_record(names).is_null(), "a list has nothing behind");
            assert_eq!(rt_group_place(names, 1), -1, "a place of a list is no group");
            let made = rt_match_list(names, behind, to);
            assert_eq!((rt_match_record(made), region_of(made)), (behind, region));
            assert_eq!(rt_group_place(made, 1), 1);
            assert_eq!((rt_list_length(made), rt_value_is_array(made)), (2, 1));
            assert_eq!(elements(made).into_iter().map(text).collect::<Vec<_>>(), ["a", "b"]);
        }
    }
}

#[test]
fn a_collection_keeps_what_a_match_points_to() {
    let _core = Core::start();
    // SAFETY: live objects of this core, which the handle keeps.
    unsafe {
        let names = rt_regex_names(string("(?<first>x)"), string(""), HEAP);
        let behind = rt_regex_names(string("(?<behind>x)"), string(""), HEAP);
        let made = Heap::root(live(rt_match_list(names, behind, HEAP)));
        Heap::collect(CollectKind::Major);
        let made = made.object().as_ptr();
        assert_eq!(elements(made).into_iter().map(text).collect::<Vec<_>>(), ["first"]);
        assert_eq!(elements(rt_match_record(made)).into_iter().map(text).collect::<Vec<_>>(), ["behind"]);
    }
}
