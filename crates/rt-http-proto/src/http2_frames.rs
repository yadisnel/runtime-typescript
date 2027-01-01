//! The vocabulary of HTTP/2 frames (RFC 9113, sections 6 and 7) and the reading of a request
//! from its fields (section 8), for [`crate::http2`].

use std::borrow::Cow;

use crate::fields::{
    CONTENT_LENGTH, decimal, is_field_value, is_host, is_of_the_connection, is_token, text_of_bytes,
};
use crate::hpack::Field;
use crate::http1::Request;
use crate::http2::FRAME_HEADER;

/// Frame types (RFC 9113, section 6).
pub mod kind {
    /// DATA.
    pub const DATA: u8 = 0x0;
    /// HEADERS.
    pub const HEADERS: u8 = 0x1;
    /// PRIORITY.
    pub const PRIORITY: u8 = 0x2;
    /// `RST_STREAM`.
    pub const RST_STREAM: u8 = 0x3;
    /// SETTINGS.
    pub const SETTINGS: u8 = 0x4;
    /// `PUSH_PROMISE`.
    pub const PUSH_PROMISE: u8 = 0x5;
    /// PING.
    pub const PING: u8 = 0x6;
    /// GOAWAY.
    pub const GOAWAY: u8 = 0x7;
    /// `WINDOW_UPDATE`.
    pub const WINDOW_UPDATE: u8 = 0x8;
    /// CONTINUATION.
    pub const CONTINUATION: u8 = 0x9;
    /// `PRIORITY_UPDATE` (RFC 9218, section 7.1).
    pub const PRIORITY_UPDATE: u8 = 0x10;
}

/// Frame flags.
pub mod flag {
    /// `END_STREAM` of DATA and HEADERS.
    pub const END_STREAM: u8 = 0x1;
    /// ACK of SETTINGS and PING.
    pub const ACK: u8 = 0x1;
    /// `END_HEADERS` of HEADERS and CONTINUATION.
    pub const END_HEADERS: u8 = 0x4;
    /// PADDED of DATA and HEADERS.
    pub const PADDED: u8 = 0x8;
    /// PRIORITY of HEADERS.
    pub const PRIORITY: u8 = 0x20;
}

/// Settings identifiers (RFC 9113, section 6.5.2).
pub mod setting {
    /// `SETTINGS_HEADER_TABLE_SIZE`.
    pub const HEADER_TABLE_SIZE: u16 = 0x1;
    /// `SETTINGS_ENABLE_PUSH`.
    pub const ENABLE_PUSH: u16 = 0x2;
    /// `SETTINGS_MAX_CONCURRENT_STREAMS`.
    pub const MAX_CONCURRENT_STREAMS: u16 = 0x3;
    /// `SETTINGS_INITIAL_WINDOW_SIZE`.
    pub const INITIAL_WINDOW_SIZE: u16 = 0x4;
    /// `SETTINGS_MAX_FRAME_SIZE`.
    pub const MAX_FRAME_SIZE: u16 = 0x5;
    /// `SETTINGS_MAX_HEADER_LIST_SIZE`.
    pub const MAX_HEADER_LIST_SIZE: u16 = 0x6;
    /// `SETTINGS_NO_RFC7540_PRIORITIES` (RFC 9218, section 2.1).
    pub const NO_RFC7540_PRIORITIES: u16 = 0x9;
}

/// Error codes (RFC 9113, section 7).
pub mod code {
    /// `NO_ERROR`.
    pub const NO_ERROR: u32 = 0x0;
    /// `PROTOCOL_ERROR`.
    pub const PROTOCOL_ERROR: u32 = 0x1;
    /// `INTERNAL_ERROR`.
    pub const INTERNAL_ERROR: u32 = 0x2;
    /// `FLOW_CONTROL_ERROR`.
    pub const FLOW_CONTROL_ERROR: u32 = 0x3;
    /// `STREAM_CLOSED`.
    pub const STREAM_CLOSED: u32 = 0x5;
    /// `FRAME_SIZE_ERROR`.
    pub const FRAME_SIZE_ERROR: u32 = 0x6;
    /// `REFUSED_STREAM`.
    pub const REFUSED_STREAM: u32 = 0x7;
    /// CANCEL.
    pub const CANCEL: u32 = 0x8;
    /// `COMPRESSION_ERROR`.
    pub const COMPRESSION_ERROR: u32 = 0x9;
    /// `ENHANCE_YOUR_CALM`.
    pub const ENHANCE_YOUR_CALM: u32 = 0xb;
}

/// A frame read from a connection.
pub(crate) struct Frame<'a> {
    pub(crate) kind: u8,
    pub(crate) flags: u8,
    pub(crate) stream: u32,
    pub(crate) payload: &'a [u8],
}

impl<'a> Frame<'a> {
    /// The frame at the start of `buf` and its length, when it is whole.
    ///
    /// # Errors
    ///
    /// `FRAME_SIZE_ERROR` for a payload of more than `largest` bytes.
    pub(crate) fn read(buf: &'a [u8], largest: u32) -> Result<Option<(Frame<'a>, usize)>, u32> {
        let Some((head, rest)) = buf.split_at_checked(FRAME_HEADER) else { return Ok(None) };
        let len = (usize::from(head[0]) << 16) | (usize::from(head[1]) << 8) | usize::from(head[2]);
        if len > largest as usize {
            return Err(code::FRAME_SIZE_ERROR);
        }
        let stream = u32_at(&head[5..]) & 0x7fff_ffff;
        let whole = |payload| {
            (Frame { kind: head[3], flags: head[4], stream, payload }, FRAME_HEADER + len)
        };
        Ok(rest.get(..len).map(whole))
    }

    /// The payload without its padding.
    pub(crate) fn unpadded(&self) -> Result<&'a [u8], u32> {
        if self.flags & flag::PADDED == 0 {
            return Ok(self.payload);
        }
        let (&pad, rest) = self.payload.split_first().ok_or(code::FRAME_SIZE_ERROR)?;
        let keep = rest.len().checked_sub(usize::from(pad)).ok_or(code::PROTOCOL_ERROR)?;
        Ok(&rest[..keep])
    }
}

/// Writes a frame.
pub(crate) fn frame(out: &mut Vec<u8>, kind: u8, flags: u8, stream: u32, payload: &[u8]) {
    let len = u32::try_from(payload.len()).unwrap_or(u32::MAX);
    out.extend_from_slice(&len.to_be_bytes()[1..]);
    out.push(kind);
    out.push(flags);
    out.extend_from_slice(&(stream & 0x7fff_ffff).to_be_bytes());
    out.extend_from_slice(payload);
}

pub(crate) fn u32_at(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}

/// The method that asks for a tunnel, which has an authority and no path (RFC 9113, section 8.5).
const CONNECT: &str = "CONNECT";
/// The path of a request about the whole server, only of `OPTIONS` (RFC 9113, section 8.3.1).
const ASTERISK: &str = "*";
const COOKIE: &str = "cookie";
const HOST: &str = "host";

/// The name and value of `f` when they follow the grammar of HTTP/2 (RFC 9113, section 8.2.1). A name
/// may still begin with the colon of a pseudo-field.
fn text_of(f: &Field) -> Result<(&str, Cow<'_, str>), ()> {
    let name = std::str::from_utf8(&f.name).map_err(|_| ())?;
    let value = text_of_bytes(&f.value);
    let regular = name.strip_prefix(':').unwrap_or(name);
    let blank = |c: char| c == ' ' || c == '\t';
    let valid = is_token(regular)
        && !name.bytes().any(|b| b.is_ascii_uppercase())
        && is_field_value(&value)
        && !value.starts_with(blank)
        && !value.ends_with(blank);
    if valid { Ok((name, value)) } else { Err(()) }
}

/// The name and value of a field that is not a pseudo-field.
fn regular(f: &Field) -> Result<(&str, Cow<'_, str>), ()> {
    let (name, value) = text_of(f)?;
    let refused = name.starts_with(':')
        || name == "upgrade"
        || is_of_the_connection(name)
        || (name == "te" && !value.eq_ignore_ascii_case("trailers"));
    if refused { Err(()) } else { Ok((name, value)) }
}

/// Whether `fields` are valid trailers: `Err` for a malformed request (RFC 9113, section 8.1).
pub(crate) fn check_trailers(fields: &[Field]) -> Result<(), ()> {
    fields.iter().try_for_each(|f| regular(f).map(|_| ()))
}

/// The pseudo-fields of a request (RFC 9113, section 8.3.1).
#[derive(Default)]
struct Pseudo<'a> {
    method: Option<&'a str>,
    scheme: Option<&'a str>,
    path: Option<&'a str>,
    authority: Option<&'a str>,
}

impl<'a> Pseudo<'a> {
    /// Takes the pseudo-field `name`, once.
    fn set(&mut self, name: &str, value: &'a str) -> Result<(), ()> {
        let slot = match name {
            ":method" => &mut self.method,
            ":scheme" => &mut self.scheme,
            ":path" => &mut self.path,
            ":authority" => &mut self.authority,
            _ => return Err(()),
        };
        if slot.replace(value).is_some() { Err(()) } else { Ok(()) }
    }

    /// The method and the target of the request.
    fn target(&self) -> Result<(&'a str, &'a str), ()> {
        let method = self.method.filter(|m| is_token(m)).ok_or(())?;
        if method == CONNECT {
            let alone = self.scheme.is_none() && self.path.is_none();
            return self.authority.filter(|_| alone).map(|a| (method, a)).ok_or(());
        }
        let path = self.path.filter(|p| p.bytes().all(|b| b.is_ascii_graphic())).ok_or(())?;
        let known = path.starts_with('/') || (path == ASTERISK && method == "OPTIONS");
        if known && self.scheme.is_some() { Ok((method, path)) } else { Err(()) }
    }
}

/// The request of a header block, and the length its `content-length` announces; `Err` for a
/// malformed one (RFC 9113, section 8.1.1). Its fields begin with `host`, from `:authority` or from
/// the field of that name, and its cookies are one field (section 8.2.3).
pub(crate) fn request_of(fields: &[Field]) -> Result<(Request, Option<usize>), ()> {
    let pseudo_fields = fields.iter().take_while(|f| f.name.starts_with(b":")).count();
    let (pseudo_fields, rest) = fields.split_at(pseudo_fields);
    let mut pseudo = Pseudo::default();
    for f in pseudo_fields {
        // Each of them has only ASCII.
        let (name, Cow::Borrowed(value)) = text_of(f)? else { return Err(()) };
        pseudo.set(name, value)?;
    }
    let (method, target) = pseudo.target()?;
    let mut headers: Vec<(String, String)> = Vec::new();
    let mut length = None;
    let mut host = None;
    let mut cookies: Option<usize> = None;
    for f in rest {
        let (name, value) = regular(f)?;
        match name {
            CONTENT_LENGTH => {
                let n = decimal(&value).ok_or(())?;
                if length.replace(n).is_some_and(|before| before != n) {
                    return Err(());
                }
            }
            HOST => {
                if host.replace(value).is_some() {
                    return Err(());
                }
                continue;
            }
            COOKIE => {
                if let Some(at) = cookies {
                    headers[at].1.push_str("; ");
                    headers[at].1.push_str(&value);
                    continue;
                }
                cookies = Some(headers.len());
            }
            _ => {}
        }
        headers.push((name.to_owned(), value.into_owned()));
    }
    let host = host.as_deref();
    // A `host` that names another server than `:authority` (section 8.3.1).
    if let (Some(a), Some(h)) = (pseudo.authority, host)
        && !a.eq_ignore_ascii_case(h)
    {
        return Err(());
    }
    if let Some(h) = pseudo.authority.or(host) {
        if !is_host(h) {
            return Err(());
        }
        headers.insert(0, (HOST.to_owned(), h.to_owned()));
    }
    let request =
        Request { method: method.to_owned(), target: target.to_owned(), headers, body: Vec::new() };
    Ok((request, length))
}

/// The status and the fields of an answer.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Head {
    pub(crate) status: u16,
    pub(crate) headers: Vec<(String, String)>,
    /// What `content-length` announces.
    pub(crate) length: Option<usize>,
}

/// The answer of a header block; `Err` for a malformed one (RFC 9113, sections 8.1.1 and 8.3.2).
pub(crate) fn response_of(fields: &[Field]) -> Result<Head, ()> {
    let (first, rest) = fields.split_first().ok_or(())?;
    let (name, status) = text_of(first)?;
    // No connection of HTTP/2 changes to another protocol with 101 (section 8.6).
    let is_right =
        name == ":status" && status.len() == 3 && status.bytes().all(|b| b.is_ascii_digit());
    let status = status.parse().ok().filter(|status| is_right && *status >= 100 && *status != 101);
    let mut head = Head { status: status.ok_or(())?, headers: Vec::new(), length: None };
    for field in rest {
        let (name, value) = regular(field)?;
        if name == CONTENT_LENGTH {
            let length = decimal(&value).ok_or(())?;
            if head.length.replace(length).is_some_and(|before| before != length) {
                return Err(());
            }
        }
        head.headers.push((name.to_owned(), value.into_owned()));
    }
    Ok(head)
}

#[cfg(test)]
#[cfg_attr(coverage, coverage(off))]
mod tests {
    use super::*;

    fn field(name: &str, value: &str) -> Field {
        Field { name: name.as_bytes().to_vec(), value: value.as_bytes().to_vec() }
    }

    fn block(extra: &[(&str, &str)]) -> Vec<Field> {
        let mut f = vec![field(":method", "GET"), field(":scheme", "https"), field(":path", "/")];
        f.extend(extra.iter().map(|(n, v)| field(n, v)));
        f
    }

    /// RFC 9113, 8.2.1 and 8.1.1: names in lower case without controls, values without NUL, CR
    /// or LF, and one `content-length` value however many times it comes.
    #[test]
    fn malformed_fields_and_lengths_are_refused() {
        for (n, v) in
            [("X-Up", "1"), ("a b", "1"), ("a\u{7f}", "1"), ("a", "x\0"), ("a", "\r"), ("a", "\n")]
        {
            assert!(request_of(&block(&[(n, v)])).is_err(), "{n:?} {v:?}");
        }
        let same = block(&[("content-length", "3"), ("content-length", "3")]);
        assert_eq!(request_of(&same).map(|(_, l)| l), Ok(Some(3)));
        assert!(request_of(&block(&[("content-length", "3"), ("content-length", "4")])).is_err());
        // A pseudo-field after a field is refused; `:authority` becomes `host`.
        let mut with_host = block(&[("host", "h")]);
        with_host.push(field(":authority", "h"));
        assert!(request_of(&with_host).is_err());
        let mut b = vec![field(":authority", "h")];
        b.extend(block(&[("host", "h")]));
        let (r, _) = request_of(&b).expect("request_of succeeds");
        assert_eq!(r.headers, [("host".to_owned(), "h".to_owned())]);
    }
}
