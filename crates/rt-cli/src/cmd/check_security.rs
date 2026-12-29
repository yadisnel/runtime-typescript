//! `rt check --security` (056 FR-004): the settings of a project that protect its program, and the ones that are off.

use std::fmt::Write as _;

use rt_project::manifest::Manifest;
use rt_project::project::ProjectError;
use rt_project::schema::{DEFAULTS, SCHEMA};
use rt_toml::tree::Value;

use crate::args::{Invocation, UsageError};
use crate::cmd::members::Member;
use crate::cmd::session::network;
use crate::commands::Output;
use crate::crates::unsafety;

/// The switch of the headers. With it off, no header of [`HEADERS`] goes with the answers.
const ALL_HEADERS: &str = "security.headers";
const HEADERS: [&str; 3] = ["security.csp", "security.hsts", "security.frame"];
/// The keys that are listed always.
const PROTECTIONS: &str = "security.";
/// The keys that are listed when the project gives them: the usual limits, and to believe no proxy, are safe.
const OWN: [&str; 2] = ["limits.", "server.trust_proxy"];
const USUAL_POLICY: &str = "the policy of rt";

/// A value as `rt.toml` writes it.
fn text(value: &Value) -> String {
    match value {
        Value::String(text) => format!("\"{text}\""),
        Value::Integer(number) => number.to_string(),
        Value::Float(number) => number.to_string(),
        Value::Boolean(is_on) => is_on.to_string(),
        Value::Array(items) => {
            let items = items.iter().map(|item| text(&item.value)).collect::<Vec<_>>();
            format!("[{}]", items.join(", "))
        }
        _ => String::new(),
    }
}

/// The value of a key that the project does not give.
fn usual(key: &str) -> Option<&'static str> {
    if key == "security.csp" {
        return Some(USUAL_POLICY);
    }
    DEFAULTS.iter().find(|(name, _)| *name == key).map(|(_, value)| *value)
}

/// The line of a key; none when there is nothing to say of it.
fn line(manifest: &Manifest, key: &str) -> Option<String> {
    let is_protection = key.starts_with(PROTECTIONS);
    if !is_protection && !OWN.iter().any(|start| key.starts_with(start)) {
        return None;
    }
    let own = manifest.get(key);
    let value = match own {
        Some(value) => text(value),
        None if is_protection => usual(key)?.to_owned(),
        None => return None,
    };
    let is_off = |key| matches!(manifest.get(key), Some(Value::Boolean(false)));
    let note = if is_protection && is_off(key) {
        " (off)"
    } else if HEADERS.contains(&key) && is_off(ALL_HEADERS) {
        " (without effect: `security.headers` is off)"
    } else {
        ""
    };
    Some(format!("{key} = {value}{note}\n"))
}

/// The settings of the projects with their native code, each one under its path when the command chose among the members
/// of a workspace.
pub(super) fn listed(invocation: &Invocation, members: &[Member]) -> Result<Output, ProjectError> {
    if let Some(other) = ["--format", "--graph", "--boundaries"].into_iter().find(|name| invocation.has(name)) {
        let message = format!("`--security` does not go with `{other}`");
        return Ok(Output::usage(&UsageError { message, command: Some("check") }));
    }
    let mut out = String::new();
    for member in members {
        if let Some(path) = &member.path {
            let _ = writeln!(out, "# {path}");
        }
        out.extend(SCHEMA.iter().filter_map(|(key, _)| line(&member.project.manifest, key)));
        for one in unsafety::listed(&member.project, network(invocation))? {
            let _ = writeln!(out, "{one}");
        }
    }
    Ok(Output::text(out))
}
