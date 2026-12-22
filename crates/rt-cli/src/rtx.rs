//! The experimental modules of a toolchain (040 `contracts/api-rtx.md`): what the `README.md` of each says of it, and
//! the warning of a program that imports one.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use rt_names::{EXPERIMENTAL_MODULE_PREFIX, STD_MODULE_PREFIX};
use rt_toml::tree::{self, Table, Value};
use rtc_diag::{Code, Diagnostic, Edit, Span};
use rtc_resolve::graph::Graph;
use rtc_resolve::rules::Root;

/// The folder of the modules, from that of the toolchain or of the repository.
pub const FOLDER: &str = "std/rtx";
/// The line around the fields of a `README.md`.
const FENCE: &str = "+++";

/// A version by its first two numbers, which are the ones a release changes on purpose.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Release(pub u32, pub u32);

impl Release {
    /// Reads `1.2`, or the first two numbers of `1.2.3`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.splitn(3, '.');
        Some(Self(parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
    }
}

impl fmt::Display for Release {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.0, self.1)
    }
}

/// Where a module is on its way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// It may change in any version.
    Experimental,
    /// It meets its criteria, and its API stays the same until the release that makes it stable.
    Stabilizing,
    /// It is an `rt:` module since a release, and the old name leads to it.
    StableIn(Release),
    /// It leaves the toolchain in a release.
    RemovedIn(Release),
}

impl Status {
    fn parse(text: &str) -> Option<Self> {
        match text {
            "experimental" => Some(Self::Experimental),
            "stabilizing" => Some(Self::Stabilizing),
            other => {
                let release = |start: &str| Release::parse(other.strip_prefix(start)?);
                release("stable in ").map(Self::StableIn).or_else(|| release("removed in ").map(Self::RemovedIn))
            }
        }
    }
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Experimental => f.write_str("experimental"),
            Self::Stabilizing => f.write_str("stabilizing"),
            Self::StableIn(release) => write!(f, "stable in {release}"),
            Self::RemovedIn(release) => write!(f, "removed in {release}"),
        }
    }
}

/// What the `README.md` of a module says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Experimental {
    /// Its name, without `rtx:`.
    pub name: String,
    /// What it is for, in one sentence.
    pub summary: String,
    /// The number of the specification that owns it.
    pub specification: String,
    /// The day it entered.
    pub entered: String,
    /// The release it entered in.
    pub since: Release,
    /// Where it is on its way.
    pub status: Status,
}

/// Reads the `README.md` of a module.
///
/// # Errors
///
/// What it lacks.
pub fn parse(name: &str, text: &str) -> Result<Experimental, String> {
    let rest = text.strip_prefix(FENCE).ok_or("does not start with `+++`")?;
    let (fields, page) = rest.split_once(&format!("\n{FENCE}\n")).ok_or("has no second `+++`")?;
    let fields = tree::parse(fields).map_err(|errors| {
        errors.first().map_or("has fields that are not TOML".to_owned(), |error| error.message.clone())
    })?;
    let since = field(&fields, "since", |text| Release::parse(text).is_some(), "a release, as in \"1.2\"")?;
    let form = "\"experimental\", \"stabilizing\", \"stable in 1.2\" or \"removed in 1.2\"";
    let status = field(&fields, "status", |text| Status::parse(text).is_some(), form)?;
    let criteria = page.split("\n## Stabilization criteria\n").nth(1).unwrap_or_default();
    if !criteria.lines().take_while(|line| !line.starts_with('#')).any(|line| line.starts_with("- ")) {
        return Err("has no section `## Stabilization criteria` with a list".to_owned());
    }
    Ok(Experimental {
        name: name.to_owned(),
        summary: field(&fields, "summary", |text| text.ends_with('.'), "a sentence")?,
        specification: field(&fields, "specification", is_number, "the three digits of a specification")?,
        entered: field(&fields, "entered", is_day, "a day, as in \"2027-01-31\"")?,
        since: Release::parse(&since).ok_or("has no `since`")?,
        status: Status::parse(&status).ok_or("has no `status`")?,
    })
}

fn field(fields: &Table, name: &str, right: fn(&str) -> bool, form: &str) -> Result<String, String> {
    match fields.get(name).map(|item| &item.value) {
        Some(Value::String(text)) if right(text) => Ok(text.clone()),
        Some(_) => Err(format!("has a `{name}` that is not {form}")),
        None => Err(format!("has no `{name}`")),
    }
}

fn is_number(text: &str) -> bool {
    text.len() == 3 && text.bytes().all(|b| b.is_ascii_digit())
}

fn is_day(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    let number = |part: &str, length: usize| (part.len() == length).then(|| part.parse::<u32>().ok()).flatten();
    matches!(parts[..], [year, month, day] if number(year, 4).is_some()
        && number(month, 2).is_some_and(|month| (1..=12).contains(&month))
        && number(day, 2).is_some_and(|day| (1..=31).contains(&day)))
}

/// The modules in the folder of a toolchain, by name, each with what is wrong with its `README.md` when it is.
#[must_use]
pub fn all(toolchain: &Path) -> BTreeMap<String, Result<Experimental, String>> {
    let entries = std::fs::read_dir(toolchain.join(FOLDER)).into_iter().flatten().flatten();
    entries
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| Some((entry.file_name().to_str()?.to_owned(), entry.path())))
        .map(|(name, folder)| {
            let text = std::fs::read_to_string(folder.join("README.md"));
            let read = text.map_err(|error| format!("cannot be read: {error}")).and_then(|text| parse(&name, &text));
            (name, read)
        })
        .collect()
}

/// A warning for each experimental module that the program imports, at the first import outside the standard library.
#[must_use]
pub fn warnings(graph: &Graph, toolchain: &Path) -> Vec<Diagnostic> {
    let mut first: BTreeMap<&str, Span> = BTreeMap::new();
    for (file, module) in graph.modules.iter().enumerate().filter(|(_, module)| module.root != Root::Std) {
        for edge in module.imports.iter().filter(|edge| edge.target.is_some()) {
            if let Some(name) = edge.specifier.strip_prefix(EXPERIMENTAL_MODULE_PREFIX) {
                first.entry(name).or_insert(Span { file, start: edge.start, end: edge.end });
            }
        }
    }
    if first.is_empty() {
        return Vec::new();
    }
    let known = all(toolchain);
    first.into_iter().map(|(name, span)| warning(name, known.get(name), span)).collect()
}

fn warning(name: &str, known: Option<&Result<Experimental, String>>, span: Span) -> Diagnostic {
    let status = known.and_then(|read| read.as_ref().ok()).map_or(Status::Experimental, |module| module.status);
    let module = format!("`{EXPERIMENTAL_MODULE_PREFIX}{name}`");
    match status {
        Status::StableIn(release) => {
            let stable = format!("{STD_MODULE_PREFIX}{name}");
            let message = format!("{module} is `{stable}` since {release}, and the old name will stop working");
            let edits = vec![Edit { span, text: format!("\"{stable}\"") }];
            Diagnostic { edits, ..Code::ModuleRtxStable.diagnostic(message).at(span, "") }
        }
        Status::RemovedIn(release) => {
            Code::ModuleRtxExperimental.diagnostic(format!("{module} leaves rt in {release}")).at(span, "")
        }
        Status::Experimental | Status::Stabilizing => Code::ModuleRtxExperimental
            .diagnostic(format!("{module} is experimental and may change in any version"))
            .at(span, ""),
    }
}
