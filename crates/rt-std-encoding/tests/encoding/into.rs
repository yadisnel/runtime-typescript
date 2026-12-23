//! The decoders that write into bytes that exist, against the steps of ECMAScript written one by one.

use rt_std_encoding::{LastChunk, Progress, into};

const ALPHABET: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
/// What the texts are made of: a few values, both alphabets, padding, white space and what belongs to none.
const PIECES: &[u8] = b"AZaz09+/-_== \t\n\x0c\r*Zm9v";

/// `FromBase64` of ECMAScript.
fn expected(text: &[u8], room: usize, url: bool, last: LastChunk) -> (Progress, Vec<u8>) {
    let mut bytes = Vec::new();
    let (mut read, mut index, mut chunk) = (0, 0, Vec::new());
    let out = |read, bytes: Vec<u8>, malformed| (Progress { read, written: bytes.len(), malformed }, bytes);
    if room == 0 {
        return out(0, bytes, false);
    }
    loop {
        index = after_space(text, index);
        let Some(&c) = text.get(index) else {
            if chunk.is_empty() {
                return out(text.len(), bytes, false);
            }
            if last == LastChunk::StopBeforePartial {
                return out(read, bytes, false);
            }
            if last == LastChunk::Strict || chunk.len() == 1 {
                return out(read, bytes, true);
            }
            bytes.extend(last_bytes(&chunk).0);
            return out(text.len(), bytes, false);
        };
        index += 1;
        if c == b'=' {
            return match padded(text, index, &chunk, last) {
                Padded::Ends(more) => out(text.len(), [bytes, more].concat(), false),
                Padded::Partial => out(read, bytes, false),
                Padded::Bad => out(read, bytes, true),
            };
        }
        let Some(value) = value_of(c, url) else { return out(read, bytes, true) };
        let left = room - bytes.len();
        if (left == 1 && chunk.len() == 2) || (left == 2 && chunk.len() == 3) {
            return out(read, bytes, false);
        }
        chunk.push(value);
        if chunk.len() == 4 {
            bytes.extend(last_bytes(&chunk).0);
            chunk.clear();
            read = index;
            if bytes.len() == room {
                return out(read, bytes, false);
            }
        }
    }
}

enum Padded {
    Ends(Vec<u8>),
    Partial,
    Bad,
}

/// The steps after the first `=`, which is before `index`.
fn padded(text: &[u8], index: usize, chunk: &[usize], last: LastChunk) -> Padded {
    if chunk.len() < 2 {
        return Padded::Bad;
    }
    let mut index = after_space(text, index);
    if chunk.len() == 2 {
        match text.get(index) {
            None if last == LastChunk::StopBeforePartial => return Padded::Partial,
            None => return Padded::Bad,
            Some(b'=') => index = after_space(text, index + 1),
            Some(_) => {}
        }
    }
    let (more, is_zero) = last_bytes(chunk);
    if index < text.len() || (last == LastChunk::Strict && !is_zero) { Padded::Bad } else { Padded::Ends(more) }
}

fn after_space(text: &[u8], mut at: usize) -> usize {
    while text.get(at).is_some_and(|c| b" \t\n\x0c\r".contains(c)) {
        at += 1;
    }
    at
}

fn value_of(c: u8, url: bool) -> Option<usize> {
    let c = match (url, c) {
        (true, b'-') => '+',
        (true, b'_') => '/',
        (true, b'+' | b'/') => return None,
        (_, c) => char::from(c),
    };
    ALPHABET.find(c)
}

/// The bytes of a group, and whether its bits left over are zero.
fn last_bytes(chunk: &[usize]) -> (Vec<u8>, bool) {
    let bits = chunk.iter().map(|value| format!("{value:06b}")).collect::<Vec<_>>().concat();
    let (whole, spare) = bits.split_at(bits.len() / 8 * 8);
    let bytes = (0..whole.len() / 8).map(|i| u8::from_str_radix(&whole[8 * i..8 * i + 8], 2).unwrap_or_default());
    (bytes.collect(), !spare.contains('1'))
}

fn check(text: &[u8], room: usize) {
    for (url, last) in [false, true].into_iter().flat_map(|url| LastChunk::ALL.map(|last| (url, last))) {
        let mut out = vec![0; room];
        let done = into::base64(text, &mut out, url, last);
        let got = (done, out[..done.written].to_vec());
        let shown = String::from_utf8_lossy(text);
        assert_eq!(got, expected(text, room, url, last), "{shown:?} in {room}, {url} {last:?}");
    }
}

/// Numbers without a pattern, always the same.
fn numbers() -> impl FnMut(usize) -> usize {
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    move |below| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        usize::try_from(state >> 33).unwrap_or(0) % below
    }
}

#[test]
fn short_texts_of_every_kind() {
    let mut next = numbers();
    for _ in 0..60_000 {
        let text: Vec<u8> = (0..next(12)).map(|_| PIECES[next(PIECES.len())]).collect();
        check(&text, next(10));
    }
}

#[test]
fn long_texts_with_a_change() {
    let mut next = numbers();
    for _ in 0..3000 {
        let mut text: Vec<u8> = (0..next(200)).map(|_| ALPHABET.as_bytes()[next(64)]).collect();
        if !text.is_empty() {
            let at = next(text.len());
            text[at] = PIECES[next(PIECES.len())];
        }
        check(&text, next(160));
    }
}

#[test]
fn hexadecimal() {
    let run = |text: &[u8], room: usize| {
        let mut out = vec![0; room];
        let Progress { read, written, malformed } = into::hex(text, &mut out);
        (read, out[..written].to_vec(), malformed)
    };
    assert_eq!(run(b"", 4), (0, vec![], false));
    assert_eq!(run(b"0aFf", 4), (4, vec![0x0a, 0xff], false));
    assert_eq!(run(b"0aFf10", 2), (4, vec![0x0a, 0xff], false));
    assert_eq!(run(b"0aFfzz", 2), (4, vec![0x0a, 0xff], false));
    assert_eq!(run(b"0aFf1", 1), (0, vec![], true));
    assert_eq!(run(b"0az0", 4), (2, vec![0x0a], true));
    assert_eq!(run(b"0a0z", 4), (2, vec![0x0a], true));
    let long = [b"0123456789abcdef".repeat(8), b"g0".to_vec()].concat();
    let bytes = [0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef].repeat(8);
    assert_eq!(run(&long, 100), (128, bytes, true));
}
