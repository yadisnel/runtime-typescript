//! DEFLATE canonical Huffman codes: two-level decoding tables and length-limited construction for
//! the compressor.

use crate::entry::Entry;

/// The most bits of the decoding table's first level.
pub(crate) const FAST_BITS: u32 = 10;
/// Maximum length of a DEFLATE code.
pub(crate) const MAX_BITS: usize = 15;

/// The codes of an alphabet with their meanings. In the first level [`Entry::NONE`] is a code longer than
/// `FAST_BITS` (second level) or one that does not exist.
#[derive(Clone, Debug)]
pub(crate) struct Decoder {
    /// As many entries as the longest code needs, up to `FAST_BITS`: a block of a few bytes has its
    /// own tables, and large ones would take longer than what they decode.
    fast: Vec<Entry>,
    /// Second level, as in `puff`: how many codes there are of each length and their entries in
    /// canonical order.
    count: [u16; MAX_BITS + 1],
    entries: Vec<Entry>,
    /// There is no code at all (e.g. a block without distances).
    empty: bool,
}

/// Why a set of lengths is not valid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TableError {
    /// More codes than fit (oversubscribed).
    Oversubscribed,
    /// Missing codes (only a single code of length 1 is allowed).
    Incomplete,
}

/// Reverses the low `len` bits of `code` (DEFLATE packs codes starting from the high bit).
pub(crate) fn reverse(code: u32, len: u32) -> u32 {
    code.reverse_bits() >> (32 - len)
}

impl Decoder {
    /// Builds the table from each symbol's length (0 = no code) and meaning.
    pub(crate) fn new(lengths: &[u8], meanings: &[Entry]) -> Result<Decoder, TableError> {
        let mut count = [0u16; MAX_BITS + 1];
        for &l in lengths {
            count[l as usize] += 1;
        }
        count[0] = 0;
        let total: u16 = count.iter().sum();
        // Kraft check: oversubscribed or incomplete.
        let mut left: i32 = 1;
        for &c in &count[1..] {
            left <<= 1;
            left -= i32::from(c);
            if left < 0 {
                return Err(TableError::Oversubscribed);
            }
        }
        let max = (1..=MAX_BITS).rev().find(|&l| count[l] > 0).unwrap_or(0);
        if left > 0 && total > 0 && !(total == 1 && max == 1) {
            return Err(TableError::Incomplete);
        }
        // Entries in canonical order: by length, and by symbol in each one.
        let mut offs = [0u16; MAX_BITS + 2];
        for len in 1..=MAX_BITS {
            offs[len + 1] = offs[len] + count[len];
        }
        let mut entries = vec![Entry::NONE; total as usize];
        for (&l, meaning) in lengths.iter().zip(meanings) {
            if l > 0 {
                entries[offs[l as usize] as usize] = meaning.coded(u32::from(l));
                offs[l as usize] += 1;
            }
        }
        let fast = first_level(&count, &entries, max.min(FAST_BITS as usize));
        Ok(Decoder { fast, count, entries, empty: total == 0 })
    }

    /// The entry of the first level, [`Entry::NONE`] when it has none.
    #[inline]
    fn first(&self, bits: u64) -> Entry {
        let [b0, b1, ..] = bits.to_le_bytes();
        // The length is a power of two.
        self.fast[usize::from(u16::from_le_bytes([b0, b1])) & (self.fast.len() - 1)]
    }

    /// The code at the start of `bits`, which has all of its bits. One that does not exist is [`Entry::WRONG`].
    #[inline]
    pub(crate) fn entry(&self, bits: u64) -> Entry {
        let entry = self.first(bits);
        if entry == Entry::NONE { self.far(bits) } else { entry }
    }

    #[cold]
    fn far(&self, bits: u64) -> Entry {
        self.second(bits, u64::BITS).ok().flatten().unwrap_or(Entry::WRONG)
    }

    /// The code at the start of `bits`, of which `avail` are there, or `None` if more are needed; `Err` if it does not
    /// exist.
    pub(crate) fn decode(&self, bits: u64, avail: u32) -> Result<Option<Entry>, ()> {
        let entry = self.first(bits);
        if entry == Entry::NONE {
            return self.second(bits, avail);
        }
        Ok((entry.length() <= avail).then_some(entry))
    }

    /// Second level: canonical bit-by-bit decoding (codes longer than `FAST_BITS`).
    fn second(&self, bits: u64, avail: u32) -> Result<Option<Entry>, ()> {
        if self.empty {
            return Err(());
        }
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for len in (1u32..).take(MAX_BITS) {
            if len > avail {
                return Ok(None);
            }
            code |= i32::from((bits >> (len - 1)) & 1 == 1);
            let count = i32::from(self.count[len as usize]);
            if code - count < first {
                let at = usize::try_from(index + (code - first)).map_err(|_| ())?;
                return Ok(Some(self.entries[at]));
            }
            index += count;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        Err(())
    }
}

/// The table for the codes of up to `most` bits. One more bit doubles it, and the shorter codes are in
/// both halves.
fn first_level(count: &[u16; MAX_BITS + 1], entries: &[Entry], most: usize) -> Vec<Entry> {
    let mut fast = Vec::with_capacity(1 << most);
    fast.push(Entry::NONE);
    let (mut left, mut code) = (entries.iter(), 0u32);
    for (len, &count) in (1u32..).zip(&count[1..=most]) {
        fast.extend_from_within(..);
        code <<= 1;
        for &entry in left.by_ref().take(usize::from(count)) {
            fast[reverse(code, len) as usize] = entry;
            code += 1;
        }
    }
    fast
}

/// Huffman code lengths for `freqs` with at most `limit` bits (symbols with frequency 0 get no
/// code). If the optimal tree is deeper, the frequencies are flattened and the tree is rebuilt:
/// the result is still a complete, near-optimal code.
pub(crate) fn code_lengths(freqs: &[u32], limit: u32) -> Vec<u8> {
    let mut f: Vec<u32> = freqs.to_vec();
    loop {
        let lens = unlimited_lengths(&f);
        if lens.iter().all(|&l| u32::from(l) <= limit) {
            return lens;
        }
        for x in f.iter_mut().filter(|x| **x > 0) {
            *x = (*x >> 1) | 1;
        }
    }
}

fn unlimited_lengths(freqs: &[u32]) -> Vec<u8> {
    let mut lens = vec![0u8; freqs.len()];
    let used: Vec<usize> = (0..freqs.len()).filter(|&i| freqs[i] > 0).collect();
    match used.len() {
        0 => return lens,
        // A single symbol: 1-bit code (DEFLATE does not allow 0-bit codes).
        1 => {
            lens[used[0]] = 1;
            return lens;
        }
        _ => {}
    }
    // Huffman tree with two queues (the sorted leaves and the internal nodes, which come out in order).
    let mut leaves: Vec<(u64, usize)> = used.iter().map(|&i| (u64::from(freqs[i]), i)).collect();
    leaves.sort_unstable();
    let n = leaves.len();
    let mut parent = vec![usize::MAX; 2 * n];
    let mut internal: Vec<u64> = Vec::with_capacity(n);
    let (mut li, mut ii) = (0usize, 0usize);
    let pick = |internal: &Vec<u64>, li: &mut usize, ii: &mut usize| -> (u64, usize) {
        let take_leaf = *ii >= internal.len() || (*li < n && leaves[*li].0 <= internal[*ii]);
        if take_leaf {
            *li += 1;
            (leaves[*li - 1].0, *li - 1)
        } else {
            *ii += 1;
            (internal[*ii - 1], n + *ii - 1)
        }
    };
    for k in 0..n - 1 {
        let (wa, a) = pick(&internal, &mut li, &mut ii);
        let (wb, b) = pick(&internal, &mut li, &mut ii);
        parent[a] = n + k;
        parent[b] = n + k;
        internal.push(wa + wb);
    }
    // Depths: the root is the last internal node.
    let mut depth = vec![0u32; 2 * n - 1];
    for node in (0..2 * n - 2).rev() {
        depth[node] = depth[parent[node]] + 1;
    }
    for (k, &(_, sym)) in leaves.iter().enumerate() {
        lens[sym] = depth[k].min(255) as u8;
    }
    lens
}

/// Canonical codes (already reversed to be written from the low bit) of some lengths.
pub(crate) fn codes(lengths: &[u8]) -> Vec<u16> {
    let mut count = [0u32; MAX_BITS + 1];
    for &l in lengths {
        count[l as usize] += 1;
    }
    count[0] = 0;
    let mut next = [0u32; MAX_BITS + 2];
    let mut code = 0u32;
    for len in 1..=MAX_BITS {
        code = (code + count[len - 1]) << 1;
        next[len] = code;
    }
    lengths
        .iter()
        .map(|&l| {
            if l == 0 {
                return 0;
            }
            let c = next[l as usize];
            next[l as usize] += 1;
            u16::try_from(reverse(c, u32::from(l))).expect("a code has at most 15 bits")
        })
        .collect()
}

#[cfg(test)]
#[cfg_attr(coverage, coverage(off))]
mod tests {
    use super::*;

    /// The table of some lengths, where each symbol is a value.
    fn table(lengths: &[u8]) -> Result<Decoder, TableError> {
        let meanings: Vec<Entry> = (0..320).map(|symbol| Entry::value_of(symbol, 0)).collect();
        Decoder::new(lengths, &meanings)
    }

    #[test]
    fn tables_validate_kraft() {
        assert_eq!(table(&[1, 1, 1]).expect_err("new fails"), TableError::Oversubscribed);
        assert_eq!(table(&[2, 2, 2]).expect_err("new fails"), TableError::Incomplete);
        assert!(table(&[1]).is_ok(), "a single 1-bit code");
        assert!(table(&[0, 0]).is_ok(), "no codes");
        let d = table(&[0, 0]).expect("new succeeds");
        assert_eq!(d.decode(0, 64), Err(()));
        assert!(d.entry(0).is_wrong());
    }

    #[test]
    fn a_table_is_no_longer_than_its_codes_need() {
        let mut long: Vec<u8> = (1..=15).collect();
        long.push(15);
        for (lengths, entries) in
            [(&[0, 0][..], 1), (&[1], 2), (&[1, 1], 2), (&[1, 2, 3, 3], 8), (&long, 1 << FAST_BITS)]
        {
            let made = table(lengths).expect("a table");
            assert_eq!(made.fast.len(), entries, "{lengths:?}");
        }
    }

    #[test]
    fn long_codes_use_the_second_level() {
        // Lengths 1..=15 and two of 15: a complete code with long codes.
        let mut lens: Vec<u8> = (1..=15).collect();
        lens.push(15);
        let d = table(&lens).expect("new succeeds");
        let c = codes(&lens);
        for (sym, &l) in lens.iter().enumerate() {
            let got = d
                .decode(u64::from(c[sym]), u32::from(l))
                .expect("decode succeeds")
                .expect("the value is present");
            assert_eq!((got.value(), got.length()), (sym, u32::from(l)));
            assert_eq!(d.entry(u64::from(c[sym])), got);
            if l > 1 {
                assert_eq!(d.decode(u64::from(c[sym]), u32::from(l) - 1), Ok(None), "missing bits");
            }
        }
    }

    #[test]
    fn limited_lengths_are_complete() {
        // Fibonacci frequencies: the optimal tree is very deep.
        let mut f = vec![1u32, 1];
        while f.len() < 30 {
            let n = f[f.len() - 1] + f[f.len() - 2];
            f.push(n);
        }
        for limit in [7, 15] {
            let lens = code_lengths(&f, limit);
            assert!(lens.iter().all(|&l| l >= 1 && u32::from(l) <= limit));
            let kraft: f64 = lens.iter().map(|&l| 2f64.powi(-i32::from(l))).sum();
            assert!((kraft - 1.0).abs() < 1e-12, "{kraft}");
            assert!(table(&lens).is_ok());
        }
        assert_eq!(code_lengths(&[0, 5, 0], 15), vec![0, 1, 0]);
        assert_eq!(code_lengths(&[0, 0], 15), vec![0, 0]);
    }
}
