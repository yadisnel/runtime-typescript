//! The encodings, the compressed streams and the forms of `std/web/`.

use std::ffi::c_void;
use std::ptr::NonNull;

use rt_abi::array::Array;
use rt_abi::bytes::bytes_of;
use rt_abi::compression_entry::{
    rt_compression_close, rt_compression_feed, rt_compression_finish, rt_compression_open, rt_compression_take,
};
use rt_abi::encoding_entry::{
    rt_base64_read, rt_base64_write, rt_encoding_decode, rt_encoding_name, rt_encoding_number, rt_encoding_put,
    rt_encoding_size, rt_encoding_units,
};
use rt_abi::entry::{rt_alloc_array, rt_string_from_utf8};
use rt_abi::object::kind;
use rt_abi::string_object;
use rt_abi::url_entry::{rt_form_parts, rt_url_pattern, rt_url_pattern_input};

use crate::common::Core;

const HEAP: u8 = 0;
const GZIP: i64 = 3;

fn live(pointer: *mut u8) -> NonNull<u8> {
    NonNull::new(pointer).expect("an object")
}

fn string(text: &str) -> *mut u8 {
    // SAFETY: the bytes of a text.
    unsafe { rt_string_from_utf8(text.as_ptr(), text.len(), HEAP) }
}

fn text(string: *mut u8) -> String {
    // SAFETY: a live string.
    String::from_utf8(unsafe { string_object::bytes(live(string)) }.to_vec()).expect("no lone surrogate")
}

/// An array of bytes with those of `given`.
fn array(given: &[u8]) -> *mut u8 {
    let length = place(given.len());
    // SAFETY: a core runs; the array has room for the bytes, which are written before its length.
    unsafe {
        let array = rt_alloc_array(kind::ARRAY, kind::RAW, 1, length, HEAP);
        let list = live(array).cast::<Array>().as_mut();
        given.as_ptr().copy_to_nonoverlapping(list.elements.cast(), given.len());
        list.length = length;
        array
    }
}

fn content(array: *mut u8) -> Vec<u8> {
    // SAFETY: a live array of bytes.
    unsafe { bytes_of(live(array)) }.to_vec()
}

fn place(size: usize) -> i64 {
    i64::try_from(size).expect("a small size")
}

#[test]
fn a_label_names_an_encoding() {
    let _core = Core::start();
    // SAFETY: live strings of this core.
    let number = |label: &str| unsafe { rt_encoding_number(string(label)) };
    // SAFETY: the number of an encoding.
    let name = |label: &str| text(unsafe { rt_encoding_name(number(label), HEAP) });
    assert_eq!(name(" UTF8\n"), "utf-8");
    assert_eq!(name("latin1"), "windows-1252");
    assert_eq!(name("shift-jis"), "shift_jis");
    assert_eq!(number("utf-7"), -1);
}

#[test]
fn a_text_goes_to_bytes_by_whole_characters() {
    let _core = Core::start();
    let s = string("a\u{f1}\u{1f600}");
    let to = array(&[0; 8]);
    // SAFETY: live objects of this core.
    unsafe {
        assert_eq!(rt_encoding_size(s), 7);
        assert_eq!(rt_encoding_units(s, 7), 4);
        assert_eq!(rt_encoding_units(s, 3), 2);
        assert_eq!(rt_encoding_put(to, 1, 6, s), 3);
        assert_eq!(content(to), [0, b'a', 0xc3, 0xb1, 0, 0, 0, 0]);
        assert_eq!(rt_encoding_put(to, 1, 8, s), 7);
    }
    assert_eq!(&content(to)[1..], "a\u{f1}\u{1f600}".as_bytes());
}

#[test]
fn a_decoder_keeps_the_end_of_a_chunk() {
    let _core = Core::start();
    let state = array(&[0; 8]);
    let decode = |bytes: &[u8], asked: i64| {
        // SAFETY: live objects of this core.
        text(unsafe { rt_encoding_decode(0, state, array(bytes), 0, place(bytes.len()), asked, HEAP) })
    };
    // SAFETY: a live string.
    assert_eq!(unsafe { rt_encoding_number(string("utf-8")) }, 0);
    assert_eq!(decode(&[b'a', 0xc3], 4), "a");
    assert_eq!(decode(&[0xb1], 4), "\u{f1}");
    assert_eq!(decode(&[0xc3], 0), "\u{fffd}");
}

#[test]
fn base64_goes_both_ways() {
    let _core = Core::start();
    // SAFETY: live strings of this core.
    let (read, write) = (
        |s: &str| text(unsafe { rt_base64_read(string(s), HEAP) }),
        |s: &str| text(unsafe { rt_base64_write(string(s), HEAP) }),
    );
    assert_eq!(write("a\u{ff}"), "Yf8=");
    assert_eq!(read(" Yf8"), "a\u{ff}");
    assert_eq!(read("Y"), "\u{100}");
    assert_eq!(write("\u{100}"), "\u{100}");
}

/// The texts of an array of strings.
fn texts(list: *mut u8) -> Vec<String> {
    // SAFETY: a live array of strings.
    unsafe {
        let list: &Array = live(list).cast().as_ref();
        let first = list.elements.cast::<c_void>().cast::<*mut u8>();
        (0..usize::try_from(list.length).expect("a length")).map(|at| text(first.add(at).read())).collect()
    }
}

/// An array of strings with those of `given`.
fn strings(given: &[&str]) -> *mut u8 {
    // SAFETY: a core runs, which collects nothing while this function has pointers to the strings.
    unsafe {
        let array = rt_alloc_array(kind::ARRAY, kind::POINTER, 8, place(given.len()), HEAP);
        let list = live(array).cast::<Array>().as_mut();
        for (at, given) in given.iter().enumerate() {
            list.elements.cast::<c_void>().cast::<*mut u8>().add(at).write(string(given));
            list.length = place(at + 1);
        }
        array
    }
}

#[test]
fn the_parts_of_a_form_are_places_of_its_bytes() {
    let _core = Core::start();
    let body = "--b\r\nContent-Disposition: form-data; name=\"a\"\r\n\r\n1\r\n--b\r\n\
                Content-Disposition: form-data; name=\"f\"; filename=\"n\"\r\nContent-Type: text/x\r\n\r\nhi\r\n--b--\r\n";
    let bytes = array(format!("??{body}").as_bytes());
    let parts = |kind: &str| -> Vec<String> {
        // SAFETY: live objects of this core.
        texts(unsafe { rt_form_parts(bytes, 2, place(body.len() + 2), string(kind), HEAP) })
    };
    let one = body.find("1\r\n--b").expect("the value") + 2;
    let two = body.find("hi\r\n").expect("the file") + 2;
    let place = |at: usize| at.to_string();
    let expected =
        [["a", "", "", "", &place(one), &place(one + 1)], ["f", "file", "n", "text/x", &place(two), &place(two + 2)]];
    assert_eq!(parts("multipart/form-data; boundary=b"), expected.concat());
    assert_eq!(parts("multipart/form-data; boundary=c"), [""]);
    assert_eq!(parts("text/plain"), [""]);
}

#[test]
fn a_pattern_of_a_url_has_eight_parts() {
    let _core = Core::start();
    // SAFETY: live arrays of strings of this core.
    let (pattern, input) = (
        |given: &[&str]| texts(unsafe { rt_url_pattern(strings(given), HEAP) }),
        |given: &[&str]| texts(unsafe { rt_url_pattern_input(strings(given), HEAP) }),
    );
    let parts = pattern(&["text", "https://a.test/:id/(b+)"]);
    assert_eq!(parts.len(), 8 * 4);
    assert_eq!(parts[..4], ["https", "^https$", "", ""]);
    assert_eq!(parts[5 * 4], "/:id/(b+)");
    assert_eq!(parts[5 * 4 + 2..6 * 4], ["id 0", "groups"]);
    assert_eq!(pattern(&["pathname", "/{"]).len(), 1);
    assert_eq!(input(&["text", "/b?c", "base", "https://a.test"])[3..7], ["a.test", "", "/b", "c"]);
    assert_eq!(input(&["text", "/b"]), [""; 0]);
}

/// The `size` bytes that the last call left in the stream `id`.
fn take(id: i64, size: i64) -> Vec<u8> {
    let to = array(&vec![0; usize::try_from(size).expect("a size")]);
    // SAFETY: a live array of bytes with the size that the last call gave.
    unsafe { rt_compression_take(id, to) };
    content(to)
}

/// A few bytes may say millions of them, which are never in memory at the same time.
#[test]
fn a_stream_is_read_back_in_parts() {
    const MOST: i64 = 3 << 20;
    let _core = Core::start();
    let plain = vec![0; 8 << 20];
    for format in 0..=GZIP {
        let id = rt_compression_open(format, 0);
        // SAFETY: a live array of bytes.
        let mut packed = take(id, unsafe { rt_compression_feed(id, array(&plain), 0, place(plain.len())) });
        packed.extend(take(id, rt_compression_finish(id)));
        rt_compression_close(id);
        assert!(packed.len() < 1 << 14, "{format}: {}", packed.len());

        let (id, input) = (rt_compression_open(format, 1), array(&packed));
        // SAFETY: as above.
        let mut told = unsafe { rt_compression_feed(id, input, 0, place(packed.len())) };
        let mut total = 0;
        while told > 0 {
            assert!(told < MOST, "{format}: {told}");
            total += take(id, told).len();
            // SAFETY: as above.
            told = unsafe { rt_compression_feed(id, input, 0, 0) };
        }
        assert_eq!((total, told, rt_compression_finish(id)), (plain.len(), 0, 0), "{format}");
        rt_compression_close(id);
    }
}

#[test]
fn a_stream_is_compressed_and_read_back() {
    let _core = Core::start();
    let input = array(b"??hello");
    let id = rt_compression_open(GZIP, 0);
    // SAFETY: a live array of bytes.
    let mut packed = take(id, unsafe { rt_compression_feed(id, input, 2, 7) });
    packed.extend(take(id, rt_compression_finish(id)));
    rt_compression_close(id);
    packed.push(0);

    let id = rt_compression_open(GZIP, 1);
    // SAFETY: as above. The byte after the end makes the input a bad one, with what goes before.
    let told = unsafe { rt_compression_feed(id, array(&packed), 0, place(packed.len())) };
    assert_eq!(told, -6);
    assert_eq!(take(id, 5), b"hello");
    rt_compression_close(id);
    // SAFETY: as above. A closed stream does nothing.
    assert_eq!(unsafe { rt_compression_feed(id, input, 0, 2) }, 0);
    let id = rt_compression_open(GZIP, 1);
    assert_eq!(rt_compression_finish(id), -1);
}
