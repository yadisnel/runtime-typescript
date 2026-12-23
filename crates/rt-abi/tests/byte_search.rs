//! The search of bytes (024 FR-003), checked against the search that compares every place.

use rt_abi::byte_search::{index_of, index_of_byte, same};

fn naive(bytes: &[u8], needle: &[u8]) -> Option<usize> {
    (0..=bytes.len().checked_sub(needle.len())?).find(|at| bytes[*at..].starts_with(needle))
}

/// The next number of a sequence that looks random.
fn next(state: &mut u64) -> usize {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    usize::try_from(*state >> 40).expect("24 bits")
}

#[test]
fn a_byte_is_found_in_every_place_of_a_block() {
    for length in 0..100 {
        assert_eq!(index_of_byte(&vec![0; length], 7), None);
        for at in 0..length {
            let mut bytes = vec![0; length];
            bytes[at..].fill(7);
            assert_eq!(index_of_byte(&bytes, 7), Some(at), "{at} of {length}");
        }
    }
}

#[test]
fn a_search_gives_the_first_place() {
    let cases: [(&[u8], &[u8], Option<usize>); 9] = [
        (b"", b"", Some(0)),
        (b"abc", b"", Some(0)),
        (b"", b"a", None),
        (b"ab", b"abc", None),
        (b"abcabcabd", b"abcabd", Some(3)),
        (b"aaaaab", b"aab", Some(3)),
        (b"aaaaaa", b"aab", None),
        (b"xbaababaab", b"baabaab", None),
        (b"abababababac", b"ababac", Some(6)),
    ];
    for (bytes, needle, expected) in cases {
        assert_eq!(index_of(bytes, needle), expected, "{needle:?}");
    }
}

#[test]
fn a_search_agrees_with_the_one_that_compares_every_place() {
    let mut state = 0x9E37_79B9_7F4A_7C15;
    let cases = if cfg!(miri) { 300 } else { 60_000 };
    for _ in 0..cases {
        let letters = 1 + next(&mut state) % 3;
        let mut made = |most: usize| {
            let length = next(&mut state) % most;
            (0..length).map(|_| u8::try_from(next(&mut state) % letters).expect("a letter")).collect::<Vec<u8>>()
        };
        let (bytes, needle) = (made(80), made(12));
        assert_eq!(index_of(&bytes, &needle), naive(&bytes, &needle), "{needle:?} in {bytes:?}");
    }
}

#[test]
fn equality_looks_at_every_byte_and_at_the_length() {
    assert!(same(b"", b"") && same(b"abc", b"abc"));
    for other in [&b"abd"[..], b"xbc", b"ab", b"abcd"] {
        assert!(!same(b"abc", other), "{other:?}");
    }
}
