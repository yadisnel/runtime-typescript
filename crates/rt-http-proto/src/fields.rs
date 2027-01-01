//! What the fields of HTTP/1.1 and HTTP/2 have in common: their grammar (RFC 9110, section 5), and what
//! an answer carries for its status and for the method of its request.

use std::borrow::Cow;

/// The name of the field with the length of a body.
pub(crate) const CONTENT_LENGTH: &str = "content-length";
/// The name of the field with the framing of a body of HTTP/1.1.
pub(crate) const TRANSFER_ENCODING: &str = "transfer-encoding";
/// The name of the field with the options of a connection of HTTP/1.1.
pub(crate) const CONNECTION: &str = "connection";
/// The option of a connection that ends after its answer.
pub(crate) const CLOSE: &str = "close";
/// The method whose answers have no body.
pub(crate) const HEAD: &str = "HEAD";

/// Fields about one connection of HTTP/1.1, which the framing writes and no answer sets, and a message
/// of HTTP/2 must not carry (RFC 9113, section 8.2.2).
const OF_THE_CONNECTION: [&str; 4] =
    [CONNECTION, "keep-alive", "proxy-connection", TRANSFER_ENCODING];

const NO_CONTENT: u16 = 204;
const RESET_CONTENT: u16 = 205;
const NOT_MODIFIED: u16 = 304;
const INTERNAL_SERVER_ERROR: u16 = 500;

/// Characters of a token (RFC 9110, section 5.6.2).
fn is_tchar(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b)
}

pub(crate) fn is_token(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(is_tchar)
}

/// Whether `b` may be in a field value, a reason phrase or a chunk extension.
pub(crate) fn is_text(b: u8) -> bool {
    b == b'\t' || (b >= b' ' && b != 0x7f)
}

/// A field value without control characters other than tab.
pub(crate) fn is_field_value(s: &str) -> bool {
    s.bytes().all(is_text)
}

/// The text of a head, with a character for each byte: the encoding of a field is a matter of the program (RFC 9110,
/// section 5.5). It is borrowed when all of it is ASCII.
pub(crate) fn text_of_bytes(bytes: &[u8]) -> Cow<'_, str> {
    match std::str::from_utf8(bytes) {
        Ok(text) if text.is_ascii() => Cow::Borrowed(text),
        _ => Cow::Owned(bytes.iter().copied().map(char::from).collect()),
    }
}

/// The bytes of a text of [`text_of_bytes`]. One with a character that is no byte goes in UTF-8.
pub(crate) fn bytes_of_text(text: String) -> Vec<u8> {
    if text.is_ascii() {
        return text.into_bytes();
    }
    let bytes: Option<Vec<u8>> = text.chars().map(|c| u8::try_from(c).ok()).collect();
    bytes.unwrap_or_else(|| text.into_bytes())
}

/// Whether `s` has only characters of a host and its port (RFC 3986, section 3.2.2), or none.
pub(crate) fn is_host(s: &str) -> bool {
    s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._~%!$&'()*+,;=:[]".contains(&b))
}

/// Whether `name` is a field about one connection of HTTP/1.1.
pub(crate) fn is_of_the_connection(name: &str) -> bool {
    OF_THE_CONNECTION.iter().any(|n| name.eq_ignore_ascii_case(n))
}

/// The number of decimal digits `s`, or the largest one when it does not fit; `None` for other text.
pub(crate) fn decimal(s: &str) -> Option<usize> {
    let digits = !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    digits.then(|| s.parse().unwrap_or(usize::MAX))
}

/// The values of the fields named `name`, ignoring case.
pub(crate) fn values<'a, 'n>(
    headers: &'a [(String, String)],
    name: &'n str,
) -> impl Iterator<Item = &'a str> + use<'a, 'n> {
    headers.iter().filter(move |(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
}

/// The members of the list `value`. Only spaces and tabs go around them (RFC 9110, section 5.6.3): a reader that drops
/// other blanks sees a coding where the one before it saw none.
pub(crate) fn members(value: &str) -> impl Iterator<Item = &str> {
    value.split(',').map(|member| member.trim_matches([' ', '\t']))
}

/// Whether a field `name` lists `option`, ignoring case.
pub(crate) fn lists(headers: &[(String, String)], name: &str, option: &str) -> bool {
    values(headers, name).flat_map(members).any(|o| o.eq_ignore_ascii_case(option))
}

/// The name and value of the line of a field of HTTP/1.1 (RFC 9112, section 5), or what is wrong.
pub(crate) fn parse_line(line: &str) -> Result<(String, String), &'static str> {
    if line.starts_with([' ', '\t']) {
        return Err("folded field");
    }
    let (name, value) = line.split_once(':').ok_or("field without a colon")?;
    let value = value.trim_matches([' ', '\t']);
    if !is_token(name) || !is_field_value(value) {
        return Err("field");
    }
    Ok((name.to_owned(), value.to_owned()))
}

/// The part of an answer that does not depend on the version of HTTP.
pub(crate) struct Answer {
    /// The status: 500 for one that is not from 200 to 599.
    pub(crate) status: u16,
    /// The text of the status, when it is not the usual one.
    pub(crate) reason: Option<String>,
    /// The valid fields, without those of the connection and the length.
    pub(crate) fields: Vec<(String, String)>,
    /// The value of `Content-Length`.
    pub(crate) length: Option<String>,
    /// Whether the answer has a body: not for `HEAD`, 204, 205 and 304 (RFC 9110, section 6.4.1).
    pub(crate) has_body: bool,
    /// The server asked to close the connection.
    pub(crate) close: bool,
}

impl Answer {
    /// The answer to a request, which was a `HEAD` when `head`, with a body of `len` bytes or, for
    /// `None`, of a length not known yet.
    pub(crate) fn new(
        status: u16,
        headers: &[(String, String)],
        head: bool,
        len: Option<usize>,
    ) -> Answer {
        let status = if (200..600).contains(&status) { status } else { INTERNAL_SERVER_ERROR };
        let given = || values(headers, CONTENT_LENGTH).find(|v| decimal(v).is_some());
        let length = match status {
            NO_CONTENT => None,
            RESET_CONTENT => Some("0".to_owned()),
            // The length is that of the body the answer to a `GET` would have, when it is known.
            _ if head || status == NOT_MODIFIED => {
                given().map(str::to_owned).or_else(|| len.filter(|n| *n > 0).map(|n| n.to_string()))
            }
            _ => len.map(|n| n.to_string()),
        };
        let fields = headers
            .iter()
            .filter(|(n, v)| {
                is_token(n)
                    && is_field_value(v)
                    && !is_of_the_connection(n)
                    && !n.eq_ignore_ascii_case(CONTENT_LENGTH)
            })
            .cloned()
            .collect();
        Answer {
            status,
            reason: None,
            fields,
            length,
            has_body: !head && !matches!(status, NO_CONTENT | RESET_CONTENT | NOT_MODIFIED),
            close: lists(headers, CONNECTION, CLOSE),
        }
    }

    /// The same with the text `reason` for its status. An empty one, or one that would end the line, is ignored.
    pub(crate) fn with_reason(self, reason: &str) -> Answer {
        let is_right = !reason.is_empty() && is_field_value(reason);
        Answer { reason: is_right.then(|| reason.to_owned()), ..self }
    }
}

#[cfg(test)]
#[cfg_attr(coverage, coverage(off))]
mod tests {
    use super::*;

    fn fields(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs.iter().map(|(n, v)| ((*n).to_owned(), (*v).to_owned())).collect()
    }

    #[test]
    fn a_length_is_decimal_digits() {
        assert_eq!(decimal("007"), Some(7));
        assert_eq!(decimal("99999999999999999999999999"), Some(usize::MAX));
        for bad in ["", "+1", "-1", "1 ", "0x1", "٣"] {
            assert_eq!(decimal(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn options_are_found_in_every_field_and_position() {
        let headers = fields(&[("Connection", "a, Close"), ("connection", "b")]);
        assert!(lists(&headers, CONNECTION, CLOSE) && lists(&headers, CONNECTION, "b"));
        assert!(!lists(&headers, CONNECTION, "clos") && !lists(&headers, "x", "b"));
    }

    #[test]
    fn the_status_and_the_method_decide_the_body_and_its_length() {
        let given = fields(&[("Content-Length", "9"), ("Content-Length", "x")]);
        let of = |status, headers: &[(String, String)], head, len| {
            let a = Answer::new(status, headers, head, len);
            (a.status, a.length, a.has_body)
        };
        let some = |n: &str| Some(n.to_owned());
        assert_eq!(of(200, &given, false, Some(3)), (200, some("3"), true));
        assert_eq!(of(200, &given, false, None), (200, None, true));
        assert_eq!(of(200, &given, true, Some(3)), (200, some("9"), false));
        assert_eq!(of(200, &[], true, Some(3)), (200, some("3"), false));
        assert_eq!(of(200, &[], true, Some(0)), (200, None, false));
        assert_eq!(of(204, &given, false, Some(3)), (204, None, false));
        assert_eq!(of(205, &given, false, Some(3)), (205, some("0"), false));
        assert_eq!(of(304, &given, false, Some(0)), (304, some("9"), false));
        for status in [0, 100, 199, 600, 65_535] {
            assert_eq!(of(status, &[], false, Some(1)), (500, some("1"), true));
        }
    }
}
