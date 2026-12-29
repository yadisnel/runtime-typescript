//! Searches in bytes, and the hash of the tables of names.

const WORD: usize = size_of::<u64>();

/// Where the first `needle` is.
pub fn memchr(needle: u8, bytes: &[u8]) -> Option<usize> {
    bytes.iter().position(|&byte| byte == needle)
}

/// Where the first `one` or `other` is.
pub fn memchr2(one: u8, other: u8, bytes: &[u8]) -> Option<usize> {
    bytes.iter().position(|&byte| byte == one || byte == other)
}

/// Every place where `needle` is.
pub fn memchr_iter(needle: u8, bytes: &[u8]) -> impl Iterator<Item = usize> {
    bytes.iter().enumerate().filter(move |(_, byte)| **byte == needle).map(|(at, _)| at)
}

/// SipHash-1-3 of `bytes` with the key of `k0` and `k1`: what the tables of names of SVG are built with.
pub fn sip_hash(k0: u64, k1: u64, bytes: &[u8]) -> u64 {
    let mut state = [
        k0 ^ 0x736f_6d65_7073_6575,
        k1 ^ 0x646f_7261_6e64_6f6d,
        k0 ^ 0x6c79_6765_6e65_7261,
        k1 ^ 0x7465_6462_7974_6573,
    ];
    let (words, rest) = bytes.as_chunks::<WORD>();
    let mut last = [0; WORD];
    last[..rest.len()].copy_from_slice(rest);
    let length = (bytes.len() as u64) << 56;
    let ending = u64::from_le_bytes(last) | length;
    for word in words.iter().map(|word| u64::from_le_bytes(*word)).chain([ending]) {
        state[3] ^= word;
        state = mixed(state);
        state[0] ^= word;
    }
    state[2] ^= 0xff;
    let [a, b, c, d] = (0..3).fold(state, |state, _| mixed(state));
    a ^ b ^ c ^ d
}

fn mixed([mut a, mut b, mut c, mut d]: [u64; 4]) -> [u64; 4] {
    a = a.wrapping_add(b);
    b = b.rotate_left(13) ^ a;
    a = a.rotate_left(32);
    c = c.wrapping_add(d);
    d = d.rotate_left(16) ^ c;
    a = a.wrapping_add(d);
    d = d.rotate_left(21) ^ a;
    c = c.wrapping_add(b);
    b = b.rotate_left(17) ^ c;
    [a, b, c.rotate_left(32), d]
}

#[cfg(test)]
mod tests {
    use std::hash::{DefaultHasher, Hasher};

    use super::*;

    #[test]
    fn a_byte_is_found_where_it_is() {
        assert_eq!((memchr(b'c', b"abcabc"), memchr(b'd', b"abc")), (Some(2), None));
        assert_eq!((memchr2(b'c', b'b', b"abc"), memchr2(b'x', b'y', b"abc")), (Some(1), None));
        assert_eq!(memchr_iter(b'a', b"abca").collect::<Vec<_>>(), [0, 3]);
    }

    /// The hasher of the standard library is SipHash-1-3 with a key of zeros.
    #[test]
    fn the_hash_is_that_of_the_standard_library() {
        let bytes: Vec<u8> = (0..64).collect();
        for length in 0..bytes.len() {
            let mut hasher = DefaultHasher::new();
            hasher.write(&bytes[..length]);
            assert_eq!(sip_hash(0, 0, &bytes[..length]), hasher.finish(), "{length}");
        }
    }
}
