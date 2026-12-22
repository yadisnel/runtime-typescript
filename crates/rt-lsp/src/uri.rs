//! The files as the editor names them: `file` URIs (RFC 8089), with their other characters written `%XX`.

use std::fmt::Write as _;

const SCHEME: &str = "file://";

/// The path of a `file` URI; none for another scheme, for a file of another machine, or when it is not UTF-8.
#[must_use]
pub fn path(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix(SCHEME)?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    if !rest.starts_with('/') {
        return None;
    }
    decoded(rest).filter(|path| !path.contains('\0'))
}

/// A text with each `%XX` as its byte; none when one is cut or wrong, or the bytes are not UTF-8.
#[must_use]
pub fn decoded(text: &str) -> Option<String> {
    let mut out = Vec::with_capacity(text.len());
    let mut bytes = text.bytes();
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let mut digit = || char::from(bytes.next()?).to_digit(16);
            let (high, low) = (digit()?, digit()?);
            out.push(u8::try_from(high * 16 + low).ok()?);
        } else {
            out.push(byte);
        }
    }
    String::from_utf8(out).ok()
}

/// The URI of an absolute path.
#[must_use]
pub fn of(path: &str) -> String {
    path.bytes().fold(SCHEME.to_owned(), |mut out, byte| {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
        out
    })
}
