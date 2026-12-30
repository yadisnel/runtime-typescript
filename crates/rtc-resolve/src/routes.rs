//! Route patterns of `contracts/routes.md` (006 FR-011): a file under `src/routes/` gives its pattern, routes are
//! ordered static segment first, parameter next and catch-all last, and two files with one pattern are
//! `route::duplicate`.

use std::cmp::Ordering;

use rt_names::{ASSET_URL_PREFIX, RESERVED_URL_PREFIX};

use crate::entries::{Diagnostic, EntryKind};

/// Two route files with the same pattern.
pub const DUPLICATE: &str = "route::duplicate";

/// A route: its pattern and the file that serves it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    /// The pattern, such as `/perfil/:id`.
    pub pattern: String,
    /// The host whose requests it is for; none for those of any host.
    pub host: Option<String>,
    /// The file, from the project's folder.
    pub file: String,
    /// `Page` or `Endpoint`.
    pub kind: EntryKind,
}

/// The start of the name of the folder of a host: `(host=api.example.com)`.
const HOST: &str = "(host=";

/// The host of a file from its path under `src/routes/`; none when it is for any host.
pub(crate) fn host(path: &str) -> Option<&str> {
    path.split('/').next()?.strip_prefix(HOST)?.strip_suffix(')')
}

/// What is wrong with the folders of hosts in the path of a file under `src/routes/`.
pub(crate) fn problem_of_host(path: &str) -> Option<String> {
    if path.split('/').skip(1).any(|part| part.starts_with(HOST)) {
        return Some("the folder of a host is directly in `src/routes`".to_owned());
    }
    let host = host(path)?;
    let is_right = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'.' | b'-');
    (host.is_empty() || !host.bytes().all(is_right))
        .then(|| format!("`{host}` is no host as a URL has it: in lower case, without a port"))
}

/// The patterns of a route file from its path under `src/routes/` without extension: one, or two for an optional
/// catch-all.
#[must_use]
pub fn patterns(stem: &str) -> Vec<String> {
    let mut segments: Vec<String> = Vec::new();
    let parts: Vec<&str> = stem.split('/').collect();
    for (i, part) in parts.iter().enumerate() {
        let last = i + 1 == parts.len();
        if is_group(part) || (last && *part == "index") {
            continue;
        }
        if let Some(name) = part.strip_prefix("[[...").and_then(|p| p.strip_suffix("]]")) {
            let base = pattern(&segments);
            segments.push(format!("*{name}"));
            return vec![base, pattern(&segments)];
        }
        segments.push(segment(part));
    }
    vec![pattern(&segments)]
}

/// The prefix of the addresses of the runtime that `pattern` has, if it has one (054 `contracts/reserved-paths.md`).
pub(crate) fn reserved(pattern: &str) -> Option<&'static str> {
    [RESERVED_URL_PREFIX, ASSET_URL_PREFIX].into_iter().find(|prefix| format!("{pattern}/").starts_with(prefix))
}

/// The pattern of a folder under `src/routes/`, for the scope of its middleware and layouts.
#[must_use]
pub fn folder_pattern(folder: &str) -> String {
    let segments: Vec<String> = folder.split('/').filter(|p| !p.is_empty() && !is_group(p)).map(segment).collect();
    pattern(&segments)
}

/// Whether a folder is a group, `(name)`, or a slot, `@name`, which the URL leaves out.
pub(crate) fn is_group(part: &str) -> bool {
    part.starts_with('@') || part.starts_with('(') && part.ends_with(')')
}

/// Whether two patterns are of the same addresses.
pub(crate) fn is_same(one: &str, other: &str) -> bool {
    key(one) == key(other)
}

/// The pattern segment of a file or folder name.
fn segment(part: &str) -> String {
    if let Some(name) = part.strip_prefix("[...").and_then(|p| p.strip_suffix(']')) {
        format!("*{name}")
    } else if let Some(name) = part.strip_prefix('[').and_then(|p| p.strip_suffix(']')) {
        format!(":{name}")
    } else {
        part.to_owned()
    }
}

/// A pattern from its segments.
fn pattern(segments: &[String]) -> String {
    format!("/{}", segments.join("/"))
}

/// What decides the order of a pattern: per segment its rank (static, parameter, catch-all) and, for a static one,
/// its text; parameter names do not count, so two patterns with the same key are the same route.
fn key(pattern: &str) -> Vec<(u8, &str)> {
    pattern
        .split('/')
        .filter(|s| !s.is_empty())
        .map(|s| match s.as_bytes().first() {
            Some(b':') => (1, ""),
            Some(b'*') => (2, ""),
            _ => (0, s),
        })
        .collect()
}

/// Orders routes, those of each host together, and reports every pattern that two files give for the same host.
pub(crate) fn order(routes: &mut Vec<Route>, diagnostics: &mut Vec<Diagnostic>) {
    let same = |a: &Route, b: &Route| a.host.cmp(&b.host).then_with(|| key(&a.pattern).cmp(&key(&b.pattern)));
    routes.sort_by(|a, b| same(a, b).then_with(|| a.file.cmp(&b.file)));
    let mut kept: Vec<Route> = Vec::with_capacity(routes.len());
    for route in routes.drain(..) {
        match kept.last() {
            Some(previous) if same(previous, &route) == Ordering::Equal => {
                let message =
                    format!("{} and {} both serve {}; rename one of them", previous.file, route.file, previous.pattern);
                diagnostics.push(Diagnostic { code: DUPLICATE, message, file: route.file.clone() });
            }
            _ => kept.push(route),
        }
    }
    *routes = kept;
}
