//! Writes the table of the runtime's crates for the bill of materials (FR-011): their licenses, notices and
//! dependencies from their folder, and the original of each copied or imported one from `third-party/files.md`.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn main() {
    let folder = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets the folder"));
    let root = folder.ancestors().nth(2).expect("the crate is in crates/ of the repository");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets the folder")).join("runtime.rs");
    std::fs::write(&out, table(root)).unwrap_or_else(|error| panic!("{}: {error}", out.display()));
}

fn read(path: &Path) -> String {
    println!("cargo::rerun-if-changed={}", path.display());
    std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// The lines of a section of a `Cargo.toml`, as keys and values.
fn section<'t>(toml: &'t str, name: &str) -> Vec<(&'t str, &'t str)> {
    let header = format!("[{name}]");
    let lines = toml.lines().skip_while(|line| *line != header).skip(1);
    lines.take_while(|line| !line.starts_with('[')).filter_map(|line| line.split_once(" = ")).collect()
}

/// The original of a crate and its commit: the heading ``### `crates/<name>` from `<original>` at `<commit>` ``.
fn original<'t>(origin: &'t str, name: &str) -> Option<(&'t str, &'t str)> {
    let start = format!("### `crates/{name}` from `");
    let rest = origin.lines().find_map(|line| line.strip_prefix(start.as_str()))?;
    rest.strip_suffix('`')?.split_once("` at `")
}

/// The files of a crate that a program has to carry, as expressions that include their text.
fn notices(folder: &Path) -> String {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(folder)
        .unwrap_or_else(|error| panic!("{}: {error}", folder.display()))
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            name.starts_with("LICENSE") || name.starts_with("NOTICE")
        })
        .collect();
    paths.sort_unstable();
    let texts: Vec<String> =
        paths.iter().map(|path| format!("include_str!({:?})", path.display().to_string())).collect();
    texts.join(", ")
}

fn table(root: &Path) -> String {
    let crates = root.join("crates");
    println!("cargo::rerun-if-changed={}", crates.display());
    let origin = read(&root.join("third-party/files.md"));
    let workspace = read(&root.join("Cargo.toml"));
    let shared = value(&section(&workspace, "workspace.package"), "license").expect("the workspace has a license");
    let mut names: Vec<String> = std::fs::read_dir(&crates)
        .unwrap_or_else(|error| panic!("{}: {error}", crates.display()))
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| name.starts_with("rt-") && crates.join(name).join("Cargo.toml").is_file())
        .collect();
    names.sort_unstable();
    let mut out = "const RUNTIME: &[RuntimeCrate] = &[\n".to_owned();
    for name in names {
        let toml = read(&crates.join(&name).join("Cargo.toml"));
        let license = value(&section(&toml, "package"), "license").unwrap_or(shared);
        let uses: Vec<&str> = section(&toml, "dependencies").iter().map(|(key, _)| *key).collect();
        let original = original(&origin, &name);
        let notices = notices(&crates.join(&name));
        let _ = writeln!(
            out,
            "    RuntimeCrate {{ name: {name:?}, license: {license:?}, uses: &{uses:?}, original: {original:?}, notices: &[{notices}] }},"
        );
    }
    out.push_str("];\n");
    out
}

fn value<'t>(fields: &[(&str, &'t str)], key: &str) -> Option<&'t str> {
    let (_, value) = fields.iter().find(|(name, _)| *name == key)?;
    Some(value.trim_matches('"'))
}
