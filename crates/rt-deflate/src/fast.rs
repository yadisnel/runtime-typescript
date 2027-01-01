//! The middle of a block, where there are always bits for a whole unit and room for what it gives: no step has to ask for
//! them, nor to be undone.

use crate::bits::Bits;
use crate::huffman::Decoder;
use crate::inflate::{DIST_BASE, DIST_EXTRA, InflateError, LEN_BASE, LEN_EXTRA};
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
        let symbol = match next(&mut here, lit) {
            Ok(symbol) => symbol,
            Err(error) => break Err(error),
        };
        if let Ok(byte) = u8::try_from(symbol) {
            bytes[at] = byte;
            at += 1;
            continue;
        }
        if symbol == 256 {
            break Ok(true);
        }
        match repetition(&mut here, usize::from(symbol) - 257, dist) {
            Ok((distance, length)) if distance <= at => {
                repeat(bytes, at, distance, length);
                at += length;
            }
            Ok(_) => break Err(InflateError::Distance),
            Err(error) => break Err(error),
        }
    };
    here.trim();
    *bits = here;
    window.advance(at);
    result
}

/// The next symbol. Its bits are there.
#[inline]
fn next(bits: &mut Bits<'_>, table: &Decoder) -> Result<u16, InflateError> {
    let (symbol, length) =
        table.decode(bits.buf, bits.cnt).ok().flatten().ok_or(InflateError::Symbol)?;
    bits.take(length);
    Ok(symbol)
}

/// The distance and the length of a repetition, whose bits are there: 48 at most, after a refill.
#[inline]
fn repetition(
    bits: &mut Bits<'_>,
    code: usize,
    dist: &Decoder,
) -> Result<(usize, usize), InflateError> {
    let base = LEN_BASE.get(code).ok_or(InflateError::Symbol)?;
    let length = usize::from(*base) + bits.take(u32::from(LEN_EXTRA[code])) as usize;
    let code = usize::from(next(bits, dist)?);
    let base = DIST_BASE.get(code).ok_or(InflateError::Symbol)?;
    let distance = usize::from(*base) + bits.take(u32::from(DIST_EXTRA[code])) as usize;
    Ok((distance, length))
}
