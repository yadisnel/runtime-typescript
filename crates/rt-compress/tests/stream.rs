//! A frame that is written in pieces.

use rt_compress::zstd::{Encoder, decompress};

/// Bytes with matches near and far, and others without any.
fn sample(size: usize) -> Vec<u8> {
    let mut state = 7_u32;
    let mut data = Vec::with_capacity(size);
    while data.len() < size {
        state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        if state & 0x1_0000 == 0 || data.len() < 2_000_000 {
            data.extend_from_slice(&state.to_le_bytes());
        } else {
            let from = data.len() - 1_900_000;
            data.extend_from_within(from..from + 1_000);
        }
        data.extend_from_slice(b"the same words again and again");
    }
    data.truncate(size);
    data
}

fn encoded(data: &[u8], piece: usize, flushes: bool) -> Vec<u8> {
    let (mut encoder, mut out) = (Encoder::default(), Vec::new());
    for piece in data.chunks(piece) {
        encoder.feed(piece, &mut out);
        if flushes {
            encoder.flush(&mut out);
        }
    }
    encoder.finish(&mut out);
    out
}

#[test]
fn a_frame_in_pieces_gives_the_same_bytes() {
    // The longest one passes what the encoder keeps.
    for (size, piece) in [(0, 1), (1, 1), (5_000, 7), (300_000, 131_072), (9_000_000, 200_000)] {
        let data = sample(size);
        for flushes in [false, true] {
            let frame = encoded(&data, piece, flushes);
            assert!(decompress(&frame, size).expect("a frame") == data, "{size} {piece} {flushes}");
        }
    }
}

#[test]
fn repeated_text_gets_shorter_in_every_piece() {
    let data = "a line of the text\n".repeat(100_000);
    assert!(encoded(data.as_bytes(), 65_536, true).len() < data.len() / 100);
}

#[test]
fn a_flush_without_input_writes_no_block() {
    let (mut encoder, mut out) = (Encoder::default(), Vec::new());
    encoder.flush(&mut out);
    let head = out.len();
    encoder.flush(&mut out);
    assert_eq!((head, out.len()), (6, 6));
}
