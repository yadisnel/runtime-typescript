//! What a request finds before the program: the redirects and the rewrites of `rt.toml`, the form of the end
//! of a path and the path that the application is under.

use std::fmt::Write as _;

use rt_http_proto::http1::Request;
use rt_http_proto::server::Response;

use crate::client::policy::Block;
use crate::message::utf8_of;
use crate::target::settle;

const PERMANENT: u16 = 308;
const TEMPORARY: u16 = 307;
const BAD_REQUEST: u16 = 400;
const NOT_FOUND: u16 = 404;
/// The schemes of another server, and their ports.
const SCHEMES: [(&str, bool, u16); 2] = [("https://", true, 443), ("http://", false, 80)];

/// How the canonical path of a page ends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TrailingSlash {
    /// Both forms are served.
    #[default]
    Any,
    /// `/about`.
    Never,
    /// `/about/`; the last segment of a file, which has a dot, keeps its form.
    Always,
}

/// What a request has besides its path for a rule to be its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Condition {
    /// The host, without its port.
    Host(String),
    /// A header, with any value or this one.
    Header(String, Option<String>),
    /// The same of a cookie.
    Cookie(String, Option<String>),
    /// The same of a parameter of the query, as it is written.
    Query(String, Option<String>),
}

/// A `[[redirects]]` or a `[[rewrites]]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    /// The status of a redirect; a rewrite has none.
    pub status: Option<u16>,
    /// The pattern of the paths, such as `/blog/:slug` or `/docs/:path*`.
    pub source: String,
    /// Where they go, with the parameters of the source.
    pub destination: String,
    /// What the request has too.
    pub has: Vec<Condition>,
}

/// The rules of a server.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Routing {
    /// The path that the application is under, such as `/app`; empty for none.
    pub base_path: String,
    /// The end of the paths.
    pub trailing_slash: TrailingSlash,
    /// The redirects and the rewrites, in the order of `rt.toml`: the first one that fits is made.
    pub rules: Vec<Rule>,
    /// The addresses where no rewrite goes, which are those of `http.client.deny`.
    pub denied: Vec<Block>,
}

/// What a request finds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// The program, which gets the target that the request has now.
    Program,
    /// An answer that the program does not give.
    Answer(Response),
    /// Another server.
    Elsewhere(Target),
}

/// Where a request goes in another server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    /// Whether it goes by HTTPS.
    pub is_tls: bool,
    /// The host, with brackets when it is an IPv6 address.
    pub host: String,
    /// The port.
    pub port: u16,
    /// The path with its query.
    pub path: String,
}

/// The value of a parameter: its name, and the segments that it took.
type Value<'r> = (&'r str, String);

impl Routing {
    /// The rules that `text` gives for each key: `routing.base_path`, `routing.trailing_slash` and `routing.rules`, which
    /// has a rule for each record (`contracts/program-object.md`).
    pub fn of<'t>(text: impl Fn(&str) -> Option<&'t str>) -> Self {
        let trailing_slash = match text("routing.trailing_slash") {
            Some("never") => TrailingSlash::Never,
            Some("always") => TrailingSlash::Always,
            _ => TrailingSlash::Any,
        };
        let rules = text("routing.rules").unwrap_or_default().split(RECORD).filter_map(Rule::read).collect();
        let base_path = text("routing.base_path").unwrap_or_default().trim_end_matches('/').to_owned();
        let denied = text("http.client.deny").unwrap_or_default();
        // The manifest has checked them.
        let denied = denied.split(',').filter_map(|block| block.trim().parse().ok()).collect();
        Self { base_path, trailing_slash, rules, denied }
    }

    /// Whether some rule sends to another server.
    #[must_use]
    pub fn has_elsewhere(&self) -> bool {
        self.rules.iter().any(Rule::is_elsewhere)
    }

    /// Whether `request`, which has no body yet and has the target that its client wrote, is for another server. `host`
    /// is as in [`Routing::apply`].
    #[must_use]
    pub fn is_elsewhere(&self, request: &Request, host: Option<&str>) -> bool {
        let mut request = request.clone();
        settle(&mut request).is_ok() && matches!(self.apply(&mut request, host), Found::Elsewhere(_))
    }

    /// What `request` finds. The target that it has then is the one that the program gets. `host` is the one that a
    /// trusted proxy says, in place of that of the request.
    pub fn apply(&self, request: &mut Request, host: Option<&str>) -> Found {
        // A target that is no path has no route: `*`, or a whole URL.
        if !request.target.starts_with('/') {
            return Found::Program;
        }
        let (path, query) = request.target.split_once('?').map_or((&*request.target, None), |(p, q)| (p, Some(q)));
        let Some(own) = self.without_base(path) else { return Found::Answer(Response::problem(NOT_FOUND)) };
        if let Some(canonical) = self.canonical(own) {
            let location = with_query(&format!("{}{canonical}", self.base_path), of_page(query).as_deref());
            return Found::Answer(redirect(PERMANENT, &location));
        }
        let found = self.rules.iter().find_map(|rule| {
            let values = rule.fits(own, query, (request, host))?;
            let destination = filled(&rule.destination, &values);
            // A redirect to the path that the client has asked for would never end.
            let is_endless = rule.status.is_some() && destination.split(['?', '#']).next() == Some(own);
            (!is_endless).then_some((rule, values, destination))
        });
        let Some((rule, values, destination)) = found else {
            request.target = with_query(own, query);
            return Found::Program;
        };
        if rule.is_elsewhere() {
            // A path that leaves the one of the destination is of no right client.
            let target = Target::of(&rule.destination, &values, query);
            return target.map_or_else(|| Found::Answer(Response::problem(BAD_REQUEST)), Found::Elsewhere);
        }
        let Some(status) = rule.status else {
            request.target = with_query(&destination, query);
            return Found::Program;
        };
        let destination = with_query(&destination, of_page(query).as_deref());
        let is_own = destination.starts_with('/');
        let location = if is_own { format!("{}{destination}", self.base_path) } else { destination };
        Found::Answer(redirect(status, &location))
    }

    /// The path under [`Routing::base_path`]; nothing for one that is not of the application.
    #[must_use]
    pub fn without_base<'p>(&self, path: &'p str) -> Option<&'p str> {
        match path.strip_prefix(&*self.base_path)? {
            "" => Some("/"),
            own if own.starts_with('/') => Some(own),
            _ => None,
        }
    }

    /// The form that `path` should have, when it has another.
    fn canonical(&self, path: &str) -> Option<String> {
        // The program chooses no form for the paths of the runtime.
        if path.starts_with(RESERVED) {
            return None;
        }
        let last = path.rsplit('/').next().unwrap_or_default();
        match self.trailing_slash {
            TrailingSlash::Never if path.len() > 1 && last.is_empty() => Some(own_path(path.trim_end_matches('/'))),
            TrailingSlash::Always if !last.is_empty() && !last.contains('.') => Some(own_path(&format!("{path}/"))),
            _ => None,
        }
    }
}

/// How the paths of the runtime begin (`contracts/reserved-paths.md`).
const RESERVED: &str = "/_rt/";

/// Between two rules, two fields of a rule and two parts of a condition: no value of `rt.toml` has them.
const RECORD: char = '\u{1e}';
const FIELD: char = '\u{1f}';
const PART: char = '\u{1d}';

impl Rule {
    /// The rule that a record is: its status, or `rewrite`, its source, its destination and its conditions.
    fn read(record: &str) -> Option<Self> {
        let mut fields = record.split(FIELD);
        let status = match fields.next()? {
            "permanent" => Some(PERMANENT),
            "temporary" => Some(TEMPORARY),
            "rewrite" => None,
            _ => return None,
        };
        let (source, destination) = (fields.next()?.to_owned(), fields.next()?.to_owned());
        Some(Self { status, source, destination, has: fields.filter_map(Condition::read).collect() })
    }

    /// Whether it is a rewrite to another server.
    fn is_elsewhere(&self) -> bool {
        self.status.is_none() && !self.destination.starts_with('/')
    }

    /// The parameters of a request that this rule is for.
    fn fits(&self, path: &str, query: Option<&str>, asked: (&Request, Option<&str>)) -> Option<Vec<Value<'_>>> {
        let values = matched(&self.source, path)?;
        self.has.iter().all(|condition| condition.holds(query, asked)).then_some(values)
    }
}

impl Target {
    /// The place that `destination` gives with `values` and with the `query` of the request, which change neither the host
    /// nor the path before them; nothing when they would.
    fn of(destination: &str, values: &[Value<'_>], query: Option<&str>) -> Option<Self> {
        let (rest, is_tls, usual) = SCHEMES
            .into_iter()
            .find_map(|(scheme, is_tls, port)| Some((destination.strip_prefix(scheme)?, is_tls, port)))?;
        let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
        let host = host_of(authority);
        let port = match authority[host.len()..].strip_prefix(':') {
            Some(port) => port.parse().ok()?,
            None => usual,
        };
        if values.iter().any(|(_, value)| leaves(value)) {
            return None;
        }
        let values: Vec<Value<'_>> = values.iter().map(|(name, value)| (*name, encoded(value, is_plain))).collect();
        let path = filled(if path.is_empty() { "/" } else { path }, &values);
        let path = path.split('#').next().unwrap_or_default();
        let query = query.map(|query| encoded(query, |byte| byte.is_ascii_graphic() && byte != b'#'));
        Some(Self { is_tls, host: host.to_owned(), port, path: with_query(path, query.as_deref()) })
    }
}

/// Whether a byte says the same in every place of a URL: those that RFC 3986 reserves for nothing, and the `/` between
/// two segments.
fn is_plain(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte)
}

/// The value of the hexadecimal digits after a `%` that is at `at`.
fn escape(text: &[u8], at: usize) -> Option<u8> {
    let digits = text.get(at + 1..at + 3).filter(|digits| digits.iter().all(u8::is_ascii_hexdigit))?;
    u8::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok().filter(|_| text[at] == b'%')
}

/// `text` with the bytes that are not `is_right` in hexadecimal, unless they are already.
fn encoded(text: &str, is_right: impl Fn(u8) -> bool) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(bytes.len());
    for (at, &byte) in bytes.iter().enumerate() {
        if is_right(byte) || escape(bytes, at).is_some() {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

/// Whether some server may read a `..` or a `.` in `value`: also when its signs are in hexadecimal, and before the `;`
/// that some servers take away from a segment.
fn leaves(value: &str) -> bool {
    let bytes = value.as_bytes();
    let (mut read, mut at) = (Vec::with_capacity(bytes.len()), 0);
    while let Some(&byte) = bytes.get(at) {
        let found = escape(bytes, at);
        read.push(found.unwrap_or(byte));
        at += if found.is_some() { 3 } else { 1 };
    }
    let mut segments = read.split(|byte| matches!(byte, b'/' | b'\\'));
    segments.any(|segment| matches!(segment.split(|&byte| byte == b';').next(), Some(b"." | b"..")))
}

impl Condition {
    fn read(field: &str) -> Option<Self> {
        let mut parts = field.split(PART);
        let (kind, name) = (parts.next()?, parts.next()?.to_owned());
        let value = parts.next().map(str::to_owned);
        match kind {
            "host" => Some(Self::Host(name)),
            "header" => Some(Self::Header(name, value)),
            "cookie" => Some(Self::Cookie(name, value)),
            "query" => Some(Self::Query(name, value)),
            _ => None,
        }
    }

    fn holds(&self, query: Option<&str>, (request, host): (&Request, Option<&str>)) -> bool {
        let is_it =
            |wanted: &Option<String>, given: &str| wanted.as_ref().is_none_or(|wanted| *wanted == utf8_of(given));
        match self {
            Self::Host(wanted) => {
                let is_wanted = |given: &str| host_of(given).eq_ignore_ascii_case(wanted);
                host.map_or_else(|| header(request, "host").any(is_wanted), is_wanted)
            }
            Self::Header(name, value) => header(request, name).any(|given| is_it(value, given)),
            Self::Cookie(name, value) => header(request, "cookie")
                .flat_map(|cookies| cookies.split(';'))
                .filter_map(|cookie| cookie.trim().split_once('='))
                .any(|(own, given)| own == name && is_it(value, given)),
            Self::Query(name, value) => query
                .into_iter()
                .flat_map(|query| query.split('&'))
                .map(|pair| pair.split_once('=').unwrap_or((pair, "")))
                .any(|(own, given)| own == name && is_it(value, given)),
        }
    }
}

fn header<'r>(request: &'r Request, name: &'r str) -> impl Iterator<Item = &'r str> {
    request.headers.iter().filter(move |(own, _)| own.eq_ignore_ascii_case(name)).map(|(_, value)| value.as_str())
}

/// A host without its port. That of an IPv6 address is after its bracket.
fn host_of(host: &str) -> &str {
    match host.rsplit_once(':') {
        Some((name, port)) if port.bytes().all(|byte| byte.is_ascii_digit()) => name,
        _ => host,
    }
}

/// The parameters of `pattern` in `path`, when it serves it. A bar at the end of one of them changes nothing.
fn matched<'r>(pattern: &'r str, path: &str) -> Option<Vec<Value<'r>>> {
    let mut values = Vec::new();
    let mut given = path.split('/').skip(1);
    let pattern = pattern.strip_suffix('/').filter(|rest| !rest.is_empty()).unwrap_or(pattern);
    for segment in pattern.split('/').skip(1) {
        let Some(name) = segment.strip_prefix(':') else {
            if given.next()? != segment {
                return None;
            }
            continue;
        };
        if let Some(name) = name.strip_suffix('*') {
            let rest: Vec<&str> = given.collect();
            values.push((name, rest.join("/")));
            return Some(values);
        }
        values.push((name, given.next().filter(|value| !value.is_empty())?.to_owned()));
    }
    matches!((given.next(), given.next()), (None, _) | (Some(""), None)).then_some(values)
}

/// `destination` with the values of its parameters. One of the application itself never becomes that of another host.
fn filled(destination: &str, values: &[Value<'_>]) -> String {
    let mut out = String::with_capacity(destination.len());
    let mut rest = destination;
    while let Some(at) = parameter(rest) {
        out.push_str(&rest[..at]);
        let name = &rest[at + 1..];
        let end = name.find(|c: char| !c.is_ascii_alphanumeric() && c != '_').unwrap_or(name.len());
        let value = values.iter().find(|(own, _)| *own == &name[..end]).map_or("", |(_, value)| value);
        if out.contains('?') {
            // In a path these are letters as the others, and in a query they would begin another parameter or be a space.
            out.push_str(&value.replace('&', "%26").replace('+', "%2B"));
        } else {
            out.push_str(value);
        }
        rest = name[end..].strip_prefix('*').unwrap_or(&name[end..]);
    }
    out.push_str(rest);
    if destination.starts_with('/') { own_path(&out) } else { out }
}

/// Where the first parameter of a destination starts: a `:` that begins a segment or a value of the query.
fn parameter(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    (1..bytes.len()).find(|&at| bytes[at] == b':' && matches!(bytes[at - 1], b'/' | b'='))
}

/// `path` as one of this host: a browser reads `//name` and `/\name` as the name of another one.
fn own_path(path: &str) -> String {
    format!("/{}", path.trim_start_matches(['/', '\\'])).replace('\\', "%5C")
}

/// How the client router says in a query which parts of the page the browser has (`contracts/api-router.md`).
const SEGMENTS: &str = "_rt_segments=";

/// `query` without what the client router adds: no address of a page has it, nor is it for another site.
fn of_page(query: Option<&str>) -> Option<String> {
    let own: Vec<&str> = query?.split('&').filter(|field| !field.starts_with(SEGMENTS)).collect();
    (!own.is_empty()).then(|| own.join("&"))
}

/// `path` with `query`, which goes after its own and before its fragment.
fn with_query(path: &str, query: Option<&str>) -> String {
    let Some(query) = query else { return path.to_owned() };
    let (path, fragment) = path.find('#').map_or((path, ""), |at| path.split_at(at));
    let mark = if path.contains('?') { '&' } else { '?' };
    format!("{path}{mark}{query}{fragment}")
}

fn redirect(status: u16, location: &str) -> Response {
    Response { status, headers: vec![("Location".to_owned(), location.to_owned())], body: Vec::new() }
}
