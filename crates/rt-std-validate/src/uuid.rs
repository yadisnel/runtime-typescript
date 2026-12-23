//! The form of a UUID (RFC 9562).

/// The digits of each part of a UUID.
const PARTS: [usize; 5] = [8, 4, 4, 4, 12];

/// Whether `text` is a UUID with its hyphens, of any version.
#[must_use]
pub fn is_uuid(text: &[u8]) -> bool {
    let mut parts = text.split(|byte| *byte == b'-');
    let is_part =
        |size: &usize| parts.next().is_some_and(|part| part.len() == *size && part.iter().all(u8::is_ascii_hexdigit));
    PARTS.iter().all(is_part) && parts.next().is_none()
}
