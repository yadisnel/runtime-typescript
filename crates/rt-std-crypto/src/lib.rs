//! The native part of `rt:crypto` (046), over `rt-crypto`, `rt-blake3` and `rt-argon2`.
//!
//! Argon2id, PBKDF2 and the keys of RSA take milliseconds or seconds: their caller runs them on the blocking pool. Each
//! core has its own [`random::Pool`].
//!
//! ```
//! use rt_std_crypto::{aead, random::Pool};
//!
//! let mut random = Pool::new();
//! let key = random.bytes(32)?;
//! let token = aead::seal(&key, b"user 7", b"session", &mut random)?;
//! assert_eq!(aead::open(&key, &token, b"session")?, b"user 7");
//! assert_eq!(aead::open(&key, &token, b"other").unwrap_err().code(), "ERR_CRYPTO_AUTH");
//! # Ok::<(), rt_std_crypto::Error>(())
//! ```
#![forbid(unsafe_code)]

pub mod aead;
pub mod call;
mod error;
pub mod hash;
pub mod hmac;
pub mod kdf;
pub mod keys;
pub mod random;
pub mod secret;
pub mod sign;
pub mod subtle;
pub mod x25519;

pub use error::Error;
pub use secret::{Secret, constant_time_equal};
