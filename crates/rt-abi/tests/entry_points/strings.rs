//! The entry points of the string methods (010 T021): their results are those of the reference engine, in the table
//! that `tests/data/strings.mjs` writes, in the heap and in an arena, and their strings have the fields 004 asks for.

use std::ptr::NonNull;

use crate::common::Core;
use crate::frames::caught;
use rt_abi::array::Array;
use rt_abi::entry::*;
use rt_abi::error::ErrorObject;
use rt_abi::header::Region;
use rt_abi::object::{header, kind};
use rt_abi::string::JsString;
use rt_abi::string_object::{StringObject, bytes, from_units};
use rt_gc::{Arena, CollectKind, GcParams, Heap, TaskKind};

const HEAP: u8 = 0;
const ARENA: u8 = 1;

fn live(pointer: *mut u8) -> NonNull<u8> {
    NonNull::new(pointer).expect("an object")
}

fn string(text: &str) -> *mut u8 {
    // SAFETY: the bytes of a text.
    unsafe { rt_string_from_utf8(text.as_ptr(), text.len(), HEAP) }
}

fn region_of(pointer: *mut u8) -> Region {
    // SAFETY: the tests ask about live objects.
    unsafe { header(live(pointer)) }.region()
}

fn text(string: *mut u8) -> String {
    // SAFETY: a live string.
    String::from_utf8(unsafe { bytes(live(string)) }.to_vec()).expect("no lone surrogate")
}

fn elements(array: *mut u8) -> Vec<*mut u8> {
    // SAFETY: a live array of strings.
    let array: &Array = unsafe { live(array).cast().as_ref() };
    let first = array.elements.cast::<std::ffi::c_void>().cast::<*mut u8>();
    // SAFETY: an index under the length.
    (0..usize::try_from(array.length).expect("a length")).map(|at| unsafe { first.add(at).read() }).collect()
}

/// The `code` of the error `f` throws.
fn code<T>(mut f: impl FnMut() -> T) -> String {
    let error = caught(|| {
        f();
    });
    // SAFETY: an error that was just thrown.
    text(unsafe { error.expect("it throws").cast::<ErrorObject>().as_ref() }.code)
}

/// The string the table writes as `s` and its units.
fn parse(cell: &str) -> *mut u8 {
    let digits = cell.strip_prefix('s').expect("a string");
    let unit = |at: usize| u16::from_str_radix(&digits[at..at + 4], 16).expect("a unit");
    let units: Vec<u16> = (0..digits.len()).step_by(4).map(unit).collect();
    from_units(&units, Region::Heap).expect("memory").as_ptr()
}

/// A string as the table writes it. Its fields are those of a string made at once from the same units.
fn show(string: *mut u8) -> String {
    // SAFETY: a live string.
    let (fields, wtf8): (&StringObject, _) = unsafe { (live(string).cast().as_ref(), bytes(live(string))) };
    let units = units_of(string);
    let whole = JsString::from_utf16(&units).expect("a string");
    assert_eq!(whole.as_wtf8(), wtf8);
    assert_eq!((fields.utf16_length, fields.flags & 3), (whole.len(), whole.flags() & 3));
    units.iter().fold("s".to_owned(), |digits, unit| format!("{digits}{unit:04x}"))
}

/// The units of a string, each one through its index.
fn units_of(string: *mut u8) -> Vec<u16> {
    // SAFETY: a live string.
    let (length, unit) =
        unsafe { (rt_string_length(string), |at| format!("{}", rt_string_char_code_at(string, at)).parse()) };
    (0..length).map(|at| unit(at).expect("a unit")).collect()
}

fn list(strings: impl IntoIterator<Item = *mut u8>) -> String {
    strings.into_iter().map(|string| show(string) + ",").collect()
}

/// `[...s]`, as a loop over the code points reads it.
fn symbols(s: *mut u8, to: u8) -> Vec<*mut u8> {
    let (mut out, mut at) = (Vec::new(), 0);
    loop {
        // SAFETY: a live string and an offset the function gave.
        let next = unsafe { rt_string_next(s, at) };
        if next < 0 {
            return out;
        }
        // SAFETY: as above.
        out.push(unsafe { rt_string_symbol(s, at, to) });
        at = next;
    }
}

/// An array with these strings.
fn array(strings: &[*mut u8]) -> *mut u8 {
    let capacity = i64::try_from(strings.len()).expect("a length");
    // SAFETY: an array of pointers with room for every string; a new object needs no barrier before the next call.
    unsafe {
        let object = rt_alloc_array(kind::ARRAY, kind::POINTER, 8, capacity, HEAP);
        let fields: &mut Array = live(object).cast().as_mut();
        for (at, string) in strings.iter().enumerate() {
            fields.elements.cast::<std::ffi::c_void>().cast::<*mut u8>().add(at).write(*string);
        }
        fields.length = capacity;
        object
    }
}

/// `strings` one after the other in an append buffer.
fn appended(strings: &[*mut u8], to: u8) -> *mut u8 {
    // SAFETY: live strings.
    unsafe {
        let buffer = rt_string_buffer_new(to);
        for string in strings {
            rt_string_buffer_append(buffer, *string);
        }
        rt_string_buffer_finish(buffer, to)
    }
}

/// The result of a line of the table.
fn compute(op: &str, cells: &[&str], to: u8) -> String {
    let string = |at: usize| parse(cells[at]);
    let number = |at: usize| cells[at].parse::<i64>().expect("a number");
    // SAFETY: live strings: no collection runs before the memory of the core is full.
    unsafe {
        match op {
            "length" => rt_string_length(string(0)).to_string(),
            "equals" => rt_string_equals(string(0), string(1)).to_string(),
            "symbols" => list(symbols(string(0), to)),
            "charAt" => show(rt_string_char_at(string(0), number(1), to)),
            "charCodeAt" => rt_string_char_code_at(string(0), number(1)).to_string(),
            "codePointAt" => match rt_string_code_point_at(string(0), number(1)) {
                -1 => "undefined".to_owned(),
                point => point.to_string(),
            },
            "slice" => show(rt_string_slice(string(0), number(1), number(2), to)),
            "substring" => show(rt_string_substring(string(0), number(1), number(2), to)),
            "indexOf" => rt_string_index_of(string(0), string(1), number(2)).to_string(),
            "lastIndexOf" => rt_string_last_index_of(string(0), string(1), number(2)).to_string(),
            "startsWith" => rt_string_starts_with(string(0), string(1), number(2)).to_string(),
            "endsWith" => rt_string_ends_with(string(0), string(1), number(2)).to_string(),
            "replace" => show(rt_string_replace(string(0), string(1), string(2), 0, to)),
            "replaceAll" => show(rt_string_replace(string(0), string(1), string(2), 1, to)),
            "split" => list(elements(rt_string_split(string(0), string(1), number(2), to))),
            "repeat" if number(1) < 0 => {
                assert_eq!(code(|| rt_string_repeat(string(0), number(1), to)), "ERR_REPEAT_COUNT");
                "RangeError".to_owned()
            }
            "repeat" => show(rt_string_repeat(string(0), number(1), to)),
            "padStart" => show(rt_string_pad(string(0), number(1), string(2), 0, to)),
            "padEnd" => show(rt_string_pad(string(0), number(1), string(2), 1, to)),
            "trimStart" => show(rt_string_trim(string(0), 1, to)),
            "trimEnd" => show(rt_string_trim(string(0), 2, to)),
            "trim" => show(rt_string_trim(string(0), 3, to)),
            "toLowerCase" => show(rt_string_to_lower_case(string(0), to)),
            "toUpperCase" => show(rt_string_to_upper_case(string(0), to)),
            "isWellFormed" => rt_string_is_well_formed(string(0)).to_string(),
            "toWellFormed" => show(rt_string_to_well_formed(string(0), to)),
            "join" => show(rt_string_join(array(&[string(0), string(1), string(0)]), string(2), to)),
            "append" => show(appended(&[string(0), string(1), string(2)], to)),
            "fromCodePoint" => {
                let point = i32::try_from(number(0)).expect("32 bits");
                if !(0..=0x10_FFFF).contains(&point) {
                    assert_eq!(code(|| rt_string_from_code_point(point, to)), "ERR_CODE_POINT");
                    return "RangeError".to_owned();
                }
                show(rt_string_from_code_point(point, to))
            }
            _ => panic!("no operation {op}"),
        }
    }
}

#[test]
fn every_method_gives_what_the_reference_engine_gives() {
    let _core = Core::with(256 << 20, GcParams { min_threshold: 512 << 20, ..GcParams::default() });
    let table = include_str!("../data/strings.tsv");
    // Miri runs one case of every 211, a prime, so that every operation has its turn.
    let step = if cfg!(miri) { 211 } else { 1 };
    for (at, line) in table.lines().enumerate().step_by(step) {
        let cells: Vec<&str> = line.split('\t').collect();
        let [op, arguments, expected] = cells.as_slice() else { panic!("a malformed line: {line}") };
        let arguments: Vec<&str> = arguments.split(' ').collect();
        let _arena = Arena::enter();
        for to in [HEAP, ARENA] {
            assert_eq!(compute(op, &arguments, to), *expected, "line {}: {op}({arguments:?})", at + 1);
        }
    }
}

#[test]
fn results_live_in_the_region_asked_for() {
    let _core = Core::start();
    let _arena = Arena::enter();
    let global = string("a long text");
    // SAFETY: live strings.
    unsafe {
        let request = rt_string_slice(global, 0, 6, ARENA);
        assert_eq!((region_of(request), text(request).as_str()), (Region::Arena, "a long"));
        assert_eq!(rt_string_slice(global, 0, i64::MAX, ARENA), global, "the whole string is the string");
        assert_eq!(rt_string_trim(request, 3, ARENA), request);
        let kept = rt_string_trim(request, 3, HEAP);
        assert_eq!((region_of(kept), text(kept).as_str()), (Region::Heap, "a long"), "the heap has no arena string");
        for literal in [rt_string_char_at(global, 0, ARENA), rt_string_slice(global, 3, 3, HEAP)] {
            assert_eq!(region_of(literal), Region::ReadOnly);
        }
        let words = rt_string_split(global, string(" "), -1, ARENA);
        assert_eq!(region_of(words), Region::Arena);
        assert_eq!(region_of(elements(words)[1]), Region::Arena);
        assert_eq!(text(rt_string_join(words, string("-"), HEAP)), "a-long-text");
        let one = array(&[global]);
        assert_eq!(rt_string_join(one, string("-"), HEAP), global);
        assert_eq!(text(rt_string_join(array(&[]), string("-"), HEAP)), "");
    }
}

#[test]
fn an_array_of_parts_keeps_them_alive() {
    let _core = Core::with(64 << 20, GcParams { stress: true, ..GcParams::default() });
    let long = Heap::root(live(string(&"abc, ".repeat(20))));
    let comma = Heap::root(live(string(", ")));
    // SAFETY: strings the handles keep alive. Every allocation runs a collection.
    unsafe {
        let parts = Heap::root(live(rt_string_split(long.object().as_ptr(), comma.object().as_ptr(), -1, HEAP)));
        Heap::collect(CollectKind::Major);
        let parts = elements(parts.object().as_ptr());
        assert_eq!(parts.len(), 21);
        assert!(parts[..20].iter().all(|part| text(*part) == "abc"));
        let padded = rt_string_pad(comma.object().as_ptr(), 45, long.object().as_ptr(), 0, HEAP);
        assert_eq!(text(padded), "abc, ".repeat(9)[..43].to_owned() + ", ");
    }
}

#[test]
fn a_long_padding_and_a_long_repetition_are_one_text() {
    let _core = Core::start();
    // SAFETY: live strings.
    unsafe {
        let line = rt_string_repeat(string("ab"), 1_000, HEAP);
        assert_eq!(text(line), "ab".repeat(1_000));
        assert_eq!(rt_string_length(rt_string_pad(line, 5_001, string("😀"), 1, HEAP)), 5_001);
        assert_eq!(rt_string_repeat(line, 1, HEAP), line);
    }
}

#[test]
fn integers_have_all_their_digits() {
    let _core = Core::start();
    // SAFETY: the memory of the core.
    unsafe {
        assert_eq!(text(rt_integer_to_string(i64::MIN, HEAP)), "-9223372036854775808");
        assert_eq!(text(rt_unsigned_to_string(u64::MAX, HEAP)), "18446744073709551615");
        assert_eq!(region_of(rt_integer_to_string(7, HEAP)), Region::ReadOnly);
    }
}

#[test]
fn texts_that_cannot_be_made_are_errors() {
    let _core = Core::with(4 << 20, GcParams::default());
    let mut request = std::pin::pin!(Arena::run(TaskKind::Request, async {
        let kept = Heap::root(live(string(&"a".repeat(1 << 20))));
        let half = kept.object().as_ptr();
        // SAFETY: each one throws inside a `catch`.
        unsafe {
            assert_eq!(code(|| rt_string_repeat(half, 4096, HEAP)), "ERR_STRING_TOO_LONG");
            assert_eq!(code(|| rt_string_repeat(half, i64::MAX, HEAP)), "ERR_REPEAT_COUNT");
            assert_eq!(code(|| rt_string_pad(half, i64::MAX, half, 0, HEAP)), "ERR_STRING_TOO_LONG");
            assert_eq!(code(|| rt_string_repeat(half, 64, HEAP)), "ERR_OUT_OF_MEMORY");
            let kept = Heap::root(live(rt_string_buffer_new(HEAP)));
            let buffer = kept.object().as_ptr();
            assert_eq!(code(|| (0..8).for_each(|_| rt_string_buffer_append(buffer, half))), "ERR_OUT_OF_MEMORY");
            let length = live(buffer).cast::<Array>().as_ref().length;
            assert!(length > 0 && length % (1 << 20) == 0, "the buffer keeps what it had: {length}");
        }
    }));
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    assert!(request.as_mut().poll(&mut context).is_ready());
}

/// 004 FR-016: what a loop builds is a string up to 127 bytes and an append buffer from 128 on.
#[test]
fn what_a_loop_builds_goes_to_a_buffer_when_it_is_long() {
    let _core = Core::start();
    let _arena = Arena::enter();
    // SAFETY: live strings of this core, and what the function gave of them.
    unsafe {
        for (to, region) in [(HEAP, Region::Heap), (ARENA, Region::Arena)] {
            for (length, expected) in [(126, kind::STRING), (127, kind::ARRAY), (128, kind::ARRAY)] {
                let start = "a".repeat(length);
                let held = rt_string_build(string(&start), string("b"), to);
                assert_eq!((header(live(held)).type_id(), region_of(held)), (expected, region), "{length}");
                assert_eq!(text(rt_string_built(held, to)), format!("{start}b"));
                let more = rt_string_build(held, string("\u{E9}"), to);
                assert_eq!(more == held, expected == kind::ARRAY, "a buffer stays the same one");
                let whole = rt_string_built(more, to);
                assert_eq!((text(whole), region_of(whole)), (format!("{start}b\u{E9}"), region));
                assert_eq!(rt_string_length(whole), i64::try_from(length + 2).expect("a length"));
            }
        }
        // Nothing appended, and the two halves of a pair on both sides of the change.
        let short = string("kept");
        assert_eq!(rt_string_built(short, HEAP), short);
        let lead = rt_string_slice(string("\u{1F600}"), 0, 1, HEAP);
        let trail = rt_string_slice(string("\u{1F600}"), 1, 2, HEAP);
        let start = "a".repeat(124);
        let held = rt_string_build(rt_string_build(string(&start), lead, HEAP), trail, HEAP);
        assert_eq!(text(rt_string_built(held, HEAP)), format!("{start}\u{1F600}"));
    }
}

/// 019 FR-004: the tables of Unicode are behind the entry points, which throw what the members throw.
#[test]
fn the_members_with_tables_give_their_text_or_throw() {
    let _core = Core::start();
    let _arena = Arena::enter();
    // SAFETY: live strings of this core.
    unsafe {
        for (to, region) in [(HEAP, Region::Heap), (ARENA, Region::Arena)] {
            let split = rt_string_normalize(string("\u{F1}"), string("NFD"), to);
            assert_eq!((text(split).as_str(), region_of(split)), ("n\u{303}", region));
            let upper = rt_string_to_locale_case(string("titles"), string("tr"), 1, to);
            assert_eq!((text(upper).as_str(), region_of(upper)), ("T\u{130}TLES", region));
            let lower = rt_string_to_locale_case(string("TITLES"), string(""), 0, to);
            assert_eq!(text(lower), "titles");
        }
        let plain = string("plain");
        assert_eq!(rt_string_normalize(plain, string("NFKC"), HEAP), plain, "the same string");
        assert_eq!(rt_string_normalize(plain, string("NFKC"), ARENA), plain, "a string of the heap is in no arena");
        let mut in_arena = rt_string_concat(plain, string("er text"), ARENA);
        in_arena = rt_string_normalize(in_arena, string("NFC"), HEAP);
        assert_eq!((text(in_arena).as_str(), region_of(in_arena)), ("plainer text", Region::Heap));
        assert_eq!(code(|| rt_string_normalize(plain, string("nfc"), HEAP)), "ERR_NORMAL_FORM");
        let tag = string("sr-Latn-RS");
        assert_eq!(rt_locale_checked(tag), tag);
        for wrong in ["", "es_ES", "\u{F1}"] {
            assert_eq!(code(|| rt_locale_checked(string(wrong))), "ERR_LOCALE", "{wrong}");
        }
    }
}

#[test]
fn the_functions_of_rt_text_use_the_tables_of_unicode() {
    let _core = Core::start();
    let _arena = Arena::enter();
    // SAFETY: live strings of this core.
    unsafe {
        for (to, region) in [(HEAP, Region::Heap), (ARENA, Region::Arena)] {
            let shown = |list: *mut u8| elements(list).into_iter().map(text).collect::<Vec<_>>();
            let graphemes = rt_text_segments(string("ae\u{301}"), 0, to);
            assert_eq!((shown(graphemes), region_of(graphemes)), (vec!["a".to_owned(), "e\u{301}".to_owned()], region));
            assert_eq!(shown(rt_text_segments(string("a b"), 1, to)), ["a", " ", "b"]);
            assert!(shown(rt_text_segments(string(""), 1, to)).is_empty());
            assert_eq!(shown(rt_text_segments(string("¿Sí? No."), 2, to)), ["¿Sí? ", "No."]);
            assert_eq!([rt_text_is_word(string("año")), rt_text_is_word(string(", "))], [1, 0]);
            let folded = rt_text_fold(string("Stra\u{DF}e"), to);
            assert_eq!((text(folded).as_str(), region_of(folded)), ("strasse", region));
            let unescaped = rt_text_unescape(string("a &lt; b"), to);
            assert_eq!((text(unescaped).as_str(), region_of(unescaped)), ("a < b", region));
            let titled = rt_text_title(string("istanbul"), string("tr"), to);
            assert_eq!((text(titled).as_str(), region_of(titled)), ("\u{130}stanbul", region));
        }
        assert_eq!(rt_text_width(string("a\u{65E5}")), 3);
        assert_eq!(["", "abc", "ae\u{301}\r\n"].map(|s| rt_text_graphemes(string(s))), [0, 3, 3]);
        assert_eq!(["a@b", "a"].map(|s| rt_text_has_format(string(s), string("email"))), [1, 0]);
    }
    assert_eq!(['_', 'a', 'A', '7', '\u{301}'].map(|c| rt_text_class(i64::from(u32::from(c)))), [0, 1, 2, 3, 4]);
    assert_eq!([-1, i64::MAX].map(|point| rt_text_class(point)), [0, 0]);
}
