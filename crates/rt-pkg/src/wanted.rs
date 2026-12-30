//! What a manifest asks of a dependency (`contracts/api-dependencies.md`, "dependency spec").

use std::fmt;

use rt_toml::tree::{Table, Value};

use crate::range::Requirement;

/// The commit that a git dependency asks for.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reference {
    /// The one that the repository gives first.
    Head,
    /// That of a tag.
    Tag(String),
    /// One of the repository.
    Revision(String),
    /// The last of a branch.
    Branch(String),
}

impl Reference {
    /// The key of `rt.toml` and its value.
    #[must_use]
    pub fn pair(&self) -> Option<(&'static str, &str)> {
        match self {
            Self::Head => None,
            Self::Tag(tag) => Some(("tag", tag)),
            Self::Revision(revision) => Some(("rev", revision)),
            Self::Branch(branch) => Some(("branch", branch)),
        }
    }
}

/// Where a package comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    /// A registry: the one with this name in `[registries]`, or the one of the project.
    Registry(Option<String>),
    /// A folder, from that of the manifest.
    Path(String),
    /// A repository of git.
    Git(String, Reference),
    /// The workspace: a member of it, or a version that all its members share.
    Workspace,
    /// A crate of Rust, which `rtc-ffi` resolves.
    Crate,
}

/// A dependency of a manifest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wanted {
    /// Where it comes from.
    pub origin: Origin,
    /// The versions that fit.
    pub requirement: Requirement,
}

/// The keys of a dependency written as a table.
const KEYS: [&str; 9] = ["version", "registry", "path", "git", "tag", "rev", "branch", "workspace", "crate"];

impl Wanted {
    /// What the value of a dependency asks for.
    ///
    /// # Errors
    ///
    /// What is wrong with the value, to say after the name of its key.
    pub fn of(value: &Value) -> Result<Self, String> {
        match value {
            Value::String(text) => Ok(Self { origin: Origin::Registry(None), requirement: requirement(text)? }),
            Value::Table(table) => Self::of_table(table),
            other => Err(format!("is a version or a table, and this is {}", other.kind())),
        }
    }

    fn of_table(table: &Table) -> Result<Self, String> {
        if let Some((key, _)) = table.iter().find(|(key, _)| !KEYS.contains(&key.name.as_str())) {
            return Err(format!("has no key `{}`", key.name));
        }
        let origins: Vec<&str> =
            ["path", "git", "workspace", "crate"].into_iter().filter(|key| table.get(key).is_some()).collect();
        if let [first, second, ..] = origins[..] {
            return Err(format!("has `{first}` and `{second}`, and a package comes from one place"));
        }
        let origin = match origins.first() {
            Some(&"path") => Origin::Path(text(table, "path")?.unwrap_or_default()),
            Some(&"git") => Origin::Git(text(table, "git")?.unwrap_or_default(), reference(table)?),
            Some(&"workspace") => match table.get("workspace").map(|item| &item.value) {
                Some(Value::Boolean(true)) => Origin::Workspace,
                _ => return Err("has `workspace`, which is true or is not there".to_owned()),
            },
            Some(_) => Origin::Crate,
            None => Origin::Registry(text(table, "registry")?),
        };
        let of_git = ["tag", "rev", "branch"].into_iter().find(|key| table.get(key).is_some());
        if let Some(key) = of_git.filter(|_| !matches!(origin, Origin::Git(..))) {
            return Err(format!("has `{key}` without `git`"));
        }
        if table.get("registry").is_some() && !matches!(origin, Origin::Registry(_)) {
            return Err("has `registry` and another place, and a package comes from one".to_owned());
        }
        if origin == Origin::Crate {
            if table.get("version").is_some() {
                return Err("has `version`, and that of a crate goes in `crate`".to_owned());
            }
            let asked = text(table, "crate")?.unwrap_or_default();
            // Cargo separates the comparisons with commas.
            let Requirement { range, .. } = requirement(&asked.replace(',', " "))?;
            return Ok(Self { origin, requirement: Requirement { text: asked, range } });
        }
        let version = text(table, "version")?;
        let requirement = match version {
            Some(version) => requirement(&version)?,
            None if matches!(origin, Origin::Registry(_)) => return Err("has no `version`".to_owned()),
            None => Requirement::any(),
        };
        Ok(Self { origin, requirement })
    }
}

/// The text of a key of the table.
fn text(table: &Table, key: &str) -> Result<Option<String>, String> {
    match table.get(key).map(|item| &item.value) {
        None => Ok(None),
        Some(Value::String(text)) if !text.is_empty() => Ok(Some(text.clone())),
        Some(_) => Err(format!("has `{key}`, which is a text")),
    }
}

fn requirement(text: &str) -> Result<Requirement, String> {
    Requirement::parse(text).ok_or_else(|| format!("asks for \"{text}\"; a requirement is like \"^2.1\" or \"1.4.0\""))
}

fn reference(table: &Table) -> Result<Reference, String> {
    let found = [text(table, "tag")?, text(table, "rev")?, text(table, "branch")?];
    match found {
        [None, None, None] => Ok(Reference::Head),
        [Some(tag), None, None] => Ok(Reference::Tag(tag)),
        [None, Some(revision), None] => Ok(Reference::Revision(revision)),
        [None, None, Some(branch)] => Ok(Reference::Branch(branch)),
        _ => Err("has more than one of `tag`, `rev` and `branch`".to_owned()),
    }
}

impl fmt::Display for Wanted {
    /// The dependency as `rt.toml` writes it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let quoted = crate::lock::quoted;
        let mut pairs: Vec<(&str, String)> = Vec::new();
        match &self.origin {
            Origin::Registry(None) => return f.write_str(&quoted(&self.requirement.text)),
            Origin::Registry(Some(registry)) => pairs.push(("registry", quoted(registry))),
            Origin::Path(path) => pairs.push(("path", quoted(path))),
            Origin::Git(address, reference) => {
                pairs.push(("git", quoted(address)));
                pairs.extend(reference.pair().map(|(key, value)| (key, quoted(value))));
            }
            Origin::Workspace => pairs.push(("workspace", "true".to_owned())),
            Origin::Crate => pairs.push(("crate", quoted(&self.requirement.text))),
        }
        if self.requirement != Requirement::any() && self.origin != Origin::Crate {
            pairs.insert(0, ("version", quoted(&self.requirement.text)));
        }
        let pairs: Vec<String> = pairs.into_iter().map(|(key, value)| format!("{key} = {value}")).collect();
        write!(f, "{{ {} }}", pairs.join(", "))
    }
}
