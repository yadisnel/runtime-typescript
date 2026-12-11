//! `cargo xtask import <source> --commit <sha> --into <crate>` (001 FR-022): brings a crate of `TeselaDB`, of the
//! common crates or of a reference implementation into `crates/`, with its tests and license files, and records it.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use crate::origin::{Block, Row};
use crate::{check_deps::files, manifest, origin, sha256};

/// What an import did that the person must follow up.
#[derive(Debug, PartialEq, Eq)]
pub struct Report {
    /// Third-party dependencies removed from `Cargo.toml`, sorted; each must be replaced by a workspace crate.
    pub removed_dependencies: Vec<String>,
}

fn is_dependency_section(name: &str) -> bool {
    let base = name.rsplit('.').next().unwrap_or(name);
    matches!(base, "dependencies" | "dev-dependencies" | "build-dependencies")
}

/// Rewrites a `Cargo.toml`: renames the package to `into` and drops every dependency that is not a `path` dependency.
/// Returns the new text and the dropped names.
#[must_use]
pub fn rewrite_manifest(text: &str, into: &str) -> (String, Vec<String>) {
    let mut out = String::new();
    let mut removed = Vec::new();
    let mut section = String::new();
    let mut skipping_table = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(name) = trimmed.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
            name.trim_matches(|c| c == '[' || c == ']').clone_into(&mut section);
            let parent = section.rsplit_once('.').map(|(head, _)| head).unwrap_or_default();
            skipping_table = is_dependency_section(parent);
            if skipping_table {
                removed.push(section.rsplit('.').next().unwrap_or_default().to_owned());
                continue;
            }
        } else if skipping_table {
            continue;
        } else if is_dependency_section(&section) && !trimmed.is_empty() && !trimmed.contains("path =") {
            if let Some((key, _)) = trimmed.split_once('=') {
                removed.push(key.trim().to_owned());
                continue;
            }
        } else if section == "package" && trimmed.starts_with("name") && trimmed.contains('=') {
            let _ = writeln!(out, "name = \"{into}\"");
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    removed.sort();
    (out, removed)
}

/// Imports the crate at `source` into `crates/<into>` of the repository at `root`.
///
/// # Errors
///
/// When the source has no `Cargo.toml`, the destination exists, or a file cannot be copied or recorded.
pub fn import(root: &Path, source: &Path, commit: &str, into: &str) -> Result<Report, String> {
    let manifest_path = source.join("Cargo.toml");
    let original = std::fs::read_to_string(&manifest_path).map_err(|e| format!("{}: {e}", manifest_path.display()))?;
    let dest_rel = format!("crates/{into}");
    let dest = root.join(&dest_rel);
    if dest.exists() {
        return Err(format!("{dest_rel} already exists; remove it before importing again"));
    }
    let name = manifest::get(&manifest::entries(&original), "package", "name").unwrap_or(into).to_owned();
    let mut rows = BTreeMap::new();
    for file in files(source).map_err(|e| format!("{}: {e}", source.display()))? {
        let rel = file.strip_prefix(source).unwrap_or(&file).to_string_lossy().replace('\\', "/");
        let bytes = std::fs::read(&file).map_err(|e| format!("{rel}: {e}"))?;
        let target = dest.join(&rel);
        std::fs::create_dir_all(target.parent().unwrap_or(&dest)).map_err(|e| format!("{rel}: {e}"))?;
        std::fs::write(&target, &bytes).map_err(|e| format!("{rel}: {e}"))?;
        let row =
            Row { source: rel.clone(), sha256: sha256::hex(&bytes), state: "kept".to_owned(), changes: String::new() };
        rows.insert(format!("{dest_rel}/{rel}"), row);
    }
    let (rewritten, removed) = rewrite_manifest(&original, into);
    std::fs::write(dest.join("Cargo.toml"), rewritten).map_err(|e| format!("{dest_rel}/Cargo.toml: {e}"))?;
    if let Some(row) = rows.get_mut(&format!("{dest_rel}/Cargo.toml")) {
        "adapted".clone_into(&mut row.state);
        row.changes = if removed.is_empty() {
            format!("renamed to `{into}`")
        } else {
            format!("renamed to `{into}`; third-party dependencies removed: {}", removed.join(", "))
        };
    }
    origin::add(root, Block { dir: dest_rel, source: name, commit: commit.to_owned(), rows })?;
    Ok(Report { removed_dependencies: removed })
}

#[cfg(test)]
mod tests {
    use super::rewrite_manifest;

    #[test]
    fn dependency_tables_and_target_sections_are_removed() {
        let text = "[package]\nname = \"a\"\n\n[dependencies.serde]\nversion = \"1\"\n\n\
                    [target.'cfg(unix)'.dependencies]\nlibc = \"0.2\"\nlocal = { path = \"x\" }\n\n[features]\nf = []\n";
        let (out, removed) = rewrite_manifest(text, "rt-a");
        assert_eq!(removed, ["libc", "serde"]);
        assert!(
            out.contains("name = \"rt-a\"") && out.contains("local = { path = \"x\" }") && out.contains("[features]")
        );
        assert!(!out.contains("serde") && !out.contains("libc"));
    }
}
