//! crates: rt-std-encoding
//! The base32 of `rt:encoding` (027 FR-002): any bytes are read or refused without a panic in both alphabets, and any data
//! comes back in upper and in lower case.

use rt_std_encoding::{Alphabet, base32};

/// Checks the input as text and as data.
pub fn fuzz(data: &[u8]) {
    for alphabet in [Alphabet::Rfc4648, Alphabet::Crockford] {
        assert!(base32::decode(data, alphabet).map_or_else(|e| e.at <= data.len(), |bytes| bytes.len() <= data.len()));
        let text = base32::encode(data, alphabet, true);
        assert_eq!(base32::decode(&text, alphabet).as_deref(), Ok(data));
        assert_eq!(base32::decode(&text.to_ascii_lowercase(), alphabet).as_deref(), Ok(data));
    }
}
