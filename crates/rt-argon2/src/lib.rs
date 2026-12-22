//! Argon2id, version 1.3 (RFC 9106): a key or a hash from a password, slow and with much memory on purpose.
//!
//! The lanes run one after another on the calling thread. `parallelism` changes the result and not the threads.
//!
//! ```
//! let input = rt_argon2::Input { password: b"password", salt: b"sixteen bytes ok", ..Default::default() };
//! let mut key = [0; 32];
//! rt_argon2::argon2id(&input, rt_argon2::Params { memory_kib: 64, iterations: 1, parallelism: 1 }, &mut key).unwrap();
//! assert_eq!(key[..4], [0x41, 0xc8, 0x40, 0x09]);
//! ```

#![forbid(unsafe_code)]

mod blake2b;
mod fill;

pub use blake2b::Blake2b;

use fill::{BLOCK_LEN, Block, Memory};

/// The version of the algorithm that the first hash takes.
const VERSION: u32 = 0x13;
/// The number of Argon2id among the three variants.
const TYPE: u32 = 2;
/// The least length of the output in bytes.
pub const MIN_OUTPUT_LEN: usize = 4;
/// The most lanes.
pub const MAX_PARALLELISM: u32 = (1 << 24) - 1;

/// How much work a hash takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Params {
    /// The memory in KiB, at least 8 for each lane. All of it is written, so the caller sets the limit.
    pub memory_kib: u32,
    /// The passes over the memory, at least 1.
    pub iterations: u32,
    /// The lanes, from 1 to [`MAX_PARALLELISM`].
    pub parallelism: u32,
}

impl Default for Params {
    /// The second recommended option of RFC 9106, section 4: 64 MiB, 3 passes and 4 lanes.
    fn default() -> Self {
        Self { memory_kib: 1 << 16, iterations: 3, parallelism: 4 }
    }
}

/// What is hashed. The secret and the associated data are optional.
#[derive(Clone, Copy, Default)]
pub struct Input<'a> {
    /// The password.
    pub password: &'a [u8],
    /// The salt, different for each password. RFC 9106 recommends 16 bytes.
    pub salt: &'a [u8],
    /// A key that is kept away from the hashes.
    pub secret: &'a [u8],
    /// Other data that the result depends on.
    pub associated_data: &'a [u8],
}

/// Why there is no hash.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The output has fewer than [`MIN_OUTPUT_LEN`] bytes, or more than fit in 32 bits.
    OutputLength,
    /// A part of the input has more bytes than fit in 32 bits.
    InputLength,
    /// The memory is less than 8 KiB for each lane.
    Memory,
    /// There are no iterations.
    Iterations,
    /// There are no lanes, or more than [`MAX_PARALLELISM`].
    Parallelism,
    /// The system did not give the memory.
    OutOfMemory,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::OutputLength => "the output is shorter than 4 bytes or too long",
            Self::InputLength => "the input is too long",
            Self::Memory => "the memory is less than 8 KiB for each lane",
            Self::Iterations => "there must be at least one iteration",
            Self::Parallelism => "the lanes must be from 1 to 16777215",
            Self::OutOfMemory => "the system did not give the memory",
        })
    }
}

impl std::error::Error for Error {}

impl Params {
    fn check(self) -> Result<Self, Error> {
        if self.parallelism == 0 || self.parallelism > MAX_PARALLELISM {
            Err(Error::Parallelism)
        } else if self.memory_kib < 8 * self.parallelism {
            Err(Error::Memory)
        } else if self.iterations == 0 {
            Err(Error::Iterations)
        } else {
            Ok(self)
        }
    }
}

/// Fills `out` with the Argon2id hash of `input`. The length of `out` is part of what is hashed.
///
/// # Errors
///
/// For parameters or lengths outside the limits of RFC 9106, and when there is no memory.
pub fn argon2id(input: &Input<'_>, params: Params, out: &mut [u8]) -> Result<(), Error> {
    let params = params.check()?;
    if out.len() < MIN_OUTPUT_LEN {
        return Err(Error::OutputLength);
    }
    let seed = first_hash(input, params, u32::try_from(out.len()).map_err(|_| Error::OutputLength)?)?;
    let mut memory = Memory::new(params)?;
    for lane in 0..params.parallelism {
        for column in 0..2_u32 {
            let mut bytes = [0; BLOCK_LEN];
            long_hash(&[&seed, &column.to_le_bytes(), &lane.to_le_bytes()], &mut bytes);
            *memory.start(lane, column) = Block::from_bytes(&bytes);
        }
    }
    long_hash(&[&memory.fill().to_bytes()], out);
    Ok(())
}

/// `H0` of RFC 9106, section 3.2: the parameters and the input, each with its length.
fn first_hash(input: &Input<'_>, params: Params, out_len: u32) -> Result<[u8; 64], Error> {
    let mut hash = Blake2b::new(64);
    for word in [params.parallelism, out_len, params.memory_kib, params.iterations, VERSION, TYPE] {
        hash.update(&word.to_le_bytes());
    }
    for part in [input.password, input.salt, input.secret, input.associated_data] {
        hash.update(&u32::try_from(part.len()).map_err(|_| Error::InputLength)?.to_le_bytes());
        hash.update(part);
    }
    Ok(hash.finish())
}

/// `H'` of RFC 9106, section 3.3: `BLAKE2b` with output of any length. Past 64 bytes, each hash gives 32 and is the input
/// of the next one.
fn long_hash(parts: &[&[u8]], out: &mut [u8]) {
    let mut hash = Blake2b::new(out.len().min(64));
    hash.update(&u32::try_from(out.len()).unwrap_or(u32::MAX).to_le_bytes());
    for part in parts {
        hash.update(part);
    }
    let mut value = hash.finish();
    let mut rest = out;
    while rest.len() > 64 {
        let (now, later) = rest.split_at_mut(32);
        now.copy_from_slice(&value[..32]);
        let mut hash = Blake2b::new(later.len().min(64));
        hash.update(&value);
        value = hash.finish();
        rest = later;
    }
    rest.copy_from_slice(&value[..rest.len()]);
}
