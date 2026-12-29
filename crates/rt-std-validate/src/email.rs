//! The addresses that `<input type=email>` accepts in the WHATWG HTML standard.

/// The most characters of a label of a domain.
const MOST_IN_LABEL: usize = 63;

/// Whether `text` is a valid email address for the WHATWG HTML standard.
#[must_use]
pub fn is_email(text: &[u8]) -> bool {
    // Neither side takes an `@`.
    let Some(at) = text.iter().position(|byte| *byte == b'@') else { return false };
    let (local, domain) = (&text[..at], &text[at + 1..]);
    !local.is_empty() && local.iter().all(|byte| is_in_local(*byte)) && domain.split(|byte| *byte == b'.').all(is_label)
}

fn is_in_local(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b".!#$%&'*+/=?^_`{|}~-".contains(&byte)
}

fn is_label(label: &[u8]) -> bool {
    let (Some(first), Some(last)) = (label.first(), label.last()) else { return false };
    label.len() <= MOST_IN_LABEL
        && first.is_ascii_alphanumeric()
        && last.is_ascii_alphanumeric()
        && label.iter().all(|byte| byte.is_ascii_alphanumeric() || *byte == b'-')
}
