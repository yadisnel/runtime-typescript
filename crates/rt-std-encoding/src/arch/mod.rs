//! The choice at run time between the portable code and the instructions of the processor.
//!
//! It is the only module of the crate with `unsafe` (D-077): a function with `#[target_feature]` is called after
//! checking that the processor has those instructions. NEON belongs to every arm64 processor.
//!
//! Each function converts the first blocks of its input and returns how many groups it did, which is zero for the portable
//! code. A decoder stops before a block with a character that has no value.
#![expect(unsafe_code, reason = "the calls to the vector code, in the module that D-077 allows")]

#[cfg(target_arch = "x86_64")]
mod avx2;
#[cfg(target_arch = "aarch64")]
mod neon;
#[cfg(target_arch = "x86_64")]
mod sse41;

/// The code that converts the blocks. The field is private to this module, so a value other than the portable one says
/// that the processor was checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Platform(Kind);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    #[cfg(any(test, miri, not(target_arch = "aarch64")))]
    Portable,
    #[cfg(target_arch = "x86_64")]
    Sse41,
    #[cfg(target_arch = "x86_64")]
    Avx2,
    #[cfg(target_arch = "aarch64")]
    Neon,
}

/// Calls the function of the platform: `avx2` names the module that has it for AVX2.
macro_rules! dispatch {
    ($self:ident, $avx2:ident, $name:ident($($argument:ident),*)) => {
        match $self.0 {
            #[cfg(any(test, miri, not(target_arch = "aarch64")))]
            Kind::Portable => 0,
            // SAFETY: only `detect` makes this value, after checking that the processor has SSE4.1.
            #[cfg(target_arch = "x86_64")]
            Kind::Sse41 => unsafe { sse41::$name($($argument),*) },
            // SAFETY: only `detect` makes this value, after checking that the processor has AVX2, which includes SSE4.1.
            #[cfg(target_arch = "x86_64")]
            Kind::Avx2 => unsafe { $avx2::$name($($argument),*) },
            // SAFETY: every arm64 processor has NEON.
            #[cfg(target_arch = "aarch64")]
            Kind::Neon => unsafe { neon::$name($($argument),*) },
        }
    };
}

impl Platform {
    /// The fastest code for this processor.
    pub fn detect() -> Self {
        // Miri does not have every vector instruction.
        #[cfg(miri)]
        return Self(Kind::Portable);
        #[cfg(not(miri))]
        Self::of_processor()
    }

    #[cfg(not(miri))]
    fn of_processor() -> Self {
        #[cfg(target_arch = "x86_64")]
        if std::arch::is_x86_feature_detected!("sse4.1") {
            return Self(if std::arch::is_x86_feature_detected!("avx2") { Kind::Avx2 } else { Kind::Sse41 });
        }
        #[cfg(target_arch = "aarch64")]
        return Self(Kind::Neon);
        #[cfg(not(target_arch = "aarch64"))]
        return Self(Kind::Portable);
    }

    #[cfg(test)]
    pub fn portable() -> Self {
        Self(Kind::Portable)
    }

    /// Every code that this processor runs.
    #[cfg(test)]
    pub fn all() -> Vec<Self> {
        let mut all = vec![Self(Kind::Portable)];
        #[cfg(target_arch = "x86_64")]
        if Self::detect().0 == Kind::Avx2 {
            all.push(Self(Kind::Sse41));
        }
        all.push(Self::detect());
        all
    }

    /// Writes groups of 3 bytes in 4 characters of `alphabet`.
    pub fn encode64(self, data: &[u8], out: &mut [u8], alphabet: &[u8; 64]) -> usize {
        dispatch!(self, avx2, encode64(data, out, alphabet))
    }

    /// Reads groups of 4 characters of `alphabet`, whose values are `values`.
    pub fn decode64(self, text: &[u8], out: &mut [u8], alphabet: &[u8; 64], values: &[u8; 256]) -> usize {
        dispatch!(self, avx2, decode64(text, out, alphabet, values))
    }

    /// Writes groups of 5 bytes in 8 characters of `alphabet`.
    pub fn encode32(self, data: &[u8], out: &mut [u8], alphabet: &[u8; 32]) -> usize {
        dispatch!(self, sse41, encode32(data, out, alphabet))
    }

    /// Reads groups of 8 characters. `values` has a value only for digits and letters, the same in both cases.
    pub fn decode32(self, text: &[u8], out: &mut [u8], values: &[u8; 256]) -> usize {
        dispatch!(self, sse41, decode32(text, out, values))
    }

    /// Writes bytes in two digits each.
    pub fn encode16(self, data: &[u8], out: &mut [u8], digits: &[u8; 16]) -> usize {
        dispatch!(self, sse41, encode16(data, out, digits))
    }

    /// Reads bytes of two digits, whose values are `values`.
    pub fn decode16(self, text: &[u8], out: &mut [u8], values: &[u8; 256]) -> usize {
        dispatch!(self, sse41, decode16(text, out, values))
    }
}

/// Gives `convert` an array of the input and one of the output for each block, until one of them does not fit or `convert`
/// refuses the block. Each block moves the input and the output by `steps` bytes, which may be less than the arrays.
/// Returns how many blocks were converted.
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[inline]
fn blocks<const I: usize, const O: usize>(
    input: &[u8],
    out: &mut [u8],
    steps: (usize, usize),
    convert: impl Fn(&[u8; I], &mut [u8; O]) -> bool,
) -> usize {
    let mut done = 0;
    while let Some(from) = input.get(done * steps.0..).and_then(<[u8]>::first_chunk)
        && let Some(to) = out.get_mut(done * steps.1..).and_then(<[u8]>::first_chunk_mut)
        && convert(from, to)
    {
        done += 1;
    }
    done
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The code without vectors would hide a platform that leaves every block to it.
    #[test]
    fn vectors_convert_all_but_the_last_blocks() {
        const GROUPS: usize = 64;
        let (zeros, text) = ([0; 5 * GROUPS], [b'A'; 8 * GROUPS]);
        let mut out = [0; 8 * GROUPS];
        let mut values = [0xff; 256];
        values[usize::from(b'A')] = 0;
        for platform in Platform::all().into_iter().filter(|&platform| platform != Platform::portable()) {
            let done = [
                platform.encode64(&zeros[..3 * GROUPS], &mut out[..4 * GROUPS], &[b'A'; 64]),
                platform.decode64(&text[..4 * GROUPS], &mut out[..3 * GROUPS], &[b'A'; 64], &values),
                platform.encode32(&zeros, &mut out, &[b'A'; 32]),
                platform.decode32(&text, &mut out[..5 * GROUPS], &values),
                platform.encode16(&zeros[..GROUPS], &mut out[..2 * GROUPS], &[b'A'; 16]),
                platform.decode16(&text[..2 * GROUPS], &mut out[..GROUPS], &values),
            ];
            assert!(done.iter().all(|&groups| groups > GROUPS - 16 && groups <= GROUPS), "{platform:?}: {done:?}");
        }
    }

    /// Bytes without a pattern, always the same.
    pub fn noise(len: usize) -> Vec<u8> {
        let mut state = 0x9e37_79b9_7f4a_7c15_u64;
        std::iter::repeat_with(|| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state.to_le_bytes()[4]
        })
        .take(len)
        .collect()
    }

    /// Every byte in every place of a text of `len` bytes.
    pub fn changed(len: usize) -> impl Iterator<Item = (usize, u8)> {
        (0..len).flat_map(|at| (0..=u8::MAX).map(move |c| (at, c)))
    }
}
