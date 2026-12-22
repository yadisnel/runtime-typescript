//! The hash of several inputs at the same time, one in each lane of the vectors. `rust_sse41.rs`, `rust_avx2.rs` and
//! `blake3_neon.c` of the source repeat this code; here a macro writes it for each vector.

/// Writes `hash_groups` for a module that has `DEGREE`, `Vector`, `set1`, `load`, `store`, `add`, `xor`, `rot16`,
/// `rot12`, `rot8`, `rot7`, `transpose` and `load_message`, all with the instructions `$feature`.
macro_rules! hash_lanes {
    ($feature:literal) => {
        /// Half of the mixing function on the four columns, or on the four diagonals when `turn` is 1, up to its
        /// first addition, which each half does with its own message words.
        #[target_feature(enable = $feature)]
        #[inline]
        fn add_words(v: &mut [Vector; 16], words: [Vector; 4], turn: usize) {
            for i in 0..4 {
                v[i] = add(add(v[i], words[i]), v[4 + (i + turn) % 4]);
            }
            for i in 0..4 {
                let d = 12 + (i + 3 * turn) % 4;
                v[d] = xor(v[d], v[i]);
            }
        }

        /// The rest of a half: `c += d` and `b ^= c`.
        #[target_feature(enable = $feature)]
        #[inline]
        fn add_turned(v: &mut [Vector; 16], turn: usize) {
            for i in 0..4 {
                let c = 8 + (i + 2 * turn) % 4;
                v[c] = add(v[c], v[12 + (i + 3 * turn) % 4]);
            }
            for i in 0..4 {
                let b = 4 + (i + turn) % 4;
                v[b] = xor(v[b], v[8 + (i + 2 * turn) % 4]);
            }
        }

        #[target_feature(enable = $feature)]
        #[inline]
        fn mix(v: &mut [Vector; 16], m: &[Vector; 16], order: &[usize], turn: usize) {
            add_words(v, [m[order[0]], m[order[2]], m[order[4]], m[order[6]]], turn);
            for d in 12..16 {
                v[d] = rot16(v[d]);
            }
            add_turned(v, turn);
            for b in 4..8 {
                v[b] = rot12(v[b]);
            }
            add_words(v, [m[order[1]], m[order[3]], m[order[5]], m[order[7]]], turn);
            for d in 12..16 {
                v[d] = rot8(v[d]);
            }
            add_turned(v, turn);
            for b in 4..8 {
                v[b] = rot7(v[b]);
            }
        }

        /// The chaining values of `DEGREE` inputs.
        #[target_feature(enable = $feature)]
        fn hash_group<const N: usize>(
            inputs: &[[u8; N]; DEGREE],
            batch: $crate::Batch<'_>,
            out: &mut [u8; DEGREE * $crate::OUT_LEN],
        ) {
            let mut h = batch.key.map(|word| set1(word));
            let counters: [[u32; 2]; DEGREE] = core::array::from_fn(|i| $crate::counter_words(batch.skip(i).counter));
            let [low, high] = [0, 1].map(|half| load(&words_to_bytes(counters.map(|c| c[half]))));
            let blocks = N / $crate::BLOCK_LEN;
            for at in 0..blocks {
                let m = load_message(&inputs.each_ref().map(|input| &input.as_chunks::<{ $crate::BLOCK_LEN }>().0[at]));
                let mut v = [set1(0); 16];
                v[..8].copy_from_slice(&h);
                for i in 0..4 {
                    v[8 + i] = set1($crate::IV[i]);
                }
                v[12] = low;
                v[13] = high;
                v[14] = set1($crate::BLOCK_LEN as u32);
                v[15] = set1(u32::from(batch.block_flags(at, blocks)));
                for order in &$crate::MSG_SCHEDULE {
                    mix(&mut v, &m, &order[..8], 0);
                    mix(&mut v, &m, &order[8..], 1);
                }
                for i in 0..8 {
                    h[i] = xor(v[i], v[8 + i]);
                }
            }
            store_values(h, out);
        }

        /// Hashes the inputs in groups of `DEGREE` and returns what is left for fewer lanes.
        #[target_feature(enable = $feature)]
        pub fn hash_groups<'a, 'b, 'k, const N: usize>(
            inputs: &'a [[u8; N]],
            mut batch: $crate::Batch<'k>,
            out: &'b mut [u8],
        ) -> (&'a [[u8; N]], $crate::Batch<'k>, &'b mut [u8]) {
            let (groups, rest) = inputs.as_chunks::<DEGREE>();
            let (values, left) = out.split_at_mut(groups.len() * DEGREE * $crate::OUT_LEN);
            for (group, out) in groups.iter().zip(values.as_chunks_mut().0) {
                hash_group(group, batch, out);
                batch = batch.skip(DEGREE);
            }
            (rest, batch, left)
        }

        /// The words in little endian, which is the order of both architectures.
        #[inline]
        fn words_to_bytes(words: [u32; DEGREE]) -> [u8; 4 * DEGREE] {
            let mut out = [0; 4 * DEGREE];
            for (bytes, word) in out.as_chunks_mut::<4>().0.iter_mut().zip(words) {
                *bytes = word.to_le_bytes();
            }
            out
        }
    };
}

/// Writes `load_message` and `store_values` for the vectors of four lanes, which need several squares for a block.
macro_rules! square_lanes {
    ($feature:literal) => {
        /// The words of a block of each input: vector `i` has the word `i` of every input.
        #[target_feature(enable = $feature)]
        #[inline]
        fn load_message(blocks: &[&[u8; BLOCK_LEN]; DEGREE]) -> [Vector; 16] {
            let mut out = [set1(0); 16];
            for (quarter, rows) in out.as_chunks_mut::<DEGREE>().0.iter_mut().enumerate() {
                *rows = transpose(blocks.map(|block| load(&block.as_chunks().0[quarter])));
            }
            out
        }

        /// Writes the chaining values, whose word `i` is in vector `i`.
        #[target_feature(enable = $feature)]
        #[inline]
        fn store_values(h: [Vector; 8], out: &mut [u8; DEGREE * OUT_LEN]) {
            let [a, b, c, d, e, f, g, i] = h;
            let (first, second) = (transpose([a, b, c, d]), transpose([e, f, g, i]));
            for (at, half) in out.as_chunks_mut().0.iter_mut().enumerate() {
                store(if at % 2 == 0 { first[at / 2] } else { second[at / 2] }, half);
            }
        }
    };
}
