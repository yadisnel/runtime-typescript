//! The string representation against its model, a `Vec<u16>` of UTF-16 units: 20,000 random pairs of unit
//! sequences, half of them surrogates so that pairs, lone leads and lone trails meet at every boundary, go through
//! `from_utf16`, `concat`, `repeat`, `code_unit_at`, `byte_offset`, `compare`, equality and `to_utf8`, and each result
//! must be the model's (004 FR-011 to FR-014).

use rt_abi::string::JsString;

/// xorshift64*: the same sequence on every run.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn unit(&mut self) -> u16 {
        let pick = [0x61, 0xE9, 0x20AC, 0xD83D, 0xDE00, 0xD800, 0xDFFF, 0xE000, 0xFF61, 0xDBFF, 0xDC00, 0x7F, 0x80];
        let i = usize::try_from(self.below(pick.len() as u64)).expect("small");
        pick[i]
    }

    fn units(&mut self) -> Vec<u16> {
        let n = if self.below(8) == 0 { self.below(300) } else { self.below(9) };
        (0..n).map(|_| self.unit()).collect()
    }
}

/// The model's UTF-8 for leaving the process.
fn model_utf8(units: &[u16]) -> String {
    char::decode_utf16(units.iter().copied()).map(|c| c.unwrap_or('\u{FFFD}')).collect()
}

/// The model's byte offset of the code point holding unit `i`.
fn model_offset(units: &[u16], i: usize) -> usize {
    let mut start = i;
    if (0xDC00..0xE000).contains(&units[i]) && i > 0 && (0xD800..0xDC00).contains(&units[i - 1]) {
        start -= 1;
    }
    char::decode_utf16(units[..start].iter().copied()).map(|c| c.map_or(3, char::len_utf8)).sum()
}

fn check(a: &[u16], b: &[u16]) {
    let (x, y) = (JsString::from_utf16(a).expect("short"), JsString::from_utf16(b).expect("short"));
    assert_eq!(x.utf16_units().collect::<Vec<_>>(), a);
    assert_eq!(x.len() as usize, a.len());
    let joined: Vec<u16> = a.iter().chain(b).copied().collect();
    let xy = x.concat(&y).expect("short");
    assert_eq!(xy, JsString::from_utf16(&joined).expect("short"), "{a:x?} + {b:x?}");
    for (i, unit) in joined.iter().enumerate() {
        let index = u32::try_from(i).expect("small");
        assert_eq!(xy.code_unit_at(index), Some(*unit), "unit {i} of {joined:x?}");
        assert_eq!(xy.byte_offset(index).map(|o| o as usize), Some(model_offset(&joined, i)), "offset {i}");
    }
    assert_eq!(x.compare(&y), a.cmp(b), "{a:x?} against {b:x?}");
    assert_eq!(x == y, a == b);
    assert_eq!(xy.to_utf8(), model_utf8(&joined));
    let thrice: Vec<u16> = a.repeat(3);
    assert_eq!(x.repeat(3).expect("short"), JsString::from_utf16(&thrice).expect("short"));
}

#[test]
fn twenty_thousand_random_pairs_match_the_utf16_model() {
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    for _ in 0..20_000 {
        let (a, b) = (random.units(), random.units());
        check(&a, &b);
        // Pairs that share a prefix, so the comparison starts in the middle.
        let mut c = a.clone();
        c.extend(random.units());
        check(&a, &c);
        assert_eq!(
            JsString::from_utf16(&a).expect("short").compare(&JsString::from_utf16(&c).expect("short")),
            a.cmp(&c)
        );
    }
}
