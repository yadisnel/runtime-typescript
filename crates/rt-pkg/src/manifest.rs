//! What the resolver reads of a manifest: the package, what it needs, the workspace and the registries. `rt-project`
//! checks the whole file against its schema.

use std::collections::BTreeMap;
use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};

use rt_names::{DEFAULT_REGISTRY, MANIFEST_FILE};
use rt_toml::tree::{self, Item, Table, Value};
use rtc_diag::{Code, Diagnostic, Report, Source, Span};
use rtc_resolve::boundaries::Rule;

use crate::boundaries::{self, Boundaries};
use crate::name::{CRATE_NAME_RULE, NAME_RULE, is_crate_name, is_name};
use crate::range::Requirement;
use crate::trouble::Trouble;
use crate::version::Version;
use crate::wanted::Wanted;

/// The key of `[dependencies]` that is not a package.
pub const POLICY: &str = "policy";

/// What a manifest says of its workspace.
#[derive(Clone, Debug, Default)]
pub struct WorkspaceTable {
    /// The patterns of the folders of the members.
    pub members: Vec<String>,
    /// Those of the folders that are not.
    pub exclude: Vec<String>,
    /// The members that a command takes when nobody says which.
    pub default_members: Vec<String>,
    /// The versions that the members share.
    pub dependencies: Vec<(String, Wanted)>,
    /// The rules between the members.
    pub rules: Vec<Rule>,
    /// Whether the members may import each other.
    pub allows_cycles: bool,
}

/// What a manifest says.
#[derive(Clone, Debug, Default)]
pub struct Manifest {
    /// The name and the version of the package; the root of a workspace may have none.
    pub package: Option<(String, Version)>,
    /// The versions of rt it works with.
    pub rt: Option<Requirement>,
    /// The patterns of the files that it publishes, when it says them.
    pub include: Option<Vec<String>>,
    /// What the package needs.
    pub needs: Vec<(String, Wanted)>,
    /// What it needs for its tests too.
    pub dev_needs: Vec<(String, Wanted)>,
    /// The workspace, in its root.
    pub workspace: Option<WorkspaceTable>,
    /// The addresses of the registries, by their names.
    pub registries: BTreeMap<String, String>,
    /// The folder of the packages of `rt vendor`.
    pub vendor: Option<String>,
    /// Whether every package has to have a verified provenance.
    pub requires_provenance: bool,
    /// The layers of the package, with their rules.
    pub boundaries: Boundaries,
}

/// A manifest and its folder.
#[derive(Clone, Debug)]
pub struct Local {
    /// The folder, after links.
    pub folder: PathBuf,
    /// The manifest.
    pub manifest: Manifest,
}

/// The place of something wrong in a manifest, and what.
pub type Wrong = (Range<usize>, String);

fn table<'t>(root: &'t Table, name: &str) -> Option<&'t Table> {
    match &root.get(name)?.value {
        Value::Table(table) => Some(table),
        _ => None,
    }
}

fn text(table: Option<&Table>, name: &str) -> Option<String> {
    match &table?.get(name)?.value {
        Value::String(text) => Some(text.clone()),
        _ => None,
    }
}

fn texts(table: &Table, name: &str) -> Vec<String> {
    let text = |item: &Item| if let Value::String(text) = &item.value { Some(text.clone()) } else { None };
    match table.get(name).map(|item| &item.value) {
        Some(Value::Array(items)) => items.iter().filter_map(text).collect(),
        _ => Vec::new(),
    }
}

/// The dependencies of a table.
fn needs(root: &Table, name: &str, found: &mut Vec<Wrong>) -> Vec<(String, Wanted)> {
    let mut out = Vec::new();
    for (key, item) in table(root, name).into_iter().flat_map(Table::iter).filter(|(key, _)| key.name != POLICY) {
        let is_crate = matches!(&item.value, Value::Table(table) if table.get("crate").is_some());
        if is_crate && !is_crate_name(&key.name) {
            found.push((key.span.clone(), format!("`{}` cannot name a crate; {CRATE_NAME_RULE}", key.name)));
            continue;
        }
        if !is_crate && !is_name(&key.name) {
            found.push((key.span.clone(), format!("`{}` cannot name a package; {NAME_RULE}", key.name)));
            continue;
        }
        match Wanted::of(&item.value) {
            Ok(wanted) => out.push((key.name.clone(), wanted)),
            Err(why) => found.push((item.span.clone(), format!("`{}` {why}", key.name))),
        }
    }
    out
}

/// The name and the version of `[package]`.
fn package(root: &Table, found: &mut Vec<Wrong>) -> Option<(String, Version)> {
    let table = table(root, "package");
    let (name, version) = (text(table, "name")?, text(table, "version")?);
    let parsed = Version::parse(&version);
    if parsed.is_none() {
        let span = root.get("package").map_or(0..0, |item| item.span.clone());
        found.push((span, format!("`package.version` is \"{version}\"; a version has three numbers, as in \"1.0.0\"")));
    }
    Some((name, parsed?))
}

fn is_true(item: &Item) -> bool {
    matches!(item.value, Value::Boolean(true))
}

impl Manifest {
    /// Reads a manifest whose diagnostics call it `path`.
    ///
    /// # Errors
    ///
    /// What is wrong with it.
    pub fn parse(text: &str, path: &str) -> Result<Self, Trouble> {
        let mut found: Vec<Wrong> = Vec::new();
        let manifest = match tree::parse(text) {
            Ok(root) => Self::of(&root, text, &mut found),
            Err(errors) => {
                found.extend(errors.into_iter().map(|error| (error.span, error.message)));
                Self::default()
            }
        };
        if found.is_empty() {
            return Ok(manifest);
        }
        let offset = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        let place = |(span, message): Wrong| -> Diagnostic {
            let span = Span { file: 0, start: offset(span.start), end: offset(span.end) };
            Diagnostic { help: None, ..Code::ProjectManifest.diagnostic(message).at(span, "") }
        };
        let report = Report::new(found.into_iter().map(place).collect());
        Err(Trouble::Wrong(report, vec![Source::project(path, text)]))
    }

    /// What the table of a manifest with this text says, with what is wrong added to `found`.
    pub fn of(root: &Table, source: &str, found: &mut Vec<Wrong>) -> Self {
        let workspace = table(root, "workspace").map(|table| WorkspaceTable {
            members: texts(table, "members"),
            exclude: texts(table, "exclude"),
            default_members: texts(table, "default-members"),
            dependencies: needs(table, "dependencies", found),
            rules: boundaries::of_workspace(table.get("boundaries"), source, found),
            allows_cycles: table.get("allow_cycles").is_some_and(is_true),
        });
        let registries = table(root, "registries").into_iter().flat_map(Table::iter);
        let address = |item: &Item| if let Value::String(text) = &item.value { Some(text.clone()) } else { None };
        let policy = table(root, "dependencies").and_then(|table| self::table(table, POLICY));
        let (needs, dev_needs) = (needs(root, "dependencies", found), needs(root, "dev-dependencies", found));
        let names: Vec<&str> = needs.iter().chain(&dev_needs).map(|(name, _)| name.as_str()).collect();
        Self {
            boundaries: boundaries::of_package(root.get("boundaries"), source, &names, found),
            package: package(root, found),
            rt: text(table(root, "package"), "rt").and_then(|text| Requirement::parse(&text)),
            include: table(root, "package")
                .filter(|table| table.get("include").is_some())
                .map(|table| texts(table, "include")),
            needs,
            dev_needs,
            workspace,
            registries: registries.filter_map(|(key, item)| Some((key.name.clone(), address(item)?))).collect(),
            vendor: text(policy, "vendor"),
            requires_provenance: policy.and_then(|policy| policy.get("require_provenance")).is_some_and(is_true),
        }
    }

    /// The address of a registry: that of a name, or the one of the project.
    #[must_use]
    pub fn registry(&self, name: Option<&str>) -> Option<&str> {
        let found = self.registries.get(name.unwrap_or("default")).map(String::as_str);
        if name.is_none() { found.or(Some(DEFAULT_REGISTRY)) } else { found }
    }
}

impl Local {
    /// The manifest of a folder.
    ///
    /// # Errors
    ///
    /// When it cannot be read or is wrong.
    pub fn read(folder: &Path) -> Result<Self, Trouble> {
        let path = folder.join(MANIFEST_FILE);
        let missing = |error: std::io::Error| Trouble::Missing(format!("cannot read `{}`: {error}", path.display()));
        let text = fs::read_to_string(&path).map_err(missing)?;
        let folder = folder.canonicalize().map_err(missing)?;
        Ok(Self { folder, manifest: Manifest::parse(&text, &path.display().to_string())? })
    }

    /// The name of the package; empty for a workspace without one.
    #[must_use]
    pub fn name(&self) -> &str {
        self.manifest.package.as_ref().map_or("", |(name, _)| name)
    }
}
