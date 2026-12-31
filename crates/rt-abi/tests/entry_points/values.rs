//! The entry points of allocation, strings, numbers, `bigint`, promises and microtasks, called as
//! compiled code calls them.

use std::cell::RefCell;
use std::ptr::NonNull;

use crate::common::Core;
use crate::frames::caught;
use rt_abi::array::Array;
use rt_abi::bigint::{as_inline, inline};
use rt_abi::date_entry::{rt_date_now, rt_date_offset, rt_date_parse, rt_date_zone_name, set_clock};
use rt_abi::entry::{
    rt_alloc_arena, rt_alloc_array, rt_alloc_beside, rt_alloc_heap, rt_array_grow, rt_array_kept, rt_array_lock,
    rt_array_write_check, rt_await, rt_bigint_binary, rt_bigint_compare, rt_bigint_compare_number,
    rt_bigint_compare_string, rt_bigint_from_number, rt_bigint_from_string, rt_bigint_low, rt_bigint_to_number,
    rt_bigint_to_string, rt_bigint_unary, rt_microtask_enqueue, rt_number_to_string, rt_object_freeze,
    rt_object_is_frozen, rt_object_is_made, rt_promise_adopt, rt_promise_followers, rt_promise_new, rt_promise_reject,
    rt_promise_resolve, rt_string_compare, rt_string_concat, rt_string_from_utf8, rt_string_to_number,
    rt_string_utf16_index, rt_value_is_array, rt_write_barrier,
};
use rt_abi::error::ErrorObject;
use rt_abi::header::{Flags, Region};
use rt_abi::math_entry::{rt_math_clz32, rt_math_f16round, rt_math_random};
use rt_abi::microtasks;
use rt_abi::number_entry::{
    rt_number_parse_float, rt_number_parse_int, rt_number_to_exponential, rt_number_to_fixed, rt_number_to_precision,
};
use rt_abi::object::{header, kind};
use rt_abi::promise::{FLAG_ADOPTED, FLAG_HANDLED, Promise, PromiseState, VALUE_OFFSET};
use rt_abi::string::{FLAG_ASCII, FLAG_INDEX_BUILT, FLAG_LONE_SURROGATES, JsString};
use rt_abi::string_object::{Literal, StringObject, bytes};
use rt_abi::time_entry::{
    Clocks, rt_time_duration, rt_time_monotonic, rt_time_name, rt_time_now, rt_zone_count, rt_zone_cron, rt_zone_find,
    rt_zone_instant, rt_zone_name, rt_zone_next, rt_zone_offset, rt_zone_system, set_clocks, set_zones,
};
use rt_abi::uri_entry::{rt_string_uri_decode, rt_string_uri_encode};
use rt_gc::{Arena, CollectKind, GcParams, Heap, TaskKind, TypeInfo};

pub const HEAP: u8 = 0;
const ARENA: u8 = 1;
const NODE: u32 = 260;
/// `promise <i64>`, `promise <string>`, `promise <string | f64>` and `promise <void>`.
const PROMISE_I64: u32 = 261;
const PROMISE_STRING: u32 = 262;
const PROMISE_UNION: u32 = 263;
const PROMISE_VOID: u32 = 264;

fn start() -> Core {
    let core = Core::start();
    TypeInfo::register(NODE, 16, &[8]);
    TypeInfo::register(PROMISE_I64, 40, &[16, 24]);
    TypeInfo::register(PROMISE_STRING, 40, &[16, 24, 32]);
    TypeInfo::register(PROMISE_UNION, 48, &[16, 24, 0x28 | rt_gc::type_info::AMBIGUOUS]);
    TypeInfo::register(PROMISE_VOID, 32, &[16, 24]);
    core
}

fn live(pointer: *mut u8) -> NonNull<u8> {
    NonNull::new(pointer).expect("an object")
}

fn region(pointer: *mut u8) -> Region {
    // SAFETY: the tests ask about live objects.
    unsafe { header(live(pointer)) }.region()
}

pub fn string(text: &str, to: u8) -> *mut u8 {
    // SAFETY: the bytes of a text.
    unsafe { rt_string_from_utf8(text.as_ptr(), text.len(), to) }
}

fn string_fields(string: *mut u8) -> &'static StringObject {
    // SAFETY: a live string.
    unsafe { live(string).cast().as_ref() }
}

pub fn text(string: *mut u8) -> Vec<u8> {
    // SAFETY: a live string.
    unsafe { bytes(live(string)) }.to_vec()
}

fn array(pointer: *mut u8) -> &'static mut Array {
    // SAFETY: a live array, which one test at a time reads and writes.
    unsafe { live(pointer).cast().as_mut() }
}

fn promise(pointer: *mut u8) -> &'static Promise {
    // SAFETY: a live promise.
    unsafe { live(pointer).cast().as_ref() }
}

/// Fulfills a promise with `value`, which is of its type.
fn resolve<T: Copy>(promise: *mut u8, value: T) {
    // SAFETY: a live promise and a value of its type.
    unsafe { rt_promise_resolve(promise, (&raw const value).cast()) };
}

/// The `code` of the error `f` throws.
pub fn code<T>(mut f: impl FnMut() -> T) -> String {
    let error = caught(|| {
        f();
    })
    .expect("it throws")
    .cast::<ErrorObject>();
    // SAFETY: an error that was just thrown.
    String::from_utf8(text(unsafe { error.as_ref() }.code)).expect("UTF-8")
}

#[test]
fn objects_go_where_they_are_asked_to() {
    let _core = start();
    // SAFETY: registered types.
    unsafe {
        let in_heap = rt_alloc_heap(NODE, 16);
        assert_eq!((region(in_heap), header(live(in_heap)).type_id()), (Region::Heap, NODE));
        assert_eq!(region(rt_alloc_arena(NODE, 16)), Region::Heap, "without an arena");
        let _arena = Arena::enter();
        assert_eq!(region(rt_alloc_arena(NODE, 16)), Region::Arena);
        assert_eq!(region(rt_alloc_beside(NODE, 16, rt_alloc_arena(NODE, 16))), Region::Arena);
        assert_eq!(region(rt_alloc_beside(NODE, 16, rt_alloc_heap(NODE, 16))), Region::Heap);
        assert_eq!(region(rt_alloc_beside(NODE, 16, std::ptr::null_mut())), Region::Heap);
        rt_abi::stack::use_thread_stack();
        let mut frame = [0_u64; 2];
        let in_frame = (&raw mut frame).cast::<u8>();
        assert_eq!(region(rt_alloc_beside(NODE, 16, in_frame)), Region::Arena, "its fields may point to the arena");
        assert_eq!(region(rt_alloc_heap(NODE, 16)), Region::Heap);
    }
}

#[test]
fn a_locked_array_refuses_writes_after_a_collection_and_is_not_frozen() {
    let _core = start();
    // SAFETY: a registered type.
    unsafe {
        let array = rt_alloc_heap(NODE, 16);
        let _array = Heap::root(live(array));
        assert_eq!(rt_array_write_check(array), array);
        rt_array_lock(array);
        Heap::collect(CollectKind::Major);
        assert!(caught(|| _ = rt_array_write_check(array)).is_some());
        assert_eq!((rt_object_is_frozen(array), header(live(array)).type_id()), (0, NODE));
    }
}

#[test]
fn a_frozen_object_stays_so_after_a_collection() {
    static NONE: Literal<0> = Literal::ascii(b"");
    let _core = start();
    // SAFETY: registered types, and an object in read-only memory that nothing writes.
    unsafe {
        let _arena = Arena::enter();
        for made in [rt_alloc_heap(NODE, 16), rt_alloc_arena(NODE, 16)] {
            assert_eq!(rt_object_is_frozen(made), 0);
            rt_object_freeze(made);
            assert_eq!(rt_object_is_frozen(made), 1);
        }
        let kept = rt_alloc_heap(NODE, 16);
        let _kept = Heap::root(live(kept));
        rt_object_freeze(kept);
        Heap::collect(CollectKind::Major);
        assert_eq!((rt_object_is_frozen(kept), header(live(kept)).type_id()), (1, NODE));
        rt_object_freeze(NONE.object());
        assert_eq!(rt_object_is_frozen(NONE.object()), 1);
    }
}

#[test]
fn arrays_grow_and_keep_their_elements() {
    let _core = start();
    for to in [HEAP, ARENA] {
        let _arena = Arena::enter();
        // SAFETY: an array of `i32`, read and written inside its capacity.
        unsafe {
            let object = rt_alloc_array(kind::ARRAY, kind::RAW, 4, 0, to);
            let _kept = (to == HEAP).then(|| Heap::root(live(object)));
            assert!(array(object).elements.is_null() && array(object).buffer().is_none());
            assert_eq!((rt_value_is_array(object), rt_value_is_array(string("text", to))), (1, 0));
            assert_eq!((rt_object_is_made(object), rt_object_is_made(string("text", to))), (0, 0));
            let mut capacities = Vec::new();
            for i in 0..100_i32 {
                let list = array(object);
                if list.length == list.capacity {
                    rt_array_grow(object, kind::RAW, 4, list.length + 1);
                    capacities.push(array(object).capacity);
                }
                let list = array(object);
                list.elements.cast::<std::ffi::c_void>().cast::<i32>().add(usize::try_from(i).expect("i")).write(i);
                list.length += 1;
            }
            assert_eq!(capacities, [4, 8, 16, 32, 64, 128]);
            Heap::collect(CollectKind::Major);
            let list = array(object);
            let elements = std::slice::from_raw_parts(list.elements.cast::<std::ffi::c_void>().cast::<i32>(), 100);
            assert!(elements.iter().copied().eq(0..100));
            let buffer = list.buffer().expect("a buffer").as_ptr();
            assert_eq!(((*buffer).header.region(), (*buffer).elem_type, (*buffer).elem_size), (region(object), 1, 4));
            rt_array_grow(object, kind::RAW, 4, 10);
            assert_eq!(array(object).capacity, 128, "it never shrinks");
        }
    }
}

#[test]
fn an_array_keeps_its_objects_alive_as_it_grows() {
    let _core = Core::with(64 << 20, GcParams { stress: true, ..GcParams::default() });
    // SAFETY: an array of strings, written inside its capacity with the barrier.
    unsafe {
        let object = rt_alloc_array(kind::ARRAY, kind::POINTER, 8, 1, HEAP);
        let _kept = Heap::root(live(object));
        for i in 0..40 {
            let element = Heap::root(live(string(&format!("element {i}"), HEAP)));
            if array(object).length == array(object).capacity {
                rt_array_grow(object, kind::POINTER, 8, i + 1);
            }
            let slot = array(object).elements.cast::<std::ffi::c_void>().cast::<*mut u8>();
            let slot = slot.add(usize::try_from(i).expect("i"));
            rt_write_barrier(object, slot, element.object().as_ptr());
            slot.write(element.object().as_ptr());
            array(object).length += 1;
        }
        let slots = array(object).elements.cast::<std::ffi::c_void>().cast::<*mut u8>();
        for i in 0..40 {
            assert_eq!(text(slots.add(i).read()), format!("element {i}").as_bytes());
        }
    }
}

#[test]
fn an_array_of_an_outer_arena_does_not_grow_into_the_inner_one() {
    let _core = start();
    let _request = Arena::enter();
    // SAFETY: arrays of `i64`.
    unsafe {
        let outer = rt_alloc_array(kind::ARRAY, kind::RAW, 8, 1, ARENA);
        let message = Arena::enter();
        rt_array_grow(outer, kind::RAW, 8, 2);
        let buffer = array(outer).buffer().expect("a buffer").cast::<u8>().as_ptr();
        assert_eq!(region(buffer), Region::Heap, "the arena of the message ends before the array");
        drop(message);
        Heap::collect(CollectKind::Major);
        assert_eq!(Heap::stats().live_bytes, 48);
    }
}

#[test]
fn an_array_that_is_kept_leaves_the_arena() {
    let _core = start();
    // SAFETY: arrays of `i64` and of strings, with their elements in the heap.
    unsafe {
        let old = rt_alloc_array(kind::ARRAY, kind::RAW, 8, 1, HEAP);
        assert_eq!(rt_array_kept(old), old, "it is in the heap");
        let request = Arena::enter();
        let empty = rt_array_kept(rt_alloc_array(kind::ARRAY, kind::POINTER, 8, 0, ARENA));
        assert_eq!((region(empty), array(empty).length, array(empty).capacity), (Region::Heap, 0, 0));
        let given = rt_alloc_array(kind::ARRAY, kind::POINTER, 8, 4, ARENA);
        let list = array(given);
        let slots = list.elements.cast::<std::ffi::c_void>().cast::<*mut u8>();
        slots.write(string("first", HEAP));
        slots.add(1).write(string("second", HEAP));
        list.length = 2;
        let kept = rt_array_kept(given);
        drop(request);
        let _alive = Heap::root(NonNull::new(kept).expect("an array"));
        Heap::collect(CollectKind::Major);
        assert_eq!((region(kept), array(kept).length, array(kept).capacity), (Region::Heap, 2, 2));
        let slots = array(kept).elements.cast::<std::ffi::c_void>().cast::<*mut u8>();
        assert_eq!([text(slots.read()), text(slots.add(1).read())], [&b"first"[..], b"second"]);
    }
}

#[test]
fn memory_that_runs_out_in_a_request_is_an_error() {
    let _core = Core::with(2 << 20, GcParams::default());
    let mut request = std::pin::pin!(Arena::run(TaskKind::Request, async {
        // SAFETY: each one throws inside a `catch`.
        unsafe {
            let array = rt_alloc_array(kind::ARRAY, kind::RAW, 8, 0, HEAP);
            let word = inline(1).expect("inline");
            let empty = string("", HEAP);
            for failure in [
                code(|| rt_alloc_heap(kind::RAW, 4 << 20)),
                code(|| rt_alloc_arena(kind::RAW, 4 << 20)),
                code(|| rt_alloc_array(kind::ARRAY, kind::RAW, 8, i64::MAX, HEAP)),
                code(|| rt_alloc_array(kind::ARRAY, kind::RAW, 8, -1, ARENA)),
                code(|| rt_array_grow(array, kind::RAW, 8, 1 << 20)),
                code(|| rt_string_concat(string(&"a".repeat(1 << 20), ARENA), empty, HEAP)),
            ] {
                assert_eq!(failure, "ERR_OUT_OF_MEMORY");
            }
            assert_eq!(rt_bigint_compare(word, word), 0);
        }
    }));
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    assert!(request.as_mut().poll(&mut context).is_ready());
}

#[test]
fn a_store_marks_the_card_of_an_old_object() {
    let _core = start();
    // SAFETY: nodes with one pointer at byte 8.
    unsafe {
        let old = Heap::root(live(rt_alloc_heap(NODE, 16)));
        Heap::collect(CollectKind::Minor);
        let young = rt_alloc_heap(NODE, 16);
        let field = old.object().cast::<*mut u8>().add(1).as_ptr();
        rt_write_barrier(old.object().as_ptr(), field, young);
        field.write(young);
        rt_write_barrier(std::ptr::null_mut(), field, young);
        Heap::collect(CollectKind::Minor);
        assert!(header(live(young)).has(Flags::OLD | Flags::MARK));
    }
}

/// Texts of every width, with pairs at the marks of the index, and a lone surrogate.
fn samples() -> Vec<JsString> {
    let mut samples: Vec<JsString> = ["", "a", "ascii only", "é", "日本語", "a😀b", "\u{FFFF}"]
        .iter()
        .map(|text| text.parse().expect("a string"))
        .collect();
    samples.push("x😀é".repeat(50).parse().expect("a string"));
    samples.push(format!("{}😀{}", "y".repeat(63), "z".repeat(200)).parse().expect("a string"));
    samples.push(JsString::from_utf16(&[0x61, 0xD83D]).expect("a string"));
    samples.push(JsString::from_utf16(&[0xDE00, 0x62]).expect("a string"));
    samples
}

/// The string object of a [`JsString`].
fn object_of(sample: &JsString, to: u8) -> *mut u8 {
    let made = rt_abi::string_object::from_units(&sample.utf16_units().collect::<Vec<_>>(), rt_abi::alloc::region(to));
    made.expect("a string").as_ptr()
}

#[test]
fn strings_have_the_fields_of_their_text() {
    let _core = start();
    for sample in samples() {
        let object = object_of(&sample, HEAP);
        let fields = string_fields(object);
        assert_eq!((fields.byte_length, fields.utf16_length), (sample.byte_len(), sample.len()));
        assert_eq!((fields.flags, fields.hash, fields.index.is_null()), (sample.flags(), 0, true));
        assert_eq!(text(object), sample.as_wtf8());
    }
    // SAFETY: an empty text at no address, and bytes that are not UTF-8.
    unsafe {
        assert_eq!(text(rt_string_from_utf8(std::ptr::null(), 0, HEAP)), b"");
        let wrong = b"ab\xFFcd";
        assert_eq!(code(|| rt_string_from_utf8(wrong.as_ptr(), 5, HEAP)), "ERR_ENCODING_INVALID_DATA");
    }
}

#[test]
fn concatenation_and_order_are_those_of_the_text() {
    let _core = start();
    let samples = samples();
    for a in &samples {
        for b in &samples {
            let (x, y) = (object_of(a, HEAP), object_of(b, HEAP));
            // SAFETY: live strings.
            unsafe {
                let joined = rt_string_concat(x, y, HEAP);
                let expected = a.concat(b).expect("a string");
                assert_eq!(text(joined), expected.as_wtf8());
                let fields = string_fields(joined);
                assert_eq!((fields.utf16_length, fields.flags), (expected.len(), expected.flags()));
                assert_eq!(rt_string_compare(x, y), a.compare(b) as i32);
            }
        }
    }
}

#[test]
fn an_empty_operand_gives_the_other_string_when_it_lives_long_enough() {
    static LITERAL: Literal<3> = Literal::ascii(b"abc");
    let _core = start();
    let _arena = Arena::enter();
    let (empty, in_arena, in_heap) = (string("", ARENA), string("abc", ARENA), string("abc", HEAP));
    // SAFETY: live strings.
    unsafe {
        for (a, b, to, same) in [
            (in_arena, empty, ARENA, in_arena),
            (empty, in_arena, ARENA, in_arena),
            (in_heap, empty, HEAP, in_heap),
            (in_heap, empty, ARENA, in_heap),
            (LITERAL.object(), empty, HEAP, LITERAL.object()),
        ] {
            assert_eq!(rt_string_concat(a, b, to), same);
        }
        let copy = rt_string_concat(in_arena, empty, HEAP);
        assert_eq!((region(copy), text(copy)), (Region::Heap, b"abc".to_vec()));
    }
    assert_eq!(string_fields(LITERAL.object()).hash, "abc".parse::<JsString>().expect("a string").hash());
}

#[test]
fn a_utf16_index_finds_the_byte_of_each_unit() {
    let _core = start();
    for sample in samples() {
        let arena = Arena::enter();
        for to in [HEAP, ARENA] {
            let object = object_of(&sample, to);
            for unit in -1..=i64::from(sample.len()) + 1 {
                let expected = u32::try_from(unit).ok().and_then(|unit| sample.byte_offset(unit));
                // SAFETY: a live string.
                assert_eq!(unsafe { rt_string_utf16_index(object, unit) }, expected.map_or(-1, i64::from), "{unit}");
            }
            let fields = string_fields(object);
            let indexed = !sample.is_ascii() && sample.len() > 64;
            assert_eq!((!fields.index.is_null(), fields.flags & FLAG_INDEX_BUILT != 0), (indexed, indexed));
            if indexed {
                assert_eq!(region(fields.index), Region::Heap);
                let _kept = (to == HEAP).then(|| Heap::root(live(object)));
                Heap::collect(CollectKind::Major);
                // SAFETY: a live string, whose index the string or its arena keeps.
                let found = unsafe { rt_string_utf16_index(object, 64) };
                assert_eq!(found, i64::from(sample.byte_offset(64).expect("64")));
            }
        }
        drop(arena);
    }
}

#[test]
fn a_string_without_room_for_its_index_is_walked() {
    let _core = Core::with(1 << 20, GcParams::default());
    let sample: JsString = "é".repeat(100).parse().expect("a string");
    let _arena = Arena::enter();
    let object = object_of(&sample, ARENA);
    // SAFETY: a live string.
    assert_eq!(unsafe { rt_string_utf16_index(object, 70) }, 140);
    assert!(string_fields(object).index.is_null());
}

#[test]
fn numbers_and_strings_convert() {
    let _core = start();
    // SAFETY: live strings; the last one throws inside a `catch`.
    unsafe {
        for (value, radix, expected) in [(0.1, 10, "0.1"), (255.0, 16, "ff"), (f64::NAN, 2, "NaN"), (-0.0, 10, "0")] {
            assert_eq!(text(rt_number_to_string(value, radix, HEAP)), expected.as_bytes());
        }
        assert_eq!(code(|| rt_number_to_string(1.0, 37, HEAP)), "ERR_RADIX");
        for (source, expected) in [(" 12.5 ", 12.5), ("", 0.0), ("0x1F", 31.0), ("-Infinity", f64::NEG_INFINITY)] {
            assert_eq!(rt_string_to_number(string(source, HEAP)).to_bits(), f64::to_bits(expected));
        }
        assert!(rt_string_to_number(string("12n", HEAP)).is_nan());
        let lone = object_of(&JsString::from_utf16(&[0x31, 0xD800]).expect("a string"), HEAP);
        assert_eq!(string_fields(lone).flags & (FLAG_ASCII | FLAG_LONE_SURROGATES), FLAG_LONE_SURROGATES);
        assert!(rt_string_to_number(lone).is_nan());
    }
}

#[test]
fn numbers_have_their_formats_and_are_read_from_a_text() {
    let _core = start();
    // SAFETY: live strings; the failures throw inside a `catch`.
    unsafe {
        let formats = [
            (rt_number_to_exponential(12345.0, 2, HEAP), "1.23e+4"),
            (rt_number_to_exponential(12345.0, -1, HEAP), "1.2345e+4"),
            (rt_number_to_exponential(f64::INFINITY, 101, HEAP), "Infinity"),
            (rt_number_to_fixed(2.5, 0, HEAP), "3"),
            (rt_number_to_precision(0.00015, 3, HEAP), "0.000150"),
            (rt_number_to_precision(f64::NAN, 0, HEAP), "NaN"),
        ];
        for (made, expected) in formats {
            assert_eq!(text(made), expected.as_bytes());
        }
        assert_eq!(code(|| rt_number_to_exponential(1.0, 101, HEAP)), "ERR_DIGITS");
        assert_eq!([-1, 101].map(|digits| code(|| rt_number_to_fixed(1.0, digits, HEAP))), ["ERR_DIGITS"; 2]);
        assert_eq!([-1, 0, 101].map(|digits| code(|| rt_number_to_precision(1.0, digits, HEAP))), ["ERR_DIGITS"; 3]);
        assert_eq!(rt_number_parse_float(string("  -.5e1x", HEAP)).to_bits(), f64::to_bits(-5.0));
        assert_eq!(rt_number_parse_int(string("0x1Fz", HEAP), 0).to_bits(), f64::to_bits(31.0));
        assert!(rt_number_parse_int(string("9", HEAP), 8).is_nan());
        // What follows a lone surrogate is no part of the number.
        let lone = object_of(&JsString::from_utf16(&[0x31, 0xD800, 0x32]).expect("a string"), HEAP);
        assert_eq!(rt_number_parse_float(lone).to_bits(), f64::to_bits(1.0));
    }
}

#[test]
fn uris_have_the_escapes_of_their_bytes() {
    let _core = start();
    // SAFETY: live strings; a failure throws inside a `catch`.
    let encode = |s: *mut u8, component| unsafe { rt_string_uri_encode(s, component, HEAP) };
    // SAFETY: as above.
    let decode = |s: *mut u8, component| unsafe { rt_string_uri_decode(s, component, HEAP) };
    let new = |s: &str| string(s, HEAP);
    assert_eq!(text(encode(new("a/ñ 😀~"), 1)), b"a%2F%C3%B1%20%F0%9F%98%80~");
    assert_eq!(text(encode(new("a/ñ#"), 0)), b"a/%C3%B1#");
    assert_eq!(text(decode(new("a%2f%C3%B1%20%f0%9F%98%80"), 1)), "a/ñ 😀".as_bytes());
    assert_eq!(text(decode(new("%2f%23%41"), 0)), b"%2f%23A");
    // Without its digits, with a byte that starts nothing, cut short, too long, a surrogate and past the last character.
    for malformed in ["%", "%4", "%zz", "%80", "%C3", "%C3x", "%C3%41", "%C0%80", "%ED%A0%80", "%F4%90%80%80", "%FF"] {
        assert_eq!(code(|| decode(new(malformed), 1)), "ERR_URI", "{malformed}");
    }
    let lone = object_of(&JsString::from_utf16(&[0x61, 0xD800]).expect("a string"), HEAP);
    assert_eq!(code(|| encode(lone, 1)), "ERR_URI");
    assert_eq!(text(decode(lone, 1)), text(lone));
}

#[test]
fn the_functions_of_math_that_are_not_of_libm() {
    // Past the largest number of 16 bits, ties between two of them, and below the least one.
    let near = 1.0 + f64::EPSILON;
    for (x, expected) in [
        (65_519.99, 65_504.0),
        (65_520.0, f64::INFINITY),
        (-1e300, f64::NEG_INFINITY),
        (2_049.0, 2_048.0),
        (2_051.0, 2_052.0),
        (2.0_f64.powi(-25), 0.0),
        (2.0_f64.powi(-25) * near, 2.0_f64.powi(-24)),
        (-0.0, -0.0),
    ] {
        assert_eq!(rt_math_f16round(x).to_bits(), f64::to_bits(expected), "{x}");
    }
    assert!(rt_math_f16round(f64::NAN).is_nan());
    assert_eq!([0.0, 1.0, -1.0, 0.5, 4_294_967_296.0].map(|x| rt_math_clz32(x)), [32, 31, 0, 32, 32]);
    let numbers: Vec<f64> = (0..1000).map(|_| rt_math_random()).collect();
    assert!(numbers.iter().all(|x| (0.0..1.0).contains(x)));
    let mean = numbers.iter().sum::<f64>() / 1000.0;
    assert!((0.4..0.6).contains(&mean), "{mean}");
    let other = std::thread::spawn(|| rt_math_random()).join().expect("a number");
    assert!(numbers.iter().all(|x| x.to_bits() != other.to_bits()));
}

#[test]
fn a_bigint_comes_from_a_number_or_a_text_and_gives_a_number() {
    let _core = start();
    // SAFETY: values and texts the runtime made.
    unsafe {
        assert_eq!(as_inline(rt_bigint_from_number(-0.0, HEAP)), Some(0));
        assert_eq!(text(unsafe_digits(rt_bigint_from_number(2f64.powi(70), HEAP), 10)), b"1180591620717411303424");
        for wrong in [1.5, f64::NAN, f64::NEG_INFINITY] {
            assert_eq!(code(|| rt_bigint_from_number(wrong, HEAP)), "ERR_NOT_INTEGER");
        }
        let read = |text: &str| rt_bigint_from_string(string(text, HEAP), HEAP);
        assert_eq!([" -12 ", "", "0xff", "+7"].map(|text| as_inline(read(text))), [-12, 0, 255, 7].map(Some));
        for wrong in ["1.5", "1n", "-0x1", "1_0", "x"] {
            assert_eq!(code(|| read(wrong)), "ERR_BIGINT_SYNTAX", "{wrong}");
        }
        assert_eq!(code(|| read(&"9".repeat(400_000))), "ERR_BIGINT_RANGE");
        assert_eq!(code(|| read(&("9".repeat(400_000) + "x"))), "ERR_BIGINT_SYNTAX");
        assert_eq!(as_inline(read(&("0".repeat(400_000) + "5"))), Some(5));
        let large = read("9007199254740993");
        assert_eq!(rt_bigint_to_number(large).to_bits(), 9_007_199_254_740_992f64.to_bits());
        let order = |number| rt_bigint_compare_number(large, number);
        let orders = [order(9_007_199_254_740_992.0), order(f64::INFINITY)];
        assert_eq!(orders.map(f64::to_bits), [1f64, -1f64].map(f64::to_bits));
        assert_eq!(rt_bigint_compare_number(read("3"), 3.0).to_bits(), 0f64.to_bits());
        assert!(order(f64::NAN).is_nan());
        let order = |text: &str| rt_bigint_compare_string(large, string(text, HEAP));
        let orders = [order(" 9007199254740992\n"), order("0x20000000000001"), order("9007199254740994"), order("")];
        assert_eq!(orders.map(f64::to_bits), [1f64, 0.0, -1.0, 1.0].map(f64::to_bits));
        let endless = "9".repeat(400_000);
        assert_eq!([order(&endless), order(&format!("-{endless}"))].map(f64::to_bits), [-1f64, 1.0].map(f64::to_bits));
        assert!(order("1.5").is_nan() && order("x").is_nan());
        for op in [2, 3] {
            assert_eq!(code(|| rt_bigint_unary(op, 1 << 53, large, HEAP)), "ERR_BIGINT_RANGE");
        }
    }
}

#[test]
fn the_low_bits_of_a_bigint_are_in_twos_complement() {
    let _core = start();
    // SAFETY: values and texts the runtime made.
    let low = |digits: &str| unsafe { rt_bigint_low(rt_bigint_from_string(string(digits, HEAP), HEAP)) };
    assert_eq!([low("0"), low("-1"), low("5")], [0, -1, 5]);
    assert_eq!([low("9223372036854775808"), low("-9223372036854775809")], [i64::MIN, i64::MAX]);
    assert_eq!([low("18446744073709551617"), low("-36893488147419103235")], [1, -3]);
}

#[test]
fn bigint_operations_allocate_their_limbs() {
    let _core = start();
    let small = |v| inline(v).expect("inline");
    let digits = |word| text(unsafe_digits(word, 10));
    // SAFETY: words made here; the failures throw inside a `catch`.
    unsafe {
        let large = rt_bigint_binary(5, small(2), small(100), HEAP);
        assert_eq!(digits(large), b"1267650600228229401496703205376");
        let kept = Heap::root(live(std::ptr::with_exposed_provenance_mut(usize::try_from(large).expect("64 bits"))));
        Heap::collect(CollectKind::Major);
        assert_eq!(
            digits(rt_bigint_binary(4, large, small(1_000_007), HEAP)),
            (2_i128.pow(100) % 1_000_007).to_string().as_bytes()
        );
        assert_eq!(as_inline(rt_bigint_binary(1, large, large, HEAP)), Some(0));
        assert_eq!((rt_bigint_compare(large, small(1)), rt_bigint_compare(small(1), large)), (1, -1));
        assert_eq!([0, 1].map(|op| as_inline(rt_bigint_unary(op, 0, small(5), HEAP))), [Some(-5), Some(-6)]);
        assert_eq!([2, 3].map(|op| as_inline(rt_bigint_unary(op, 8, small(-1), HEAP))), [Some(-1), Some(255)]);
        assert_eq!(text(unsafe_digits(large, 16)), b"10000000000000000000000000");
        assert_eq!(code(|| rt_bigint_binary(3, large, small(0), HEAP)), "ERR_DIV_ZERO");
        assert_eq!(code(|| rt_bigint_binary(9, large, large, HEAP)), "ERR_BIGINT_RANGE");
        assert_eq!(code(|| rt_bigint_to_string(large, 1, HEAP)), "ERR_RADIX");
        drop(kept);
    }
}

fn unsafe_digits(word: u64, radix: u32) -> *mut u8 {
    // SAFETY: a word of the test that calls it.
    unsafe { rt_bigint_to_string(word, radix, HEAP) }
}

thread_local! {
    static LOG: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}

fn log() -> Vec<u64> {
    LOG.with_borrow_mut(std::mem::take)
}

/// A state struct with its number at byte 8, without pointers.
fn state(number: u64, to: u8) -> *mut u8 {
    // SAFETY: a new object of 16 bytes.
    unsafe {
        let object = if to == ARENA { rt_alloc_arena(kind::RAW, 16) } else { rt_alloc_heap(kind::RAW, 16) };
        live(object).cast::<u64>().add(1).write(number);
        object
    }
}

extern "C-unwind" fn resume(state: *mut u8) {
    // SAFETY: a state of `state`.
    LOG.with_borrow_mut(|log| log.push(unsafe { live(state).cast::<u64>().add(1).read() }));
}

/// Logs, and queues another one.
extern "C-unwind" fn resume_twice(first: *mut u8) {
    resume(first);
    // SAFETY: a new state.
    unsafe { rt_microtask_enqueue(resume, state(100, HEAP)) };
}

#[test]
fn microtasks_run_in_order_with_those_they_queue() {
    let _core = start();
    // SAFETY: states that `resume` takes, or null for a function that takes nothing.
    unsafe {
        rt_microtask_enqueue(resume_twice, state(1, HEAP));
        rt_microtask_enqueue(resume, state(2, HEAP));
    }
    Heap::collect(CollectKind::Major);
    assert_eq!(Heap::stats().live_bytes, 32, "the queue keeps its states");
    assert_eq!((microtasks::run(), log()), (3, vec![1, 2, 100]));
    assert_eq!((microtasks::run(), log()), (0, vec![]));
}

#[test]
fn a_promise_resumes_what_waits_in_order() {
    let _core = start();
    // SAFETY: promises of `i64` and their states.
    unsafe {
        let object = rt_promise_new(PROMISE_I64, HEAP);
        let _kept = Heap::root(live(object));
        assert_eq!((promise(object).state, promise(object).flags), (PromiseState::Pending, 0));
        for number in 1..=3 {
            rt_await(state(number, HEAP), object, resume);
        }
        assert_eq!(promise(object).flags, FLAG_HANDLED);
        Heap::collect(CollectKind::Major);
        assert_eq!((microtasks::run(), log()), (0, vec![]));
        resolve(object, 42_i64);
        resolve(object, 43_i64);
        rt_promise_reject(object, state(0, HEAP));
        assert_eq!((promise(object).state, promise(object).reason.is_null()), (PromiseState::Fulfilled, true));
        assert_eq!(live(object).byte_add(VALUE_OFFSET).cast::<i64>().read(), 42, "it settles once");
        assert_eq!(log(), [], "never before the microtasks run");
        assert_eq!((microtasks::run(), log()), (3, vec![1, 2, 3]));
        rt_await(state(4, HEAP), object, resume);
        assert_eq!((microtasks::run(), log()), (1, vec![4]), "also when it was settled before");
    }
}

/// Logs, and says whether what it allocates goes to the arena of its state.
extern "C-unwind" fn resume_beside(own: *mut u8) {
    resume(own);
    assert!(Arena::current_holds(own));
}

#[test]
fn a_promise_of_the_heap_resumes_the_states_whose_arena_goes_on() {
    let _core = start();
    // SAFETY: a promise of `i64` and states, those of the arenas used only while these last.
    unsafe {
        let object = rt_promise_new(PROMISE_I64, HEAP);
        let _kept = Heap::root(live(object));
        let ended = Arena::enter();
        rt_await(state(1, ARENA), object, resume);
        rt_await(state(2, HEAP), object, resume);
        drop(ended);
        let request = Arena::enter();
        rt_await(state(3, ARENA), object, resume_beside);
        let message = Arena::enter();
        Heap::collect(CollectKind::Major);
        resolve(object, 42_i64);
        assert_eq!((microtasks::run(), log()), (2, vec![2, 3]));
        rt_microtask_enqueue(resume, state(4, ARENA));
        drop(message);
        assert_eq!((microtasks::run(), log()), (0, vec![]), "its arena ended before the microtask");
        drop(request);
    }
}

#[test]
fn a_rejected_promise_keeps_its_error() {
    let _core = start();
    // SAFETY: a promise without value, its state and an error.
    unsafe {
        let object = rt_promise_new(PROMISE_VOID, HEAP);
        let _kept = Heap::root(live(object));
        rt_await(state(5, HEAP), object, resume);
        let error = rt_abi::error::new_error(rt_abi::error::ErrorClass::Type, "ERR_TEST", "no").expect("memory");
        rt_promise_reject(object, error.as_ptr());
        rt_promise_resolve(object, std::ptr::null());
        Heap::collect(CollectKind::Major);
        assert_eq!((promise(object).state, promise(object).reason), (PromiseState::Rejected, error.as_ptr()));
        assert_eq!((microtasks::run(), log()), (1, vec![5]));
        let nothing = rt_promise_new(PROMISE_VOID, HEAP);
        rt_promise_resolve(nothing, std::ptr::null());
        assert_eq!(promise(nothing).state, PromiseState::Fulfilled);
    }
}

#[test]
fn a_promise_of_an_object_with_a_then_keeps_what_follows_it() {
    let _core = start();
    // SAFETY: promises of `i64` and without value, and two states as their lists.
    unsafe {
        let object = rt_promise_new(PROMISE_I64, HEAP);
        let _kept = Heap::root(live(object));
        assert!(rt_promise_followers(object).is_null(), "it stands for no object");
        let list = state(1, HEAP);
        rt_promise_adopt(object, list);
        Heap::collect(CollectKind::Major);
        assert_eq!((promise(object).flags, rt_promise_followers(object)), (FLAG_ADOPTED, list));
        assert_eq!(promise(object).flags, FLAG_ADOPTED | FLAG_HANDLED);
        resolve(object, 42_i64);
        assert!(rt_promise_followers(object).is_null() && promise(object).reason.is_null());
        let refused = rt_promise_new(PROMISE_VOID, HEAP);
        let _kept = Heap::root(live(refused));
        rt_promise_adopt(refused, state(2, HEAP));
        let _ = rt_promise_followers(refused);
        let error = rt_abi::error::new_error(rt_abi::error::ErrorClass::Type, "ERR_TEST", "no").expect("memory");
        rt_promise_reject(refused, error.as_ptr());
        assert_eq!((promise(refused).reason, rt_promise_followers(refused).is_null()), (error.as_ptr(), true));
    }
}

thread_local! {
    static UNHANDLED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn report(rejection: &rt_abi::rejection::Rejection) {
    // A report that allocates may move the collector forward: the errors still to report stay.
    Heap::collect(CollectKind::Major);
    UNHANDLED.with_borrow_mut(|all| all.push(rejection.text()));
}

/// A promise rejected with an error of this message.
fn rejected(message: &str, to: u8) -> *mut u8 {
    // SAFETY: a new promise without value and a new error; the promise is a root while the error is made.
    unsafe {
        let object = rt_promise_new(PROMISE_VOID, to);
        let _kept = Heap::root(live(object));
        let error = rt_abi::error::new_error(rt_abi::error::ErrorClass::Type, "ERR_TEST", message).expect("memory");
        rt_promise_reject(object, error.as_ptr());
        object
    }
}

/// Awaits the promise that is the state.
extern "C-unwind" fn handle(object: *mut u8) {
    // SAFETY: the state is a live promise.
    unsafe { rt_await(std::ptr::null_mut(), object, ignore) };
}

extern "C-unwind" fn ignore(_: *mut u8) {}

#[test]
fn a_rejection_that_nothing_handles_is_reported_once() {
    static REPORT: std::sync::Once = std::sync::Once::new();
    REPORT.call_once(|| rt_abi::rejection::set_report(report));
    let _core = start();
    let unhandled = || UNHANDLED.with_borrow_mut(std::mem::take);
    rejected("first", HEAP);
    rejected("", HEAP);
    let late = rejected("handled in a microtask", HEAP);
    // SAFETY: the state is the promise, which `handle` awaits.
    unsafe { rt_microtask_enqueue(handle, late) };
    // SAFETY: a live promise.
    unsafe { rt_await(std::ptr::null_mut(), rejected("handled at once", HEAP), ignore) };
    Heap::collect(CollectKind::Major);
    assert_eq!(unhandled(), Vec::<String>::new(), "a handler may still come");
    microtasks::run();
    assert_eq!(unhandled(), ["TypeError: first", "TypeError"]);
    microtasks::run();
    assert_eq!((rt_abi::rejection::check(), unhandled()), (0, Vec::new()));
    let arena = Arena::enter();
    rejected("of a request", ARENA);
    assert_eq!((rt_abi::rejection::check(), unhandled()), (1, vec!["TypeError: of a request".to_owned()]));
    drop(arena);
    Heap::collect(CollectKind::Major);
}

#[test]
fn a_core_that_stops_forgets_its_rejections() {
    let core = start();
    rejected("late", HEAP);
    drop(core);
    let _core = start();
    assert_eq!(rt_abi::rejection::check(), 0);
}

#[test]
fn a_promise_keeps_its_value_alive() {
    let _core = start();
    // SAFETY: promises of a string and of a union, with values of their types.
    unsafe {
        let of_string = Heap::root(live(rt_promise_new(PROMISE_STRING, HEAP)));
        let of_union = Heap::root(live(rt_promise_new(PROMISE_UNION, HEAP)));
        Heap::collect(CollectKind::Minor);
        let (first, second) = (string("first", HEAP), string("second", HEAP));
        rt_promise_resolve(of_string.object().as_ptr(), (&raw const first).cast());
        resolve(of_union.object().as_ptr(), (0_u64, second));
        Heap::collect(CollectKind::Minor);
        assert!([first, second].iter().all(|s| header(live(*s)).has(Flags::OLD | Flags::MARK)));
        let number = Heap::root(live(rt_promise_new(PROMISE_UNION, HEAP)));
        resolve(number.object().as_ptr(), (1_u64, 0.5_f64));
        assert_eq!(number.object().byte_add(40).cast::<f64>().read().to_bits(), 0.5_f64.to_bits());
    }
}

#[test]
fn a_promise_of_a_request_lives_in_its_arena() {
    let _core = start();
    let _arena = Arena::enter();
    // SAFETY: a promise and a state of the arena.
    unsafe {
        let object = rt_promise_new(PROMISE_I64, ARENA);
        rt_await(state(6, ARENA), object, resume);
        assert_eq!((region(object), Heap::stats().heap_bytes), (Region::Arena, 0));
        resolve(object, 1_i64);
    }
    assert_eq!((microtasks::run(), log()), (1, vec![6]));
}

#[test]
fn a_date_has_the_clock_and_the_zone_of_the_process() {
    let _core = start();
    set_clock(|| 1_797_961_506_123);
    assert_eq!(rt_date_now(), 1_797_961_506_123);
    let zone = rt_std_lang::date::zone(std::env::var("TZ").ok().as_deref());
    let summer = 1_784_111_415_250;
    assert_eq!(rt_date_offset(summer, 0), rt_std_lang::date::offset(&zone, summer));
    assert_eq!(rt_date_offset(summer, 1), rt_std_lang::date::offset_of_local(&zone, summer));
    // SAFETY: a live string.
    let name = unsafe { bytes(live(rt_date_zone_name(summer, HEAP))) };
    assert_eq!(name, rt_std_lang::date::zone_name(&zone, summer).as_bytes());
    // SAFETY: live strings.
    let parse = |text: &[u8]| unsafe { rt_date_parse(rt_string_from_utf8(text.as_ptr(), text.len(), HEAP)) };
    assert_eq!(parse(b"2026-07-15T10:30:15.250Z").to_bits(), 1_784_111_415_250.0_f64.to_bits());
    assert!(parse(b"tomorrow").is_nan());
}

#[test]
fn rt_time_has_two_clocks_and_the_zones_by_their_place() {
    let _core = start();
    set_clocks(Clocks { now: || 1_797_961_506_123_456_789, monotonic: || 5 });
    let every: Vec<&str> = rt_tz::names().collect();
    set_zones(rt_tz::pack(&every).expect("the zones of the database").leak());
    assert_eq!((rt_time_now(), rt_time_monotonic()), (1_797_961_506_123_456_789, 5));
    // SAFETY: live strings.
    let string = |text: &str| unsafe { rt_string_from_utf8(text.as_ptr(), text.len(), HEAP) };
    // SAFETY: live strings.
    let shown = |made: *mut u8| unsafe { bytes(live(made)) }.to_vec();
    // SAFETY: live strings.
    let durations = ["1h30m", "1 h", "200000d"].map(|text| unsafe { rt_time_duration(string(text)) });
    assert_eq!(durations, [5_400_000_000_000, i64::MIN, i64::MIN + 1]);
    // SAFETY: live strings.
    let names = [11, 12, -1].map(|place| shown(unsafe { rt_time_name(string("es"), place, HEAP) }));
    assert_eq!(names, [&b"diciembre"[..], b"lun", b""]);
    // SAFETY: live strings.
    let [madrid, nowhere] = ["Europe/Madrid", "Nowhere"].map(|name| unsafe { rt_zone_find(string(name)) });
    assert_eq!((nowhere, madrid < rt_zone_count()), (-1, true));
    // SAFETY: a zone of the database.
    let zone_name = |place: i32| shown(unsafe { rt_zone_name(place, HEAP) });
    assert_eq!(zone_name(madrid), b"Europe/Madrid");
    let change = 1_774_746_000;
    assert_eq!((rt_zone_offset(madrid, change), rt_zone_next(madrid, change - 1)), (7200, change));
    assert_eq!(rt_zone_instant(madrid, change + 7200), change);
    // From midnight of the night when the clocks of Madrid go from 02:00 to 03:00.
    let next = |schedule: &str| {
        let schedule = string(schedule);
        // SAFETY: a live string.
        unsafe { rt_zone_cron(madrid, schedule, change - 7200) }
    };
    let runs = ["0 3 * * *", "30 2 * * *", "0 0 30 2 *", "0 25 * * *"].map(next);
    assert_eq!(runs, [change, change, i64::MAX, i64::MIN]);
    let zone = rt_std_lang::date::zone(std::env::var("TZ").ok().as_deref());
    assert_eq!(zone_name(rt_zone_system()), zone.name().as_bytes());
}
