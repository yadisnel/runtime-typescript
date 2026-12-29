//! The entry points over the bytes of an `ArrayBuffer` (019 T029 to T032).

use std::ptr::NonNull;

use rt_abi::array::Array;
use rt_abi::bigint::inline;
use rt_abi::bytes::Element;
use rt_abi::bytes_entry::{
    rt_bytes_copy, rt_bytes_from_base64, rt_bytes_from_hex, rt_bytes_get_bigint, rt_bytes_get_number, rt_bytes_resize,
    rt_bytes_set_bigint, rt_bytes_set_number, rt_bytes_sort, rt_bytes_take, rt_bytes_to_base64, rt_bytes_to_hex,
};
use rt_abi::entry::{rt_alloc_array, rt_bigint_from_string, rt_bigint_to_string, rt_string_from_utf8};
use rt_abi::object::kind;
use rt_abi::string_object;
use rt_gc::{Arena, CollectKind, Heap};

use crate::common::Core;

pub(crate) const HEAP: u8 = 0;
const ARENA: u8 = 1;
const LITTLE: u8 = 1;
const BIG: u8 = 0;

/// What each number is in the classes from `Int8Array` to `Float32Array`, the most significant byte first, as Node 24.14
/// writes them.
const CONVERTED: &str = "\
0 00 00 00 0000 0000 00000000 00000000 0000 00000000
-0 00 00 00 0000 0000 00000000 00000000 8000 80000000
1 01 01 01 0001 0001 00000001 00000001 3c00 3f800000
-1 ff ff 00 ffff ffff ffffffff ffffffff bc00 bf800000
1.5 01 01 02 0001 0001 00000001 00000001 3e00 3fc00000
2.5 02 02 02 0002 0002 00000002 00000002 4100 40200000
-0.5 00 00 00 0000 0000 00000000 00000000 b800 bf000000
0.5 00 00 00 0000 0000 00000000 00000000 3800 3f000000
127 7f 7f 7f 007f 007f 0000007f 0000007f 57f0 42fe0000
128 80 80 80 0080 0080 00000080 00000080 5800 43000000
-129 7f 7f 00 ff7f ff7f ffffff7f ffffff7f d808 c3010000
254.5 fe fe fe 00fe 00fe 000000fe 000000fe 5bf4 437e8000
255.5 ff ff ff 00ff 00ff 000000ff 000000ff 5bfc 437f8000
256 00 00 ff 0100 0100 00000100 00000100 5c00 43800000
65504 e0 e0 ff ffe0 ffe0 0000ffe0 0000ffe0 7bff 477fe000
65519.99 ef ef ff ffef ffef 0000ffef 0000ffef 7bff 477feffd
65520 f0 f0 ff fff0 fff0 0000fff0 0000fff0 7c00 477ff000
-65520 10 10 00 0010 0010 ffff0010 ffff0010 fc00 c77ff000
65536 00 00 ff 0000 0000 00010000 00010000 7c00 47800000
2147483648 00 00 ff 0000 0000 80000000 80000000 7c00 4f000000
4294967301 05 05 ff 0005 0005 00000005 00000005 7c00 4f800000
-2147483649 ff ff 00 ffff ffff 7fffffff 7fffffff fc00 cf000000
1e300 00 00 ff 0000 0000 00000000 00000000 7c00 7f800000
-1e300 00 00 00 0000 0000 00000000 00000000 fc00 ff800000
NaN 00 00 00 0000 0000 00000000 00000000 7e00 7fc00000
Infinity 00 00 ff 0000 0000 00000000 00000000 7c00 7f800000
-Infinity 00 00 00 0000 0000 00000000 00000000 fc00 ff800000
5.960464477539063e-8 00 00 00 0000 0000 00000000 00000000 0001 33800000
2.9802322387695312e-8 00 00 00 0000 0000 00000000 00000000 0000 33000000
2.9805e-8 00 00 00 0000 0000 00000000 00000000 0001 330002f2
6.1e-5 00 00 00 0000 0000 00000000 00000000 03ff 387fda40
6.103515625e-5 00 00 00 0000 0000 00000000 00000000 0400 38800000
1.0004882812500002 01 01 01 0001 0001 00000001 00000001 3c01 3f801000
1.00048828125 01 01 01 0001 0001 00000001 00000001 3c00 3f801000
1.00146484375 01 01 01 0001 0001 00000001 00000001 3c02 3f803000
1e-45 00 00 00 0000 0000 00000000 00000000 0000 00000001
7e-46 00 00 00 0000 0000 00000000 00000000 0000 00000000
7.1e-46 00 00 00 0000 0000 00000000 00000000 0000 00000001
3.4028235677973366e38 00 00 ff 0000 0000 00000000 00000000 7c00 7f800000
3.4028235677973362e38 00 00 ff 0000 0000 00000000 00000000 7c00 7f7fffff
1e-40 00 00 00 0000 0000 00000000 00000000 0000 000116c2
1.1754943508222875e-38 00 00 00 0000 0000 00000000 00000000 0000 00800000
0.1 00 00 00 0000 0000 00000000 00000000 2e66 3dcccccd
9007199254740993 00 00 ff 0000 0000 00000000 00000000 7c00 5a000000
1e-310 00 00 00 0000 0000 00000000 00000000 0000 00000000";

fn number(element: Element) -> u32 {
    element as u32
}

fn live(pointer: *mut u8) -> NonNull<u8> {
    NonNull::new(pointer).expect("an object")
}

fn array(pointer: *mut u8) -> &'static mut Array {
    // SAFETY: a live array, which one test at a time reads and writes.
    unsafe { &mut *pointer.cast() }
}

/// An array of no bytes with room for `capacity`.
pub(crate) fn empty(capacity: i64, region: u8) -> *mut u8 {
    // SAFETY: a type of the runtime.
    unsafe { rt_alloc_array(kind::ARRAY, kind::RAW, 1, capacity, region) }
}

pub(crate) fn bytes(data: &[u8], region: u8) -> *mut u8 {
    let made = empty(i64::try_from(data.len()).expect("a length"), region);
    // SAFETY: a live array with that room.
    unsafe {
        rt_bytes_resize(made, i64::try_from(data.len()).expect("a length"));
        rt_abi::bytes::bytes_of(live(made)).copy_from_slice(data);
    }
    made
}

pub(crate) fn read(bytes: *mut u8) -> Vec<u8> {
    // SAFETY: a live array of bytes.
    unsafe { rt_abi::bytes::bytes_of(live(bytes)) }.to_vec()
}

pub(crate) fn string(text: &str) -> *mut u8 {
    // SAFETY: the bytes of a text.
    unsafe { rt_string_from_utf8(text.as_ptr(), text.len(), HEAP) }
}

pub(crate) fn text(string: *mut u8) -> String {
    // SAFETY: a live string.
    let bytes = unsafe { string_object::bytes(live(string)) };
    String::from_utf8(bytes.to_vec()).expect("UTF-8")
}

#[test]
fn the_length_goes_up_to_the_room_with_zeros() {
    let _core = Core::start();
    let made = empty(4, HEAP);
    // SAFETY: live arrays of bytes.
    unsafe {
        rt_bytes_resize(made, 3);
        rt_bytes_set_number(made, number(Element::Uint8), 2, 7.0, LITTLE);
        assert_eq!(read(made), [0, 0, 7]);
        rt_bytes_resize(made, 1);
        rt_bytes_resize(made, 9);
        assert_eq!(read(made), [0, 0, 0, 0]);
        let none = empty(0, HEAP);
        rt_bytes_resize(none, 0);
        assert!(read(none).is_empty());
    }
}

#[test]
fn the_bytes_change_of_array() {
    let _core = Core::start();
    let _arena = Arena::enter();
    for (from, to) in [(HEAP, HEAP), (HEAP, ARENA), (ARENA, ARENA), (ARENA, HEAP)] {
        let (source, target) = (bytes(&[1, 2, 3], from), empty(0, to));
        let elements = array(source).elements;
        // SAFETY: two live arrays of bytes.
        unsafe { rt_bytes_take(target, source) };
        assert_eq!((read(target), read(source)), (vec![1, 2, 3], vec![]));
        assert_eq!((array(source).capacity, array(source).elements.is_null()), (0, true));
        assert_eq!(array(target).elements == elements, (from, to) != (ARENA, HEAP), "{from} {to}");
    }
    let (none, target) = (empty(0, HEAP), empty(0, HEAP));
    // SAFETY: two live arrays of bytes.
    unsafe { rt_bytes_take(target, none) };
    assert!(read(target).is_empty());
}

#[test]
fn the_bytes_taken_live_as_long_as_their_new_array() {
    let _core = Core::start();
    let target = empty(0, HEAP);
    let _kept = Heap::root(live(target));
    Heap::collect(CollectKind::Major);
    // SAFETY: two live arrays of bytes.
    unsafe { rt_bytes_take(target, bytes(&[5; 100], HEAP)) };
    Heap::collect(CollectKind::Minor);
    Heap::collect(CollectKind::Major);
    assert_eq!(read(target), [5; 100]);
}

#[test]
fn a_copy_can_overlap() {
    let _core = Core::start();
    let made = bytes(&[1, 2, 3, 4, 5], HEAP);
    let other = bytes(&[8, 9], HEAP);
    // SAFETY: live arrays of bytes and places inside them.
    unsafe {
        rt_bytes_copy(made, 1, made, 0, 3);
        assert_eq!(read(made), [1, 1, 2, 3, 5]);
        rt_bytes_copy(made, 0, made, 2, 3);
        assert_eq!(read(made), [2, 3, 5, 3, 5]);
        rt_bytes_copy(made, 3, other, 0, 2);
        rt_bytes_copy(made, 5, other, 2, 0);
        assert_eq!(read(made), [2, 3, 5, 8, 9]);
    }
}

#[test]
fn numbers_are_written_as_node_writes_them() {
    let _core = Core::start();
    let made = bytes(&[0; 9], HEAP);
    for line in CONVERTED.lines() {
        let mut words = line.split(' ');
        let value: f64 = words.next().and_then(|word| word.parse().ok()).expect("a number");
        for (element, expected) in Element::ALL.into_iter().zip(words) {
            for (order, at) in [(BIG, 0), (BIG, 1), (LITTLE, 0), (LITTLE, 1)] {
                // SAFETY: a live array of bytes and places inside it.
                unsafe { rt_bytes_set_number(made, number(element), at, value, order) };
                let start = usize::try_from(at).expect("a place");
                let mut written = read(made)[start..start + element.width()].to_vec();
                if order == LITTLE {
                    written.reverse();
                }
                let shown = written.iter().map(|byte| format!("{byte:02x}")).collect::<Vec<_>>().concat();
                assert_eq!(shown, expected, "{value} in {element:?}");
            }
        }
    }
}

#[test]
fn numbers_are_read_with_their_sign_and_order() {
    let _core = Core::start();
    let made = bytes(&[0xff, 0xfe, 0xfd, 0xfc, 0xc0, 0x45, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00], HEAP);
    let get = |element, at, order| {
        // SAFETY: a live array of bytes and places inside it.
        unsafe { rt_bytes_get_number(made, number(element), at, order) }
    };
    let cases = [
        (Element::Int8, 1, BIG, -2.0),
        (Element::Uint8, 1, BIG, 254.0),
        (Element::Uint8Clamped, 1, LITTLE, 254.0),
        (Element::Int16, 0, BIG, -2.0),
        (Element::Int16, 0, LITTLE, -257.0),
        (Element::Uint16, 0, LITTLE, 65279.0),
        (Element::Int32, 0, BIG, -66052.0),
        (Element::Uint32, 0, BIG, 4_294_901_244.0),
        (Element::Float16, 4, BIG, -2.134_765_625),
        (Element::Float32, 4, BIG, -3.078_125),
        (Element::Float64, 4, BIG, -42.0),
        (Element::BigInt64, 4, BIG, 0.0),
    ];
    for (element, at, order, expected) in cases {
        assert_eq!(get(element, at, order).to_bits(), f64::to_bits(expected), "{element:?} at {at}");
    }
}

#[test]
fn every_float_of_16_bits_comes_back() {
    let _core = Core::start();
    let made = bytes(&[0; 2], HEAP);
    let step = if cfg!(miri) { 257 } else { 1 };
    for bits in (0..=u16::MAX).step_by(step) {
        let half = number(Element::Float16);
        // SAFETY: a live array of bytes and places inside it.
        unsafe {
            rt_bytes_set_number(made, number(Element::Uint16), 0, f64::from(bits), LITTLE);
            let value = rt_bytes_get_number(made, half, 0, LITTLE);
            rt_bytes_set_number(made, half, 0, value, LITTLE);
            let again = rt_bytes_get_number(made, number(Element::Uint16), 0, LITTLE);
            let expected = if value.is_nan() { 0x7e00 } else { bits };
            assert_eq!(value.is_nan(), bits & 0x7fff > 0x7c00);
            assert_eq!(again.to_bits(), f64::from(expected).to_bits(), "{bits:#x}");
        }
    }
}

#[test]
fn a_bigint_of_64_bits() {
    let _core = Core::start();
    let made = bytes(&[0; 9], HEAP);
    let cases = [
        ("5", "5", "5"),
        ("-1", "-1", "18446744073709551615"),
        ("9223372036854775808", "-9223372036854775808", "9223372036854775808"),
        ("-18446744073709551617", "-1", "18446744073709551615"),
        ("36893488147419103233", "1", "1"),
    ];
    for (value, signed, unsigned) in cases {
        for order in [BIG, LITTLE] {
            // SAFETY: live values and places inside the array.
            unsafe {
                rt_bytes_set_bigint(made, 1, rt_bigint_from_string(string(value), HEAP), order);
                let get = |element| rt_bytes_get_bigint(made, number(element), 1, order, HEAP);
                assert_eq!(text(rt_bigint_to_string(get(Element::BigInt64), 10, HEAP)), signed);
                assert_eq!(text(rt_bigint_to_string(get(Element::BigUint64), 10, HEAP)), unsigned);
            }
        }
    }
    // SAFETY: a value without limbs.
    unsafe { rt_bytes_set_bigint(made, 0, inline(0x0102).expect("a small value"), BIG) };
    assert_eq!(read(made)[..8], [0, 0, 0, 0, 0, 0, 1, 2]);
}

#[test]
fn an_order_for_each_element() {
    let _core = Core::start();
    let values = [f64::NAN, 3.0, -1.0, 0.0, -0.0, f64::INFINITY, 200.0, f64::NEG_INFINITY, -2.0];
    let floats = [f64::NEG_INFINITY, -2.0, -1.0, -0.0, 0.0, 3.0, 200.0, f64::INFINITY, f64::NAN];
    for element in Element::ALL.into_iter().take(10) {
        let width = i64::try_from(element.width()).expect("a width");
        let made = bytes(&[7; 80], HEAP);
        let get = |at: i64| {
            // SAFETY: a live array of bytes and places inside it.
            unsafe { rt_bytes_get_number(made, number(element), at * width, LITTLE) }
        };
        let untouched = get(0);
        // SAFETY: a live array of bytes and places inside it.
        unsafe {
            for (at, value) in (1..).zip(values) {
                rt_bytes_set_number(made, number(element), at * width, value, LITTLE);
            }
            rt_bytes_sort(made, number(element), width, 10 * width);
        }
        let sorted: Vec<u64> = (1..10).map(|at| get(at).to_bits()).collect();
        if matches!(element, Element::Float16 | Element::Float32 | Element::Float64) {
            assert_eq!(sorted, floats.map(f64::to_bits), "{element:?}");
        }
        assert!((1..9).all(|at| get(at) <= get(at + 1) || get(at + 1).is_nan()), "{element:?}");
        assert_eq!(get(0).to_bits(), untouched.to_bits());
    }
}

#[test]
fn an_order_for_the_bigints() {
    let _core = Core::start();
    let sorted = |element: Element| {
        let made = bytes(&[0; 24], HEAP);
        // SAFETY: a live array of bytes and places inside it.
        unsafe {
            for (at, value) in [(0, 1), (8, -1), (16, 0)] {
                rt_bytes_set_bigint(made, at, inline(value).expect("a small value"), LITTLE);
            }
            rt_bytes_sort(made, number(element), 0, 24);
        }
        read(made).chunks(8).map(|word| word[0]).collect::<Vec<_>>()
    };
    assert_eq!(sorted(Element::BigInt64), [0xff, 0, 1]);
    assert_eq!(sorted(Element::BigUint64), [0, 1, 0xff]);
}

#[test]
fn texts_of_the_bytes() {
    let _core = Core::start();
    let made = bytes(&[0, 0xfb, 0xff, 0x0a, 9], HEAP);
    // SAFETY: a live array of bytes and places inside it.
    unsafe {
        assert_eq!(text(rt_bytes_to_hex(made, 1, 4, HEAP)), "fbff0a");
        assert_eq!(text(rt_bytes_to_base64(made, 1, 3, 0, 1, HEAP)), "+/8=");
        assert_eq!(text(rt_bytes_to_base64(made, 1, 3, 1, 0, HEAP)), "-_8");
        assert_eq!(text(rt_bytes_to_base64(made, 2, 2, 0, 1, HEAP)), "");
    }
}

#[test]
fn the_bytes_of_a_text() {
    let _core = Core::start();
    let base64 = |source: &str, room, url, last| {
        let made = empty(room, HEAP);
        // SAFETY: a live array of bytes without any and a live string.
        let read_up_to = unsafe { rt_bytes_from_base64(made, string(source), url, last) };
        (read_up_to, read(made))
    };
    assert_eq!(base64("AQID", 9, 0, 0), (4, vec![1, 2, 3]));
    assert_eq!(base64("AQIDBA", 9, 0, 0), (6, vec![1, 2, 3, 4]));
    assert_eq!(base64("AQIDBA", 9, 0, 1), (!4, vec![1, 2, 3]));
    assert_eq!(base64("AQIDBA", 9, 0, 2), (4, vec![1, 2, 3]));
    assert_eq!(base64("-_8", 9, 1, 0), (3, vec![0xfb, 0xff]));
    assert_eq!(base64("*", 9, 0, 0), (!0, vec![]));
    assert_eq!(base64("AQID", 0, 0, 0), (0, vec![]));
    let hexadecimal = |source: &str, room| {
        let made = empty(room, HEAP);
        // SAFETY: a live array of bytes without any and a live string.
        let read_up_to = unsafe { rt_bytes_from_hex(made, string(source)) };
        (read_up_to, read(made))
    };
    assert_eq!(hexadecimal("0aFF", 4), (4, vec![10, 255]));
    assert_eq!(hexadecimal("0aFF", 1), (2, vec![10]));
    assert_eq!(hexadecimal("0ag0", 4), (!2, vec![10]));
}

#[test]
fn a_decoder_leaves_zeros_after_its_bytes() {
    let _core = Core::start();
    let made = empty(300, HEAP);
    let source = format!("{}*", "////".repeat(33));
    // SAFETY: a live array of bytes without any and a live string.
    unsafe {
        assert_eq!(rt_bytes_from_base64(made, string(&source), 0, 0), !132);
        rt_bytes_resize(made, 300);
    }
    let all = read(made);
    assert!(all[..99].iter().all(|byte| *byte == 0xff) && all[99..].iter().all(|byte| *byte == 0));
}
