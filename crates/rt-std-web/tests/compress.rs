//! The formats of the compression streams (021 FR-011), against themselves and against streams of other tools.

use rt_std_web::compress::{Decoder, Encoder, Format, Malformed};

/// What `zlib.gzipSync("hello hello hello")` gives in Node 24.14.0.
const GZIP: &[u8] =
    &[31, 139, 8, 0, 0, 0, 0, 0, 0, 19, 203, 72, 205, 201, 201, 87, 200, 64, 144, 0, 128, 136, 249, 229, 17, 0, 0, 0];
const TEXT: &[u8] = b"hello hello hello";

fn compressed(format: Format, chunks: &[&[u8]]) -> Vec<u8> {
    let mut encoder = Encoder::new(format);
    let mut out = Vec::new();
    for chunk in chunks {
        encoder.feed(chunk, &mut out);
    }
    encoder.finish(&mut out);
    out
}

/// What `input` gives in chunks of `size` bytes.
fn decompressed(format: Format, input: &[u8], size: usize) -> Result<Vec<u8>, Malformed> {
    let mut decoder = Decoder::new(format);
    let mut out = Vec::new();
    for chunk in input.chunks(size) {
        decoder.feed(chunk, &mut out)?;
    }
    decoder.finish().map(|()| out)
}

fn long_text() -> Vec<u8> {
    (0..40_000_u32).flat_map(|n| (n.wrapping_mul(2_654_435_761) >> 20).to_string().into_bytes()).collect()
}

#[test]
fn each_format_gives_back_what_it_took() {
    let text = long_text();
    let halves = text.split_at(text.len() / 3);
    for format in Format::ALL {
        for chunks in [vec![], vec![TEXT], vec![&b""[..], TEXT, b""], vec![halves.0, halves.1]] {
            let packed = compressed(format, &chunks);
            for size in [1, 7, 4096, usize::MAX] {
                assert_eq!(decompressed(format, &packed, size), Ok(chunks.concat()), "{format:?} {size}");
            }
        }
        assert!(compressed(format, &[&text]).len() < text.len() / 2, "{format:?}");
    }
}

#[test]
fn a_stream_that_another_tool_wrote_is_read() {
    assert_eq!(decompressed(Format::Gzip, GZIP, 3), Ok(TEXT.to_vec()));
    // The same block of DEFLATE without the header and the trailer.
    assert_eq!(decompressed(Format::Deflate, &GZIP[10..GZIP.len() - 8], 1), Ok(TEXT.to_vec()));
}

#[test]
fn a_stream_has_one_end_and_nothing_after_it() {
    for format in Format::ALL {
        let packed = compressed(format, &[TEXT]);
        for size in [1, usize::MAX] {
            assert_eq!(decompressed(format, &packed[..packed.len() - 1], size), Err(Malformed), "{format:?}");
            for more in [&b"\0"[..], &packed] {
                assert_eq!(decompressed(format, &[&packed, more].concat(), size), Err(Malformed), "{format:?} {size}");
            }
        }
        // What goes before the extra bytes is there.
        let mut out = Vec::new();
        assert_eq!(Decoder::new(format).feed(&[&packed[..], b"\0"].concat(), &mut out), Err(Malformed));
        assert_eq!(out, TEXT);
        assert_eq!(decompressed(format, b"", 1), Err(Malformed), "{format:?}");
    }
}

#[test]
fn a_wrong_checksum_is_an_error() {
    for format in [Format::Zlib, Format::Gzip] {
        let mut packed = compressed(format, &[TEXT]);
        let last = packed.len() - 1;
        packed[last] ^= 1;
        assert_eq!(decompressed(format, &packed, 5), Err(Malformed), "{format:?}");
    }
}

#[test]
fn every_format_gives_what_it_has_at_a_flush() {
    for format in Format::ALL {
        let (mut encoder, mut decoder) = (Encoder::with_level(format, 9), Decoder::new(format));
        let mut plain = Vec::new();
        for whole in ["one", "one, two", "one, two, three"] {
            let mut out = Vec::new();
            encoder.feed(&whole.as_bytes()[plain.len()..], &mut out);
            encoder.flush(&mut out);
            decoder.feed(&out, &mut plain).expect("valid bytes");
            assert_eq!(plain, whole.as_bytes(), "{format:?}");
        }
        let mut out = Vec::new();
        encoder.finish(&mut out);
        decoder.feed(&out, &mut plain).expect("valid bytes");
        decoder.finish().expect("the end");
    }
}
