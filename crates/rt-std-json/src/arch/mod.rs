//! The choice at run time between the portable code and the instructions of the processor.
//!
//! It is the only module of the crate with `unsafe` (D-076): a function with `#[target_feature]` is called after
//! checking that the processor has those instructions. SSE2 and NEON belong to every processor of their architecture.
#![expect(unsafe_code, reason = "the calls to the vector code, in the module that D-076 allows")]

use crate::scan::{BLOCK, Masks, Walk};

#[cfg(target_arch = "x86_64")]
mod avx2;
#[cfg(target_arch = "aarch64")]
mod neon;
mod portable;
#[cfg(target_arch = "x86_64")]
mod sse2;

/// The code that classifies the bytes. The field is private to this module, so the AVX2 one says that the processor was
/// checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Platform(Kind);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    #[cfg(any(test, not(any(target_arch = "x86_64", target_arch = "aarch64"))))]
    Portable,
    #[cfg(target_arch = "x86_64")]
    Sse2,
    #[cfg(target_arch = "x86_64")]
    Avx2,
    #[cfg(target_arch = "aarch64")]
    Neon,
}

impl Platform {
    /// The fastest code for this processor.
    pub fn detect() -> Self {
        #[cfg(target_arch = "x86_64")]
        return Self(if std::arch::is_x86_feature_detected!("avx2") { Kind::Avx2 } else { Kind::Sse2 });
        #[cfg(target_arch = "aarch64")]
        return Self(Kind::Neon);
        #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
        return Self(Kind::Portable);
    }

    /// Every code that this processor runs.
    #[cfg(test)]
    pub fn all() -> Vec<Self> {
        vec![
            Self(Kind::Portable),
            #[cfg(target_arch = "x86_64")]
            Self(Kind::Sse2),
            Self::detect(),
        ]
    }

    #[cfg(test)]
    fn classify(self, block: &[u8; BLOCK]) -> Masks {
        match self.0 {
            Kind::Portable => portable::classify(block),
            // SAFETY: every x86-64 processor has SSE2.
            #[cfg(target_arch = "x86_64")]
            Kind::Sse2 => unsafe { sse2::classify(block) },
            // SAFETY: only `detect` makes this value, after checking that the processor has AVX2.
            #[cfg(target_arch = "x86_64")]
            Kind::Avx2 => unsafe { avx2::classify(block) },
            // SAFETY: every arm64 processor has NEON.
            #[cfg(target_arch = "aarch64")]
            Kind::Neon => unsafe { neon::classify(block) },
        }
    }

    /// Gives every block of `text` to `walk`, the last one filled with spaces.
    pub fn walk(self, text: &[u8], walk: &mut Walk) {
        match self.0 {
            #[cfg(any(test, not(any(target_arch = "x86_64", target_arch = "aarch64"))))]
            Kind::Portable => blocks(text, walk, portable::classify),
            // SAFETY: every x86-64 processor has SSE2.
            #[cfg(target_arch = "x86_64")]
            Kind::Sse2 => unsafe { sse2::walk(text, walk) },
            // SAFETY: only `detect` makes this value, after checking that the processor has AVX2.
            #[cfg(target_arch = "x86_64")]
            Kind::Avx2 => unsafe { avx2::walk(text, walk) },
            // SAFETY: every arm64 processor has NEON.
            #[cfg(target_arch = "aarch64")]
            Kind::Neon => unsafe { neon::walk(text, walk) },
        }
    }
}

/// The bytes that [`plain`] looks at together.
const LANES: usize = 16;

/// [`BLOCK`] as a position.
const BLOCK_LEN: u32 = 64;

#[inline]
fn blocks(text: &[u8], walk: &mut Walk, classify: impl Fn(&[u8; BLOCK]) -> Masks) {
    let (whole, rest) = text.as_chunks::<BLOCK>();
    // `Index::with` refuses a text whose positions do not fit in 32 bits, so the base of every block does.
    let mut base = 0u32;
    for block in whole {
        if !walk.block(base, classify(block)) {
            return;
        }
        base = base.wrapping_add(BLOCK_LEN);
    }
    if !rest.is_empty() {
        let mut last = [b' '; BLOCK];
        last[..rest.len()].copy_from_slice(rest);
        walk.block(base, classify(&last));
    }
}

/// How many bytes `bytes` has before the first that a JSON string cannot carry as it is: a quote, a backslash, a control
/// character or 0xed, which starts the surrogates of WTF-8.
#[inline]
pub(crate) fn plain(bytes: &[u8]) -> usize {
    let (whole, rest) = bytes.as_chunks::<LANES>();
    for (i, chunk) in whole.iter().enumerate() {
        let first = first_special(chunk);
        if first < LANES {
            return i * LANES + first;
        }
    }
    if rest.is_empty() {
        return bytes.len();
    }
    // The last bytes again with those before them, or alone in a longer array.
    if let Some(last) = bytes.last_chunk() {
        return bytes.len() - LANES + first_special(last);
    }
    let mut last = [b'a'; LANES];
    last[..rest.len()].copy_from_slice(rest);
    first_special(&last).min(rest.len())
}

#[inline]
fn first_special(chunk: &[u8; LANES]) -> usize {
    // SAFETY: every arm64 processor has NEON.
    #[cfg(target_arch = "aarch64")]
    return unsafe { neon::first_special(chunk) };
    // SAFETY: every x86-64 processor has SSE2.
    #[cfg(target_arch = "x86_64")]
    return unsafe { sse2::first_special(chunk) };
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    return portable::first_special(chunk);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_byte_has_its_classes() {
        for byte in 0..=u8::MAX {
            for at in 0..BLOCK {
                let mut block = [b'a'; BLOCK];
                block[at] = byte;
                let bit = |on: bool| u64::from(on) << at;
                let expected = Masks {
                    quote: bit(byte == b'"'),
                    backslash: bit(byte == b'\\'),
                    operator: bit(b"{}[]:,".contains(&byte)),
                    space: bit(b" \t\n\r".contains(&byte)),
                    control: bit(byte < 0x20),
                };
                for platform in Platform::all() {
                    assert_eq!(platform.classify(&block), expected, "{platform:?}: {byte:#x} at {at}");
                }
            }
        }
    }

    #[test]
    fn the_first_special_byte_is_found_at_every_place() {
        for len in 0..50 {
            assert_eq!(plain(&vec![b'a'; len]), len);
            for at in 0..len {
                for byte in 0..=u8::MAX {
                    let mut text = vec![b'a'; len];
                    text[at] = byte;
                    let special = byte < 0x20 || [b'"', b'\\', 0xed].contains(&byte);
                    if let Some(chunk) = text.first_chunk() {
                        assert_eq!(first_special(chunk), portable::first_special(chunk));
                    }
                    assert_eq!(plain(&text), if special { at } else { len }, "{byte:#x} at {at} of {len}");
                }
            }
        }
    }
}
