//! crates: rt-std-web
//! The encodings of `TextDecoder` (021 FR-006). The first byte chooses the encoding and the second one how long the
//! chunks are. Any bytes give a text, the same one in chunks as at once; UTF-8 gives what the standard library reads;
//! and what `fatal` takes is what gives no character for wrong bytes.

use rt_std_web::encoding::{Encoding, Options, State, decode};
use rt_std_web::forgiving;

const LOSSY: Options = Options { fatal: false, keeps_mark: true, is_partial: false };

/// Checks the input.
pub fn fuzz(data: &[u8]) {
    let [chosen, length, bytes @ ..] = data else { return };
    let _ = forgiving::decode(bytes);
    let encoding = Encoding::ALL[usize::from(*chosen) % Encoding::ALL.len()];
    let whole = decode(encoding, &mut State::default(), bytes, LOSSY).expect("without fatal nothing fails");
    let mut state = State::default();
    let mut joined = String::new();
    for chunk in bytes.chunks(usize::from(*length).max(1)) {
        let partial = Options { is_partial: true, ..LOSSY };
        joined += &decode(encoding, &mut state, chunk, partial).expect("without fatal nothing fails");
        // A program keeps the state in bytes between two chunks.
        state = State::from_bytes(state.to_bytes());
    }
    joined += &decode(encoding, &mut state, b"", LOSSY).expect("without fatal nothing fails");
    assert_eq!(joined, whole, "{encoding:?}");
    if encoding == Encoding::of_label("utf-8").expect("the first of the standard") {
        assert_eq!(whole, String::from_utf8_lossy(bytes));
    }
    match decode(encoding, &mut State::default(), bytes, Options { fatal: true, ..LOSSY }) {
        Ok(strict) => assert_eq!(strict, whole, "{encoding:?}"),
        Err(_) => assert!(whole.contains('\u{fffd}'), "{encoding:?}"),
    }
}
