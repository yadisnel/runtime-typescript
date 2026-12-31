//! `[routing]`, `[[redirects]]` and `[[rewrites]]` of `rt.toml`: what is wrong with a rule, and the rules as
//! the server reads them (`contracts/program-object.md`).

use std::fmt::Write as _;
use std::net::Ipv6Addr;

use rt_toml::tree::{Item, Table, Value};

use crate::manifest::Manifest;

/// Between two rules, two fields of a rule and two parts of a condition.
const RECORD: char = '\u{1e}';
const FIELD: char = '\u{1f}';
const PART: char = '\u{1d}';

const SOURCE: &str = "source";
const DESTINATION: &str = "destination";
const PERMANENT: &str = "permanent";
const HAS: &str = "has";
/// The types of a condition; only the first one has no `key`.
const CONDITIONS: [&str; 4] = ["host", "header", "cookie", "query"];

fn text<'t>(table: &'t Table, key: &str) -> Option<&'t str> {
    match &table.get(key)?.value {
        Value::String(text) => Some(text),
        _ => None,
    }
}

fn tables(value: &Value) -> Option<Vec<&Table>> {
    let Value::Array(items) = value else { return None };
    items.iter().map(|Item { value, .. }| if let Value::Table(table) = value { Some(table) } else { None }).collect()
}

/// The names of the parameters of a pattern or of a path of destination.
fn parameters(path: &str) -> Vec<&str> {
    let starts = path.match_indices(':').filter(|(at, _)| path[..*at].ends_with(['/', '=']));
    let name = |at: usize| {
        let rest = &path[at + 1..];
        &rest[..rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '_').unwrap_or(rest.len())]
    };
    starts.map(|(at, _)| name(at)).collect()
}

/// What is wrong with the pattern of the paths of a rule.
fn problem_of_source(source: &str) -> Option<String> {
    if !source.starts_with('/') || source.contains(['?', '#']) {
        return Some(format!("has the source \"{source}\"; it is a path, which starts with / and has no query"));
    }
    let segments: Vec<&str> = source[1..].split('/').collect();
    let names = parameters(source);
    let is_name = |segment: &str| {
        let name = segment.strip_suffix('*').unwrap_or(segment);
        !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    };
    let is_wrong = |(at, segment): (usize, &&str)| match segment.strip_prefix(':') {
        Some(name) => !is_name(name) || (name.ends_with('*') && at + 1 < segments.len()),
        None => segment.contains([':', '*']),
    };
    if segments.iter().enumerate().any(is_wrong) {
        return Some(format!("has the source \"{source}\"; a parameter is :name, or :name* at the end"));
    }
    let twice = names.iter().enumerate().find(|(at, name)| names[..*at].contains(name));
    twice.map(|(_, name)| format!("has the source \"{source}\", with the parameter :{name} twice"))
}

/// Whether `authority` is a host with a port or without it: no user, and no parameter that a client could fill.
fn is_authority(authority: &str) -> bool {
    let is_name = |host: &str| {
        !host.is_empty() && host.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"-._".contains(&byte))
    };
    let address = authority.strip_prefix('[').and_then(|rest| rest.split_once(']'));
    let (is_right, port) = if let Some((address, port)) = address {
        (address.parse::<Ipv6Addr>().is_ok(), port)
    } else {
        let (host, port) = authority.split_at(authority.find(':').unwrap_or(authority.len()));
        (is_name(host), port)
    };
    let is_port =
        |port: &str| port.bytes().all(|byte| byte.is_ascii_digit()) && port.parse::<u16>().is_ok_and(|port| port > 0);
    is_right && (port.is_empty() || port.strip_prefix(':').is_some_and(is_port))
}

fn problem_of_destination(source: &str, destination: &str, is_rewrite: bool) -> Option<String> {
    let origin = ["https://", "http://"].iter().find_map(|scheme| destination.strip_prefix(scheme));
    let path = origin.map_or(destination, |rest| &rest[rest.find('/').unwrap_or(rest.len())..]);
    let host = origin.map(|rest| &rest[..rest.len() - path.len()]);
    let is_url = |host: &str| is_authority(host) && destination.bytes().all(|byte| byte.is_ascii_graphic());
    let is_elsewhere = is_rewrite && !destination.starts_with('/');
    if is_elsewhere && !host.is_some_and(is_url) {
        let right = "a path of the application, or a URL of http or https with a host and no user";
        return Some(format!("has the destination \"{destination}\"; a rewrite goes to {right}"));
    }
    if host.is_some_and(|host| host.is_empty() || host.contains(['*', '@']))
        || (origin.is_none() && (!destination.starts_with('/') || destination.starts_with("//")))
    {
        return Some(format!("has the destination \"{destination}\"; it is a path, or a URL of http or https"));
    }
    let known = parameters(source);
    let unknown = parameters(path).into_iter().find(|name| !known.contains(name))?;
    Some(format!("has the destination \"{destination}\", whose parameter :{unknown} is not in the source"))
}

fn problem_of_condition(condition: &Table) -> Option<String> {
    let kind = text(condition, "type").unwrap_or_default();
    if !CONDITIONS.contains(&kind) {
        return Some(format!("has a condition of type \"{kind}\"; it is one of {}", CONDITIONS.join(", ")));
    }
    let needed = if kind == CONDITIONS[0] { "value" } else { "key" };
    let allowed = |name: &str| name == "type" || name == needed || name == "value";
    if let Some((key, _)) = condition.iter().find(|(key, item)| !allowed(&key.name) || !is_text(&item.value)) {
        return Some(format!("has a condition of type \"{kind}\" with a wrong `{}`", key.name));
    }
    condition.get(needed).is_none().then(|| format!("has a condition of type \"{kind}\" without `{needed}`"))
}

/// A text without the signs that separate the rules.
fn is_text(value: &Value) -> bool {
    matches!(value, Value::String(text) if !text.contains(char::is_control))
}

fn problem_of_rule(rule: &Table, is_rewrite: bool) -> Option<String> {
    for (key, item) in rule.iter() {
        let is_right = match key.name.as_str() {
            SOURCE | DESTINATION => is_text(&item.value),
            PERMANENT if !is_rewrite => matches!(item.value, Value::Boolean(_)),
            HAS => tables(&item.value).is_some(),
            _ => return Some(format!("has a rule with the key `{}`, which is none of its own", key.name)),
        };
        if !is_right {
            return Some(format!("has a rule whose `{}` is {}", key.name, item.value.kind()));
        }
    }
    let Some(source) = text(rule, SOURCE) else { return Some("has a rule without `source`".to_owned()) };
    let Some(destination) = text(rule, DESTINATION) else {
        return Some(format!("has the source \"{source}\" without `destination`"));
    };
    let conditions = rule.get(HAS).and_then(|item| tables(&item.value)).unwrap_or_default();
    problem_of_source(source)
        .or_else(|| problem_of_destination(source, destination, is_rewrite))
        .or_else(|| conditions.into_iter().find_map(problem_of_condition))
}

/// What is wrong with the rules of `[[redirects]]` or of `[[rewrites]]`, which are tables.
pub(crate) fn problem(rules: &Value, is_rewrite: bool) -> Option<String> {
    tables(rules)?.into_iter().find_map(|rule| problem_of_rule(rule, is_rewrite))
}

fn record(rule: &Table, is_rewrite: bool) -> String {
    let is_permanent = matches!(rule.get(PERMANENT).map(|item| &item.value), Some(Value::Boolean(true)));
    let kind = match (is_rewrite, is_permanent) {
        (true, _) => "rewrite",
        (false, true) => "permanent",
        (false, false) => "temporary",
    };
    let (source, destination) = (text(rule, SOURCE), text(rule, DESTINATION));
    let mut out = [kind, source.unwrap_or_default(), destination.unwrap_or_default()].join(&FIELD.to_string());
    for condition in rule.get(HAS).and_then(|item| tables(&item.value)).unwrap_or_default() {
        let parts = ["type", "key", "value"].map(|key| text(condition, key));
        let parts: Vec<&str> = parts.into_iter().flatten().collect();
        out.push(FIELD);
        out.push_str(&parts.join(&PART.to_string()));
    }
    out
}

/// The lines of the settings with what `manifest` says of its paths; the redirects go before the rewrites.
pub(crate) fn settings(manifest: &Manifest) -> String {
    let mut out = String::new();
    for key in ["routing.base_path", "routing.trailing_slash"] {
        if manifest.get(key).is_some() {
            let _ = writeln!(out, "{key}={}", manifest.text(key));
        }
    }
    let of = |key: &str, is_rewrite: bool| -> Vec<String> {
        let rules = manifest.get(key).and_then(tables).unwrap_or_default();
        rules.into_iter().map(|rule| record(rule, is_rewrite)).collect()
    };
    let rules = [of("redirects", false), of("rewrites", true)].concat();
    if !rules.is_empty() {
        let _ = writeln!(out, "routing.rules={}", rules.join(&RECORD.to_string()));
    }
    out
}
