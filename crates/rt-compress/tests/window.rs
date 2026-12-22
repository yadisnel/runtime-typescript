//! The window of a frame: the `zstd` content coding of HTTP allows 8 MiB at most (RFC 9659, section 3).

use rt_compress::zstd;

/// The most bytes a decoder of HTTP keeps.
const WINDOW: usize = 8 << 20;
const DESCRIPTOR: usize = 4;
const SINGLE_SEGMENT: u8 = 0x20;
/// The window descriptor of 8 MiB: 2 to the power of 10 + 13.
const WINDOW_OF_8_MIB: u8 = 13 << 3;

/// The frame of 200 bytes, zeros and the same 200 bytes `distance` after the first.
fn repeated_at(distance: usize) -> Vec<u8> {
    let unit: Vec<u8> = (0..200u8).map(|i| i.wrapping_mul(167) ^ 0x5a).collect();
    let mut data = unit.clone();
    data.resize(distance, 0);
    data.extend_from_slice(&unit);
    zstd::compress(&data)
}

#[test]
fn content_up_to_the_window_is_one_segment() {
    let data = vec![7; WINDOW];
    let frame = zstd::compress(&data);
    assert_ne!(frame[DESCRIPTOR] & SINGLE_SEGMENT, 0);
    assert_eq!(zstd::decompress(&frame, WINDOW).expect("our frame").len(), data.len());
}

#[test]
fn longer_content_names_the_window() {
    let data = vec![7; WINDOW + 1];
    let frame = zstd::compress(&data);
    assert_eq!(frame[DESCRIPTOR] & SINGLE_SEGMENT, 0);
    assert_eq!(frame[DESCRIPTOR + 1], WINDOW_OF_8_MIB);
    assert_eq!(zstd::decompress(&frame, WINDOW + 1).expect("our frame").len(), data.len());
}

#[test]
fn a_match_is_never_farther_than_the_window() {
    let (near, far) = (repeated_at(WINDOW), repeated_at(WINDOW + 1));
    assert!(near.len() + 150 < far.len(), "{} bytes in reach, {} out of it", near.len(), far.len());
}
