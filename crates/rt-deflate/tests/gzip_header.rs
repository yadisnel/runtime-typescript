//! The gzip header is read in constant memory and time per byte, however long its optional fields are, and a wrong
//! byte is reported when it arrives (RFC 1952, 2.3).

use rt_deflate::gzip::{GzipDecoder, GzipError, compress};

const FHCRC: u8 = 2;
const FEXTRA: u8 = 4;
const FNAME: u8 = 8;
const FCOMMENT: u8 = 16;

fn fixed(flags: u8) -> Vec<u8> {
    vec![0x1f, 0x8b, 8, flags, 0, 0, 0, 0, 0, 255]
}

/// Length of what the decoder holds, as its `Debug` text shows it.
fn held(decoder: &GzipDecoder) -> usize {
    format!("{decoder:?}").len()
}

#[test]
fn a_name_that_never_ends_is_not_kept() {
    for flag in [FNAME, FCOMMENT] {
        let mut decoder = GzipDecoder::new();
        let mut out = Vec::new();
        decoder.feed(&fixed(flag), &mut out).expect("a valid start");
        let start = held(&decoder);
        for _ in 0..1_000 {
            decoder.feed(&[b'n'; 1_000], &mut out).expect("a longer name");
        }
        assert!(held(&decoder) < start + 100, "{} bytes against {start}", held(&decoder));
        assert!(!decoder.at_member_boundary());
        assert!(out.is_empty());
    }
}

#[test]
fn long_fields_are_skipped_in_pieces_of_any_size() {
    let mut data = fixed(FHCRC | FEXTRA | FNAME | FCOMMENT);
    data.extend_from_slice(&u16::MAX.to_le_bytes());
    data.extend(std::iter::repeat_n(0, usize::from(u16::MAX)));
    data.extend(std::iter::repeat_n(b'n', 70_000));
    data.push(0);
    data.extend(std::iter::repeat_n(b'c', 70_000));
    data.push(0);
    let [low, high, ..] = rt_hash::crc32(&data).to_le_bytes();
    data.extend_from_slice(&[low, high]);
    data.extend_from_slice(&compress(b"data", 6)[10..]);
    for size in [1, 3, 4_096, data.len()] {
        let mut decoder = GzipDecoder::new();
        let mut out = Vec::new();
        for piece in data.chunks(size) {
            decoder.feed(piece, &mut out).expect("a valid stream");
        }
        assert!(decoder.at_member_boundary(), "pieces of {size}");
        assert_eq!(out, b"data", "pieces of {size}");
    }
}

#[test]
fn empty_optional_fields_are_valid() {
    let mut data = fixed(FEXTRA | FNAME | FCOMMENT);
    data.extend_from_slice(&[0, 0, 0, 0]);
    data.extend_from_slice(&compress(b"data", 6)[10..]);
    let mut out = Vec::new();
    GzipDecoder::new().feed(&data, &mut out).expect("a valid stream");
    assert_eq!(out, b"data");
}

#[test]
fn a_wrong_byte_is_an_error_when_it_arrives() {
    let cases: [&[u8]; 5] =
        [&[0], &[0x1f, 0], &[0x1f, 0x8b, 7], &[0x1f, 0x8b, 8, 0x20], &[0x1f, 0x8b, 8, 0x80]];
    for bytes in cases {
        let (last, start) = bytes.split_last().expect("at least one byte");
        let mut decoder = GzipDecoder::new();
        decoder.feed(start, &mut Vec::new()).expect("a valid start");
        assert_eq!(decoder.feed(&[*last], &mut Vec::new()), Err(GzipError::Header), "{bytes:02x?}");
    }
}
