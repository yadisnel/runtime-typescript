//! The decoders of the Encoding Standard against its own `indexes.json` and `encodings.json` (021 FR-006).
//!
//! `RT_INDEXES_BLESS=1` writes the indexes of `data/` from `indexes.json`.

use std::path::Path;

use rt_json_core::{Value, parse};
use rt_std_web::encoding::{Encoding, Malformed, Options, State, decode};

const LAST: Options = Options { fatal: false, keeps_mark: false, is_partial: false };
const FATAL: Options = Options { fatal: true, ..LAST };
const PARTIAL: Options = Options { is_partial: true, ..LAST };

fn indexes() -> Value {
    parse(include_bytes!("data/whatwg/indexes.json")).unwrap()
}

/// The code points of an index by their pointer, with 0 where there is none.
fn points(indexes: &Value, name: &str) -> Vec<u32> {
    let list = indexes.get(name).and_then(Value::as_array).unwrap();
    list.iter().map(|point| point.as_u64().map_or(0, |point| u32::try_from(point).unwrap())).collect()
}

fn low(points: &[u32]) -> Vec<u8> {
    points.iter().flat_map(|point| point.to_le_bytes()[..2].to_vec()).collect()
}

fn check_file(name: &str, expected: &[u8]) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("data").join(name);
    if std::env::var_os("RT_INDEXES_BLESS").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, expected).unwrap();
    }
    assert!(std::fs::read(&path).unwrap() == expected, "{name} is not what the standard says");
}

fn text(encoding: Encoding, bytes: &[u8]) -> String {
    decode(encoding, &mut State::default(), bytes, LAST).unwrap()
}

/// The encodings with a byte for each character that have an index of their own, in the order of [`Encoding::ALL`].
fn single_byte() -> impl Iterator<Item = (Encoding, String)> {
    let first = Encoding::Ibm866 as usize;
    let last = Encoding::MacCyrillic as usize;
    Encoding::ALL[first..=last].iter().map(|&encoding| {
        // The right to left texts in their visual and in their logical order have the same characters.
        let index = if encoding == Encoding::Iso8859x8I { Encoding::Iso8859x8 } else { encoding };
        (encoding, index.name().to_owned())
    })
}

#[test]
fn the_indexes_are_those_of_the_standard() {
    let indexes = indexes();
    for name in ["gb18030", "big5", "euc-kr", "jis0208", "jis0212"] {
        check_file(&format!("{name}.bin"), &low(&points(&indexes, name)));
    }
    let big5 = points(&indexes, "big5");
    let mut plane = vec![0_u8; big5.len().div_ceil(8)];
    for (pointer, _) in big5.iter().enumerate().filter(|(_, point)| **point > 0xFFFF) {
        plane[pointer / 8] |= 1 << (pointer % 8);
    }
    check_file("big5-plane.bin", &plane);
    check_file(
        "single-byte.bin",
        &single_byte().flat_map(|(_, name)| low(&points(&indexes, &name))).collect::<Vec<_>>(),
    );
    let ranges = indexes.get("gb18030-ranges").and_then(Value::as_array).unwrap();
    let numbers = ranges.iter().flat_map(|range| range.as_array().unwrap());
    let ranges = numbers.flat_map(|number| u32::try_from(number.as_u64().unwrap()).unwrap().to_le_bytes());
    check_file("gb18030-ranges.bin", &ranges.collect::<Vec<_>>());
}

#[test]
fn every_label_names_its_encoding() {
    let groups = parse(include_bytes!("data/whatwg/encodings.json")).unwrap();
    let mut read = 0;
    for group in groups.as_array().unwrap() {
        for encoding in group.get("encodings").and_then(Value::as_array).unwrap() {
            let name = encoding.get("name").and_then(Value::as_str).unwrap().to_ascii_lowercase();
            let expected = if name == "replacement" { None } else { Some(name) };
            for label in encoding.get("labels").and_then(Value::as_array).unwrap() {
                let label = format!("\t {}\r\n", label.as_str().unwrap().to_ascii_uppercase());
                assert_eq!(Encoding::of_label(&label).map(Encoding::name), expected.as_deref(), "{label:?}");
                read += 1;
            }
        }
    }
    assert!(read > 200, "{read} labels");
    assert_eq!(Encoding::of_label("utf-7"), None);
    // A blank that is not one of ASCII is part of the label.
    assert_eq!(Encoding::of_label("utf-8\u{a0}"), None);
}

#[test]
fn a_byte_for_each_character() {
    let indexes = indexes();
    for (encoding, name) in single_byte() {
        for (byte, point) in (0x80..=0xFF).zip(points(&indexes, &name)) {
            let expected = if point == 0 { '\u{fffd}' } else { char::from_u32(point).unwrap() };
            assert_eq!(text(encoding, &[b'a', byte, b'z']), format!("a{expected}z"), "{name} {byte:x}");
        }
    }
    assert_eq!(text(Encoding::UserDefined, &[0x7F, 0x80, 0xFF]), "\u{7f}\u{f780}\u{f7ff}");
}

/// Checks the pointers of an index, whose bytes `bytes` gives.
fn check_pointers(encoding: Encoding, name: &str, bytes: impl Fn(usize) -> Option<Vec<u8>>) {
    let mut read = 0;
    for (pointer, point) in points(&indexes(), name).into_iter().enumerate().filter(|(_, point)| *point != 0) {
        let Some(bytes) = bytes(pointer) else { continue };
        let expected = char::from_u32(point).unwrap().to_string();
        assert_eq!(text(encoding, &bytes), expected, "{name} {pointer}: {bytes:x?}");
        // A chunk that ends in the middle of the character keeps its start.
        let mut state = State::default();
        let first = decode(encoding, &mut state, &bytes[..1], PARTIAL).unwrap();
        let mut state = State::from_bytes(state.to_bytes());
        let second = decode(encoding, &mut state, &bytes[1..], LAST).unwrap();
        assert_eq!((first.as_str(), second), ("", expected), "{name} {pointer} in two chunks");
        read += 1;
    }
    assert!(read > 5000, "{name}: {read}");
}

fn byte(number: usize) -> u8 {
    u8::try_from(number).unwrap()
}

#[test]
fn every_character_of_two_bytes() {
    let chinese = |pointer: usize| {
        let trail = pointer % 190;
        Some(vec![byte(pointer / 190 + 0x81), byte(trail + if trail < 0x3F { 0x40 } else { 0x41 })])
    };
    check_pointers(Encoding::Gb18030, "gb18030", chinese);
    check_pointers(Encoding::Gbk, "gb18030", chinese);
    check_pointers(Encoding::Big5, "big5", |pointer| {
        let trail = pointer % 157;
        Some(vec![byte(pointer / 157 + 0x81), byte(trail + if trail < 0x3F { 0x40 } else { 0x62 })])
    });
    check_pointers(Encoding::EucKr, "euc-kr", |pointer| {
        Some(vec![byte(pointer / 190 + 0x81), byte(pointer % 190 + 0x41)])
    });
}

#[test]
fn every_japanese_character() {
    let row = |pointer: usize| (pointer / 94, pointer % 94);
    check_pointers(Encoding::EucJp, "jis0208", |pointer| {
        let (row, cell) = row(pointer);
        (row < 94).then(|| vec![byte(row + 0xA1), byte(cell + 0xA1)])
    });
    check_pointers(Encoding::EucJp, "jis0212", |pointer| {
        let (row, cell) = row(pointer);
        Some(vec![0x8F, byte(row + 0xA1), byte(cell + 0xA1)])
    });
    check_pointers(Encoding::ShiftJis, "jis0208", |pointer| {
        let (lead, trail) = (pointer / 188, pointer % 188);
        let lead = lead + if lead < 0x1F { 0x81 } else { 0xC1 };
        // The pointers of private use have another character.
        let is_private = (8836..=10715).contains(&pointer);
        (!is_private).then(|| vec![byte(lead), byte(trail + if trail < 0x3F { 0x40 } else { 0x41 })])
    });
    for (pointer, point) in points(&indexes(), "jis0208").into_iter().enumerate().take(94 * 94) {
        let (row, cell) = row(pointer);
        let bytes = [0x1B, b'$', b'B', byte(row + 0x21), byte(cell + 0x21), 0x1B, b'(', b'B', b'z'];
        let expected = char::from_u32(point).filter(|_| point != 0).unwrap_or('\u{fffd}');
        assert_eq!(text(Encoding::Iso2022Jp, &bytes), format!("{expected}z"), "{pointer}");
    }
}

#[test]
fn the_ranges_of_gb18030() {
    let cases: [(&[u8], &str); 8] = [
        (&[0x81, 0x30, 0x81, 0x30], "\u{80}"),
        (&[0x81, 0x35, 0xF4, 0x37], "\u{e7c7}"),
        (&[0x84, 0x31, 0xA4, 0x39], "\u{ffff}"),
        (&[0x84, 0x31, 0xA5, 0x30], "\u{fffd}"),
        (&[0x90, 0x30, 0x81, 0x30], "\u{10000}"),
        (&[0xE3, 0x32, 0x9A, 0x35], "\u{10ffff}"),
        (&[0xE3, 0x32, 0x9A, 0x36], "\u{fffd}"),
        (&[0x80, 0xFF], "€\u{fffd}"),
    ];
    for (bytes, expected) in cases {
        assert_eq!(text(Encoding::Gb18030, bytes), expected, "{bytes:x?}");
    }
}

#[test]
fn the_bytes_after_a_wrong_one_are_read_again() {
    let cases: [(Encoding, &[u8], &str); 27] = [
        (Encoding::Utf8, b"a\xC0\xE2\x82z\xF0\x9F", "a\u{fffd}\u{fffd}z\u{fffd}"),
        (Encoding::Utf8, b"\xED\xA0\x80", "\u{fffd}\u{fffd}\u{fffd}"),
        (Encoding::Utf16Le, b"\x00\xD8a\x00\x00\xDCb", "\u{fffd}a\u{fffd}\u{fffd}"),
        (Encoding::Utf16Le, b"\x3D\xD8\x00\xDE", "😀"),
        (Encoding::Utf16Be, b"\xD8\x3D\xDE\x00\xD8\x3D\xDE", "😀\u{fffd}"),
        (Encoding::Gb18030, b"\x81 ", "\u{fffd} "),
        (Encoding::Gb18030, b"\x81\xFF", "\u{fffd}"),
        (Encoding::Gb18030, b"\x810a", "\u{fffd}0a"),
        (Encoding::Gb18030, b"\x810\x81a", "\u{fffd}0\u{4e64}"),
        (Encoding::Gb18030, b"\x810\x81", "\u{fffd}"),
        (Encoding::Big5, b"\x81 \x80\x81\x80\x87", "\u{fffd} \u{fffd}\u{fffd}\u{fffd}"),
        (Encoding::Big5, b"\x88\x62\x88\x64\x88\xA3\x88\xA5", "Ê̄Ê̌ê̄ê̌"),
        (Encoding::EucKr, b"\x81 \xFF\x81\xFF\x81", "\u{fffd} \u{fffd}\u{fffd}\u{fffd}"),
        (Encoding::EucJp, b"\x8E\xB1\x8Ea\x8E\xE0\xFF\x8E", "ｱ\u{fffd}a\u{fffd}\u{fffd}\u{fffd}"),
        (Encoding::EucJp, b"\x8Fa\x8F\xA1a\x8F\xA1\xFF\x8F\xA1", "\u{fffd}a\u{fffd}a\u{fffd}\u{fffd}"),
        (Encoding::EucJp, b"\xA1a\xA1\xFF", "\u{fffd}a\u{fffd}"),
        (Encoding::ShiftJis, b"\x80\xB1\xA0\xFD\x81 \x81\xFD\x81", "\u{80}ｱ\u{fffd}\u{fffd}\u{fffd} \u{fffd}\u{fffd}"),
        (Encoding::ShiftJis, b"\xF0\x40\xF9\xFC", "\u{e000}\u{e757}"),
        (Encoding::Iso2022Jp, b"\x1B(J\\~a\x1B(I1\x1B(B\\\x0E", "¥‾aｱ\\\u{fffd}"),
        (Encoding::Iso2022Jp, b"\x1B(I\x20", "\u{fffd}"),
        (Encoding::Iso2022Jp, b"\x1B$x", "\u{fffd}$x"),
        (Encoding::Iso2022Jp, b"\x1B$", "\u{fffd}$"),
        (Encoding::Iso2022Jp, b"\x1B", "\u{fffd}"),
        (Encoding::Iso2022Jp, b"\x1B$B\x1B(Ba", "\u{fffd}a"),
        (Encoding::Iso2022Jp, b"\x1B$@$\x1B(Ba", "\u{fffd}a"),
        (Encoding::Iso2022Jp, b"\x1B$B$ $", "\u{fffd}\u{fffd}"),
        (Encoding::Iso2022Jp, b"\x1B$B \x1B(B", "\u{fffd}"),
    ];
    for (encoding, bytes, expected) in cases {
        assert_eq!(text(encoding, bytes), expected, "{encoding:?} {bytes:x?}");
        if expected.contains('\u{fffd}') {
            assert_eq!(
                decode(encoding, &mut State::default(), bytes, FATAL),
                Err(Malformed),
                "{encoding:?} {bytes:x?}"
            );
        }
        // The text is the same a byte at a time.
        let (mut state, mut out) = (State::default(), String::new());
        for byte in bytes {
            out += &decode(encoding, &mut state, &[*byte], PARTIAL).unwrap();
            state = State::from_bytes(state.to_bytes());
        }
        out += &decode(encoding, &mut state, &[], LAST).unwrap();
        assert_eq!((out.as_str(), state), (expected, State::default()), "{encoding:?} {bytes:x?} a byte at a time");
    }
}

#[test]
fn the_byte_order_mark_is_no_part_of_the_text() {
    let marked = b"\xEF\xBB\xBF\xEF\xBB\xBFa";
    assert_eq!(text(Encoding::Utf8, marked), "\u{feff}a");
    let kept = Options { keeps_mark: true, ..LAST };
    assert_eq!(decode(Encoding::Utf8, &mut State::default(), marked, kept).unwrap(), "\u{feff}\u{feff}a");
    assert_eq!(text(Encoding::Utf16Le, b"\xFF\xFEa\0"), "a");
    assert_eq!(text(Encoding::Utf16Be, b"\xFE\xFF\0a"), "a");
    // gb18030 can write the mark, which is a character there.
    assert_eq!(text(Encoding::Gb18030, b"\x84\x31\x95\x33a"), "\u{feff}a");
    let mut state = State::default();
    for (chunk, expected) in
        [(&b"\xEF"[..], ""), (b"\xBB", ""), (b"\xBF", ""), (b"a", "a"), (b"\xEF\xBB\xBF", "\u{feff}")]
    {
        assert_eq!(decode(Encoding::Utf8, &mut state, chunk, PARTIAL).unwrap(), expected);
    }
}

#[test]
fn an_error_leaves_the_decoder_new() {
    let mut state = State::default();
    let partial = Options { fatal: true, ..PARTIAL };
    assert_eq!(decode(Encoding::Utf8, &mut state, b"\xE2\x82", partial).as_deref(), Ok(""));
    assert_ne!(state, State::default());
    assert_eq!(decode(Encoding::Utf8, &mut state, b"a", partial), Err(Malformed));
    assert_eq!(state, State::default());
}
