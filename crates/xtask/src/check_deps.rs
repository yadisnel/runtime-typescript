//! `cargo xtask check-deps` (001 FR-008): the workspace has no third-party packages, copied and imported code is
//! inventoried and licensed as D-046 allows, pure crates do no I/O, and no product path refers to npm.

use std::fmt;
use std::path::{Path, PathBuf};

use crate::{manifest, origin_doc, sha256};

/// License identifiers that D-046 allows for copied and imported crates.
pub const ALLOWED_LICENSES: &[&str] = &[
    "MIT",
    "Apache-2.0",
    "LLVM-exception",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    "Zlib",
    "CC0-1.0",
    "Unicode-3.0",
    "CDLA-Permissive-2.0",
    "LicenseRef-public-domain",
];

/// Standard library paths a crate declared without I/O must not use.
pub const IO_PATHS: &[&str] = &["std::fs", "std::net", "std::process", "std::thread", "std::time::SystemTime"];

/// Crates allowed to use `unsafe` (constitution, Engineering standards); every other crate forbids it at its root.
pub const UNSAFE_ALLOWED: &[&str] = &["rt-engine", "rt-gc", "rt-abi", "rt-start", "rtc-codegen-harness"];

/// Crates that may use `unsafe` in some folders or files of their sources only (D-067, D-070, D-076 to D-078, D-082, D-083,
/// D-092), with a row for each path.
pub const UNSAFE_MODULES: &[(&str, &str)] = &[
    ("rt-avif", "src/rav1e"),
    ("rt-blake3", "src/arch"),
    ("rt-crypto", "src/arch"),
    ("rt-export-syn", "src/proc_macro2/fallback.rs"),
    ("rt-export-syn", "src/proc_macro2/mod.rs"),
    ("rt-export-syn", "src/proc_macro2/wrapper.rs"),
    ("rt-export-syn", "src/syn/buffer.rs"),
    ("rt-export-syn", "src/syn/discouraged.rs"),
    ("rt-export-syn", "src/syn/parse.rs"),
    ("rt-export-syn", "src/syn/thread.rs"),
    ("rt-export-syn", "src/syn/token.rs"),
    ("rt-export-syn", "src/unicode_ident/mod.rs"),
    ("rt-hash", "src/arch"),
    ("rt-native", "src/shim"),
    ("rt-random", "src/sys.rs"),
    ("rt-sqlite", "src/ffi.rs"),
    ("rt-std-bytes", "src/shared.rs"),
    ("rt-std-encoding", "src/arch"),
    ("rt-std-json", "src/arch"),
    ("rtc-llvm-sys", "src/ffi"),
];

/// Packages that take part only in the build of a native crate (D-083), with the only ones that may depend on them.
pub const NATIVE_ONLY: &[(&str, &[&str])] =
    &[("rt", &["rt-export"]), ("rt-export", &["rt"]), ("rt-export-syn", &["rt-export"])];

/// The crate whose code runs in the Rust compiler and is linked into no program (D-083).
const MACRO: &str = "rt-export";

/// The package of the system tests (065).
const SYSTEM_TESTS: &str = "e2e";

/// Directories that hold the product, where npm must not appear.
pub const PRODUCT_DIRS: &[&str] = &["crates", "std", "registry", "examples", "editors", "e2e"];

/// The extension of VS Code, which the editor reads as a package of npm (D-033).
pub const EXTENSION_DIR: &str = "editors/vscode";

const NPM_FILES: &[&str] = &["package.json", "package-lock.json", "yarn.lock", "pnpm-lock.yaml", "bun.lockb"];
const SCRIPT_EXTENSIONS: &[&str] = &["ts", "tsx", "mts", "js", "mjs", "cjs"];

/// One problem found by the check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Finding {
    /// A package of `Cargo.lock` comes from outside the workspace.
    ForeignPackage(String),
    /// `crates/rt-engine` declares a dependency.
    EngineDependency,
    /// A file of a copied or imported crate has no inventory row.
    MissingOriginRow(String),
    /// A file recorded as `kept` changed.
    ChangedKeptFile(String),
    /// A crate's license has an identifier outside D-046.
    LicenseNotAllowed(String, String),
    /// An imported crate has no `LICENSE*` file.
    MissingLicenseFile(String),
    /// An imported Apache-2.0 crate has no `NOTICE`.
    MissingNotice(String),
    /// A crate without I/O uses an I/O module.
    IoInPureCrate(String, &'static str),
    /// A product path refers to npm.
    NpmReference(String),
    /// A crate outside [`UNSAFE_ALLOWED`] does not forbid `unsafe` at its root, or one of [`UNSAFE_MODULES`] lifts the
    /// lint outside its path.
    UnsafeNotForbidden(String),
    /// A package depends on one of [`NATIVE_ONLY`] and is not one that may.
    NativeOnlyDependency(String, String),
    /// `rt-export` is not a procedural macro, so programs would link it.
    MacroIsLinked,
    /// A file of the system tests has tests that Cargo does not build, because its manifest does not declare it.
    UndeclaredTest(String),
}

impl Finding {
    /// Stable short name of the kind of finding.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Self::ForeignPackage(_) => "foreign-package",
            Self::EngineDependency => "engine-dependency",
            Self::MissingOriginRow(_) => "missing-origin-row",
            Self::ChangedKeptFile(_) => "changed-kept-file",
            Self::LicenseNotAllowed(..) => "license-not-allowed",
            Self::MissingLicenseFile(_) => "missing-license-file",
            Self::MissingNotice(_) => "missing-notice",
            Self::IoInPureCrate(..) => "io-in-pure-crate",
            Self::NpmReference(_) => "npm-reference",
            Self::UnsafeNotForbidden(_) => "unsafe-not-forbidden",
            Self::NativeOnlyDependency(..) => "native-only-dependency",
            Self::MacroIsLinked => "macro-is-linked",
            Self::UndeclaredTest(_) => "undeclared-test",
        }
    }
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ForeignPackage(name) => write!(f, "Cargo.lock: `{name}` is not a workspace package (D-046)"),
            Self::EngineDependency => {
                write!(f, "crates/rt-engine/Cargo.toml: the engine has no dependencies (002 FR-004)")
            }
            Self::MissingOriginRow(path) => write!(f, "{path}: no row in the inventory of docs/origin.md"),
            Self::ChangedKeptFile(path) => write!(f, "{path}: recorded as kept but its SHA-256 changed"),
            Self::LicenseNotAllowed(krate, id) => write!(f, "crates/{krate}: license `{id}` is outside D-046"),
            Self::MissingLicenseFile(krate) => write!(f, "crates/{krate}: imported crate without a LICENSE file"),
            Self::MissingNotice(krate) => write!(f, "crates/{krate}: Apache-2.0 import without its NOTICE"),
            Self::IoInPureCrate(path, module) => write!(f, "{path}: uses `{module}` in a crate declared `io = false`"),
            Self::NpmReference(path) => write!(f, "{path}: refers to npm on a product path"),
            Self::UnsafeNotForbidden(path) => {
                write!(f, "{path}: lacks #![forbid(unsafe_code)] or lifts it where no decision allows `unsafe`")
            }
            Self::NativeOnlyDependency(name, needed) => {
                write!(f, "Cargo.lock: `{name}` depends on `{needed}`, which is only for native crates (D-083)")
            }
            Self::MacroIsLinked => write!(f, "crates/{MACRO}/Cargo.toml: lacks `proc-macro = true` (D-083)"),
            Self::UndeclaredTest(path) => {
                write!(f, "{path}: its tests never run, because no `[[test]]` of its `Cargo.toml` has it")
            }
        }
    }
}

/// Runs every check on the repository at `root` and returns the findings sorted by kind order and path.
///
/// # Errors
///
/// An I/O error when `Cargo.lock` or `docs/origin.md` cannot be read.
pub fn check(root: &Path) -> std::io::Result<Vec<Finding>> {
    let lock = std::fs::read_to_string(root.join("Cargo.lock"))?;
    let mut findings = foreign_packages(&lock);
    findings.extend(native_only(&lock));
    let origin = origin_doc::parse(&std::fs::read_to_string(root.join("docs/origin.md"))?);
    for (name, dir) in crates(root)? {
        let toml = manifest::entries(&std::fs::read_to_string(dir.join("Cargo.toml")).unwrap_or_default());
        if name == "rt-engine" && manifest::has_section_entries(&toml, "dependencies") {
            findings.push(Finding::EngineDependency);
        }
        if name == MACRO && manifest::get(&toml, "lib", "proc-macro") != Some("true") {
            findings.push(Finding::MacroIsLinked);
        }
        let imported = origin.imported.contains(&name);
        if imported || origin.copied.contains(&name) {
            findings.extend(inventory(root, &dir, &origin)?);
            findings.extend(license(&name, &dir, &toml, imported));
        }
        let modules: Vec<PathBuf> =
            UNSAFE_MODULES.iter().filter(|(allowed, _)| *allowed == name).map(|(_, module)| dir.join(module)).collect();
        if !modules.is_empty() {
            findings.extend(unsafe_outside(root, &dir, &modules)?);
        } else if !UNSAFE_ALLOWED.contains(&name.as_str()) {
            findings.extend(unsafe_roots(root, &dir));
        }
        if manifest::get(&toml, "package.metadata.rt", "io") == Some("false") {
            findings.extend(pure_io(root, &dir)?);
        }
    }
    findings.extend(undeclared_tests(root)?);
    findings.extend(npm(root)?);
    Ok(findings)
}

fn foreign_packages(lock: &str) -> Vec<Finding> {
    let entries = manifest::entries(lock);
    entries
        .iter()
        .filter(|entry| entry.section == "package" && entry.key == "source")
        .filter_map(|source| {
            entries.iter().find(|e| e.section == "package" && e.index == source.index && e.key == "name")
        })
        .map(|name| Finding::ForeignPackage(name.value.clone()))
        .collect()
}

/// The dependencies on the packages of [`NATIVE_ONLY`] that nobody allows. The lock has those of every kind and target,
/// with the names of the packages.
fn native_only(lock: &str) -> Vec<Finding> {
    let mut findings = Vec::new();
    for package in lock.split("[[package]]").skip(1) {
        let entries = manifest::entries(package);
        let name = manifest::get(&entries, "", "name").unwrap_or_default();
        // ` "name",` or ` "name 1.0.0",` for each one.
        let needed = package.lines().filter_map(|line| line.strip_prefix(" \"")?.split(['"', ' ']).next());
        for needed in needed {
            let known = NATIVE_ONLY.iter().find(|(only, _)| *only == needed);
            if known.is_some_and(|(_, allowed)| !allowed.contains(&name)) {
                findings.push(Finding::NativeOnlyDependency(name.to_owned(), needed.to_owned()));
            }
        }
    }
    findings
}

fn crates(root: &Path) -> std::io::Result<Vec<(String, PathBuf)>> {
    let dir = root.join("crates");
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut out: Vec<(String, PathBuf)> = std::fs::read_dir(dir)?
        .filter_map(Result::ok)
        .filter(|entry| entry.path().join("Cargo.toml").is_file())
        .map(|entry| (entry.file_name().to_string_lossy().into_owned(), entry.path()))
        .collect();
    out.sort();
    Ok(out)
}

fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root).unwrap_or(path).to_string_lossy().replace('\\', "/")
}

fn inventory(root: &Path, dir: &Path, origin: &origin_doc::Origin) -> std::io::Result<Vec<Finding>> {
    let mut findings = Vec::new();
    let mut folders = std::collections::BTreeSet::new();
    for file in files(dir)? {
        let path = relative(root, &file);
        match origin.row_for(&path) {
            None => findings.push(Finding::MissingOriginRow(path)),
            Some((key, row)) if key.ends_with('/') => {
                if row.state == "kept" {
                    folders.insert((key.to_owned(), row.sha256.clone()));
                }
            }
            Some((_, row)) if row.state == "kept" && sha256::hex(&std::fs::read(&file)?) != row.sha256 => {
                findings.push(Finding::ChangedKeptFile(path));
            }
            Some(_) => {}
        }
    }
    for (folder, sha) in folders {
        if origin_doc::tree_sha256(&root.join(&folder))? != sha {
            findings.push(Finding::ChangedKeptFile(folder));
        }
    }
    Ok(findings)
}

fn license(name: &str, dir: &Path, toml: &[manifest::Entry], imported: bool) -> Vec<Finding> {
    let mut findings = Vec::new();
    let expression = manifest::get(toml, "package", "license").unwrap_or("");
    for id in expression.split(|c: char| c.is_whitespace() || c == '(' || c == ')').filter(|t| !t.is_empty()) {
        if !matches!(id, "OR" | "AND" | "WITH") && !ALLOWED_LICENSES.contains(&id) {
            findings.push(Finding::LicenseNotAllowed(name.to_owned(), id.to_owned()));
        }
    }
    if imported {
        let names: Vec<String> = std::fs::read_dir(dir)
            .map(|entries| {
                entries.filter_map(Result::ok).map(|e| e.file_name().to_string_lossy().into_owned()).collect()
            })
            .unwrap_or_default();
        if !names.iter().any(|n| n.starts_with("LICENSE") || n.starts_with("COPYING")) {
            findings.push(Finding::MissingLicenseFile(name.to_owned()));
        }
        if expression.contains("Apache-2.0") && !names.iter().any(|n| n.starts_with("NOTICE")) {
            findings.push(Finding::MissingNotice(name.to_owned()));
        }
    }
    findings
}

fn unsafe_roots(root: &Path, dir: &Path) -> Vec<Finding> {
    ["src/lib.rs", "src/main.rs"]
        .iter()
        .map(|rel| dir.join(rel))
        .filter(|file| file.is_file())
        .filter(|file| !std::fs::read_to_string(file).unwrap_or_default().contains("#![forbid(unsafe_code)]"))
        .map(|file| Finding::UnsafeNotForbidden(relative(root, &file)))
        .collect()
}

/// The root of a crate of [`UNSAFE_MODULES`] when it does not deny `unsafe`, and its files outside `modules` that
/// lift that lint.
fn unsafe_outside(root: &Path, dir: &Path, modules: &[PathBuf]) -> std::io::Result<Vec<Finding>> {
    let lib = dir.join("src/lib.rs");
    let mut findings = Vec::new();
    for file in files(&dir.join("src"))? {
        if modules.iter().any(|module| file.starts_with(module)) || file.extension().is_none_or(|ext| ext != "rs") {
            continue;
        }
        let text = std::fs::read_to_string(&file)?;
        let lifted = text.contains("allow(unsafe_code") || text.contains("expect(unsafe_code");
        let denied = text.contains("#![deny(unsafe_code)]") || text.contains("#![forbid(unsafe_code)]");
        if lifted || (file == lib && !denied) {
            findings.push(Finding::UnsafeNotForbidden(relative(root, &file)));
        }
    }
    Ok(findings)
}

/// Whether `text` has `path` as a path of its own, and not as part of a longer name (`zstd::fse`).
fn names_path(text: &str, path: &str) -> bool {
    let in_name = |c: char| c.is_alphanumeric() || c == '_';
    text.match_indices(path)
        .any(|(at, _)| !text[..at].ends_with(in_name) && !text[at + path.len()..].starts_with(in_name))
}

fn pure_io(root: &Path, dir: &Path) -> std::io::Result<Vec<Finding>> {
    let mut findings = Vec::new();
    for file in files(&dir.join("src"))? {
        if file.extension().is_some_and(|ext| ext == "rs") {
            let text = std::fs::read_to_string(&file)?;
            if let Some(module) = IO_PATHS.iter().find(|module| names_path(&text, module)) {
                findings.push(Finding::IoInPureCrate(relative(root, &file), module));
            }
        }
    }
    Ok(findings)
}

/// The files with tests of the package of the system tests that its manifest does not name. Cargo finds none by itself,
/// for they are in several folders.
fn undeclared_tests(root: &Path) -> std::io::Result<Vec<Finding>> {
    let dir = root.join(SYSTEM_TESTS);
    let toml = manifest::entries(&std::fs::read_to_string(dir.join("Cargo.toml")).unwrap_or_default());
    let declared: Vec<PathBuf> =
        toml.iter().filter(|entry| entry.key == "path").map(|entry| dir.join(&entry.value)).collect();
    let mut findings = Vec::new();
    for file in files(&dir)? {
        let is_rust = file.extension().is_some_and(|ext| ext == "rs");
        if !is_rust || file.starts_with(dir.join("src")) || declared.contains(&file) {
            continue;
        }
        if std::fs::read_to_string(&file)?.contains("#[test]") {
            findings.push(Finding::UndeclaredTest(relative(root, &file)));
        }
    }
    Ok(findings)
}

/// Whether a file of the extension of VS Code, by its path in it, needs npm: its manifest names packages or scripts, or
/// a script loads something other than the editor, Node and the files beside it.
pub fn needs_npm(name: &str, text: &str) -> bool {
    if name == "package.json" {
        let named = ["dependencies", "devDependencies", "optionalDependencies", "peerDependencies", "scripts"];
        return named.iter().any(|key| text.contains(&format!("\"{key}\"")));
    }
    let given = |rest: &str| ["\"vscode\")", "\"node:", "\"./"].iter().any(|known| rest.starts_with(known));
    let script = Path::new(name).extension().is_some_and(|ext| SCRIPT_EXTENSIONS.iter().any(|s| ext == *s));
    NPM_FILES.contains(&name)
        || name.contains("node_modules/")
        || (script && text.split("require(").skip(1).any(|rest| !given(rest)))
}

fn npm(root: &Path) -> std::io::Result<Vec<Finding>> {
    let mut findings = Vec::new();
    for top in PRODUCT_DIRS {
        for file in files(&root.join(top))? {
            let path = relative(root, &file);
            // Test fixtures: inputs of tests, such as the parser fixtures and the inputs a parser test found.
            if path.contains("/tests/fixtures/") || path.contains("/tests/found/") {
                continue;
            }
            let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let script = file.extension().is_some_and(|ext| SCRIPT_EXTENSIONS.iter().any(|s| ext == *s));
            if let Some(own) = path.strip_prefix(EXTENSION_DIR).and_then(|own| own.strip_prefix('/')) {
                if needs_npm(own, &std::fs::read_to_string(&file).unwrap_or_default()) {
                    findings.push(Finding::NpmReference(path));
                }
                continue;
            }
            let bad_source = script && {
                let text = std::fs::read_to_string(&file).unwrap_or_default();
                calls_require(&text) || text.contains("from \"npm:") || text.contains("from 'npm:")
            };
            if NPM_FILES.contains(&name.as_str()) || path.contains("node_modules/") || bad_source {
                findings.push(Finding::NpmReference(path));
            }
        }
    }
    Ok(findings)
}

/// Whether a source calls the `require` of Node: the declaration of a member with that name, such as
/// `require(name: string): string`, and a call of a member of another object than `module` are not that.
fn calls_require(text: &str) -> bool {
    const CALL: &str = "require(";
    let is_name = |c: char| c.is_alphanumeric() || c == '_' || c == '$';
    text.match_indices(CALL).any(|(at, _)| {
        let (before, after) = (&text[..at], &text[at + CALL.len()..]);
        let is_member = before.ends_with('.') && !before.ends_with("...") && !before.ends_with("module.");
        // `require(): T`, or a parameter with its type; `a ? require(b) : c` is a call.
        let rest = after.trim_start_matches(is_name);
        let mark = if rest.len() == after.len() { ')' } else { '?' };
        let is_declared = rest.strip_prefix(mark).unwrap_or(rest).trim_start().starts_with(':');
        !before.ends_with(is_name) && !is_member && !is_declared
    })
}

/// Every file under `dir`, sorted, skipping `target/` and hidden directories; an absent `dir` gives none.
///
/// # Errors
///
/// An I/O error while listing a directory that exists.
pub fn files(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    if !dir.is_dir() {
        return Ok(out);
    }
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        for entry in std::fs::read_dir(&current)? {
            let path = entry?.path();
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if path.is_dir() {
                if name != "target" && !name.starts_with('.') {
                    stack.push(path);
                }
            } else {
                out.push(path);
            }
        }
    }
    out.sort();
    Ok(out)
}
