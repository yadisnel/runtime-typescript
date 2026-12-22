//! `cargo xtask api-diff` (040 FR-016): compares what the `rt:*` modules export with the last release, and requires
//! the version that semantic versioning gives the change. Experimental modules (`rtx:*`) may change in any version.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use rtc_syntax::imports::imports;
use rtc_syntax::parse::{FileKind, Parsed, parse_file};
use rtc_types::describe::{Member, Shape, shapes};
use rtc_types::{File, Linked, check_linked};

use crate::temp::TempDir;

/// What a change asks of the version.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// A program that compiled still compiles.
    Addition,
    /// A program that compiled may stop compiling.
    Break,
}

/// One difference between two releases.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Change {
    /// What it asks of the version.
    pub kind: Kind,
    /// What changed, in one sentence.
    pub text: String,
}

/// What one module shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Api {
    /// The type of each export; a name that is both a value and a type has both.
    pub exports: BTreeMap<String, Vec<String>>,
    /// The named types that its exports lead to.
    pub shapes: BTreeMap<String, Vec<Shape>>,
    /// The exports with `@deprecated` in the comment of every declaration they have.
    pub deprecated: BTreeSet<String>,
}

/// A version of rt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32, pub u32);

impl Version {
    /// Reads `1.2.3` or `v1.2.3`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.strip_prefix('v').unwrap_or(text).split('.').map(|part| part.parse().ok());
        let version = Self(parts.next()??, parts.next()??, parts.next()??);
        parts.next().is_none().then_some(version)
    }

    /// The first version that may carry a change of this kind. Before 1.0 a break asks for a minor version.
    #[must_use]
    pub const fn after(self, kind: Kind) -> Self {
        match (kind, self.0) {
            (Kind::Break, 1..) => Self(self.0 + 1, 0, 0),
            (Kind::Addition, 1..) | (Kind::Break, 0) => Self(self.0, self.1 + 1, 0),
            (Kind::Addition, 0) => Self(self.0, self.1, self.2 + 1),
        }
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// Compares the working tree with the release `tag`, or with the last one; without releases there is nothing to compare.
///
/// # Errors
///
/// A tag that git does not have, or a standard library that does not check.
pub fn check(root: &Path, tag: Option<&str>) -> Result<Vec<String>, String> {
    let tags = git(root, &["tag", "--list", "v*"])?;
    let released = tags.lines().filter_map(|tag| Some((Version::parse(tag)?, tag))).max();
    let Some((before, tag)) = tag.map_or(Ok(released), |tag| {
        Version::parse(tag).map(|version| Some((version, tag))).ok_or_else(|| format!("`{tag}` is not a version"))
    })?
    else {
        println!("api-diff: there is no release to compare with");
        return Ok(Vec::new());
    };
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).map_err(|e| format!("Cargo.toml: {e}"))?;
    let next = manifest
        .lines()
        .find_map(|line| Version::parse(line.strip_prefix("version = \"")?.strip_suffix('"')?))
        .ok_or("Cargo.toml has no version")?;
    let work = TempDir::new("api-diff")?;
    extract(root, tag, &work)?;
    Ok(findings(&library(&work.join("std"))?, &library(&root.join("std"))?, before, next))
}

/// What is wrong with giving the version `next` to what changed since `before`.
#[must_use]
pub fn findings(
    old: &BTreeMap<String, Api>,
    new: &BTreeMap<String, Api>,
    before: Version,
    next: Version,
) -> Vec<String> {
    let changes = compare(old, new);
    let mut out = Vec::new();
    if let Some(kind) = changes.iter().map(|change| change.kind).max() {
        let needed = before.after(kind);
        if next < needed {
            let asking = changes.iter().filter(|change| change.kind == kind);
            out.extend(asking.map(|change| format!("{} since {before}: it asks for version {needed}", change.text)));
        }
    }
    if before.0 > 0 {
        out.extend(removed(old, new).filter(|(module, name)| !old[*module].deprecated.contains(*name)).map(
            |(module, name)| format!("`rt:{module}` removes `{name}`, which {before} does not mark `@deprecated`"),
        ));
    }
    out
}

/// The exports that are gone, those of the modules that are gone included.
fn removed<'a>(
    old: &'a BTreeMap<String, Api>,
    new: &'a BTreeMap<String, Api>,
) -> impl Iterator<Item = (&'a String, &'a String)> {
    old.iter().flat_map(|(module, api)| {
        let kept = new.get(module).map(|api| &api.exports);
        let gone = api.exports.keys().filter(move |name| kept.is_none_or(|kept| !kept.contains_key(*name)));
        gone.map(move |name| (module, name))
    })
}

/// The differences between two standard libraries, sorted.
#[must_use]
pub fn compare(old: &BTreeMap<String, Api>, new: &BTreeMap<String, Api>) -> Vec<Change> {
    let empty = Api::default();
    let mut out = Vec::new();
    for (module, api) in new {
        if old.contains_key(module) {
            let added = api.exports.keys().filter(|name| !old[module].exports.contains_key(*name));
            let text = |name| format!("`rt:{module}` exports `{name}`, which is new");
            out.extend(added.map(|name| Change { kind: Kind::Addition, text: text(name) }));
        } else {
            out.push(Change { kind: Kind::Addition, text: format!("`rt:{module}` is new") });
        }
    }
    for (module, name) in removed(old, new) {
        out.push(Change { kind: Kind::Break, text: format!("`rt:{module}` no longer exports `{name}`") });
    }
    for (module, before) in old {
        let after = new.get(module).unwrap_or(&empty);
        for (name, ty) in &before.exports {
            if let Some(kind) = after.exports.get(name).and_then(|now| change_of_texts(ty, now)) {
                out.push(Change { kind, text: format!("the type of `{name}` of `rt:{module}` changed") });
            }
        }
        for (name, before) in &before.shapes {
            for (what, kind) in after.shapes.get(name).into_iter().flat_map(|now| change_of_shapes(before, now)) {
                out.push(Change { kind, text: format!("{what} of `{name}` in `rt:{module}` changed") });
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// What changed between the types with one name: which part, and what it asks.
fn change_of_shapes(old: &[Shape], new: &[Shape]) -> Vec<(String, Kind)> {
    if old == new {
        return Vec::new();
    }
    let ([old], [new]) = (old, new) else { return vec![("the structure".to_owned(), Kind::Break)] };
    let names: BTreeSet<&str> = old.members.iter().chain(&new.members).map(|m| m.name.as_str()).collect();
    let mut out = Vec::new();
    for name in names {
        fn of<'a>(shape: &'a Shape, name: &str) -> Vec<&'a Member> {
            shape.members.iter().filter(|m| m.name == name && !m.hidden).collect()
        }
        let (before, after) = (of(old, name), of(new, name));
        let kind = if before.is_empty() && !after.is_empty() {
            // A program writes values of an interface, so a member it must have is one those values lack.
            let free = new.class || after.iter().all(|m| m.optional);
            Some(if free { Kind::Addition } else { Kind::Break })
        } else {
            change_of_members(&before, &after)
        };
        let what = if name.is_empty() { "the definition".to_owned() } else { format!("the member `{name}`") };
        out.extend(kind.map(|kind| (what, kind)));
    }
    out
}

fn change_of_members(old: &[&Member], new: &[&Member]) -> Option<Kind> {
    if old == new {
        return None;
    }
    let writable = |now: &Member, before: &Member| !now.readonly || before.readonly;
    let flags = old.len() == new.len()
        && old.iter().zip(new).all(|(before, now)| before.optional == now.optional && writable(now, before));
    let texts = |all: &[&Member]| all.iter().map(|m| m.ty.clone()).collect::<Vec<_>>();
    if !flags {
        return Some(Kind::Break);
    }
    // With the same types what is left is a member that is no longer readonly.
    Some(change_of_texts(&texts(old), &texts(new)).unwrap_or(Kind::Addition))
}

fn change_of_texts(old: &[String], new: &[String]) -> Option<Kind> {
    if old == new {
        return None;
    }
    let grows = old.len() == new.len() && old.iter().zip(new).all(|(old, new)| old == new || accepts_more(old, new));
    Some(if grows { Kind::Addition } else { Kind::Break })
}

/// Whether the signature `new` is `old` with more optional parameters at its end.
fn accepts_more(old: &str, new: &str) -> bool {
    let (Some((before, old_rest)), Some((after, new_rest))) = (parameters(old), parameters(new)) else {
        return false;
    };
    old_rest == new_rest
        && after.starts_with(&before)
        && after[before.len()..].iter().all(|added| {
            let name = added.split(':').next().unwrap_or_default();
            name.ends_with('?') || name.starts_with("...")
        })
}

/// The parameters of a signature and the text after them, `=>` included; what comes before them, the type parameters,
/// goes with that text.
fn parameters(text: &str) -> Option<(Vec<&str>, (&str, &str))> {
    let open = if text.starts_with('<') { text.find(">(")? + 1 } else { 0 };
    let inside = text[open..].strip_prefix('(')?;
    let (mut depth, mut quoted, mut start) = (0_u32, false, 0);
    let mut out = Vec::new();
    let mut before = ' ';
    for (at, c) in inside.char_indices() {
        match c {
            '"' if before != '\\' => quoted = !quoted,
            _ if quoted => {}
            ')' if depth == 0 => {
                out.extend(Some(inside[start..at].trim()).filter(|last| !last.is_empty()));
                return Some((out, (&text[..open], &inside[at + 1..])));
            }
            ',' if depth == 0 => {
                out.push(inside[start..at].trim());
                start = at + 1;
            }
            '(' | '[' | '{' | '<' => depth += 1,
            '>' if before == '=' => {}
            ')' | ']' | '}' | '>' => depth = depth.saturating_sub(1),
            _ => {}
        }
        before = c;
    }
    None
}

/// What each module of a `std` folder shows, by its name without `rt:`: `std/<m>/mod.ts` is `m`, and `std/<m>/<sub>.ts`
/// is `m/sub`.
///
/// # Errors
///
/// A module that cannot be read or does not check.
pub fn library(std: &Path) -> Result<BTreeMap<String, Api>, String> {
    let mut files = Vec::new();
    source_files(std, Path::new(""), &mut files)?;
    let names: Vec<String> = files.iter().map(|(path, _)| format!("rt:{path}")).collect();
    let parsed: Vec<Parsed> = files.iter().map(|(_, text)| parse_file(text.as_bytes(), FileKind::Ts)).collect();
    let place: HashMap<&str, usize> = files.iter().enumerate().map(|(i, (path, _))| (path.as_str(), i)).collect();
    let mut deprecated: Vec<Deprecated> = Vec::new();
    let mut program = Vec::new();
    for (((path, text), name), parsed) in files.iter().zip(&names).zip(parsed) {
        let module = parsed.program.as_ref().ok_or_else(|| format!("std/{path} does not parse"))?;
        deprecated.push(marked(&parsed, text));
        let to = |specifier: String| Some((specifier.clone(), *place.get(target(path, &specifier).as_str())?));
        let links = imports(module).into_iter().filter_map(|import| to(import.specifier)).collect();
        program.push(Linked { file: File { name, text }, module: parsed.program, imports: links });
    }
    let checked = check_linked(program, rt_project::templates::RT_ENV);
    if let Some(error) = checked.diagnostics.first() {
        return Err(format!("std/{} does not check: {}", files[error.file].0, error.message));
    }
    let types = &checked.program.types;
    let mut out = BTreeMap::new();
    for module in &checked.program.modules {
        let path = &files[module.file].0;
        let mut api = Api::default();
        for (name, ty) in module.exports.iter().chain(&module.exported_types) {
            api.exports.entry(name.clone()).or_default().push(types.display(*ty));
        }
        api.exports.values_mut().for_each(Vec::dedup);
        for shape in shapes(&checked.program, module.exports.iter().chain(&module.exported_types).map(|(_, ty)| *ty)) {
            api.shapes.entry(shape.name.clone()).or_default().push(shape);
        }
        let folder = path.split('/').next().unwrap_or_default();
        let near = files.iter().zip(&deprecated).filter(|((path, _), _)| path.split('/').next() == Some(folder));
        let near: Vec<&Deprecated> = near.map(|(_, marks)| marks).collect();
        api.deprecated = api.exports.keys().filter(|name| is_marked(&near, name)).cloned().collect();
        let name = path.strip_suffix("/mod.ts").or_else(|| path.strip_suffix(".ts")).unwrap_or(path);
        out.insert(name.to_owned(), api);
    }
    Ok(out)
}

/// The exported declarations of a file: each name, and whether its comment has `@deprecated`.
type Deprecated = Vec<(String, bool)>;

fn is_marked(files: &[&Deprecated], name: &str) -> bool {
    let mut of_name = files.iter().flat_map(|marks| marks.iter()).filter(|(declared, _)| declared == name).peekable();
    of_name.peek().is_some() && of_name.all(|(_, marked)| *marked)
}

/// Reads the exported declarations from the text, which the comment stands right before.
fn marked(parsed: &Parsed, text: &str) -> Deprecated {
    let mut out = Vec::new();
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let start = at;
        at += line.len();
        let Some(rest) = line.strip_prefix("export ").filter(|rest| !rest.starts_with(['{', '*'])) else { continue };
        let mut words = rest.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$')).filter(|w| !w.is_empty());
        let keywords =
            ["declare", "abstract", "async", "const", "let", "function", "class", "interface", "type", "enum"];
        let Some(name) = words.find(|word| !keywords.contains(word)) else { continue };
        let above = parsed.comments.iter().rfind(|comment| comment.end as usize <= start);
        let is_marked = above.is_some_and(|comment| {
            comment.block && comment.text.contains("@deprecated") && text[comment.end as usize..start].trim().is_empty()
        });
        out.push((name.to_owned(), is_marked));
    }
    out
}

fn is_source(path: &str) -> bool {
    Path::new(path).extension().is_some_and(|extension| extension == "ts")
}

/// The path in `std` that `specifier` names from the file `from`.
fn target(from: &str, specifier: &str) -> String {
    if let Some(name) = specifier.strip_prefix("rt:") {
        return if name.contains('/') { format!("{name}.ts") } else { format!("{name}/mod.ts") };
    }
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in specifier.split('/').filter(|part| *part != ".") {
        if part == ".." {
            parts.pop();
        } else {
            parts.push(part);
        }
    }
    let path = parts.join("/");
    if is_source(&path) { path } else { format!("{path}.ts") }
}

/// The modules under a folder by their path, sorted: neither the experimental ones nor the tests.
fn source_files(folder: &Path, inside: &Path, out: &mut Vec<(String, String)>) -> Result<(), String> {
    let mut entries: Vec<PathBuf> =
        std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()).collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let inner = inside.join(&name);
        if path.is_dir() {
            let experimental = inside.as_os_str().is_empty() && name == "rtx";
            if !experimental && name != "tests" {
                source_files(&path, &inner, out)?;
            }
        } else if is_source(&name) && !name.ends_with(".test.ts") {
            let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            out.push((inner.to_string_lossy().into_owned(), text));
        }
    }
    Ok(())
}

fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git").arg("-C").arg(root).args(args).stderr(Stdio::null()).output();
    let output = output.map_err(|error| format!("git: {error}"))?;
    if !output.status.success() {
        return Err(format!("`git {}` failed", args.join(" ")));
    }
    String::from_utf8(output.stdout).map_err(|error| format!("git: {error}"))
}

/// Writes the `std` of a release in `folder`.
fn extract(root: &Path, tag: &str, folder: &Path) -> Result<(), String> {
    let archive = folder.join("std.tar");
    let out = archive.display().to_string();
    git(root, &["archive", "-o", &out, tag, "std"])?;
    let status = Command::new("tar").arg("-xf").arg(&archive).arg("-C").arg(folder).status();
    if status.map_err(|error| format!("tar: {error}"))?.success() { Ok(()) } else { Err("tar failed".to_owned()) }
}
