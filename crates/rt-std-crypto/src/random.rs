//! `random`: bytes of `getrandom(2)` through a buffer.

use std::fmt;
use std::time::Duration;

pub use rt_random::Call;
use rt_random::Source;
use rt_std_encoding::base64;

use crate::Error;

/// The length of the buffer.
const BUFFER_LEN: usize = 4096;
/// The longest answer of [`Pool::bytes`], 64 MiB.
const LONGEST: usize = 64 << 20;

/// The random bytes of a core. The kernel fills the buffer when it is empty, and what is given is erased from it.
pub struct Pool {
    source: Source,
    buffer: Box<[u8; BUFFER_LEN]>,
    /// The bytes at the start of the buffer that nobody has.
    left: usize,
    /// The time and the counter of the last UUID of version 7.
    last: u64,
}

impl fmt::Debug for Pool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Pool").field("left", &self.left).finish_non_exhaustive()
    }
}

impl Default for Pool {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        self.buffer.fill(0);
        std::hint::black_box(&self.buffer);
    }
}

impl Pool {
    /// An empty buffer over the kernel.
    #[must_use]
    pub fn new() -> Self {
        Self::over(Source::os())
    }

    /// An empty buffer over the bytes that `call` gives.
    #[must_use]
    pub fn from_call(call: Call) -> Self {
        Self::over(Source::from_call(call))
    }

    /// An empty buffer over `source`.
    #[must_use]
    pub fn over(source: Source) -> Self {
        Self { source, buffer: Box::new([0; BUFFER_LEN]), left: 0, last: 0 }
    }

    /// Fills `out`. A long one goes straight to the kernel.
    ///
    /// # Errors
    ///
    /// [`Error::Random`] when the kernel gives no bytes.
    pub fn fill(&mut self, out: &mut [u8]) -> Result<(), Error> {
        if out.len() > BUFFER_LEN {
            return self.source.fill(out).map_err(|_| Error::Random);
        }
        if self.left < out.len() {
            self.source.fill(&mut self.buffer[..]).map_err(|_| Error::Random)?;
            self.left = BUFFER_LEN;
        }
        let given = &mut self.buffer[self.left - out.len()..self.left];
        out.copy_from_slice(given);
        given.fill(0);
        self.left -= out.len();
        Ok(())
    }

    /// `N` random bytes.
    ///
    /// # Errors
    ///
    /// [`Error::Random`].
    pub fn array<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        let mut out = [0; N];
        self.fill(&mut out)?;
        Ok(out)
    }

    /// `length` random bytes.
    ///
    /// # Errors
    ///
    /// [`Error::Input`] for more than 64 MiB, and [`Error::Random`].
    pub fn bytes(&mut self, length: usize) -> Result<Vec<u8>, Error> {
        if length > LONGEST {
            return Err(Error::Input("at most 64 MiB of random bytes at once"));
        }
        let mut out = vec![0; length];
        self.fill(&mut out)?;
        Ok(out)
    }

    /// A number from `min` to the one before `max`, each as likely as the others.
    ///
    /// # Errors
    ///
    /// [`Error::Input`] when `max` is not over `min`, and [`Error::Random`].
    pub fn int(&mut self, min: i64, max: i64) -> Result<i64, Error> {
        if min >= max {
            return Err(Error::Input("the upper limit of a random number is over the lower one"));
        }
        let count = max.wrapping_sub(min).cast_unsigned();
        // The first 2^64 mod `count` of the low halves would make some numbers likelier (Lemire, 2019).
        let biased = count.wrapping_neg() % count;
        loop {
            let (low, high) = u64::from_le_bytes(self.array()?).carrying_mul(count, 0);
            if low >= biased {
                return Ok(min.wrapping_add_unsigned(high));
            }
        }
    }

    /// `length` random bytes in base64url.
    ///
    /// # Errors
    ///
    /// [`Error::Input`] for a length of 0 or over 64 MiB, and [`Error::Random`].
    pub fn token(&mut self, length: usize) -> Result<String, Error> {
        if length == 0 {
            return Err(Error::Input("a token has at least one byte"));
        }
        Ok(base64::encode(&self.bytes(length)?, true, false).into_iter().map(char::from).collect())
    }

    /// A random UUID, of version 4.
    ///
    /// # Errors
    ///
    /// [`Error::Random`].
    pub fn uuid_v4(&mut self) -> Result<String, Error> {
        Ok(uuid(u128::from_be_bytes(self.array()?), 4))
    }

    /// A UUID of version 7 for the time since 1970. Those of a pool are in order: the 12 bits after the milliseconds
    /// have the fraction of the millisecond (RFC 9562, section 6.2, method 3), and a time that is not later than the
    /// last one counts one more.
    ///
    /// # Errors
    ///
    /// [`Error::Random`].
    pub fn uuid_v7(&mut self, now: Duration) -> Result<String, Error> {
        let fraction = (now.subsec_nanos() % 1_000_000) * 4096 / 1_000_000;
        let milliseconds = now.as_secs().wrapping_mul(1000).wrapping_add(now.subsec_millis().into());
        self.last = (milliseconds << 12 | u64::from(fraction)).max(self.last.saturating_add(1));
        let (milliseconds, counter) = (self.last >> 12, self.last & 0xfff);
        let random = u64::from_be_bytes(self.array()?);
        Ok(uuid(u128::from(milliseconds << 16 | counter) << 64 | u128::from(random), 7))
    }
}

/// The text of a UUID with its version and the variant of RFC 9562.
fn uuid(bits: u128, version: u128) -> String {
    let bits = bits & !(0xf << 76 | 0b11 << 62) | version << 76 | 0b10 << 62;
    let field = |shift: u32, digits: u32| bits >> shift & ((1 << (4 * digits)) - 1);
    let (time, middle, high) = (field(96, 8), field(80, 4), field(64, 4));
    format!("{time:08x}-{middle:04x}-{high:04x}-{:04x}-{:012x}", field(48, 4), field(0, 12))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_buffer_forgets_what_it_gave() {
        let mut pool = Pool::new();
        while pool.buffer.contains(&0) {
            pool.source.fill(&mut pool.buffer[..]).expect("random bytes");
            pool.buffer.iter_mut().for_each(|byte| *byte |= 1);
            pool.left = BUFFER_LEN;
        }
        pool.bytes(100).expect("bytes");
        assert_eq!(pool.left, BUFFER_LEN - 100);
        assert!(pool.buffer[..pool.left].iter().all(|byte| *byte != 0));
        assert!(pool.buffer[pool.left..].iter().all(|byte| *byte == 0));
    }
}
