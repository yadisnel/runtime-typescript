//! The files that a drawing has inside, in `data:` addresses: the processor of `data:` URLs of the Fetch standard.

const SCHEME: &str = "data:";
const ENCODING: &str = "base64";
const DEFAULT_TYPE: &str = "text/plain";

/// The type and the bytes of a `data:` address, or nothing when `address` is another one. The bytes are nothing when
/// they are wrong base64.
pub fn decoded(address: &str) -> Option<(String, Option<Vec<u8>>)> {
    let address = address.trim_matches(|c: char| c <= ' ');
    let has_scheme = address.get(..SCHEME.len()).is_some_and(|scheme| scheme.eq_ignore_ascii_case(SCHEME));
    let (head, body) = address.get(SCHEME.len()..).filter(|_| has_scheme)?.split_once(',')?;
    let body = body.split_once('#').map_or(body, |(body, _)| body);
    let bytes = without_percents(body);
    let head = head.trim_matches(' ');
    let Some(kind) = without_encoding(head) else {
        return Some((media_type(head), Some(bytes)));
    };
    Some((media_type(kind), from_base64(&bytes)))
}

/// The head without the `;base64` at its end, when it has one.
fn without_encoding(head: &str) -> Option<&str> {
    let at = head.len().checked_sub(ENCODING.len())?;
    let encoding = head.get(at..)?;
    let before = head[..at].trim_end_matches(' ').strip_suffix(';')?;
    encoding.eq_ignore_ascii_case(ENCODING).then_some(before)
}

/// The type without its parameters, in lower case.
fn media_type(head: &str) -> String {
    let essence = head.split(';').next().unwrap_or_default().trim_matches(' ');
    let is_token = |name: &str| !name.is_empty() && name.bytes().all(is_token_byte);
    match essence.split_once('/') {
        Some((kind, subtype)) if is_token(kind) && is_token(subtype) => essence.to_ascii_lowercase(),
        _ => DEFAULT_TYPE.to_owned(),
    }
}

fn is_token_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte)
}

/// The bytes of the body: a tab or a line break is not part of an address.
fn without_percents(body: &str) -> Vec<u8> {
    let body: Vec<u8> = body.bytes().filter(|byte| !matches!(byte, b'\t' | b'\n' | b'\r')).collect();
    let mut bytes = Vec::with_capacity(body.len());
    let mut rest = body.as_slice();
    while let [first, after @ ..] = rest {
        if let (b'%', Some(byte)) = (first, escaped(after)) {
            bytes.push(byte);
            rest = &after[2..];
        } else {
            bytes.push(*first);
            rest = after;
        }
    }
    bytes
}

fn escaped(after: &[u8]) -> Option<u8> {
    let digit = |at: usize| char::from(*after.get(at)?).to_digit(16);
    u8::try_from(digit(0)? * 16 + digit(1)?).ok()
}

/// Base64 that may have spaces inside and no padding at its end.
fn from_base64(text: &[u8]) -> Option<Vec<u8>> {
    let mut packed: Vec<u8> = text.iter().copied().filter(|byte| !byte.is_ascii_whitespace()).collect();
    if !packed.len().is_multiple_of(4) && !packed.contains(&b'=') {
        packed.resize(packed.len().next_multiple_of(4), b'=');
    }
    rt_encoding_core::from_base64(std::str::from_utf8(&packed).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(address: &str) -> Option<(String, Option<String>)> {
        let (kind, bytes) = decoded(address)?;
        Some((kind, bytes.map(|bytes| String::from_utf8(bytes).unwrap())))
    }

    fn file(kind: &str, text: &str) -> Option<(String, Option<String>)> {
        Some((kind.to_owned(), Some(text.to_owned())))
    }

    #[test]
    fn base64_is_read_with_spaces_and_without_padding() {
        assert_eq!(read("data:image/png;base64,aGVsbG8="), file("image/png", "hello"));
        assert_eq!(read(" DATA:Image/PNG;x=y; BASE64,aGVs\n bG8"), file("image/png", "hello"));
        assert_eq!(read("data:image/png;base64,aGVsbG8%3D"), file("image/png", "hello"));
    }

    #[test]
    fn text_is_read_without_its_percents_and_its_fragment() {
        assert_eq!(read("data:image/svg+xml,%3Csvg/%3E%zz%4#part"), file("image/svg+xml", "<svg/>%zz%4"));
        assert_eq!(read("data:,a,b"), file("text/plain", "a,b"));
        assert_eq!(read("data:;charset=utf-8,a"), file("text/plain", "a"));
    }

    #[test]
    fn another_address_is_nothing_and_wrong_base64_has_no_bytes() {
        assert_eq!(read("image.png"), None);
        assert_eq!(read("data:image/png"), None);
        assert_eq!(read("é"), None);
        assert_eq!(read("data:image/png;base64,a"), Some(("image/png".to_owned(), None)));
        assert_eq!(read("data:image/png;base64,a*=="), Some(("image/png".to_owned(), None)));
    }
}
