//! The choice at run time between the portable code and the instructions of the processor.
//!
//! It is the only module of the crate with `unsafe` (D-070): the functions with `#[target_feature]` are called after
//! checking that the processor has those instructions, and vectors are read and written through pointers to arrays.
#![expect(unsafe_code, reason = "the instructions of `core::arch`, in the module that D-070 allows")]

use crate::{Batch, Block, CvWords, portable};

#[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
#[macro_use]
mod lanes;
#[cfg(target_arch = "x86_64")]
mod avx2;
#[cfg(target_arch = "aarch64")]
mod neon;
#[cfg(target_arch = "x86_64")]
mod sse41;

/// The most inputs that [`Platform::hash_many`] hashes at the same time on this architecture.
#[cfg(target_arch = "x86_64")]
pub const MAX_DEGREE: usize = 8;
#[cfg(not(target_arch = "x86_64"))]
pub const MAX_DEGREE: usize = 4;

/// The compression function of a block.
pub type Compress = fn(&CvWords, Block<'_>) -> [u32; 16];

/// The code that a hasher uses. The fields are private to this module, so a value other than the portable one says that
/// the processor was checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Platform(Kind);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Portable,
    #[cfg(target_arch = "x86_64")]
    Sse41,
    #[cfg(target_arch = "x86_64")]
    Avx2,
    #[cfg(target_arch = "aarch64")]
    Neon,
}

impl Platform {
    /// The fastest code for this processor.
    pub fn detect() -> Self {
        #[cfg(target_arch = "x86_64")]
        if std::arch::is_x86_feature_detected!("sse4.1") {
            return Self(if std::arch::is_x86_feature_detected!("avx2") { Kind::Avx2 } else { Kind::Sse41 });
        }
        #[cfg(target_arch = "aarch64")]
        if std::arch::is_aarch64_feature_detected!("neon") {
            return Self(Kind::Neon);
        }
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

    /// How many inputs are hashed at the same time.
    pub fn degree(self) -> usize {
        match self.0 {
            Kind::Portable => 1,
            #[cfg(target_arch = "x86_64")]
            Kind::Sse41 => sse41::DEGREE,
            #[cfg(target_arch = "x86_64")]
            Kind::Avx2 => avx2::DEGREE,
            #[cfg(target_arch = "aarch64")]
            Kind::Neon => neon::DEGREE,
        }
    }

    /// The compression function. For NEON it is the portable one, as in the source.
    pub fn compress(self) -> Compress {
        match self.0 {
            Kind::Portable => portable::compress,
            #[cfg(target_arch = "x86_64")]
            // SAFETY: both values are only made after detecting SSE4.1.
            Kind::Sse41 | Kind::Avx2 => |cv, block| unsafe { sse41::compress(cv, block) },
            #[cfg(target_arch = "aarch64")]
            Kind::Neon => portable::compress,
        }
    }

    /// Writes the chaining value of each input, one after another.
    pub fn hash_many<const N: usize>(self, mut inputs: &[[u8; N]], mut batch: Batch<'_>, mut out: &mut [u8]) {
        #[cfg(target_arch = "x86_64")]
        if self.0 == Kind::Avx2 {
            // SAFETY: this value is only made after detecting AVX2.
            (inputs, batch, out) = unsafe { avx2::hash_groups(inputs, batch, out) };
        }
        #[cfg(target_arch = "x86_64")]
        if self.0 != Kind::Portable {
            // SAFETY: the values other than the portable one are only made after detecting SSE4.1.
            (inputs, batch, out) = unsafe { sse41::hash_groups(inputs, batch, out) };
        }
        #[cfg(target_arch = "aarch64")]
        if self.0 == Kind::Neon {
            // SAFETY: this value is only made after detecting NEON.
            (inputs, batch, out) = unsafe { neon::hash_groups(inputs, batch, out) };
        }
        portable::hash_many(inputs, batch, self.compress(), out);
    }
}
