//! The trace that a request belongs to (053 FR-004, W3C Trace Context).

use crate::crypto_entry::random_hex;

const HEADER: &str = "traceparent";
/// The digits of each part of the header.
const VERSION: usize = 2;
const TRACE: usize = 32;
const PARENT: usize = 16;
const FLAGS: usize = 2;
/// The version that no header has, and the one whose headers have no more parts.
const NO_VERSION: &str = "ff";
const FIRST_VERSION: &str = "00";
/// The bytes of the id of a trace.
const TRACE_BYTES: usize = 16;

fn is_hex(text: &str, digits: usize) -> bool {
    text.len() == digits && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// An id without a digit over zero is of nothing.
fn is_id(text: &str, digits: usize) -> bool {
    is_hex(text, digits) && text.bytes().any(|byte| byte != b'0')
}

/// The id of the trace in `value`, a `traceparent`; none when it is malformed.
fn read(value: &str) -> Option<&str> {
    let mut parts = value.trim().split('-');
    let [version, trace, parent, flags] = [parts.next()?, parts.next()?, parts.next()?, parts.next()?];
    let is_right = is_hex(version, VERSION)
        && version != NO_VERSION
        && is_id(trace, TRACE)
        && is_id(parent, PARENT)
        && is_hex(flags, FLAGS)
        && (version != FIRST_VERSION || parts.next().is_none());
    is_right.then_some(trace)
}

/// The id of the trace that `headers` say. A request with the header twice belongs to none.
#[must_use]
pub fn told(headers: &[(String, String)]) -> Option<String> {
    let mut own = headers.iter().filter(|(name, _)| name.eq_ignore_ascii_case(HEADER));
    let (_, value) = own.next()?;
    if own.next().is_some() { None } else { read(value).map(str::to_owned) }
}

/// The id of a new trace; empty when the system gives no random bytes.
#[must_use]
pub fn begun() -> String {
    random_hex::<TRACE_BYTES>().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRACE_ID: &str = "4bf92f3577b34da6a3ce929d0e0e4736";

    fn headers(values: &[&str]) -> Vec<(String, String)> {
        let others = [("host".to_owned(), "a".to_owned())];
        others.into_iter().chain(values.iter().map(|value| ("TraceParent".to_owned(), (*value).to_owned()))).collect()
    }

    #[test]
    fn a_request_belongs_to_the_trace_of_its_header() {
        for value in [
            format!("00-{TRACE_ID}-00f067aa0ba902b7-01"),
            format!(" 00-{TRACE_ID}-00f067aa0ba902b7-00 "),
            format!("cc-{TRACE_ID}-00f067aa0ba902b7-01-what-comes"),
        ] {
            assert_eq!(told(&headers(&[&value])).as_deref(), Some(TRACE_ID), "{value}");
        }
    }

    #[test]
    fn a_malformed_header_says_nothing() {
        let zeros = "0".repeat(TRACE);
        for value in [
            String::new(),
            TRACE_ID.to_owned(),
            format!("00-{TRACE_ID}"),
            format!("00-{TRACE_ID}-00f067aa0ba902b7"),
            format!("0-{TRACE_ID}-00f067aa0ba902b7-01"),
            format!("ff-{TRACE_ID}-00f067aa0ba902b7-01"),
            format!("00-{zeros}-00f067aa0ba902b7-01"),
            format!("00-{TRACE_ID}-0000000000000000-01"),
            format!("00-{}-00f067aa0ba902b7-01", TRACE_ID.to_uppercase()),
            format!("00-{TRACE_ID}-00f067aa0ba902b7-1"),
            format!("00-{TRACE_ID}-00f067aa0ba902b7-01-more"),
        ] {
            assert_eq!(told(&headers(&[&value])), None, "{value}");
        }
    }

    #[test]
    fn a_request_without_one_header_belongs_to_none() {
        assert_eq!(told(&headers(&[])), None);
        let value = format!("00-{TRACE_ID}-00f067aa0ba902b7-01");
        assert_eq!(told(&headers(&[&value, &value])), None);
    }

    #[test]
    fn each_new_trace_has_an_id_of_its_own() {
        let [one, other] = [begun(), begun()];
        assert!(is_id(&one, TRACE), "{one}");
        assert_ne!(one, other);
    }
}
