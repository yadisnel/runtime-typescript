//! The streams of the reference tests: each `name.compressed` (or `name.compressed.NN`) decodes to `name`, and each
//! plain file survives the encoder at every quality.

use std::path::{Path, PathBuf};

use rt_brotli::{Compressor, Decompressor, MAX_QUALITY, Status, WINDOW_BITS, compress, decompress};

/// Larger than any file of the corpus.
const LIMIT: u64 = 1 << 20;

fn data() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data")
}

fn read(name: &str) -> Vec<u8> {
    std::fs::read(data().join(name)).expect("a file of the corpus")
}

/// Names of the files of the corpus, sorted.
fn names() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(data())
        .expect("the corpus")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.is_file())
        .map(|path| path.file_name().expect("a name").to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Every compressed file with the plain file it decodes to.
fn pairs() -> Vec<(String, String)> {
    let names = names();
    names
        .iter()
        .filter_map(|name| {
            let (plain, _) = name.split_once(".compressed")?;
            names.iter().any(|other| other == plain).then(|| (name.clone(), plain.to_owned()))
        })
        .collect()
}

fn decode_in_pieces(stream: &[u8], size: usize) -> Vec<u8> {
    let mut decoder = Decompressor::new(LIMIT);
    let mut out = Vec::new();
    for piece in stream.chunks(size) {
        assert!(!decoder.is_done());
        let (taken, _) = decoder.feed(piece, &mut out).expect("a valid stream");
        assert_eq!(taken, piece.len());
    }
    assert!(decoder.is_done());
    out
}

#[test]
fn every_stream_decodes_in_pieces_of_any_size() {
    let pairs = pairs();
    assert!(pairs.len() >= 45, "{} streams", pairs.len());
    for (stream, plain) in pairs {
        let (bytes, expected) = (read(&stream), read(&plain));
        for size in [1, 7, 4_096, bytes.len()] {
            assert!(decode_in_pieces(&bytes, size) == expected, "{stream} in pieces of {size}");
        }
    }
}

#[test]
fn a_cut_stream_is_truncated_and_never_ends() {
    for (stream, plain) in pairs() {
        let (bytes, expected) = (read(&stream), read(&plain));
        for cut in (0..bytes.len()).step_by(bytes.len() / 20 + 1) {
            let mut out = Vec::new();
            let mut decoder = Decompressor::new(LIMIT);
            assert_eq!(decoder.feed(&bytes[..cut], &mut out), Ok((cut, Status::NeedInput)), "{stream} cut at {cut}");
            assert!(expected.starts_with(&out), "{stream} cut at {cut}");
        }
    }
}

#[test]
fn every_file_survives_every_quality() {
    for name in names().iter().filter(|name| !name.contains(".compressed") && !name.ends_with(".dict")) {
        let plain = read(name);
        // The two best qualities take seconds on a large file without optimization.
        let sample = &plain[..plain.len().min(60_000)];
        for quality in 0..=MAX_QUALITY {
            let packed = compress(sample, quality);
            assert!(decompress(&packed, LIMIT).expect("our stream") == sample, "{name} at quality {quality}");
        }
        assert!(decompress(&compress(&plain, 5), LIMIT).expect("our stream") == plain, "{name} whole");
    }
}

#[test]
fn every_window_decodes_and_a_flush_gives_all_the_input_so_far() {
    let plain = &read("alice29.txt")[..40_000];
    for bits in WINDOW_BITS {
        for quality in [0, 1, 2, 4, 5, 9, 10, 11] {
            let mut encoder = Compressor::new(quality, bits);
            let mut decoder = Decompressor::new(LIMIT);
            let mut out = Vec::new();
            for (index, piece) in plain.chunks(15_000).enumerate() {
                let mut packed = Vec::new();
                encoder.feed(piece, &mut packed);
                encoder.flush(&mut packed);
                assert_eq!(decoder.feed(&packed, &mut out), Ok((packed.len(), Status::NeedInput)));
                assert_eq!(out.len(), (index * 15_000) + piece.len(), "quality {quality}, window {bits}");
            }
            let mut packed = Vec::new();
            encoder.finish(&mut packed);
            assert_eq!(decoder.feed(&packed, &mut out), Ok((packed.len(), Status::Done)));
            assert!(out == plain, "quality {quality}, window {bits}");
        }
    }
}

#[test]
fn a_quality_or_a_window_outside_takes_the_nearest_one() {
    let plain = read("quickfox");
    assert_eq!(compress(&plain, 200), compress(&plain, MAX_QUALITY));
    let pack = |bits| {
        let mut out = Vec::new();
        let mut encoder = Compressor::new(5, bits);
        encoder.feed(&plain, &mut out);
        encoder.finish(&mut out);
        out
    };
    assert_eq!(pack(0), pack(*WINDOW_BITS.start()));
    assert_eq!(pack(60), pack(*WINDOW_BITS.end()));
}

#[test]
fn a_flush_larger_than_one_step_gives_all_the_input_so_far() {
    let plain = read("alice29.txt");
    let mut encoder = Compressor::new(5, 22);
    let (mut packed, mut out) = (Vec::new(), Vec::new());
    encoder.feed(&plain, &mut packed);
    encoder.flush(&mut packed);
    let mut decoder = Decompressor::new(LIMIT);
    assert_eq!(decoder.feed(&packed, &mut out), Ok((packed.len(), Status::NeedInput)));
    assert_eq!(out.len(), plain.len());
    assert!(out == plain);
}

#[test]
fn an_encoder_goes_on_with_the_stream_of_another() {
    for name in ["alice29.txt", "asyoulik.txt", "10x10y", "monkey"] {
        let plain = read(name);
        for at in [0, 1, plain.len() / 3, plain.len()] {
            let (before, after) = plain.split_at(at.min(plain.len()));
            for (first, quality) in [(11, 0), (11, 1), (5, 4), (11, 6), (9, 9), (0, 11)] {
                let mut packed = Vec::new();
                let mut encoder = Compressor::new(first, 22);
                encoder.feed(before, &mut packed);
                encoder.flush(&mut packed);
                let mut encoder = Compressor::following(quality, 22, before);
                for piece in after.chunks(20_000) {
                    encoder.feed(piece, &mut packed);
                    encoder.flush(&mut packed);
                }
                encoder.finish(&mut packed);
                assert!(decompress(&packed, LIMIT).as_deref() == Ok(&plain), "{name} at {at}, {first} and {quality}");
            }
        }
    }
}

/// A stream of one metadata block of five bytes, which the decoder skips, and the empty last block.
#[test]
fn metadata_blocks_are_skipped() {
    let stream = [&[0x2c, 0x02][..], b"hello", &[0x03]].concat();

    assert_eq!(decompress(&stream, 0), Ok(Vec::new()));
}
