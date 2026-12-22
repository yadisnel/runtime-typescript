//! crates: rt-std-redis
//! The replies of a server of Redis (037 FR-002): any bytes give values or an error without a panic, and the same ones
//! in pieces of any length. The first byte is the length of the pieces.

use rt_std_redis::resp3::{Decoder, Error, Value};

/// The longest reply, so the limit is reached too.
const LONGEST: usize = 4096;

fn read(data: &[u8], piece: usize) -> (Vec<Value>, Option<Error>) {
    let mut decoder = Decoder::new(LONGEST);
    let mut values = Vec::new();
    for bytes in data.chunks(piece) {
        decoder.feed(bytes);
        loop {
            match decoder.next_value() {
                Ok(Some(value)) => values.push(value),
                Ok(None) => break,
                Err(error) => return (values, Some(error)),
            }
        }
    }
    (values, None)
}

/// Reads the input at once and in pieces.
pub fn fuzz(data: &[u8]) {
    let Some((piece, data)) = data.split_first() else { return };
    let whole = read(data, data.len().max(1));
    let parts = read(data, usize::from(*piece).max(1));
    // A number that is not one is different from itself, so the texts are compared.
    assert_eq!(format!("{whole:?}"), format!("{parts:?}"));
}
