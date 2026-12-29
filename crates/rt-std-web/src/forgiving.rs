//! The forgiving base64 of the Infra Standard, which `atob` reads (021 FR-006): with blanks anywhere, with or without
//! padding, and with any value in the bits that are left over.

/// The characters of a group.
const GROUP: usize = 4;

/// The bytes of `text`; nothing when it is not base64.
#[must_use]
pub fn decode(text: &[u8]) -> Option<Vec<u8>> {
    let text: Vec<u8> = text.iter().copied().filter(|byte| !b"\t\n\x0c\r ".contains(byte)).collect();
    let padding = if text.len().is_multiple_of(GROUP) {
        text.iter().rev().take(2).take_while(|&&byte| byte == b'=').count()
    } else {
        0
    };
    let text = &text[..text.len() - padding];
    if text.len() % GROUP == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() / GROUP * 3 + 2);
    for group in text.chunks(GROUP) {
        let mut bits = 0;
        for &byte in group {
            bits = bits << 6 | u32::from(value(byte)?);
        }
        let missing = GROUP - group.len();
        let [_, bytes @ ..] = (bits << (6 * missing)).to_be_bytes();
        out.extend_from_slice(&bytes[..bytes.len() - missing]);
    }
    Some(out)
}

/// The six bits of a character.
fn value(byte: u8) -> Option<u8> {
    match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}
