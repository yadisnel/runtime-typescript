//! Random bytes from the operating system, for keys, tokens and nonces.
//!
//! A [`Source`] asks the kernel with `getrandom(2)`, which needs no file: an image made `FROM scratch` may have no
//! `/dev/urandom`. A test gives it another call, such as one that fails, to see how its caller answers when there are no
//! random bytes.
//!
//! ```
//! let key: [u8; 32] = rt_random::Source::os().bytes().expect("random bytes");
//! assert_eq!(key.len(), 32);
//! ```

#![deny(unsafe_code)]

use std::fmt::Write as _;
use std::io;

mod sys;

/// A call that writes random bytes at the start of a buffer and says how many.
pub type Call = fn(&mut [u8]) -> io::Result<usize>;

/// Where random bytes come from: the operating system, or another call for the tests of a failing one.
#[derive(Debug, Clone, Copy)]
pub struct Source {
    call: Call,
}

impl Default for Source {
    fn default() -> Self {
        Self::os()
    }
}

impl Source {
    /// The operating system's generator. It only waits when the system has just started and has no entropy yet.
    #[must_use]
    pub fn os() -> Self {
        Self::from_call(sys::random)
    }

    /// The bytes that `call` gives.
    #[must_use]
    pub fn from_call(call: Call) -> Self {
        Self { call }
    }

    /// Fills `buf`.
    ///
    /// # Errors
    ///
    /// The error of the call, or [`io::ErrorKind::UnexpectedEof`] when it gives no bytes. An interrupted call is
    /// repeated.
    pub fn fill(&self, mut buf: &mut [u8]) -> io::Result<()> {
        while !buf.is_empty() {
            match (self.call)(buf) {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(count) => buf = buf.split_at_mut(count).1,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }

    /// `N` random bytes.
    ///
    /// # Errors
    ///
    /// As [`Source::fill`].
    pub fn bytes<const N: usize>(&self) -> io::Result<[u8; N]> {
        let mut out = [0u8; N];
        self.fill(&mut out)?;
        Ok(out)
    }

    /// A random UUID (version 4, RFC 9562) in its lower-case hyphenated form, as Go's `uuid.NewString` writes it.
    ///
    /// # Errors
    ///
    /// As [`Source::fill`].
    pub fn uuid(&self) -> io::Result<String> {
        let mut b = self.bytes::<16>()?;
        b[6] = (b[6] & 0x0f) | 0x40;
        b[8] = (b[8] & 0x3f) | 0x80;
        let hex = b.iter().fold(String::with_capacity(32), |mut hex, x| {
            // Writing to a String does not fail.
            let _ = write!(hex, "{x:02x}");
            hex
        });
        Ok(format!("{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..]))
    }
}
