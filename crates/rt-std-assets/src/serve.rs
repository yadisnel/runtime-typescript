//! The answer to a request for an asset (`contracts/api-assets.md`): which of its forms the client takes, and
//! whether it has it already.

use crate::embedded::{Asset, Assets, Content};

/// The path of the assets.
pub const FOLDER: &str = "/_a/";
/// The name of a file never has other bytes, so nobody asks for it twice.
const IMMUTABLE: &str = "public, max-age=31536000, immutable";
/// How many characters the hash of a name has.
pub const HASH: usize = 8;
const OK: u16 = 200;
const NOT_MODIFIED: u16 = 304;
const NOT_FOUND: u16 = 404;
const METHOD_NOT_ALLOWED: u16 = 405;

/// The bytes of an answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body<'a> {
    /// None.
    Empty,
    /// Those of the executable.
    Held(&'a [u8]),
    /// Those of a file in the folder beside it, which has so many.
    File(String, u32),
}

/// An answer. One of an error has no body: the server writes the document of its status. That of a `HEAD` is the one of a
/// `GET`, whose bytes the protocol leaves out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer<'a> {
    /// The status.
    pub status: u16,
    /// The headers.
    pub headers: Vec<(&'static str, String)>,
    /// The bytes.
    pub body: Body<'a>,
}

impl Answer<'_> {
    fn empty(status: u16, headers: Vec<(&'static str, String)>) -> Self {
        Self { status, headers, body: Body::Empty }
    }
}

/// The form of a file that a client takes: the value of `Content-Encoding`, the end of its file and its bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Form<'a> {
    /// The value of `Content-Encoding`.
    pub encoding: Option<&'static str>,
    /// The end of its file, such as `.br`.
    pub end: &'static str,
    /// Its bytes.
    pub content: Content<'a>,
}

/// The answer of `assets` to a request with `method` and the path `path`, with the header fields `headers`; nothing for
/// a path that is not of the assets.
#[must_use]
pub fn answer<'a>(
    assets: &Assets<'a>,
    (method, path): (&str, &str),
    headers: &[(String, String)],
) -> Option<Answer<'a>> {
    let name = path.strip_prefix(FOLDER)?;
    let Some(asset) = assets.find(name) else { return Some(Answer::empty(NOT_FOUND, Vec::new())) };
    if !matches!(method, "GET" | "HEAD") {
        return Some(Answer::empty(METHOD_NOT_ALLOWED, vec![("allow", "GET, HEAD".to_owned())]));
    }
    let form = form(&asset, headers);
    // The hash is of the bytes of the asset, and each form has a tag of its own (RFC 9110, section 8.8.3.3).
    let hash = hash(name);
    let tag = format!("\"{hash}{}\"", form.end.replace('.', "-"));
    let mut fields = vec![("etag", tag.clone()), ("cache-control", IMMUTABLE.to_owned())];
    if asset.gzip.is_some() || asset.brotli.is_some() {
        fields.push(("vary", "accept-encoding".to_owned()));
    }
    if values(headers, "if-none-match").any(|known| known == "*" || known.trim_start_matches("W/") == tag) {
        return Some(Answer::empty(NOT_MODIFIED, fields));
    }
    fields.push(("content-type", asset.media_type.to_owned()));
    fields.extend(form.encoding.map(|encoding| ("content-encoding", encoding.to_owned())));
    let body = match form.content {
        Content::Held(bytes) => Body::Held(bytes),
        Content::OnDisk(length) => Body::File(format!("{name}{}", form.end), length),
    };
    Some(Answer { status: OK, headers: fields, body })
}

/// The hash in the name of a file: its last part, or the one before the extension.
fn hash(name: &str) -> &str {
    let is_hash = |part: &&str| part.len() == HASH && part.bytes().all(|byte| byte.is_ascii_hexdigit());
    name.rsplit('.').take(2).find(is_hash).unwrap_or(name)
}

/// The form of the best compression that the client takes.
#[must_use]
pub fn form<'a>(asset: &Asset<'a>, headers: &[(String, String)]) -> Form<'a> {
    let small = [("br", ".br", asset.brotli), ("gzip", ".gz", asset.gzip)];
    let small = small.into_iter().find_map(|(name, end, content)| {
        content.filter(|_| takes(headers, name)).map(|content| Form { encoding: Some(name), end, content })
    });
    small.unwrap_or(Form { encoding: None, end: "", content: asset.plain })
}

/// Whether the client takes `encoding`: it names it, or every one, and not with a weight of zero (RFC 9110, section
/// 12.5.3).
fn takes(headers: &[(String, String)], encoding: &str) -> bool {
    let weight = |wanted: &str| {
        values(headers, "accept-encoding").find_map(|value| {
            let (name, weight) = value.split_once(';').unwrap_or((value, ""));
            name.trim().eq_ignore_ascii_case(wanted).then(|| !is_zero(weight))
        })
    };
    weight(encoding).or_else(|| weight("*")).unwrap_or(false)
}

/// Whether the parameter `q` of `weight` is zero.
fn is_zero(weight: &str) -> bool {
    let value = weight.split_once('=').filter(|(name, _)| name.trim().eq_ignore_ascii_case("q"));
    value.is_some_and(|(_, value)| value.trim().parse().is_ok_and(|value: f32| value <= 0.0))
}

/// The parts between commas of the fields `name`.
fn values<'h>(headers: &'h [(String, String)], name: &'h str) -> impl Iterator<Item = &'h str> {
    let fields = headers.iter().filter(move |(field, _)| field.eq_ignore_ascii_case(name));
    fields.flat_map(|(_, value)| value.split(',')).map(str::trim)
}
