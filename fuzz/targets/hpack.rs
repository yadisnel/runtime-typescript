//! crates: rt-http-proto
//! The compression of the fields of HTTP/2 (RFC 7541, 033 FR-004): any blocks are read or refused without a panic, the
//! list and the table stay under their limits, and the fields come back when they are written again.

use rt_http_proto::hpack::{Decoder, Encoder};

const TABLE: usize = 256;
const LIST: usize = 1024;
/// What each field adds to the size of a list and of a table (RFC 9113, section 6.5.2).
const OVERHEAD: usize = 32;

/// Reads the input as blocks, each one after a byte with its length.
pub fn fuzz(data: &[u8]) {
    let (mut decoder, mut encoder) = (Decoder::new(TABLE, LIST), Encoder::new());
    let mut again = Decoder::new(4096, LIST);
    let mut rest = data;
    while let Some((length, after)) = rest.split_first() {
        let (block, next) = after.split_at(usize::from(*length).min(after.len()));
        rest = next;
        let Ok(fields) = decoder.decode(block) else { return };
        assert!(decoder.table_size() <= TABLE);
        assert!(fields.iter().map(|field| field.name.len() + field.value.len() + OVERHEAD).sum::<usize>() <= LIST);
        encoder.set_max_table_size(usize::from(*length));
        assert_eq!(again.decode(&encoder.encode(&fields)), Ok(fields));
    }
}
