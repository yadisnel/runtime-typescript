//! What a registry reads of the archive that somebody uploads (061 FR-002): its files, when they are those that
//! `rt publish` packs, and what its manifest says.

use std::path::Path;

use rt_json_core::{Object, Value};
use rt_names::MANIFEST_FILE;
use rt_toml::tree::{self, Item, Table, Value as Toml};
use rtc_resolve::glob::matches;

use crate::archive::{Files, unpack};
use crate::manifest::Manifest;
use crate::name::{NAME_RULE, NO_SCOPE, is_name, parts};
use crate::publish::{INCLUDE, MADE};
use crate::range::Requirement;
use crate::wanted::{Origin, Wanted};

const README: &str = "README.md";
/// The most bytes of the readme, which goes in what the registry says of a package.
const MAX_README: usize = 512 << 10;
/// The most characters of the description, of the license and of the repository.
const MAX_LINE: usize = 300;
/// The most keywords, and the most characters of one.
const MAX_KEYWORDS: usize = 10;
const MAX_KEYWORD: usize = 40;

/// The workflow of GitHub that may publish a package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Publisher {
    /// The repository, as `org/repo`.
    pub repository: String,
    /// The name of the file of the workflow.
    pub workflow: String,
}

/// A package as its archive has it.
#[derive(Clone, Debug)]
pub struct Unpacked {
    /// Its name, with its scope.
    pub name: String,
    /// Its version.
    pub version: String,
    /// Its files.
    pub files: Files,
    /// The description, the license and the repository.
    lines: [(&'static str, String); 3],
    keywords: Vec<String>,
    rt: String,
    needs: Vec<(String, String)>,
    readme: String,
    publisher: Option<Publisher>,
}

/// The value of a path of names.
fn at<'t>(root: &'t Table, path: &[&str]) -> Option<&'t Toml> {
    let (last, folders) = path.split_last()?;
    let table = folders.iter().try_fold(root, |table, name| match &table.get(name)?.value {
        Toml::Table(table) => Some(table),
        _ => None,
    })?;
    table.get(last).map(|item| &item.value)
}

/// A key of `[package]` with a line of text; empty when it is not there.
fn line(root: &Table, key: &'static str) -> Result<(&'static str, String), String> {
    let is_line = |text: &String| text.chars().count() <= MAX_LINE && !text.chars().any(char::is_control);
    match at(root, &["package", key]) {
        None => Ok((key, String::new())),
        Some(Toml::String(text)) if is_line(text) => Ok((key, text.clone())),
        Some(_) => Err(format!("has a `package.{key}` that is not a line of at most {MAX_LINE} characters")),
    }
}

fn keywords(root: &Table) -> Result<Vec<String>, String> {
    let is_word = |text: &String| {
        (1..=MAX_KEYWORD).contains(&text.chars().count()) && text.trim() == text && !text.chars().any(char::is_control)
    };
    let word = |item: &Item| match &item.value {
        Toml::String(text) if is_word(text) => Some(text.clone()),
        _ => None,
    };
    let found = match at(root, &["package", "keywords"]) {
        None => Some(Vec::new()),
        Some(Toml::Array(items)) if items.len() <= MAX_KEYWORDS => items.iter().map(word).collect(),
        Some(_) => None,
    };
    let rule = format!("at most {MAX_KEYWORDS} words of at most {MAX_KEYWORD} characters");
    found.ok_or_else(|| format!("has `package.keywords`, which is a list of {rule}"))
}

/// Whether a text is a name of GitHub, which leads to no other folder.
fn is_part(text: &str) -> bool {
    !text.starts_with('.') && !text.is_empty() && text.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

impl Publisher {
    /// The one of `[publishing] github`, if the manifest names it.
    ///
    /// # Errors
    ///
    /// When it is not a repository and a workflow.
    pub fn of(root: &Table) -> Result<Option<Self>, String> {
        let Some(value) = at(root, &["publishing", "github"]) else { return Ok(None) };
        let text = |key: &str| match value {
            Toml::Table(table) => match &table.get(key)?.value {
                Toml::String(text) => Some(text.clone()),
                _ => None,
            },
            _ => None,
        };
        let repository = text("repository")
            .filter(|text| text.split_once('/').is_some_and(|(owner, name)| is_part(owner) && is_part(name)));
        let is_yaml = |text: &String| Path::new(text).extension().is_some_and(|end| end == "yml" || end == "yaml");
        let is_file = |text: &String| is_part(text) && is_yaml(text);
        match (repository, text("workflow").filter(is_file)) {
            (Some(repository), Some(workflow)) => Ok(Some(Self { repository, workflow })),
            _ => Err(
                "has a `publishing.github` that is not like { repository = \"org/repo\", workflow = \"release.yml\" }"
                    .to_owned(),
            ),
        }
    }
}

/// What the package needs of its registry. Those of Rust are not there: `rt` reads them in the manifest.
fn needs(manifest: &Manifest) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    for (name, Wanted { origin, requirement }) in &manifest.needs {
        match origin {
            Origin::Registry(None) => out.push((name.clone(), requirement.text.clone())),
            Origin::Crate => {}
            _ => return Err(format!("needs `{name}` from another place than its registry")),
        }
    }
    Ok(out)
}

/// Checks that the files are those that `rt publish` packs.
fn check_files(files: &Files, manifest: &Manifest) -> Result<(), String> {
    let usual = INCLUDE.map(str::to_owned);
    let include = manifest.include.as_deref().unwrap_or(&usual);
    for path in files.keys().filter(|path| *path != MANIFEST_FILE) {
        let mut folders = path.split('/');
        let is_made = folders.next().is_some_and(|first| MADE.contains(&first));
        let why = if path.split('/').any(|part| part.starts_with('.')) {
            "starts with a dot"
        } else if is_made {
            "a tool makes"
        } else if !include.iter().any(|pattern| matches(pattern, path)) {
            "`package.include` does not name"
        } else {
            continue;
        };
        return Err(format!("has the file `{path}`, which {why}"));
    }
    Ok(())
}

fn readme(files: &Files) -> Result<String, String> {
    let bytes = files.get(README).map(Vec::as_slice).unwrap_or_default();
    if bytes.len() > MAX_README {
        return Err(format!("has a `{README}` of more than 512 KiB"));
    }
    String::from_utf8(bytes.to_vec()).map_err(|_| format!("has a `{README}` that is not UTF-8"))
}

impl Unpacked {
    /// The package of an archive.
    ///
    /// # Errors
    ///
    /// Why a registry does not take it, to say after "the package".
    pub fn of(archive: &[u8]) -> Result<Self, String> {
        let files = unpack(archive)?;
        let bytes = files.get(MANIFEST_FILE).ok_or("has no `rt.toml`")?;
        let text = std::str::from_utf8(bytes).map_err(|_| "has an `rt.toml` that is not UTF-8")?;
        let root = tree::parse(text).map_err(|errors| {
            let messages: Vec<String> = errors.into_iter().map(|error| error.message).collect();
            format!("has a wrong `rt.toml`: {}", messages.join("; "))
        })?;
        let mut found = Vec::new();
        let manifest = Manifest::of(&root, text, &mut found);
        if let Some((_, why)) = found.into_iter().next() {
            return Err(format!("has a wrong `rt.toml`: {why}"));
        }
        let (name, version) = manifest.package.clone().ok_or("has no `[package]` with its `name` and its `version`")?;
        if !is_name(&name) {
            return Err(format!("is called `{name}`, and {NAME_RULE}"));
        }
        if parts(&name).0 == NO_SCOPE {
            return Err(format!("is called `{name}`, which has no scope"));
        }
        if !manifest.dev_needs.is_empty() {
            return Err("has `[dev-dependencies]`, which `rt publish` leaves out".to_owned());
        }
        check_files(&files, &manifest)?;
        if at(&root, &["package", "rt"]).is_some() && manifest.rt.is_none() {
            return Err("has a `package.rt` that is not a requirement, as \">=1.0\"".to_owned());
        }
        Ok(Self {
            name,
            version: version.to_string(),
            lines: [line(&root, "description")?, line(&root, "license")?, line(&root, "repository")?],
            keywords: keywords(&root)?,
            rt: manifest.rt.clone().unwrap_or_else(Requirement::any).text,
            needs: needs(&manifest)?,
            readme: readme(&files)?,
            publisher: Publisher::of(&root)?,
            files,
        })
    }

    /// What `rt unpack` prints.
    #[must_use]
    pub fn json(&self) -> Value {
        let texts = |list: &[(&str, &str)]| Value::Object(list.iter().copied().collect());
        let needs: Object = self.needs.iter().map(|(name, wanted)| (name.as_str(), wanted.as_str())).collect();
        let publisher = self.publisher.as_ref().map_or(Value::Null, |publisher| {
            texts(&[("repository", &publisher.repository), ("workflow", &publisher.workflow)])
        });
        let file = |(path, bytes): (&String, &Vec<u8>)| {
            let size = Value::from(bytes.len() as u64);
            Value::Object([("path", Value::from(path.as_str())), ("size", size)].into_iter().collect())
        };
        let first = [("name", self.name.as_str()), ("version", self.version.as_str())];
        let lines = self.lines.iter().map(|(key, text)| (*key, text.as_str()));
        let mut out: Object = first.into_iter().chain(lines).collect();
        out.insert("keywords", Value::Array(self.keywords.iter().map(|word| Value::from(word.as_str())).collect()));
        out.insert("rt", self.rt.as_str());
        out.insert("dependencies", Value::Object(needs));
        out.insert("readme", self.readme.as_str());
        out.insert("publisher", publisher);
        out.insert("files", Value::Array(self.files.iter().map(file).collect()));
        Value::Object(out)
    }
}
