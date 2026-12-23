//! The hashes of the keys of `Map` and `Set` (FR-011, 019 FR-005). A program takes keys from whoever calls it, so the
//! hash has a secret that each process picks: nobody can prepare many keys that share one.

use std::hash::{BuildHasher, DefaultHasher, Hash, Hasher, RandomState};
use std::sync::OnceLock;

use crate::bigint;
use crate::entry::{EntryPoint, named, object};
use crate::string_object::bytes;

static SECRET: OnceLock<Secret> = OnceLock::new();

/// What the hashes of a process start from: a SipHash-1-3 that has read 128 bits.
#[derive(Clone, Debug)]
pub struct Secret(DefaultHasher);

impl Secret {
    /// The secret of a seed: the same one in each process.
    #[must_use]
    pub fn of_seed(seed: u64) -> Self {
        Self::of([seed, 0])
    }

    /// A secret that nobody knows.
    fn random() -> Self {
        let state = RandomState::new();
        Self::of([0_u64, 1].map(|which| state.hash_one(which)))
    }

    fn of(words: [u64; 2]) -> Self {
        let mut hasher = DefaultHasher::new();
        words.hash(&mut hasher);
        Self(hasher)
    }

    /// The hash of `key`, which is not negative.
    pub fn hash(&self, key: impl Hash) -> i32 {
        let mut hasher = self.0.clone();
        key.hash(&mut hasher);
        let [a, b, c, d, ..] = hasher.finish().to_le_bytes();
        i32::from_le_bytes([a, b, c, d]) & i32::MAX
    }
}

/// Makes the hashes of this process those of `seed`, before the first one is made.
///
/// # Panics
///
/// When the process has its secret already.
pub fn set_hash_seed(seed: u64) {
    assert!(SECRET.set(Secret::of_seed(seed)).is_ok(), "the process has the secret of its hashes already");
}

fn hash(key: impl Hash) -> i32 {
    SECRET.get_or_init(Secret::random).hash(key)
}

/// The hash of a string, by its text.
///
/// # Safety
///
/// `text` is a live string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_string_hash(text: *mut u8) -> i32 {
    // SAFETY: the contract of this function.
    hash(unsafe { bytes(object(text)) })
}

/// The hash of a number: one for 0 and −0, and one for every `NaN`.
#[unsafe(no_mangle)]
pub extern "C" fn rt_number_hash(number: f64) -> i32 {
    let number = if number.is_nan() { f64::NAN } else { number + 0.0 };
    hash(number.to_bits())
}

/// The hash of a whole number of 64 bits.
#[unsafe(no_mangle)]
pub extern "C" fn rt_integer_hash(number: i64) -> i32 {
    hash(number)
}

/// The hash of a key of several parts: `before`, that of the ones already read, and `part`, that of the next one.
#[unsafe(no_mangle)]
pub extern "C" fn rt_hash_join(before: i32, part: i32) -> i32 {
    hash([before, part])
}

/// The hash of a `bigint`, by its value.
///
/// # Safety
///
/// `value` is a live `bigint`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_bigint_hash(value: u64) -> i32 {
    match bigint::as_inline(value) {
        Some(value) => hash(value),
        // SAFETY: the contract of this function.
        None => hash(unsafe { bigint::large(value) }),
    }
}

/// The hash of an object, by its identity: the collector does not move it.
#[unsafe(no_mangle)]
pub extern "C" fn rt_object_hash(object: *mut u8) -> i32 {
    hash(object.addr())
}

pub(crate) fn hash_entry_points() -> [EntryPoint; 6] {
    named![rt_string_hash, rt_number_hash, rt_integer_hash, rt_hash_join, rt_bigint_hash, rt_object_hash]
}
