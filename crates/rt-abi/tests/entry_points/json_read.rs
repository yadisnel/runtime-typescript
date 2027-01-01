//! The JSON reader of the decoders, called as compiled code calls it.

use std::ptr::NonNull;

use crate::common::Core;
use crate::frames::caught;
use rt_abi::array::Array;
use rt_abi::dynamic::Unknown;
use rt_abi::entry::{rt_alloc_array, rt_array_grow, rt_string_from_utf8};
use rt_abi::error::ErrorObject;
use rt_abi::json_read::{
    rt_json_read_back, rt_json_read_decimal, rt_json_read_end, rt_json_read_enter, rt_json_read_integer,
    rt_json_read_is_decimal, rt_json_read_key, rt_json_read_more, rt_json_read_next, rt_json_read_open,
    rt_json_read_paths, rt_json_read_place, rt_json_read_raw, rt_json_read_scalar, rt_json_read_skip,
    rt_json_read_text, rt_json_read_unique, rt_json_read_unknown,
};
use rt_abi::object::kind;
use rt_abi::string_object::bytes;
use rt_abi::{LIST, UNKNOWN_LIST};
use rt_gc::{Heap, RootHandle, TypeInfo};

const HEAP: u8 = 0;
const UNKNOWNS: u32 = 300;
const LONGS: u32 = 301;
const F64: u32 = 1 << 8;
/// An array of `unknown` and one of `i64`.
static TYPES: &[u32] = &[2, UNKNOWNS, 32 | LIST | UNKNOWN_LIST, 1, 25, 0, LONGS, 32 | LIST, 1, 25, 2, 8, F64];
/// The word of the last value read.
const VALUE: usize = 11;
/// What `rt_json_read_next` gives for a number.
const NUMBER: i64 = 3;

fn string(text: &[u8]) -> *mut u8 {
    // SAFETY: a text of that length.
    unsafe { rt_string_from_utf8(text.as_ptr(), text.len(), HEAP) }
}

fn list(ty: u32, element: (u32, u32)) -> *mut u8 {
    // SAFETY: a type of the program.
    unsafe { rt_alloc_array(ty, element.0, element.1, 0, HEAP) }
}

fn text_of(string: *mut u8) -> String {
    // SAFETY: a live string.
    String::from_utf8_lossy(unsafe { bytes(NonNull::new(string).expect("a string")) }).into_owned()
}

fn elements<'a, T>(array: *mut u8) -> &'a [T] {
    // SAFETY: a live array of `T`.
    unsafe {
        let array = NonNull::new(array).expect("an array").cast::<Array>().as_ref();
        let first = NonNull::new(array.elements.cast::<T>()).unwrap_or(NonNull::dangling());
        std::slice::from_raw_parts(first.as_ptr(), usize::try_from(array.length).expect("a length"))
    }
}

/// A text and its reader, which roots keep.
struct Reading {
    text: *mut u8,
    reader: *mut u8,
    _roots: [RootHandle; 2],
}

impl Reading {
    fn new(text: &str) -> Self {
        let (text, reader) = (string(text.as_bytes()), list(LONGS, (kind::RAW, 8)));
        let roots = [text, reader].map(|object| Heap::root(NonNull::new(object).expect("an object")));
        Self { text, reader, _roots: roots }
    }

    /// The reader at the start of `text`.
    fn open(text: &str) -> Self {
        let own = Self::new(text);
        // SAFETY: a live string and a live empty array.
        unsafe { rt_json_read_open(own.text, own.reader) };
        own
    }

    fn word(&self, at: usize) -> i64 {
        elements::<i64>(self.reader)[at]
    }

    fn give<T>(&self, function: unsafe extern "C-unwind" fn(*mut u8, *mut u8) -> T) -> T {
        // SAFETY: the text and its reader.
        unsafe { function(self.text, self.reader) }
    }

    fn string(&self, function: unsafe extern "C-unwind" fn(*mut u8, *mut u8, u8) -> *mut u8) -> String {
        // SAFETY: the text and its reader.
        text_of(unsafe { function(self.text, self.reader, HEAP) })
    }

    fn integer(&self, bits: i32, is_unsigned: u8) -> (i64, i64) {
        // SAFETY: the text and its reader.
        let status = unsafe { rt_json_read_integer(self.text, self.reader, bits, is_unsigned) };
        (status, self.word(VALUE))
    }

    /// The pointers of `places`: each one has how many marks were before a value, and the end of its pointer.
    fn pointers(&self, places: &[String]) -> Vec<String> {
        let given = list(kind::ARRAY, (kind::POINTER, 8));
        let _given = Heap::root(NonNull::new(given).expect("an array"));
        let places: Vec<*mut u8> = places.iter().map(|place| string(place.as_bytes())).collect();
        let _places: Vec<_> = places.iter().map(|at| Heap::root(NonNull::new(*at).expect("a string"))).collect();
        let length = i64::try_from(places.len()).expect("a length");
        // SAFETY: a live array of strings, which grows to hold all of them, and the text with its reader.
        let paths = unsafe {
            rt_array_grow(given, kind::POINTER, 8, length);
            let array = NonNull::new_unchecked(given).cast::<Array>().as_mut();
            let first = NonNull::new_unchecked(array.elements).cast::<*mut u8>();
            first.copy_from_nonoverlapping(NonNull::from(places.as_slice()).cast(), places.len());
            array.length = length;
            rt_json_read_paths(self.text, self.reader, given, HEAP)
        };
        elements::<*mut u8>(paths).iter().map(|path| text_of(*path)).collect()
    }

    fn place(&self, names: &str) -> i64 {
        // SAFETY: the text, its reader and a live string.
        unsafe { rt_json_read_place(self.text, self.reader, string(names.as_bytes())) }
    }
}

/// The code and the message of an error.
fn said(error: Option<NonNull<u8>>) -> (String, String) {
    // SAFETY: an error of the runtime, with a code and a message.
    let error = unsafe { error.expect("an error").cast::<ErrorObject>().as_ref() };
    (text_of(error.code), text_of(error.message))
}

fn start() -> Core {
    let core = Core::start();
    TypeInfo::register_table(TYPES);
    core
}

#[test]
fn a_value_is_read_piece_by_piece() {
    let _core = start();
    let own = Reading::open(r#" {"a": [1.5, true, null, false], "né\n" : "x\u0041", "z": {"q": []} } "#);
    assert_eq!(own.give(rt_json_read_next), 6);
    own.give(rt_json_read_enter);
    assert_eq!((own.give(rt_json_read_more), own.place("b\na\nc")), (1, 3));
    assert_eq!(own.give(rt_json_read_next), 5);
    own.give(rt_json_read_enter);
    let kinds = [NUMBER, 2, 1, 2].map(|kind| {
        assert_eq!((own.give(rt_json_read_more), own.give(rt_json_read_next)), (1, kind));
        assert_eq!(own.give(rt_json_read_scalar), 1);
        own.word(VALUE)
    });
    assert_eq!(kinds, [1.5f64.to_bits().cast_signed(), 1, 0, 0]);
    assert_eq!(own.give(rt_json_read_more), 2);
    assert_eq!((own.give(rt_json_read_more), own.place("né\\n")), (1, 2));
    assert_eq!((own.give(rt_json_read_next), own.string(rt_json_read_text)), (4, "xA".to_owned()));
    assert_eq!((own.give(rt_json_read_more), own.string(rt_json_read_key)), (1, "z".to_owned()));
    assert_eq!(own.string(rt_json_read_raw), r#"{"q": []}"#);
    assert_eq!(own.give(rt_json_read_more), 2);
    own.give(rt_json_read_end);
}

#[test]
fn an_integer_is_exact_or_says_why_not() {
    let _core = start();
    let cases = [
        ("9007199254740993", 64, 0, (1, 9_007_199_254_740_993)),
        ("-9223372036854775808", 64, 0, (1, i64::MIN)),
        ("18446744073709551615", 64, 1, (1, -1)),
        ("1e3", 32, 0, (1, 1000)),
        ("1.0", 8, 1, (1, 1)),
        ("1.5", 32, 0, (2, 0)),
        ("2147483648", 32, 0, (3, 0)),
        ("-1", 32, 1, (3, 0)),
        ("256", 8, 1, (3, 0)),
    ];
    for (text, bits, is_unsigned, expected) in cases {
        assert_eq!(Reading::open(text).integer(bits, is_unsigned), expected, "{text}");
    }
    assert_eq!(Reading::open("1e999").give(rt_json_read_scalar), 3);
}

#[test]
fn a_decimal_comes_from_a_number_or_a_string() {
    let _core = start();
    for (text, expected) in [("12.50", 1), ("\"12.50\"", 1), ("\"x\"", 3), ("1e40", 3)] {
        let own = Reading::open(text);
        assert_eq!(own.give(rt_json_read_is_decimal), expected, "{text}");
        assert_eq!(own.word(0), 0, "it stays before the value");
    }
    let [number, string] = ["12.50", "\"12.50\""].map(|text| {
        let own = Reading::open(text);
        let words = own.give(rt_json_read_decimal);
        own.give(rt_json_read_end);
        (words.first, words.second)
    });
    assert_eq!(number, string);
}

#[test]
fn a_reader_goes_back_and_reads_again() {
    let _core = start();
    let own = Reading::open(r#"[{"a":[1]},2]"#);
    own.give(rt_json_read_enter);
    own.give(rt_json_read_more);
    let (mark, depth) = (own.word(0), own.word(1));
    own.give(rt_json_read_enter);
    own.give(rt_json_read_more);
    assert_eq!(own.string(rt_json_read_key), "a");
    own.give(rt_json_read_enter);
    // SAFETY: a reader that was there.
    unsafe { rt_json_read_back(own.reader, mark, depth) };
    assert_eq!(own.string(rt_json_read_raw), r#"{"a":[1]}"#);
    own.give(rt_json_read_more);
    own.give(rt_json_read_skip);
    assert_eq!(own.give(rt_json_read_more), 2);
    own.give(rt_json_read_end);
}

#[test]
fn each_value_has_its_pointer() {
    let _core = start();
    let own = Reading::open(r#"{"a/b":[0,{"~":true}],"c":"x"}"#);
    own.give(rt_json_read_enter);
    own.give(rt_json_read_more);
    own.string(rt_json_read_key);
    let list_mark = own.word(0);
    own.give(rt_json_read_enter);
    own.give(rt_json_read_more);
    own.give(rt_json_read_skip);
    own.give(rt_json_read_more);
    own.give(rt_json_read_enter);
    own.give(rt_json_read_more);
    own.string(rt_json_read_key);
    let inner = own.word(0);
    own.give(rt_json_read_skip);
    own.give(rt_json_read_more);
    own.give(rt_json_read_more);
    own.give(rt_json_read_more);
    own.string(rt_json_read_key);
    let last = own.word(0);
    let places = [format!("{last}"), format!("{inner}/x"), "0/~1".to_owned(), format!("{list_mark}")];
    assert_eq!(own.pointers(&places), ["/c", "/a~1b/1/~0/x", "/~1", "/a~1b"]);
}

#[test]
fn a_pointer_has_no_key_that_makes_it_too_long() {
    let _core = start();
    let (long, most) = ("k".repeat(1 << 16), "m".repeat(1023));
    for (key, expected) in [(&long, "/…/b/x".to_owned()), (&most, format!("/{most}/…/x"))] {
        let own = Reading::open(&format!(r#"{{"{key}":{{"b":0}}}}"#));
        for _ in 0..2 {
            own.give(rt_json_read_enter);
            own.give(rt_json_read_more);
            own.string(rt_json_read_key);
        }
        let place = format!("{}/x", own.word(0));
        own.give(rt_json_read_skip);
        assert_eq!(own.pointers(&[place]), [expected]);
    }
}

#[test]
fn a_repeated_key_leaves_its_last_value() {
    let _core = start();
    let cases = [
        (r#"{"a": 1, "b": [ {"c":1,"c":"\u0041"} ], "a": {"x": 1e2}}"#, r#"{"a":{"x":1e2},"b":[{"c":"\u0041"}]}"#),
        (r#"{"a": 1, "b": 2}"#, r#"{"a": 1, "b": 2}"#),
    ];
    for (text, expected) in cases {
        assert_eq!(Reading::open(text).string(rt_json_read_unique), expected);
    }
    let own = Reading::open("[1]");
    // SAFETY: the text and its reader.
    assert_eq!(unsafe { rt_json_read_unique(own.text, own.reader, HEAP) }, own.text);
}

#[test]
fn a_value_of_any_type_is_the_one_of_json_parse() {
    let _core = start();
    let own = Reading::open("[7,8]");
    let made = list(UNKNOWNS, (kind::UNION_24, 24));
    let _made = Heap::root(NonNull::new(made).expect("an array"));
    own.give(rt_json_read_enter);
    for _ in 0..2 {
        own.give(rt_json_read_more);
        // SAFETY: the text, its reader and a live array of `unknown`.
        unsafe { rt_json_read_unknown(own.text, own.reader, made) };
    }
    assert_eq!(
        elements::<Unknown>(made).iter().map(|value| value.as_number()).collect::<Vec<_>>(),
        [Some(7.0), Some(8.0)]
    );
    assert_eq!(own.give(rt_json_read_more), 2);
}

#[test]
fn what_is_not_json_is_thrown_with_its_place() {
    let _core = start();
    let unended = Reading::new("\"a");
    let (code, _) =
        said(caught(|| unended.give(rt_json_read_open)).or_else(|| caught(|| _ = unended.string(rt_json_read_text))));
    assert_eq!(code, "ERR_JSON_SYNTAX");
    let own = Reading::open("[1,\n x]");
    own.give(rt_json_read_enter);
    own.give(rt_json_read_more);
    own.give(rt_json_read_skip);
    own.give(rt_json_read_more);
    let expected = ("ERR_JSON_SYNTAX".to_owned(), "JSON at line 2, column 2: unexpected character".to_owned());
    assert_eq!(said(caught(|| _ = own.give(rt_json_read_next))), expected);
    let two = Reading::open("1 2");
    two.give(rt_json_read_skip);
    assert_eq!(said(caught(|| two.give(rt_json_read_end))).0, "ERR_JSON_SYNTAX");
}

#[test]
fn a_text_is_read_again_so_many_times() {
    const TIMES: usize = 1 << 20;
    let _core = start();
    let own = Reading::open("[1,2]");
    let again = |times: usize| {
        for _ in 0..times {
            own.give(rt_json_read_skip);
            // SAFETY: the reader was at the start of the text.
            unsafe { rt_json_read_back(own.reader, 0, 0) };
        }
    };
    again(1_000);
    let failed = caught(|| again(TIMES));
    assert_eq!(said(failed).0, "ERR_JSON_UNION");
    let next = caught(|| _ = own.give(rt_json_read_next));
    assert_eq!(said(next).0, "ERR_JSON_UNION", "and no more after it");
}
