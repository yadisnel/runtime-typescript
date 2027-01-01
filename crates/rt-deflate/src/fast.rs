//! The middle of a block, where there are always bits for a whole unit and room for what it gives: no step has to ask for
//! them, nor to be undone.

use crate::bits::Bits;
use crate::huffman::Decoder;
use crate::inflate::InflateError;
use crate::window::{ROOM, Window, repeat};

/// Reads units until the block ends, which is `true`, or until the input or the room is about to. It gives `most` bytes
/// at most.
pub(crate) fn units(
    bits: &mut Bits<'_>,
    window: &mut Window,
    most: usize,
    [lit, dist]: [&Decoder; 2],
) -> Result<bool, InflateError> {
    let (bytes, mut at) = window.parts();
    let end = bytes.len().min(at.saturating_add(most));
    // A copy, which stays in the registers.
    let mut here = *bits;
    let result = loop {
        if at + ROOM > end || !here.refill() {
            break Ok(false);
        }
        let entry = lit.entry(here.buf);
        here.skip(entry.length());
        if let Some(byte) = entry.literal() {
            bytes[at] = byte;
            at += 1;
            continue;
        }
        if !entry.is_base() {
            break if entry.is_end() { Ok(true) } else { Err(InflateError::Symbol) };
        }
        // 48 bits at most with those of the length, and a refill leaves 56.
        let length = entry.value() + here.take(entry.extra()) as usize;
        let entry = dist.entry(here.buf);
        here.skip(entry.length());
        if !entry.is_base() {
            break Err(InflateError::Symbol);
        }
        let distance = entry.value() + here.take(entry.extra()) as usize;
        if distance > at {
            break Err(InflateError::Distance);
        }
        repeat(bytes, at, distance, length);
        at += length;
    };
    here.trim();
    *bits = here;
    window.advance(at);
    result
}
