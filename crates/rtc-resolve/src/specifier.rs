//! Relative specifiers (006 FR-006, FR-009): the path from the importing module's folder, the four tries of a path
//! without extension, ambiguity, case-only differences and paths that leave the root.

use rtc_syntax::ext::{ModuleKind, check_import, classify, is_javascript};
use rtc_syntax::parse::FileKind;

use crate::codes;
use crate::provider::SourceProvider;
use crate::rules::{Context, ModuleRef, ResolveError, Target, TargetKind, root_folder};

/// What a path names in a root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Lookup {
    /// A file, by its absolute path.
    File(String),
    /// A folder.
    Dir,
    /// Nothing.
    Missing,
    /// Something whose name differs only in case: the path with the names on disk.
    Case(String),
}

/// A module found in a root.
pub(crate) struct Located {
    /// Its canonical path from the root.
    pub(crate) path: String,
    /// What it is.
    pub(crate) kind: TargetKind,
}

/// Looks `rel` up under `folder` part by part, comparing names byte for byte.
pub(crate) fn lookup(provider: &dyn SourceProvider, folder: &str, rel: &str) -> Lookup {
    let (dirs, last): (Vec<&str>, &str) =
        rel.rsplit_once('/').map_or((Vec::new(), rel), |(dirs, last)| (dirs.split('/').collect(), last));
    let mut at = folder.to_owned();
    for (i, part) in dirs.iter().enumerate() {
        match entry(provider, &at, part) {
            Found::Exact(true) => at = format!("{at}/{part}"),
            Found::Exact(false) | Found::None => return Lookup::Missing,
            Found::Case(name) => {
                let mut actual = dirs.clone();
                actual[i] = &name;
                return Lookup::Case(format!("{}/{last}", actual.join("/")));
            }
        }
    }
    match entry(provider, &at, last) {
        Found::Exact(true) => Lookup::Dir,
        Found::Exact(false) => Lookup::File(format!("{at}/{last}")),
        Found::Case(name) if dirs.is_empty() => Lookup::Case(name),
        Found::Case(name) => Lookup::Case(format!("{}/{name}", dirs.join("/"))),
        Found::None => Lookup::Missing,
    }
}

/// What a folder holds under a name.
enum Found {
    /// The exact name; whether it is a folder.
    Exact(bool),
    /// A name that differs only in case.
    Case(String),
    /// Nothing.
    None,
}

/// Looks a name up in a folder.
fn entry(provider: &dyn SourceProvider, folder: &str, name: &str) -> Found {
    let entries = provider.entries(folder).unwrap_or_default();
    if let Some(entry) = entries.iter().find(|e| e.name == name) {
        return Found::Exact(entry.dir);
    }
    entries.into_iter().find(|e| e.name.eq_ignore_ascii_case(name)).map_or(Found::None, |e| Found::Case(e.name))
}

/// Rules 4 and 5: a specifier that starts with `./` or `../`.
pub(crate) fn relative(
    provider: &dyn SourceProvider,
    context: &Context,
    from: &ModuleRef,
    specifier: &str,
    json: bool,
) -> Result<Target, ResolveError> {
    let folder = root_folder(context, &from.root)?;
    let mut parts: Vec<&str> = from.path.split('/').collect();
    parts.pop();
    let parts = normalize(parts, specifier).ok_or_else(|| outside(specifier))?;
    let rel = parts.join("/");
    let kind = classify(&rel);
    let located = if kind == ModuleKind::Unsupported && !json && !is_javascript(&rel) {
        tries(provider, &folder, specifier, &rel)?
    } else {
        let kind = match check_import(&rel, json) {
            Ok(ModuleKind::Source(FileKind::Dts)) => TargetKind::Declaration,
            Ok(ModuleKind::Source(_)) => TargetKind::Source,
            Ok(ModuleKind::Json) => TargetKind::Json,
            Ok(ModuleKind::Asset) => TargetKind::Asset,
            Ok(ModuleKind::Unsupported) | Err(_) => {
                let error = check_import(&rel, json).err().map_or_else(String::new, |e| e.message);
                return Err(ResolveError::new(codes::UNSUPPORTED_EXTENSION, error));
            }
        };
        find_module(provider, &folder, specifier, &rel, kind)?
    };
    Ok(Target { root: from.root.clone(), path: located.path, kind: located.kind })
}

/// The parts of the path a relative specifier names from the parts of a folder, or `None` above the root.
fn normalize<'a>(mut parts: Vec<&'a str>, specifier: &'a str) -> Option<Vec<&'a str>> {
    for part in specifier.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    Some(parts)
}

/// The error of a path outside the root.
fn outside(specifier: &str) -> ResolveError {
    let message = format!("`{specifier}` leads outside the folder of the importing module's project or package");
    ResolveError::new(codes::OUTSIDE_PROJECT, message)
}

/// A file named exactly, checked to stay in its root after links.
pub(crate) fn find_module(
    provider: &dyn SourceProvider,
    folder: &str,
    specifier: &str,
    rel: &str,
    kind: TargetKind,
) -> Result<Located, ResolveError> {
    match lookup(provider, folder, rel) {
        Lookup::File(path) => contain(provider, folder, specifier, &path, kind),
        Lookup::Case(actual) => Err(case(specifier, &actual)),
        Lookup::Dir | Lookup::Missing => {
            Err(ResolveError::new(codes::NOT_FOUND, format!("`{specifier}`: there is no file {rel}")))
        }
    }
}

/// The error of a name that differs in case.
fn case(specifier: &str, actual: &str) -> ResolveError {
    let message = format!("`{specifier}` differs in case from the file {actual}; write the name as on disk");
    ResolveError::new(codes::CASE_MISMATCH, message)
}

/// The module at `path` if its real path, after links, is inside `folder`.
fn contain(
    provider: &dyn SourceProvider,
    folder: &str,
    specifier: &str,
    path: &str,
    kind: TargetKind,
) -> Result<Located, ResolveError> {
    let inside = provider
        .real_path(path)
        .zip(provider.real_path(folder))
        .and_then(|(target, root)| target.strip_prefix(&root).and_then(|r| r.strip_prefix('/')).map(str::to_owned));
    let path = inside.ok_or_else(|| outside(specifier))?;
    Ok(Located { path, kind })
}

/// The four tries of a path without extension (FR-006).
fn tries(provider: &dyn SourceProvider, folder: &str, specifier: &str, rel: &str) -> Result<Located, ResolveError> {
    let candidates = [format!("{rel}.ts"), format!("{rel}.tsx"), format!("{rel}/index.ts"), format!("{rel}/index.tsx")];
    let looked: Vec<(&String, Lookup)> = candidates.iter().map(|c| (c, lookup(provider, folder, c))).collect();
    let found: Vec<(&String, &String)> =
        looked.iter().filter_map(|(c, l)| if let Lookup::File(p) = l { Some((*c, p)) } else { None }).collect();
    match found.as_slice() {
        [(_, path)] => contain(provider, folder, specifier, path, TargetKind::Source),
        [] => {
            if let Some(actual) = looked.iter().find_map(|(_, l)| if let Lookup::Case(a) = l { Some(a) } else { None })
            {
                return Err(case(specifier, actual));
            }
            let tried: Vec<&str> = candidates.iter().map(String::as_str).collect();
            Err(ResolveError::new(codes::NOT_FOUND, format!("`{specifier}`: none of {} exists", tried.join(", "))))
        }
        many => {
            let names: Vec<&str> = many.iter().map(|(c, _)| c.as_str()).collect();
            let message = format!("`{specifier}` names {}; write the one you mean", names.join(" and "));
            Err(ResolveError::new(codes::AMBIGUOUS, message))
        }
    }
}
