//! What a request finds before the program: the redirects and the rewrites of `rt.toml`, the form of the end
//! of a path and the path that the application is under.

use rt_http_proto::http1::Request;
use rt_http_proto::server::Response;

const PERMANENT: u16 = 308;
const TEMPORARY: u16 = 307;
const NOT_FOUND: u16 = 404;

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
        Self { base_path, trailing_slash, rules }
    }

    /// The answer to a request that the program does not see, or nothing: then the target of `request` is the one that
    /// the program gets.
    pub fn apply(&self, request: &mut Request) -> Option<Response> {
        // A target that is no path has no route: `*`, or a whole URL.
        if !request.target.starts_with('/') {
            return None;
        }
        let (path, query) = request.target.split_once('?').map_or((&*request.target, None), |(p, q)| (p, Some(q)));
        let Some(own) = self.without_base(path) else { return Some(Response::problem(NOT_FOUND)) };
        if let Some(canonical) = self.canonical(own) {
            let location = with_query(&format!("{}{canonical}", self.base_path), query);
            return Some(redirect(PERMANENT, &location));
        }
        let found = self.rules.iter().find_map(|rule| Some((rule, rule.fits(own, query, request)?)));
        let Some((rule, values)) = found else {
            request.target = with_query(own, query);
            return None;
        };
        let destination = with_query(&filled(&rule.destination, &values), query);
        let Some(status) = rule.status else {
            request.target = destination;
            return None;
        };
        let is_own = destination.starts_with('/');
        Some(redirect(status, &if is_own { format!("{}{destination}", self.base_path) } else { destination }))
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

    /// The parameters of a request that this rule is for.
    fn fits(&self, path: &str, query: Option<&str>, request: &Request) -> Option<Vec<Value<'_>>> {
        let values = matched(&self.source, path)?;
        self.has.iter().all(|condition| condition.holds(query, request)).then_some(values)
    }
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

    fn holds(&self, query: Option<&str>, request: &Request) -> bool {
        let is_it = |wanted: &Option<String>, given: &str| wanted.as_ref().is_none_or(|wanted| wanted == given);
        match self {
            Self::Host(host) => header(request, "host").any(|given| host_of(given).eq_ignore_ascii_case(host)),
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

/// The parameters of `pattern` in `path`, when it serves it.
fn matched<'r>(pattern: &'r str, path: &str) -> Option<Vec<Value<'r>>> {
    let mut values = Vec::new();
    let mut given = path.split('/').skip(1);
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
    given.next().is_none().then_some(values)
}

/// `destination` with the values of its parameters. One of the application itself never becomes that of another host.
fn filled(destination: &str, values: &[Value<'_>]) -> String {
    let mut out = String::with_capacity(destination.len());
    let mut rest = destination;
    while let Some(at) = parameter(rest) {
        out.push_str(&rest[..at]);
        let name = &rest[at + 1..];
        let end = name.find(|c: char| !c.is_ascii_alphanumeric() && c != '_').unwrap_or(name.len());
        out.push_str(values.iter().find(|(own, _)| *own == &name[..end]).map_or("", |(_, value)| value));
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
