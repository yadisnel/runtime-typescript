//! The requests and the answers of the protocol as the program has them (014 FR-001).

use std::fmt::Write as _;

use rt_abi::request_entry::{Failure, Received, Reply};
use rt_http_proto::http1::Request;
use rt_http_proto::server::Response;
use rt_http_proto::server1::reason_phrase;
use rt_json_core::{Value, to_string};
use rt_std_web::url::{Part, Url};

use crate::client::Client;

const BAD_REQUEST: u16 = 400;
const UNSUPPORTED_MEDIA_TYPE: u16 = 415;
const NOT_IMPLEMENTED: u16 = 501;
/// The methods that no `Request` has, whose requests no program sees.
const NOT_FOR_PROGRAMS: [&str; 3] = ["CONNECT", "TRACE", "TRACK"];
const HOST: &str = "host";
/// The scheme of a URL when no proxy says another.
const SCHEME: &str = "http";
const CONTENT_TYPE: &str = "content-type";
const CONTENT_ENCODING: &str = "content-encoding";
/// The encoding of a body that has none.
const IDENTITY: &str = "identity";

/// The request that the program gets for the `request` of `client`, which came to `address`.
///
/// # Errors
///
/// The status of the answer to a request that the program does not get.
pub fn received(request: Request, client: &Client, address: &str) -> Result<Received, u16> {
    if NOT_FOR_PROGRAMS.contains(&request.method.as_str()) {
        return Err(NOT_IMPLEMENTED);
    }
    if !request.body.is_empty() && is_encoded(&request) {
        return Err(UNSUPPORTED_MEDIA_TYPE);
    }
    let host = request.headers.iter().find(|(name, _)| name.eq_ignore_ascii_case(HOST));
    let host = client.host.as_deref().or(host.map(|(_, host)| host.as_str()));
    let host = host.filter(|host| !host.is_empty()).unwrap_or(address);
    let url = url(client.scheme.unwrap_or(SCHEME), host, &request.target).ok_or(BAD_REQUEST)?;
    let headers = request.headers.into_iter().map(|(name, value)| (name, byte_string(&value))).collect();
    let address = client.address.to_string();
    Ok(Received { method: request.method, url, address, headers, body: request.body })
}

/// Whether the body of `request` is compressed: the program would take its bytes as what they stand for (033 FR-016).
fn is_encoded(request: &Request) -> bool {
    let encodings = request.headers.iter().filter(|(name, _)| name.eq_ignore_ascii_case(CONTENT_ENCODING));
    let mut encodings = encodings.flat_map(|(_, value)| value.split(',')).map(str::trim);
    encodings.any(|encoding| !encoding.is_empty() && !encoding.eq_ignore_ascii_case(IDENTITY))
}

/// The URL of a request: its target after the host, or the target when it is already a whole URL (RFC 9112, section
/// 3.2). A `Request` has no credentials, and no fragment comes from a client.
fn url(scheme: &str, host: &str, target: &str) -> Option<String> {
    let text = match target {
        "*" => format!("{scheme}://{host}/*"),
        _ if target.starts_with('/') => format!("{scheme}://{host}{target}"),
        _ => target.to_owned(),
    };
    let url = Url::parse(&text, None)?;
    let is_right = matches!(url.part(Part::Protocol).as_str(), "http:" | "https:")
        && url.part(Part::Username).is_empty()
        && url.part(Part::Password).is_empty();
    is_right.then(|| url.to_string())
}

/// The value of a header as the web gives it: a character for each byte.
fn byte_string(value: &str) -> String {
    value.bytes().map(char::from).collect()
}

/// The value of a header of the program as the protocol writes it: the bytes that its characters are, or the characters
/// when those bytes are no text.
fn text_of_bytes(value: String) -> String {
    let bytes: Option<Vec<u8>> = value.chars().map(|c| u8::try_from(c).ok()).collect();
    bytes.and_then(|bytes| String::from_utf8(bytes).ok()).unwrap_or(value)
}

/// The answer of the protocol for `reply`, and the text of its status.
#[must_use]
pub fn response(reply: Reply) -> (Response, String) {
    let headers = reply.headers.into_iter().map(|(name, value)| (name, text_of_bytes(value))).collect();
    (Response { status: reply.status, headers, body: reply.body }, reply.reason)
}

/// The document of [`Response::problem`] with more members, each one a text.
pub(crate) fn document(status: u16, members: &[(&str, &str)]) -> Vec<u8> {
    let mut out = format!("{{\"type\":\"about:blank\",\"title\":\"{}\",\"status\":{status}", reason_phrase(status));
    for (name, text) in members {
        let _ = write!(out, ",\"{name}\":{}", to_string(&Value::from(*text)).unwrap_or_default());
    }
    out.push('}');
    out.into_bytes()
}

/// The answer to a request that ended with an error: a problem document with what the client is told (RFC 9457).
#[must_use]
pub fn problem(failure: Failure) -> Response {
    let mut answer = Response::problem(failure.status);
    if !failure.detail.is_empty() {
        answer.body = document(failure.status, &[("detail", &failure.detail)]);
    }
    let headers = failure.headers.into_iter().map(|(name, value)| (name, text_of_bytes(value)));
    // The document says its own type.
    answer.headers.extend(headers.filter(|(name, _)| !name.eq_ignore_ascii_case(CONTENT_TYPE)));
    answer
}
