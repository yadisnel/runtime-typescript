//! `scryptBlockMix` (RFC 7914, section 4) with the Salsa20/8 core (section 3).

/// The words of a block of Salsa20.
const SIZE: usize = 16;

/// The words of each quarter round: the columns of the state, and then its rows.
const QUARTERS: [[usize; 4]; 8] = [
    [0, 4, 8, 12],
    [5, 9, 13, 1],
    [10, 14, 2, 6],
    [15, 3, 7, 11],
    [0, 1, 2, 3],
    [5, 6, 7, 4],
    [10, 11, 8, 9],
    [15, 12, 13, 14],
];

/// The Salsa20 core with 8 rounds, in its place.
fn salsa20_8(block: &mut [u32; SIZE]) {
    let mut x = *block;
    for _ in 0..4 {
        for [a, b, c, d] in QUARTERS {
            x[b] ^= x[a].wrapping_add(x[d]).rotate_left(7);
            x[c] ^= x[b].wrapping_add(x[a]).rotate_left(9);
            x[d] ^= x[c].wrapping_add(x[b]).rotate_left(13);
            x[a] ^= x[d].wrapping_add(x[c]).rotate_left(18);
        }
    }
    for (word, mixed) in block.iter_mut().zip(x) {
        *word = word.wrapping_add(mixed);
    }
}

/// Mixes `input`, of an even number of blocks of Salsa20, into `output`, of the same length: the even ones go to the
/// first half and the odd ones to the second.
pub(crate) fn block_mix(input: &[u32], output: &mut [u32]) {
    let (blocks, _) = input.as_chunks::<SIZE>();
    let (even, odd) = output.split_at_mut(input.len() / 2);
    let halves = even.as_chunks_mut::<SIZE>().0.iter_mut().zip(odd.as_chunks_mut::<SIZE>().0);
    let Some(mut x) = blocks.last().copied() else { return };
    for (pair, (first, second)) in blocks.as_chunks::<2>().0.iter().zip(halves) {
        for (block, to) in pair.iter().zip([first, second]) {
            for (word, other) in x.iter_mut().zip(block) {
                *word ^= other;
            }
            salsa20_8(&mut x);
            *to = x;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{SIZE, block_mix, salsa20_8};

    fn words(hex: &str) -> Vec<u32> {
        let digits: String = hex.split_whitespace().collect();
        let word = |at: usize| u32::from_str_radix(&digits[at..at + 8], 16).expect("hex").swap_bytes();
        (0..digits.len()).step_by(8).map(word).collect()
    }

    #[test]
    fn the_vector_of_salsa20_8_matches() {
        let input = "7e879a214f3ec9867ca940e641718f26 baee555b8c61c1b50df846116dcd3b1d
                     ee24f319df9b3d8514121e4b5ac5aa32 76021d2909c74829edebc68db8b8c25e";
        let output = "a41f859c6608cc993b81cacb020cef05 044b2181a2fd337dfd7b1c6396682f29
                      b4393168e3c9e6bcfe6bc5b7a06d96ba e424cc102c91745c24ad673dc7618f81";
        let mut block: [u32; SIZE] = words(input).try_into().expect("a block");
        salsa20_8(&mut block);
        assert_eq!(block.to_vec(), words(output));
    }

    #[test]
    fn the_vector_of_block_mix_matches() {
        let input = "f7ce0b653d2d72a4108cf5abe912ffdd 777616dbbb27a70e8204f3ae2d0f6fad
                     89f68f4811d1e87bcc3bd7400a9ffd29 094f0184639574f39ae5a1315217bcd7
                     894991447213bb226c25b54da86370fb cd984380374666bb8ffcb5bf40c254b0
                     67d27c51ce4ad5fed829c90b505a571b 7f4d1cad6a523cda770e67bceaaf7e89";
        let output = "a41f859c6608cc993b81cacb020cef05 044b2181a2fd337dfd7b1c6396682f29
                      b4393168e3c9e6bcfe6bc5b7a06d96ba e424cc102c91745c24ad673dc7618f81
                      20edc975323881a80540f64c162dcd3c 21077cfe5f8d5fe2b1a4168f953678b7
                      7d3b3d803b60e4ab920996e59b4d53b6 5d2a225877d5edf5842cb9f14eefe425";
        let mut mixed = vec![0; 2 * SIZE];
        block_mix(&words(input), &mut mixed);
        assert_eq!(mixed, words(output));
    }
}
