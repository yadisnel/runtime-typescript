//! Maps and sets for the keys that the compiler makes itself: numbers of types and of values, places and names. Their
//! hash is a multiplication for each word, without the protection against chosen keys that the standard one has. What
//! goes through one in order must not reach the program: the order is that of the hashes.

#![forbid(unsafe_code)]

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

/// A map with the fast hash.
pub type Map<K, V> = HashMap<K, V, BuildHasherDefault<FastHasher>>;

/// A set with the fast hash.
pub type Set<K> = HashSet<K, BuildHasherDefault<FastHasher>>;

/// An odd number with its bits spread: 2^64 divided by the golden ratio.
const SPREAD: u64 = 0x9e37_79b9_7f4a_7c15;

/// The turn that takes the high bits, the best mixed ones, to where a table looks for a place.
const TURN: u32 = 26;

/// The hash of the keys of [`Map`] and [`Set`].
#[derive(Clone, Copy, Debug, Default)]
pub struct FastHasher(u64);

impl FastHasher {
    fn add(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(SPREAD);
    }
}

impl Hasher for FastHasher {
    fn write(&mut self, bytes: &[u8]) {
        let (words, rest) = bytes.as_chunks::<8>();
        for word in words {
            self.add(u64::from_le_bytes(*word));
        }
        if !rest.is_empty() {
            let mut last = [0; 8];
            last[..rest.len()].copy_from_slice(rest);
            // The length tells a short end from one with zeros.
            self.add(u64::from_le_bytes(last) | (rest.len() as u64) << 56);
        }
    }

    fn write_u8(&mut self, value: u8) {
        self.add(value.into());
    }

    fn write_u16(&mut self, value: u16) {
        self.add(value.into());
    }

    fn write_u32(&mut self, value: u32) {
        self.add(value.into());
    }

    fn write_u64(&mut self, value: u64) {
        self.add(value);
    }

    fn write_usize(&mut self, value: usize) {
        self.add(value as u64);
    }

    fn finish(&self) -> u64 {
        self.0.rotate_left(TURN)
    }
}

#[cfg(test)]
mod tests {
    use std::hash::{BuildHasher, Hash};

    use super::*;

    fn hash(key: impl Hash) -> u64 {
        BuildHasherDefault::<FastHasher>::default().hash_one(key)
    }

    #[test]
    fn numbers_in_a_row_go_to_places_apart() {
        // A table of 1024 places takes ten of the low bits, and tells its keys apart by the seven high ones.
        let places: HashSet<u64> = (0..1024_u32).map(|key| hash(key) & 1023).collect();
        let marks: HashSet<u64> = (0..1024_u32).map(|key| hash(key) >> 57).collect();
        assert!(places.len() > 600, "{} places", places.len());
        assert_eq!(marks.len(), 128);
    }

    #[test]
    fn the_parts_of_a_key_and_their_order_count() {
        assert_ne!(hash((1_u32, 2_u32)), hash((2_u32, 1_u32)));
        assert_ne!(hash("rt:web/a.ts"), hash("rt:web/b.ts"));
        assert_ne!(hash("a"), hash("a\0"));
        assert_ne!(hash([1_u8, 2, 3, 4, 5, 6, 7, 8, 9].as_slice()), hash([1_u8, 2, 3, 4, 5, 6, 7, 8].as_slice()));
        assert_eq!(hash(String::from("rt:web")), hash("rt:web"));
    }
}
