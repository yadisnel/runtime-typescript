//! Every path of this processor against the reference implementation.

use crate::arch::Platform;
use crate::tree::hash_whole;
use crate::{Block, CHUNK_LEN, Hasher, IV, KEY_LEN, portable, reference};

/// A generator for repeatable tests (SplitMix64).
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, limit: usize) -> usize {
        usize::try_from(self.next() % limit as u64).expect("below a usize")
    }

    fn bytes(&mut self, len: usize) -> Vec<u8> {
        (0..len).map(|_| self.next().to_le_bytes()[0]).collect()
    }
}

/// A new hasher of each mode on `platform`, with the reference one.
fn pairs(platform: Platform, key: &[u8; KEY_LEN], context: &str) -> [(Hasher, reference::Hasher); 3] {
    [
        (Hasher::new_on(platform), reference::Hasher::new()),
        (Hasher::new_keyed_on(key, platform), reference::Hasher::new_keyed(key)),
        (Hasher::new_derive_key_on(context, platform), reference::Hasher::new_derive_key(context)),
    ]
}

#[test]
fn every_path_gives_the_hash_of_the_reference_whole_and_in_pieces() {
    let mut random = Random(46);
    let data = random.bytes(70 * CHUNK_LEN);
    let key = [7; KEY_LEN];
    // Around each number of chunks where the tree or the lanes change, and any length.
    let edges = [0, 1, 2, 3, 4, 5, 7, 8, 9, 15, 16, 17, 31, 32, 33, 64, 69].map(|chunks| chunks * CHUNK_LEN);
    let near = edges.into_iter().flat_map(|len| [len, len + 1, len + 64, len + CHUNK_LEN - 1]);
    let lengths: Vec<usize> = near.chain((0..100).map(|_| random.below(data.len()))).collect();
    for platform in Platform::all() {
        for &len in &lengths {
            for (mut whole, mut wanted) in pairs(platform, &key, "rt tests") {
                let mut pieces = whole.clone();
                let mut rest = &data[..len];
                while !rest.is_empty() {
                    let (now, later) = rest.split_at(random.below(rest.len().min(9 * CHUNK_LEN)) + 1);
                    pieces.update(now);
                    rest = later;
                }
                whole.update(&data[..len]);
                wanted.update(&data[..len]);
                let [mut a, mut b, mut c] = [[0; 200]; 3];
                whole.finalize(&mut a);
                pieces.finalize(&mut b);
                wanted.finalize(&mut c);
                assert_eq!(a, c, "{platform:?}: {len} bytes");
                assert_eq!(b, c, "{platform:?}: {len} bytes in pieces");
            }
            let mut wanted = reference::Hasher::new();
            wanted.update(&data[..len]);
            let mut out = [0; 32];
            wanted.finalize(&mut out);
            assert_eq!(hash_whole(&data[..len], platform), out, "{platform:?}: {len} bytes in one call");
        }
    }
}

#[test]
fn a_hash_can_be_read_after_each_piece() {
    let data = Random(1).bytes(20 * CHUNK_LEN);
    for platform in Platform::all() {
        let (mut hasher, mut wanted) = (Hasher::new_on(platform), reference::Hasher::new());
        for piece in data.chunks(CHUNK_LEN) {
            hasher.update(piece);
            wanted.update(piece);
            hasher.update(&[]);
            let [mut a, mut b] = [[0; 32]; 2];
            hasher.finalize(&mut a);
            wanted.finalize(&mut b);
            assert_eq!(a, b, "{platform:?}");
        }
    }
}

#[test]
fn a_counter_over_32_bits_reaches_both_words() {
    let mut random = Random(2);
    let inputs: Vec<[u8; CHUNK_LEN]> = (0..19).map(|_| random.bytes(CHUNK_LEN).try_into().expect("a chunk")).collect();
    for counter in [0, u64::from(u32::MAX) - 5, u64::from(u32::MAX), 1 << 40, (1 << 54) - 19] {
        for step in [0, 1] {
            let batch = crate::Batch { key: &IV, counter, step, flags: 16, start: 1, end: 2 };
            let mut wanted = vec![0; inputs.len() * 32];
            portable::hash_many(&inputs, batch, portable::compress, &mut wanted);
            for platform in Platform::all() {
                let mut out = vec![0; wanted.len()];
                platform.hash_many(&inputs, batch, &mut out);
                assert!(out == wanted, "{platform:?}: {counter} by {step}");
            }
        }
    }
}

#[test]
fn a_block_gives_the_same_16_words_on_every_path() {
    let mut random = Random(3);
    for _ in 0..200 {
        let bytes = random.bytes(64).try_into().expect("a block");
        let cv = std::array::from_fn(|_| random.next() as u32);
        let block =
            Block { bytes: &bytes, len: random.below(65) as u8, counter: random.next(), flags: random.next() as u8 };
        for platform in Platform::all() {
            assert_eq!(platform.compress()(&cv, block), portable::compress(&cv, block), "{platform:?}");
        }
    }
}

#[test]
fn the_text_of_a_hasher_says_nothing_of_its_input() {
    let mut hasher = Hasher::new_keyed(&[9; KEY_LEN]);
    hasher.update(b"secret");
    let text = format!("{hasher:?}");
    assert!(text.starts_with("Hasher { platform: Platform("), "{text}");
    assert!(text.ends_with("), .. }"), "{text}");
}
