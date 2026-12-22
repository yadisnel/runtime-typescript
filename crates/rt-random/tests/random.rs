//! The random bytes of the system, and calls that fail, stop or give a few bytes at a time.

use std::io::{Error, ErrorKind};
use std::sync::atomic::{AtomicU8, Ordering};

use rt_random::Source;

#[test]
fn the_system_gives_different_bytes_each_time() {
    let source = Source::default();
    let [a, b]: [[u8; 32]; 2] = [source.bytes().expect("random bytes"), Source::os().bytes().expect("random bytes")];
    assert_ne!(a, b);
    assert_ne!(a, [0; 32]);
}

#[test]
fn a_long_buffer_is_filled_to_its_end() {
    let mut buf = vec![0; 100_000];
    Source::os().fill(&mut buf).expect("random bytes");
    // 32 zeros in a row do not happen by chance.
    assert!(buf.chunks(32).all(|part| part.iter().any(|byte| *byte != 0)));
    Source::os().fill(&mut []).expect("nothing to fill");
}

#[test]
fn an_error_of_the_system_and_a_call_without_bytes_are_errors() {
    let missing = Source::from_call(|_| Err(ErrorKind::Unsupported.into())).bytes::<8>();
    assert_eq!(missing.err().map(|e| e.kind()), Some(ErrorKind::Unsupported));
    let empty = Source::from_call(|_| Ok(0)).bytes::<8>();
    assert_eq!(empty.err().map(|e| e.kind()), Some(ErrorKind::UnexpectedEof));
    assert!(Source::from_call(|_| Ok(0)).uuid().is_err());
}

#[test]
fn an_interrupted_call_is_repeated_and_a_short_one_goes_on() {
    static CALLS: AtomicU8 = AtomicU8::new(0);
    let source = Source::from_call(|buf| {
        let call = CALLS.fetch_add(1, Ordering::Relaxed) + 1;
        if call == 2 {
            return Err(Error::from(ErrorKind::Interrupted));
        }
        let count = buf.len().min(3);
        buf[..count].fill(call);
        Ok(count)
    });
    assert_eq!(source.bytes::<8>().expect("the bytes"), [1, 1, 1, 3, 3, 3, 4, 4]);
}

#[test]
fn a_uuid_is_of_version_4_and_its_variant() {
    let id = Source::os().uuid().expect("random bytes");
    let parts: Vec<&str> = id.split('-').collect();
    assert_eq!(parts.iter().map(|p| p.len()).collect::<Vec<_>>(), [8, 4, 4, 4, 12], "{id}");
    assert!(parts[2].starts_with('4'), "{id}");
    assert!(matches!(parts[3].as_bytes()[0], b'8' | b'9' | b'a' | b'b'), "{id}");
    assert!(id.chars().all(|c| c == '-' || c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
    assert_ne!(id, Source::os().uuid().expect("random bytes"));
}
