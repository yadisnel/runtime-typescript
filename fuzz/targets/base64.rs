//! crates: rt-std-encoding
//! The base64 of `rt:encoding` (027 FR-002): any bytes are read or refused without a panic with every option, what a
//! strict decoder reads is written again as it was, and any data comes back.

use rt_std_encoding::{Base64, base64};

/// Checks the input as text and as data.
pub fn fuzz(data: &[u8]) {
    for url in [false, true] {
        let loose = base64::decode(data, Base64 { url, strict: false });
        let strict = base64::decode(data, Base64 { url, strict: true });
        assert!(loose.as_ref().map_or_else(|e| e.at <= data.len(), |_| true));
        if let Ok(bytes) = strict {
            assert_eq!(base64::encode(&bytes, url, data.contains(&b'=')), data);
            assert_eq!(loose, Ok(bytes));
        }
        let text = base64::encode(data, url, true);
        assert_eq!(base64::decode(&text, Base64 { url, strict: true }).as_deref(), Ok(data));
    }
}
