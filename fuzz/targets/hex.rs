//! crates: rt-std-encoding
//! The hexadecimal of `rt:encoding` (027 FR-002): any bytes are read or refused without a panic, a text that is read is
//! written again as it was in lower case, and any data comes back.

use rt_std_encoding::hex;

/// Checks the input as text and as data.
pub fn fuzz(data: &[u8]) {
    match hex::decode(data) {
        Ok(bytes) => assert_eq!(hex::encode(&bytes, false), data.to_ascii_lowercase()),
        Err(e) => assert!(e.at <= data.len() && (e.at == data.len() || !data[e.at].is_ascii_hexdigit())),
    }
    for upper in [false, true] {
        assert_eq!(hex::decode(&hex::encode(data, upper)).as_deref(), Ok(data));
    }
}
