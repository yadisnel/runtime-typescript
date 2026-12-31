//! The messages of `permessage-deflate` (RFC 7692, section 7.2). Each one is compressed alone: both sides agree on
//! `no_context_takeover`, so an open connection keeps no window of 32 KiB for each direction.

use rt_deflate::{Deflater, InflateError, Inflater};

use super::{Broken, close};

/// Fast, as a message waits for it.
const LEVEL: u8 = 1;
/// What the sender takes from the end of a message, and the reader puts back.
const TAIL: [u8; 4] = [0, 0, 0xff, 0xff];

/// The message for a reader with a window of two to the power of `bits` bytes. None of its blocks is a final one: a reader
/// that keeps its window reads no message after one of those.
pub(super) fn compress(data: &[u8], bits: u8) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() / 2 + 64);
    let mut deflater = Deflater::with_window(LEVEL, 1 << bits);
    deflater.feed(data, &mut out);
    deflater.flush(&mut out);
    out.truncate(out.len() - TAIL.len());
    out
}

pub(super) fn decompress(data: &[u8], limit: usize) -> Result<Vec<u8>, Broken> {
    let mut out = Vec::new();
    let mut rest = [data, &TAIL].concat();
    // A final block ends a stream, and another one may come after it.
    while !rest.is_empty() {
        let left = u64::try_from(limit - out.len()).unwrap_or(u64::MAX);
        let mut inflater = Inflater::with_limit(left);
        let (used, _) = inflater.feed(&rest, &mut out).map_err(|error| match error {
            InflateError::TooLarge => (close::TOO_BIG, "a message over the limit"),
            _ => (close::INVALID_DATA, "a message that does not decompress"),
        })?;
        rest = [inflater.take_trailing().as_slice(), &rest[used..]].concat();
    }
    Ok(out)
}
