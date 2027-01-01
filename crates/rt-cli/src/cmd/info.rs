//! `rt info`: the toolchain, its caches and the configuration of the project.

use std::path::Path;

use rt_json_core::{Object, Value as Json};
use rt_pkg::lock::quoted;
use rt_project::project::{Project, ProjectError, toolchain};
use rt_project::schema::{DEFAULTS, is_secret};
use rt_toml::tree::{Table, Value};

use crate::args::Invocation;
use crate::cmd::clean::{PROJECT_CACHE, bytes_in, size, user_cache};
use crate::cmd::project;
use crate::commands::Output;
use crate::toolchain::installed;

/// Prints what `rt` knows of the machine and of the project.
pub fn run(invocation: &Invocation) -> Output {
    // Outside a project there is a toolchain to describe all the same; a wrong manifest is told.
    let (project, wrong) = match project(invocation) {
        Ok(project) => (Some(project), None),
        Err(ProjectError::Missing(_)) if invocation.value("--manifest-path").is_none() => (None, None),
        Err(error) => (None, Some(error)),
    };
    if let Some(error) = wrong {
        return super::check::without_project(invocation, error);
    }
    let facts = Facts::of(project.as_ref());
    Output::text(if invocation.has("--json") { facts.json() } else { facts.text() })
}

struct Facts {
    targets: Vec<&'static str>,
    toolchain: String,
    user_cache: u64,
    project: Option<ProjectFacts>,
}

struct ProjectFacts {
    name: String,
    version: String,
    folder: String,
    cache: u64,
    /// Each key with its value as TOML, and whether the manifest gives it.
    configuration: Vec<(String, String, bool)>,
}

impl Facts {
    fn of(project: Option<&Project>) -> Self {
        let folder = toolchain();
        Self {
            targets: installed(&folder).iter().map(|target| target.name).collect(),
            toolchain: shown(&folder),
            user_cache: user_cache().map_or(0, |cache| bytes_in(&cache)),
            project: project.map(|project| ProjectFacts {
                name: project.manifest.text("package.name").to_owned(),
                version: project.manifest.text("package.version").to_owned(),
                folder: shown(&project.folder),
                cache: bytes_in(&project.root().join(PROJECT_CACHE)),
                configuration: configuration(project),
            }),
        }
    }

    fn text(&self) -> String {
        let targets = if self.targets.is_empty() { "none".to_owned() } else { self.targets.join(", ") };
        let mut lines = vec![
            format!("rt {}", env!("CARGO_PKG_VERSION")),
            format!("  ABI         {}", rt_abi::ABI_VERSION),
            format!("  folder      {}", self.toolchain),
            format!("  targets     {targets}"),
            format!("  user cache  {}", size(self.user_cache)),
        ];
        if let Some(project) = &self.project {
            // The root of a workspace may have no package.
            let is_package = !project.name.is_empty();
            let title =
                if is_package { format!("{} {}", project.name, project.version) } else { "workspace".to_owned() };
            lines.extend([
                String::new(),
                title,
                format!("  folder      {}", project.folder),
                format!("  cache       {}", size(project.cache)),
                String::new(),
                "Configuration:".to_owned(),
            ]);
            lines.extend(project.configuration.iter().map(|(key, value, given)| {
                let origin = if *given { "" } else { "  (default)" };
                format!("  {key} = {value}{origin}")
            }));
        }
        lines.join("\n") + "\n"
    }

    fn json(&self) -> String {
        let text = |text: &str| Json::String(text.to_owned());
        let number = |bytes: u64| Json::Number(rt_json_core::Number::UInt(bytes));
        let mut root = Object::new();
        root.insert("rt", text(env!("CARGO_PKG_VERSION")));
        root.insert("abi", number(u64::from(rt_abi::ABI_VERSION)));
        root.insert("folder", text(&self.toolchain));
        root.insert("targets", Json::Array(self.targets.iter().map(|target| text(target)).collect()));
        root.insert("userCacheBytes", number(self.user_cache));
        let project = self.project.as_ref().map_or(Json::Null, |project| {
            let mut out = Object::new();
            out.insert("name", text(&project.name));
            out.insert("version", text(&project.version));
            out.insert("folder", text(&project.folder));
            out.insert("cacheBytes", number(project.cache));
            let settings = project.configuration.iter().map(|(key, value, given)| {
                let mut setting = Object::new();
                setting.insert("key", text(key));
                setting.insert("value", text(value));
                setting.insert("default", Json::Bool(!given));
                Json::Object(setting)
            });
            out.insert("configuration", Json::Array(settings.collect()));
            Json::Object(out)
        });
        root.insert("project", project);
        rt_json_core::to_string(&Json::Object(root)).unwrap_or_default() + "\n"
    }
}

fn shown(path: &Path) -> String {
    path.display().to_string()
}

/// The keys of the manifest, in its order, then those it leaves with their default.
fn configuration(project: &Project) -> Vec<(String, String, bool)> {
    let mut out = Vec::new();
    settings(project.manifest.root(), "", &mut out);
    let absent = DEFAULTS.iter().filter(|(key, _)| project.manifest.get(key).is_none());
    out.extend(absent.map(|(key, value)| ((*key).to_owned(), (*value).to_owned(), false)));
    out
}

fn settings(table: &Table, prefix: &str, out: &mut Vec<(String, String, bool)>) {
    for (key, item) in table.iter() {
        let name = named(&key.name);
        let path = if prefix.is_empty() { name } else { format!("{prefix}.{name}") };
        match &item.value {
            Value::Table(inner) => settings(inner, &path, out),
            value => {
                let value = if is_secret(&path) { "(hidden)".to_owned() } else { toml(value) };
                out.push((path, value, true));
            }
        }
    }
}

/// The name of a key as TOML writes it: between quotes when it has other characters than those of a bare one.
fn named(name: &str) -> String {
    let is_bare = !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'));
    if is_bare { name.to_owned() } else { quoted(name) }
}

/// A value as TOML writes it on one line.
fn toml(value: &Value) -> String {
    let list = |parts: Vec<String>| parts.join(", ");
    match value {
        Value::String(text) => quoted(text),
        Value::Integer(n) => n.to_string(),
        Value::Float(n) => format!("{n:?}"),
        Value::Boolean(on) => on.to_string(),
        Value::DateTime(date) => date.clone(),
        Value::Array(items) => format!("[{}]", list(items.iter().map(|item| toml(&item.value)).collect())),
        Value::Table(table) => {
            let pairs = table.iter().map(|(key, item)| format!("{} = {}", named(&key.name), toml(&item.value)));
            format!("{{ {} }}", list(pairs.collect()))
        }
    }
}
