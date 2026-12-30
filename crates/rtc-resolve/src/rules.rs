//! The rules of `contracts/resolution.md`, in their order (006 FR-005, FR-008): `rt:`, `rtx:`, `crate:`, relative
//! assets, other relative specifiers, packages of `rt.toml`, and every other scheme.

use std::collections::{BTreeMap, BTreeSet};

use rtc_diag::explain::nearest;

use crate::codes;
use crate::provider::SourceProvider;
use crate::specifier::{Located, Lookup, find_module, lookup, relative};

/// What the driver knows of the build (006 data model, "Resolution context").
#[derive(Clone, Debug, Default)]
pub struct Context {
    /// The project's folder.
    pub project: String,
    /// The toolchain's folder, holding `std/`.
    pub toolchain: String,
    /// The modules that an application imports without a word, for what its settings ask for (053).
    pub of_application: Vec<&'static str>,
    /// `[features] rtx`.
    pub rtx: bool,
    /// The packages by name: the dependencies of `rt.toml` and what they need (059).
    pub dependencies: BTreeMap<String, Dependency>,
    /// The packages that only a dependency names in its `rt.toml`, which the project does not import (059 FR-012).
    pub hidden: BTreeSet<String>,
    /// The packages that a manifest names and that nobody has downloaded.
    pub missing: BTreeSet<String>,
    /// The crates of `rt.toml`.
    pub crates: BTreeSet<String>,
}

/// A package that is not the project.
#[derive(Clone, Debug, Default)]
pub struct Dependency {
    /// Its folder.
    pub folder: String,
    /// `package.exports`: `.` and `./<path>` to a file of the folder; empty means `"." = "src/mod.ts"`.
    pub exports: BTreeMap<String, String>,
    /// The packages that its own `rt.toml` names.
    pub needs: BTreeSet<String>,
}

/// The root a module belongs to.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Root {
    /// The project.
    Project,
    /// The toolchain's `std/`.
    Std,
    /// A dependency, by its name in `rt.toml`.
    Dependency(String),
}

/// A module: its root and its path in that root.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModuleRef {
    /// Its root.
    pub root: Root,
    /// Its path from the root, with `/`.
    pub path: String,
}

/// What a module is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TargetKind {
    /// TypeScript source.
    Source,
    /// An asset of 045.
    Asset,
    /// A JSON module.
    Json,
    /// A declaration file.
    Declaration,
}

/// Where an import leads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    /// The root of the module.
    pub root: Root,
    /// Its canonical path from the root.
    pub path: String,
    /// What it is.
    pub kind: TargetKind,
}

/// Why an import does not resolve.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolveError {
    /// A code of [`codes`].
    pub code: &'static str,
    /// What is wrong.
    pub message: String,
    /// The fix, when there is one.
    pub rewrite: Option<String>,
}

impl ResolveError {
    pub(crate) fn new(code: &'static str, message: String) -> Self {
        Self { code, message, rewrite: None }
    }
}

/// The schemes of rt's own modules.
const RT: &str = "rt:";
const RTX: &str = "rtx:";
const CRATE: &str = "crate:";
const C: &str = "c:";

/// The file that a module is.
const MODULE: &str = "mod.ts";
/// The files of a module that are not submodules: the module itself and its declarations of native functions.
const NOT_SUBMODULES: [&str; 2] = [MODULE, "native.ts"];

/// Resolves `specifier`, imported by `from`; `json` says whether the import carries `with { type: "json" }`.
///
/// # Errors
///
/// The diagnostic of the first rule that matches and fails.
pub fn resolve(
    provider: &dyn SourceProvider,
    context: &Context,
    from: &ModuleRef,
    specifier: &str,
    json: bool,
) -> Result<Target, ResolveError> {
    if let Some(name) = specifier.strip_prefix(RT) {
        return std_module(provider, context, name, false);
    }
    if let Some(name) = specifier.strip_prefix(RTX) {
        if !context.rtx {
            let message = format!("`{specifier}` is experimental: set `[features] rtx = true` in rt.toml to use it");
            return Err(ResolveError::new(codes::RTX_DISABLED, message));
        }
        return std_module(provider, context, name, true);
    }
    if let Some(name) = specifier.strip_prefix(CRATE) {
        return crate_module(provider, context, name);
    }
    if let Some(name) = specifier.strip_prefix(C) {
        let undeclared = format!("`c:{name}` is in no `.d.ts` file of `native/` that `rt check` has read");
        return written(provider, context, format!(".rt/types/c/{name}.ts"))
            .ok_or_else(|| ResolveError::new(codes::NOT_DECLARED, undeclared));
    }
    if specifier.starts_with("./") || specifier.starts_with("../") {
        return relative(provider, context, from, specifier, json);
    }
    if specifier.contains(':') {
        let message =
            format!("`{specifier}` uses a scheme rt does not resolve: import `rt:*` modules or packages of rt.toml");
        return Err(ResolveError::new(codes::UNSUPPORTED_SCHEME, message));
    }
    package(provider, context, &from.root, specifier)
}

/// The folder of a root.
///
/// # Errors
///
/// When it is a package that `rt.toml` does not have.
pub fn root_folder(context: &Context, root: &Root) -> Result<String, ResolveError> {
    match root {
        Root::Project => Ok(context.project.clone()),
        Root::Std => Ok(format!("{}/std", context.toolchain)),
        Root::Dependency(name) => {
            context.dependencies.get(name).map(|d| d.folder.clone()).ok_or_else(|| {
                ResolveError::new(codes::NOT_DECLARED, format!("`{name}` is not a dependency of rt.toml"))
            })
        }
    }
}

/// Rules 1 and 2: `rt:<m>`, `rt:<m>/<sub>` and `rtx:<m>`. When the project is the library itself, they are its own modules:
/// a second copy of a module would have other classes.
fn std_module(provider: &dyn SourceProvider, context: &Context, name: &str, rtx: bool) -> Result<Target, ResolveError> {
    let std = format!("{}/std", context.toolchain);
    let (scheme, base) = if rtx { (RTX, format!("{std}/rtx")) } else { (RT, std.clone()) };
    let (module, sub) = name.split_once('/').map_or((name, None), |(m, s)| (m, Some(s)));
    // `lang` and `web` have no such file: they are what the names without an import come from.
    let is_module = |name: &str| matches!(lookup(provider, &base, &format!("{name}/{MODULE}")), Lookup::File(_));
    let modules = list(provider, &base, |entry| entry.dir && is_module(&entry.name));
    if module.is_empty() || !modules.iter().any(|m| m == module) {
        let known =
            if modules.is_empty() { "there are none".to_owned() } else { format!("there are {}", modules.join(", ")) };
        let message = format!("`{scheme}{name}` is not a module of the toolchain; {known}");
        return Err(ResolveError::new(codes::UNKNOWN_STD, message));
    }
    let prefix = if rtx { "rtx/" } else { "" };
    let path = match sub {
        None => format!("{prefix}{module}/{MODULE}"),
        Some(sub) => {
            let folder = format!("{base}/{module}");
            let files = list(provider, &folder, |entry| !entry.dir && !NOT_SUBMODULES.contains(&&*entry.name));
            let subs: Vec<String> = files.iter().filter_map(|s| s.strip_suffix(".ts")).map(str::to_owned).collect();
            if rtx || !subs.iter().any(|s| s == sub) {
                let message =
                    format!("`{scheme}{name}` is not a submodule of `{scheme}{module}`; there are {}", subs.join(", "));
                return Err(ResolveError::new(codes::UNKNOWN_STD, message));
            }
            format!("{module}/{sub}.ts")
        }
    };
    match lookup(provider, &std, &path) {
        Lookup::File(_) => {
            let root = if context.project == std { Root::Project } else { Root::Std };
            Ok(Target { root, path, kind: TargetKind::Source })
        }
        _ => Err(ResolveError::new(codes::UNKNOWN_STD, format!("`{scheme}{name}` has no `{path}` in the toolchain"))),
    }
}

/// The names of the entries of a folder that `keep` accepts, sorted.
fn list(provider: &dyn SourceProvider, folder: &str, keep: impl Fn(&crate::provider::Entry) -> bool) -> Vec<String> {
    let mut names: Vec<String> =
        provider.entries(folder).unwrap_or_default().into_iter().filter(keep).map(|e| e.name).collect();
    names.sort();
    names
}

/// Rule 3: `crate:<name>`; [`written`] has `c:<name>`.
fn crate_module(provider: &dyn SourceProvider, context: &Context, name: &str) -> Result<Target, ResolveError> {
    if !context.crates.contains(name) {
        let mut error = ResolveError::new(codes::NOT_DECLARED, format!("`crate:{name}` is not a crate of rt.toml"));
        error.rewrite = Some(format!("rt add --crate {name}"));
        return Err(error);
    }
    let path = format!(".rt/types/crate/{name}.ts");
    let missing = format!("`crate:{name}` is not built yet: `rt check` writes {path}");
    written(provider, context, path).ok_or_else(|| ResolveError::new(codes::NOT_FOUND, missing))
}

/// A module that rt writes in the project from its native code (060).
fn written(provider: &dyn SourceProvider, context: &Context, path: String) -> Option<Target> {
    let is_there = matches!(lookup(provider, &context.project, &path), Lookup::File(_));
    is_there.then_some(Target { root: Root::Project, path, kind: TargetKind::Source })
}

/// The package that a module names, which its own `rt.toml` has to name too (059 FR-012).
fn declared<'c>(context: &'c Context, from: &Root, name: &str) -> Result<&'c Dependency, ResolveError> {
    let (is_named, whose) = match from {
        Root::Project | Root::Std => (!context.hidden.contains(name), "rt.toml".to_owned()),
        Root::Dependency(own) => {
            let is_named = context.dependencies.get(own).is_some_and(|own| own.needs.contains(name));
            (is_named, format!("the rt.toml of `{own}`"))
        }
    };
    if is_named && context.missing.contains(name) {
        let message = format!("`{name}` is in {whose}, and this machine does not have it: `rt check` downloads it");
        return Err(ResolveError::new(codes::NOT_FOUND, message));
    }
    context.dependencies.get(name).filter(|_| is_named).ok_or_else(|| {
        let mut message = format!("`{name}` is not a dependency of {whose}");
        if let Some(note) = crate::npm::note(name) {
            message = format!("{message}; {note}");
        }
        let mut error = ResolveError::new(codes::NOT_DECLARED, message);
        error.rewrite = Some(format!("rt add {name}"));
        error
    })
}

/// The error of a path that a package does not export.
fn not_exported(specifier: &str, name: &str, key: &str, exports: &BTreeMap<String, String>) -> ResolveError {
    let keys: Vec<String> = exports.keys().map(|key| format!("`{key}`")).collect();
    let near = nearest(key, exports.keys().map(String::as_str)).map(|near| near.replacen('.', name, 1));
    let hint = near.map(|near| format!("; did you mean `{near}`?")).unwrap_or_default();
    let message = format!("`{specifier}` is not an export of `{name}`, which exports {}{hint}", keys.join(", "));
    ResolveError::new(codes::NOT_EXPORTED, message)
}

/// Rule 6: a package of `rt.toml`, `<pkg>[/<path>]` or `@scope/pkg[/<path>]`.
fn package(
    provider: &dyn SourceProvider,
    context: &Context,
    from: &Root,
    specifier: &str,
) -> Result<Target, ResolveError> {
    let parts: Vec<&str> = specifier.split('/').collect();
    let scoped = specifier.starts_with('@');
    let take = if scoped { 2 } else { 1 };
    if parts.len() < take || parts[..take].iter().any(|p| p.is_empty() || *p == "@") {
        let message = format!("`{specifier}` is not a relative path, a package of rt.toml or an `rt:` module");
        return Err(ResolveError::new(codes::NOT_FOUND, message));
    }
    let name = parts[..take].join("/");
    let dependency = declared(context, from, &name)?;
    let key = if parts.len() == take { ".".to_owned() } else { format!("./{}", parts[take..].join("/")) };
    let default = BTreeMap::from([(".".to_owned(), "src/mod.ts".to_owned())]);
    let exports = if dependency.exports.is_empty() { &default } else { &dependency.exports };
    let file = exports.get(&key).ok_or_else(|| not_exported(specifier, &name, &key, exports))?;
    // A package that needs the project gets the project, and not a second copy of its modules.
    let root = if dependency.folder == context.project { Root::Project } else { Root::Dependency(name) };
    let file = file.trim_start_matches("./");
    let kind = if file.ends_with(".d.ts") { TargetKind::Declaration } else { TargetKind::Source };
    find_module(provider, &dependency.folder, specifier, file, kind).map(|Located { path, kind }| Target {
        root,
        path,
        kind,
    })
}
