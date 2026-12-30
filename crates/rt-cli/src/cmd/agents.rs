//! `rt agents update`: the instructions for coding agents, written again where rt owns them (040 FR-017, SC-007).

use std::fs;
use std::io;
use std::path::Path;

use rt_project::jsonc::{self, Node, Value};
use rt_project::templates::{AGENTS, CLAUDE, SERVERS, SKILLS};

use crate::args::{Invocation, UsageError};
use crate::cmd::check::without_project;
use crate::cmd::project;
use crate::commands::{Output, exit};

/// The marks around the text that rt owns.
const START: &str = "<!-- rt:agents:start -->";
const END: &str = "<!-- rt:agents:end -->";
/// The table of the servers, and the one of rt.
const TABLE: &str = "mcpServers";
const SERVER: &str = "rt";
const ENTRY: &str = r#"{ "command": "rt", "args": ["mcp"] }"#;

/// A file, how it is brought up to date and what is written when there is none.
type Owned = (&'static str, fn(&str) -> Result<String, String>, &'static str);

const FILES: [Owned; 3] = [
    ("AGENTS.md", |text| block(text, AGENTS), AGENTS),
    ("CLAUDE.md", |text| block(text, CLAUDE), CLAUDE),
    (".mcp.json", servers, SERVERS),
];

/// Brings the files up to date.
pub fn run(invocation: &Invocation) -> Output {
    if invocation.arguments != ["update"] {
        let message = "`rt agents` does one thing: `rt agents update`".to_owned();
        return Output::usage(&UsageError { message, command: Some(invocation.command.name) });
    }
    let folder = match project(invocation) {
        Ok(project) => project.folder,
        Err(error) => return without_project(invocation, error),
    };
    let (mut updated, mut errors) = (Vec::new(), Vec::new());
    for (name, change, whole) in FILES {
        match update(&folder.join(name), change, whole) {
            Ok(true) => updated.push(format!("updated {name}\n")),
            Ok(false) => {}
            Err(why) => errors.push(format!("error: `{name}` {why}\n")),
        }
    }
    for (name, whole) in SKILLS {
        match skill(&folder.join(name), whole) {
            Ok(true) => updated.push(format!("updated {name}\n")),
            Ok(false) => {}
            Err(why) => errors.push(format!("error: `{name}` {why}\n")),
        }
    }
    if updated.is_empty() && errors.is_empty() {
        updated.push("nothing to update\n".to_owned());
    }
    if invocation.has("--quiet") {
        updated.clear();
    }
    let code = if errors.is_empty() { exit::SUCCESS } else { exit::FAILURE };
    Output { err: updated.concat() + &errors.concat(), code, ..Output::default() }
}

/// Whether a file changed.
fn update(path: &Path, change: impl Fn(&str) -> Result<String, String>, whole: &str) -> Result<bool, String> {
    let given = match fs::read_to_string(path) {
        Ok(text) => Some(text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(format!("cannot be read: {error}")),
    };
    let text = given.as_deref().map_or_else(|| Ok(whole.to_owned()), change)?;
    if given.as_deref() == Some(&text) {
        return Ok(false);
    }
    fs::write(path, text).map_err(|error| format!("cannot be written: {error}"))?;
    Ok(true)
}

/// Whether a skill changed. The whole file is of rt.
fn skill(path: &Path, whole: &str) -> Result<bool, String> {
    let cannot = |error| format!("cannot be written: {error}");
    fs::create_dir_all(path.parent().unwrap_or(path)).map_err(cannot)?;
    update(path, |_| Ok(whole.to_owned()), whole)
}

/// The text with the block of rt replaced; after everything else when the text has none.
fn block(text: &str, whole: &str) -> Result<String, String> {
    let Some(start) = text.find(START) else {
        let gap = match text {
            "" => "",
            text if text.ends_with('\n') => "\n",
            _ => "\n\n",
        };
        return Ok(format!("{text}{gap}{whole}"));
    };
    let length = text[start..].find(END).ok_or_else(|| format!("has `{START}` without `{END}` after it"))?;
    Ok(format!("{}{}{}", &text[..start], whole.trim_end(), &text[start + length + END.len()..]))
}

/// The configuration with the server of rt, the rest as it is.
fn servers(text: &str) -> Result<String, String> {
    let wrong = || format!("is not an object with the servers in `{TABLE}`");
    let is_object = |node: &Node| matches!(node.value, Value::Object(_));
    let root = jsonc::parse(text).ok().filter(is_object).ok_or_else(wrong)?;
    let Some(table) = root.field(TABLE).map(|field| &field.node) else {
        return Ok(add(text, &root, TABLE, &format!("{{ \"{SERVER}\": {ENTRY} }}")));
    };
    if !is_object(table) {
        return Err(wrong());
    }
    let Some(server) = table.field(SERVER).map(|field| &field.node) else {
        return Ok(add(text, table, SERVER, ENTRY));
    };
    let right = server.field("command").is_some_and(|field| field.node.texts() == [SERVER])
        && server.field("args").is_some_and(|field| field.node.texts() == ["mcp"]);
    if right {
        return Ok(text.to_owned());
    }
    Ok(format!("{}{ENTRY}{}", &text[..server.span.start], &text[server.span.end..]))
}

/// The text with a field at the start of an object.
fn add(text: &str, object: &Node, name: &str, value: &str) -> String {
    let (before, after) = text.split_at(object.span.start + 1);
    let end = if object.fields().is_empty() { " " } else { "," };
    format!("{before} \"{name}\": {value}{end}{after}")
}
