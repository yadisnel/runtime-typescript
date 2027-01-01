//! `JSON.parse` and the objects it makes, called as compiled code calls them.

use std::ptr::NonNull;

use crate::common::Core;
use crate::frames::caught;
use rt_abi::array::Array;
use rt_abi::dynamic::Unknown;
use rt_abi::entry::{
    rt_alloc_array, rt_alloc_heap, rt_array_grow, rt_string_buffer_append, rt_string_buffer_finish,
    rt_string_buffer_new, rt_string_from_utf8,
};
use rt_abi::entry::{rt_array_write_check, rt_object_is_frozen};
use rt_abi::error::ErrorObject;
use rt_abi::json_entry::{
    rt_dynamic_find, rt_dynamic_keys, rt_dynamic_values, rt_json_object, rt_json_parse, rt_list_length, rt_unknown_list,
};
use rt_abi::json_write::{
    rt_json_bigint_fail, rt_json_enter, rt_json_indent, rt_json_integer, rt_json_key, rt_json_leave, rt_json_number,
    rt_json_string,
};
use rt_abi::object::kind;
use rt_abi::string_object::bytes;
use rt_abi::{HELD_OPTIONAL, HELD_UNION, LIST, UNKNOWN_LIST};
use rt_gc::header::{Header, Region};
use rt_gc::object::header;
use rt_gc::{Arena, CollectKind, Heap, TypeInfo};

const HEAP: u8 = 0;
const ARENA: u8 = 1;
/// The arrays of `unknown` and those of numbers of a program.
const UNKNOWNS: u32 = 300;
const NUMBERS: u32 = 301;
const TUPLE: u32 = 302;
const TUPLE_SIZE: u32 = 0x70;
/// The arrays of objects.
const POINTERS: u32 = 303;
const I64: u32 = 1 << 6;
const U64: u32 = 1 << 7;
const F64: u32 = 1 << 8;
const POINTER: u32 = 1 << 9;
const BIGINT: u32 = 1 << 10;
const CLOSURE: u32 = 1 << 12;
static TYPES: &[u32] = &[
    4,
    UNKNOWNS,
    32 | LIST | UNKNOWN_LIST,
    1,
    25,
    2,
    24,
    HELD_UNION | 1 | I64 | U64 | F64 | POINTER | BIGINT | CLOSURE,
    NUMBERS,
    32 | LIST,
    1,
    25,
    2,
    8,
    F64,
    TUPLE,
    TUPLE_SIZE | LIST,
    0,
    23,
    0,
    8,
    1,
    12,
    1 << 3,
    16,
    1 << 6,
    24,
    HELD_OPTIONAL | F64,
    40,
    HELD_OPTIONAL | F64,
    56,
    HELD_UNION | F64 | POINTER,
    72,
    HELD_UNION | F64 | POINTER,
    88,
    POINTER,
    9,
    1 << 1,
    96,
    1 << 4,
    104,
    1 << 7,
    POINTERS,
    32 | LIST,
    1,
    25,
    2,
    8,
    POINTER,
];

fn start() -> Core {
    let core = Core::start();
    TypeInfo::register_table(TYPES);
    core
}

fn string(text: &[u8]) -> *mut u8 {
    // SAFETY: a text of that length.
    unsafe { rt_string_from_utf8(text.as_ptr(), text.len(), HEAP) }
}

fn list(ty: u32, element: (u32, u32)) -> *mut u8 {
    // SAFETY: a type of the program.
    unsafe { rt_alloc_array(ty, element.0, element.1, 0, HEAP) }
}

/// The value of `text`, which a root keeps.
fn parsed(text: &str) -> (Unknown, rt_gc::RootHandle) {
    let made = list(UNKNOWNS, (kind::UNION_24, 24));
    let root = Heap::root(NonNull::new(made).expect("an array"));
    let text = string(text.as_bytes());
    // The collector does not know where the stack of a test is.
    let _text = Heap::root(NonNull::new(text).expect("a string"));
    // SAFETY: a live string and a live empty array of `unknown`.
    unsafe { rt_json_parse(text, made) };
    (elements::<Unknown>(made)[0], root)
}

fn elements<'a, T>(array: *mut u8) -> &'a [T] {
    // SAFETY: a live array of `T`, which a root keeps.
    unsafe {
        let array = NonNull::new(array).expect("an array").cast::<Array>().as_ref();
        let first = NonNull::new(array.elements.cast::<T>()).unwrap_or(NonNull::dangling());
        std::slice::from_raw_parts(first.as_ptr(), usize::try_from(array.length).expect("a length"))
    }
}

/// The digits of a value that is held as an `i64` or as a `u64`.
fn long(value: Unknown) -> String {
    // SAFETY: a tag and two words of payload.
    let [tag, digits, _] = unsafe { std::mem::transmute::<Unknown, [u64; 3]>(value) };
    match tag {
        1 => format!("i64 {}", digits.cast_signed()),
        2 => format!("u64 {digits}"),
        _ => format!("tag {tag}"),
    }
}

/// The value as JSON, with the keys in their order.
fn shown(value: Unknown) -> String {
    for (known, text) in [(Unknown::NULL, "null"), (Unknown::UNDEFINED, "undefined")] {
        if value == known {
            return text.to_owned();
        }
    }
    for known in [true, false] {
        if value == Unknown::boolean(known) {
            return known.to_string();
        }
    }
    let Some(object) = value.as_object() else {
        return value.as_number().map_or_else(|| long(value), |number| number.to_string());
    };
    // SAFETY: a live object, with the header of its kind.
    let id = unsafe { header(object) }.type_id();
    let object = object.as_ptr();
    match id {
        // SAFETY: a live string.
        kind::STRING => format!("{:?}", String::from_utf8_lossy(unsafe { bytes(NonNull::new_unchecked(object)) })),
        UNKNOWNS => {
            format!("[{}]", elements::<Unknown>(object).iter().map(|v| shown(*v)).collect::<Vec<_>>().join(","))
        }
        _ => {
            // SAFETY: a live object.
            let (keys, values) = unsafe { (rt_dynamic_keys(object), rt_dynamic_values(object)) };
            let keys = elements::<NonNull<u8>>(keys).iter().map(|key| shown(Unknown::object(*key)));
            let pairs = keys.zip(elements::<Unknown>(values)).map(|(key, value)| format!("{key}:{}", shown(*value)));
            format!("{{{}}}", pairs.collect::<Vec<_>>().join(","))
        }
    }
}

/// The code and the message of the error of `text`.
fn refused(text: &str) -> (String, String) {
    let made = list(UNKNOWNS, (kind::UNION_24, 24));
    let _root = Heap::root(NonNull::new(made).expect("an array"));
    let text = string(text.as_bytes());
    // SAFETY: a live string and a live empty array of `unknown`.
    let error = caught(|| unsafe { rt_json_parse(text, made) }).expect("an error");
    said(error)
}

/// The code and the message of an error.
fn said(error: NonNull<u8>) -> (String, String) {
    // SAFETY: an error of the runtime, with a code and a message.
    unsafe {
        let error = error.cast::<ErrorObject>().as_ref();
        let text = |string: *mut u8| String::from_utf8_lossy(bytes(NonNull::new(string).expect("a text"))).into_owned();
        (text(error.code), text(error.message))
    }
}

#[test]
fn each_kind_of_value_is_read() {
    let _core = start();
    let same = [
        "null",
        "true",
        "false",
        "0",
        "-1.5",
        "[]",
        "{}",
        "\"a\"",
        "[1,[2,[3]],\"x\"]",
        "{\"a\":{\"b\":[]},\"c\":null}",
        "[{\"a\":1},{\"a\":2}]",
    ];
    for text in same {
        assert_eq!(shown(parsed(text).0), text);
    }
    assert_eq!(shown(parsed(" [ 1 , {\"k\\u00e9y\" : \"\\n\\ud83d\\ude00\"} ] ").0), "[1,{\"kéy\":\"\\n😀\"}]");
}

#[test]
fn the_keys_are_in_the_order_of_ecmascript() {
    let _core = start();
    let cases = [
        (r#"{"b":1,"a":2,"1":3,"0":4}"#, r#"{"0":4,"1":3,"b":1,"a":2}"#),
        (r#"{"a":1,"b":2,"a":3}"#, r#"{"a":3,"b":2}"#),
        (
            r#"{"01":1,"-1":2,"4294967295":3,"4294967294":4,"1.0":5,"":6}"#,
            r#"{"4294967294":4,"01":1,"-1":2,"4294967295":3,"1.0":5,"":6}"#,
        ),
        (r#"{"__proto__":1,"length":2}"#, r#"{"__proto__":1,"length":2}"#),
    ];
    for (text, expected) in cases {
        assert_eq!(shown(parsed(text).0), expected);
    }
}

#[test]
fn an_object_with_many_keys_finds_each_one() {
    const COUNT: usize = 3000;
    let _core = start();
    let pairs =
        (0..COUNT).rev().map(|at| if at % 3 == 0 { format!("\"{at}\":{at}") } else { format!("\"k{at}\":{at}") });
    let (value, _root) = parsed(&format!("{{{},\"k1\":-1}}", pairs.collect::<Vec<_>>().join(",")));
    Heap::collect(CollectKind::Major);
    let object = value.as_object().expect("an object").as_ptr();
    // SAFETY: a live object and live strings.
    let (find, values) =
        unsafe { (|key: &str| rt_dynamic_find(object, string(key.as_bytes())), rt_dynamic_values(object)) };
    let values = elements::<Unknown>(values);
    assert_eq!(values.len(), COUNT);
    let at = |key: &str| values[usize::try_from(find(key)).expect("a key")].as_number().expect("a number");
    assert_eq!((at("0"), at("2997"), at("k2"), at("k2999"), at("k1")), (0.0, 2997.0, 2.0, 2999.0, -1.0));
    assert_eq!((find("0"), find("3"), find("1"), find("k0"), find("")), (0, 1, -1, -1, -1));
}

#[test]
fn a_text_that_is_not_json_says_where() {
    let _core = start();
    let cases = [
        ("", "ERR_JSON_SYNTAX", "JSON at line 1, column 1: the text ends before the value does"),
        ("{\n \"é\": tru}", "ERR_JSON_SYNTAX", "JSON at line 2, column 7: unexpected character"),
        ("[1,]", "ERR_JSON_SYNTAX", "JSON at line 1, column 4: unexpected character"),
        ("1 2", "ERR_JSON_SYNTAX", "JSON at line 1, column 3: unexpected character after the value"),
    ];
    for (text, code, message) in cases {
        assert_eq!(refused(text), (code.to_owned(), message.to_owned()), "{text}");
    }
    let nested = |depth: usize| "[".repeat(depth) + &"]".repeat(depth);
    assert_eq!(shown(parsed(&nested(512)).0), nested(512));
    assert_eq!(refused(&nested(513)).0, "ERR_JSON_DEPTH");
}

#[test]
fn an_array_of_unknown_values_is_its_own_list() {
    let _core = start();
    let (value, _root) = parsed("[[1],{}]");
    let array = value.as_object().expect("an array").as_ptr();
    // SAFETY: live objects.
    unsafe {
        assert_eq!(rt_unknown_list(array), array);
        assert_eq!(rt_array_write_check(array), array);
        assert_eq!(rt_list_length(array), 2);
        assert!(rt_dynamic_keys(array).is_null() && rt_dynamic_values(array).is_null());
        assert_eq!(rt_dynamic_find(array, string(b"length")), -2);
        let text = string(b"x");
        assert_eq!(rt_list_length(text), -1);
        assert!(caught(|| _ = rt_unknown_list(text)).is_some());
    }
}

#[test]
fn the_elements_of_any_list_are_read_by_how_it_holds_them() {
    let _core = start();
    // SAFETY: new objects of the types of the program, filled as their types say.
    unsafe {
        let numbers = list(NUMBERS, (kind::RAW, 8));
        assert_eq!(shown(Unknown::object(NonNull::new_unchecked(rt_unknown_list(numbers)))), "[]");
        rt_array_grow(numbers, kind::RAW, 8, 2);
        let array = NonNull::new_unchecked(numbers).cast::<Array>().as_mut();
        NonNull::new_unchecked(array.elements).cast::<[f64; 2]>().write([1.5, -2.0]);
        array.length = 2;
        assert_eq!(rt_list_length(numbers), 2);
        let copy = rt_unknown_list(numbers);
        assert_eq!(shown(Unknown::object(NonNull::new_unchecked(copy))), "[1.5,-2]");
        assert_eq!(rt_array_write_check(numbers), numbers);
        assert!(caught(|| _ = rt_array_write_check(copy)).is_some());
        assert_eq!(rt_object_is_frozen(copy), 0);

        let tuple = NonNull::new_unchecked(rt_alloc_heap(TUPLE, TUPLE_SIZE));
        tuple.add(8).write(1);
        tuple.add(9).write(200);
        tuple.add(12).cast::<i32>().write(-7);
        tuple.add(16).cast::<i64>().write(i64::MIN + 1);
        tuple.add(32).cast::<f64>().write(0.25);
        tuple.add(40).write(2);
        tuple.add(64).cast::<f64>().write(4.0);
        tuple.add(72).write(1);
        tuple.add(80).cast::<*mut u8>().write(string(b"in a union"));
        tuple.add(96).cast::<u32>().write(u32::MAX);
        tuple.add(104).cast::<u64>().write(1 << 63);
        assert_eq!(rt_list_length(tuple.as_ptr()), 11);
        let texts = shown(Unknown::object(NonNull::new_unchecked(rt_unknown_list(tuple.as_ptr()))));
        assert_eq!(
            texts,
            "[true,-7,i64 -9223372036854775807,0.25,undefined,4,\"in a union\",null,200,4294967295,u64 9223372036854775808]"
        );
        let longs = [
            (1 << 53, 1 << 53, "9007199254740992", "9007199254740992"),
            (-(1 << 53), 7, "-9007199254740992", "7"),
            ((1 << 53) + 1, (1 << 53) + 1, "i64 9007199254740993", "i64 9007199254740993"),
            (-(1 << 53) - 1, (1 << 63) - 1, "i64 -9007199254740993", "i64 9223372036854775807"),
            (i64::MIN, u64::MAX, "i64 -9223372036854775808", "u64 18446744073709551615"),
        ];
        for (signed, unsigned, first, second) in longs {
            tuple.add(16).cast::<i64>().write(signed);
            tuple.add(104).cast::<u64>().write(unsigned);
            let held = elements::<Unknown>(rt_unknown_list(tuple.as_ptr()));
            assert_eq!([shown(held[2]), shown(held[10])], [first, second]);
        }
    }
}

#[test]
fn the_list_of_a_tuple_of_the_frame_goes_where_its_values_are() {
    let _core = start();
    rt_abi::stack::use_thread_stack();
    let mut frame = [0_u64; TUPLE_SIZE as usize / 8];
    frame[0] = Header::in_frame(TUPLE).bits();
    let text = b"of the request";
    // SAFETY: a tuple as its type says, in a frame that is there until the end.
    unsafe {
        let _arena = Arena::enter();
        frame[9] = 1;
        frame[10] = rt_string_from_utf8(text.as_ptr(), text.len(), ARENA).expose_provenance() as u64;
        let list = rt_unknown_list((&raw mut frame).cast());
        assert_eq!(header(NonNull::new_unchecked(list)).region(), Region::Arena);
        assert_eq!(shown(elements::<Unknown>(list)[6]), "\"of the request\"");
    }
}

#[test]
fn a_collection_while_it_reads_keeps_what_it_made() {
    let _core = start();
    let row = r#"{"id":1,"name":"a longer text","tags":["x","y"],"9":{"a":[null]}}"#;
    let ordered = r#"{"9":{"a":[null]},"id":1,"name":"a longer text","tags":["x","y"]}"#;
    let all = |row: &str| format!("[{}]", vec![row; 20_000].join(","));
    let (value, _root) = parsed(&all(row));
    Heap::collect(CollectKind::Major);
    assert_eq!(shown(value), all(ordered));
}

#[test]
fn an_object_of_given_keys_has_them_in_order() {
    let _core = start();
    let (names, _names) = parsed(r#"["b","7","a","1"]"#);
    let (values, _values) = parsed("[1,2,3,4]");
    let keys = list(kind::ARRAY, (kind::POINTER, 8));
    let made = list(UNKNOWNS, (kind::UNION_24, 24));
    let _roots = [keys, made].map(|array| Heap::root(NonNull::new(array).expect("an array")));
    // SAFETY: live arrays; the strings of the first go in the second, which has room for them.
    unsafe {
        let names = elements::<Unknown>(names.as_object().expect("an array").as_ptr());
        rt_array_grow(keys, kind::POINTER, 8, 4);
        let array = NonNull::new_unchecked(keys).cast::<Array>().as_mut();
        for (at, name) in names.iter().enumerate() {
            NonNull::new_unchecked(array.elements).cast().add(at).write(name.as_object().expect("a string"));
        }
        array.length = 4;
        rt_json_object(keys, values.as_object().expect("an array").as_ptr(), made);
    }
    assert_eq!(shown(elements::<Unknown>(made)[0]), r#"{"1":4,"7":2,"b":1,"a":3}"#);
}

#[test]
fn each_kind_of_value_is_written() {
    let _core = start();
    // SAFETY: a live buffer and live strings.
    let text = unsafe {
        let buffer = rt_string_buffer_new(HEAP);
        let _root = Heap::root(NonNull::new(buffer).expect("a buffer"));
        rt_string_buffer_append(buffer, string(b"{"));
        rt_json_key(buffer, string(b"a\""));
        rt_json_string(buffer, string("é\n\u{1}".as_bytes()));
        rt_json_key(buffer, string(b""));
        rt_json_number(buffer, -0.5);
        rt_json_key(buffer, string(b"no"));
        rt_json_number(buffer, f64::NAN);
        for (value, is_unsigned) in [(i64::MIN, 0), (-1, 1), (7, 0)] {
            rt_json_key(buffer, string(b"n"));
            rt_json_integer(buffer, value, is_unsigned);
        }
        rt_string_buffer_append(buffer, string(b"}"));
        rt_string_buffer_finish(buffer, HEAP)
    };
    let expected = concat!(
        r#"{"a\"":"é\n\u0001","":-0.5,"no":null,"n":-9223372036854775808,"#,
        r#""n":18446744073709551615,"n":7}"#
    );
    // SAFETY: live strings.
    unsafe {
        assert_eq!(String::from_utf8_lossy(bytes(NonNull::new_unchecked(text))), expected);
        let lines = rt_json_indent(string(br#"{"a":[1,[]]}"#), string(b" "), HEAP);
        assert_eq!(bytes(NonNull::new_unchecked(lines)), b"{\n \"a\": [\n  1,\n  []\n ]\n}");
    }
}

#[test]
fn an_object_inside_itself_is_an_error() {
    let _core = start();
    let open = list(POINTERS, (kind::POINTER, 8));
    let _root = Heap::root(NonNull::new(open).expect("an array"));
    let (value, _value) = parsed("[[],[],[]]");
    let objects = elements::<Unknown>(value.as_object().expect("an array").as_ptr());
    let objects: Vec<*mut u8> = objects.iter().map(|value| value.as_object().expect("an object").as_ptr()).collect();
    // SAFETY: a live array of objects and live objects.
    unsafe {
        rt_json_enter(open, objects[0]);
        rt_json_enter(open, objects[1]);
        rt_json_leave(open);
        rt_json_enter(open, objects[1]);
        rt_json_enter(open, objects[2]);
        assert_eq!(elements::<*mut u8>(open), objects);
        let error = caught(|| rt_json_enter(open, objects[1])).expect("an error");
        assert_eq!(said(error).0, "ERR_JSON_CYCLE");
        assert_eq!(elements::<*mut u8>(open), objects);
        assert_eq!(said(caught(|| rt_json_bigint_fail()).expect("an error")).0, "ERR_JSON_BIGINT");
    }
}
