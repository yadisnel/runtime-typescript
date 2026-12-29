//! The shims of `rt::export`, called as compiled code calls them (060 FR-002 to FR-005), over a runtime of the test with
//! the functions of `contracts/ffi-calls.md`.

mod exported;
mod jobs;
mod runtime;

use exported::{Colour, Shape, Size};
use runtime::{Array, Error, Text, taken, thrown};

/// The region of what a shim gives.
const HEAP: u8 = 0;

unsafe extern "C-unwind" {
    fn rt_ffi_calls_add(a: i32, b: i32) -> i32;
    fn rt_ffi_calls_every_number(a: i64, b: u8, c: u32, d: u64, e: f32, f: f64) -> f64;
    fn rt_ffi_calls_not(value: u8) -> u8;
    fn rt_ffi_calls_nothing();
    fn rt_ffi_calls_shout(text: *const u8, region: u8) -> *mut u8;
    fn rt_ffi_calls_length_of(text: *const u8) -> u32;
    fn rt_ffi_calls_thumbnail(png: *const u8, start: i64, length: i64, width: u32, region: u8) -> *mut u8;
    fn rt_ffi_calls_reversed(bytes: *const u8, start: i64, length: i64, region: u8) -> *mut u8;
    fn rt_ffi_calls_fill(bytes: *const u8, start: i64, length: i64, with: u8);
    fn rt_ffi_calls_divided(a: i32, b: i32) -> i32;
    fn rt_ffi_calls_checked(size: *const u8, start: i64, length: i64, region: u8) -> *mut u8;
    fn rt_ffi_calls_scaled(size: *const u8, start: i64, length: i64, by: u32, region: u8) -> *mut u8;
    fn rt_ffi_calls_described(shape: *const u8, start: i64, length: i64, region: u8) -> *mut u8;
    fn rt_ffi_calls_next(colour: *const u8, start: i64, length: i64, region: u8) -> *mut u8;
    fn rt_ffi_calls_found(texts: *const u8, start: i64, length: i64, wanted: *const u8, region: u8) -> *mut u8;
    fn rt_ffi_calls_broken(at: u32) -> u32;
}

#[test]
fn a_number_and_a_boolean_go_by_value() {
    // SAFETY: the shims take these arguments.
    unsafe {
        assert_eq!(rt_ffi_calls_add(2, -5), -3);
        assert!((rt_ffi_calls_every_number(-1, 2, 3, 4, 0.5, 0.25) - 8.75).abs() < f64::EPSILON);
        assert_eq!((rt_ffi_calls_not(1), rt_ffi_calls_not(0)), (0, 1));
        rt_ffi_calls_nothing();
    }
}

#[test]
fn a_text_is_read_where_it_is_and_given_as_a_copy() {
    let text = Text::new("año");
    // SAFETY: `text` is a string with the layout of the runtime.
    let (loud, length) = unsafe { (rt_ffi_calls_shout(text.object(), HEAP), rt_ffi_calls_length_of(text.object())) };
    assert_eq!((taken(loud), length), ("AÑO!".as_bytes().to_vec(), 4));
}

#[test]
fn half_of_a_surrogate_pair_is_replaced() {
    let text = Text::with(b"a\xed\xa0\x80b\xed\xb0\x80", 1 << 1);
    // SAFETY: `text` is a string with the layout of the runtime.
    let loud = unsafe { rt_ffi_calls_shout(text.object(), HEAP) };
    assert_eq!(taken(loud), "A\u{FFFD}B\u{FFFD}!".as_bytes());
}

#[test]
fn bytes_are_a_part_of_an_array() {
    let mut array = Array::new(vec![9, 1, 2, 3, 9]);
    // SAFETY: the array has the layout of the runtime, and the part is inside it.
    unsafe {
        assert_eq!(taken(rt_ffi_calls_thumbnail(array.object(), 1, 3, 2, HEAP)), [1, 2]);
        assert_eq!(taken(rt_ffi_calls_reversed(array.object(), 1, 3, HEAP)), [3, 2, 1]);
        rt_ffi_calls_fill(array.object(), 1, 2, 7);
        assert_eq!(taken(rt_ffi_calls_reversed(Array::empty().object(), 0, 0, HEAP)), [0_u8; 0]);
    }
    assert_eq!(array.elements(), [9, 7, 7, 3, 9]);
}

#[test]
fn an_error_is_thrown_with_its_code() {
    let size = Array::of(&Size { width: 0, height: 2 });
    // SAFETY: the shims take these arguments.
    let (whole, zero, wrong) = unsafe {
        (
            rt_ffi_calls_divided(6, 3),
            thrown(|| _ = rt_ffi_calls_divided(1, 0)),
            thrown(|| _ = rt_ffi_calls_checked(size.object(), 0, size.length(), HEAP)),
        )
    };
    assert_eq!(whole, 2);
    assert_eq!(zero, Error::new("cannot divide by zero", "ERR_NATIVE"));
    assert_eq!(wrong, Error::new("0 × 2 is no size", "ERR_IMAGE_SIZE"));
}

#[test]
fn a_panic_is_an_error() {
    // The bytes of a value of another version of the crate.
    let short = Array::new(vec![1, 0]);
    // SAFETY: the shims take these arguments.
    let (right, broken, other) = unsafe {
        (
            rt_ffi_calls_broken(1),
            thrown(|| _ = rt_ffi_calls_broken(9)),
            thrown(|| _ = rt_ffi_calls_checked(short.object(), 0, 2, HEAP)),
        )
    };
    assert_eq!((right, broken), (2, Error::new("no number 9", "ERR_NATIVE_PANIC")));
    assert_eq!(other.code, "ERR_NATIVE_PANIC");
}

#[test]
fn a_struct_goes_by_fields() {
    let size = Array::of(&Size { width: 3, height: 5 });
    // SAFETY: the array has the bytes of the value.
    let bytes = unsafe { taken(rt_ffi_calls_scaled(size.object(), 0, size.length(), 2, HEAP)) };
    assert_eq!(bytes, [6, 0, 0, 0, 10, 0, 0, 0]);
    assert_eq!(rt::shim::decoded::<Size>(&bytes), Size { width: 6, height: 10 });
}

#[test]
fn an_enum_goes_by_the_number_of_its_variant_and_its_fields() {
    let described = |shape: &Shape| {
        let shape = Array::of(shape);
        // SAFETY: the array has the bytes of the value.
        let text = unsafe { taken(rt_ffi_calls_described(shape.object(), 0, shape.length(), HEAP)) };
        String::from_utf8(text).expect("a text")
    };
    assert_eq!(described(&Shape::Empty), "nothing");
    assert_eq!(described(&Shape::Circle { radius: 1.5, tags: vec!["a".to_owned(), "b".to_owned()] }), "circle 1.5 a,b");
    assert_eq!(described(&Shape::Box(Size { width: 1, height: 2 })), "box 1 × 2");
    let next = |colour: &Array| {
        // SAFETY: the array has the bytes of a number.
        unsafe { taken(rt_ffi_calls_next(colour.object(), 0, colour.length(), HEAP)) }
    };
    assert_eq!(next(&Array::of(&Colour::Red)), [1, 0, 0, 0]);
    let error = thrown(|| drop(next(&Array::new(vec![7, 0, 0, 0]))));
    assert!(error.message.starts_with("the enum has no variant 7"), "{error:?}");
}

#[test]
fn a_list_and_an_option_are_copied() {
    let texts = Array::of(&vec!["uno".to_owned(), "dos".to_owned()]);
    let found = |wanted: &str| {
        // SAFETY: the array has the bytes of the value, and the text the layout of the runtime.
        let bytes =
            unsafe { taken(rt_ffi_calls_found(texts.object(), 0, texts.length(), Text::new(wanted).object(), HEAP)) };
        rt::shim::decoded::<Option<u32>>(&bytes)
    };
    assert_eq!((found("dos"), found("tres")), (Some(1), None));
}
