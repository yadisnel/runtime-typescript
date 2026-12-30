//! crates: rt-std-web
//! The compressed streams (021 FR-011). The first byte chooses the format and the second one how long the chunks are. Any
//! bytes are read or refused, and the same ones compressed in chunks are read back.

use rt_std_web::compress::{Decoder, Encoder, Format};

/// Checks the input.
pub fn fuzz(data: &[u8]) {
    let [chosen, length, bytes @ ..] = data else { return };
    let format = Format::ALL[usize::from(*chosen) % Format::ALL.len()];
    let length = usize::from(*length).max(1);
    let _ = read(format, bytes, length);
    let (mut encoder, mut packed) = (Encoder::new(format), Vec::new());
    for chunk in bytes.chunks(length) {
        encoder.feed(chunk, &mut packed);
    }
    encoder.finish(&mut packed);
    assert_eq!(read(format, &packed, length).as_deref(), Some(bytes), "{format:?}");
    packed.pop();
    assert_eq!(read(format, &packed, length), None, "{format:?}");
}

fn read(format: Format, bytes: &[u8], length: usize) -> Option<Vec<u8>> {
    let (mut decoder, mut out) = (Decoder::new(format), Vec::new());
    for chunk in bytes.chunks(length) {
        decoder.feed(chunk, &mut out).ok()?;
    }
    decoder.finish().ok()?;
    Some(out)
}
