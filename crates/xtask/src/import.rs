//! `cargo xtask import <source> --commit <sha> --into <crate>` (001 FR-022): brings a crate of `TeselaDB`, of the
//! common crates or of a reference implementation into `crates/`, with its tests and license files, and records it.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use crate::origin::{Block, Row};
use crate::{check_deps::files, ctx, manifest, origin, sha256};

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
        } else if section == "package" && trimmed.split_once('=').is_some_and(|(key, _)| key.trim() == "name") {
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
    let original = ctx(std::fs::read_to_string(&manifest_path), manifest_path.display())?;
    let dest_rel = format!("crates/{into}");
    let dest = root.join(&dest_rel);
    if dest.exists() {
        return Err(format!("{dest_rel} already exists; remove it before importing again"));
    }
    let name = manifest::get(&manifest::entries(&original), "package", "name").unwrap_or(into).to_owned();
    let mut rows = BTreeMap::new();
    for file in ctx(files(source), source.display())? {
        let rel = file.strip_prefix(source).unwrap_or(&file).to_string_lossy().replace('\\', "/");
        let bytes = ctx(std::fs::read(&file), &rel)?;
        let target = dest.join(&rel);
        ctx(std::fs::create_dir_all(target.parent().unwrap_or(&dest)), &rel)?;
        ctx(std::fs::write(&target, &bytes), &rel)?;
        let row =
            Row { source: rel.clone(), sha256: sha256::hex(&bytes), state: "kept".to_owned(), changes: String::new() };
        rows.insert(format!("{dest_rel}/{rel}"), row);
    }
    let (rewritten, removed) = rewrite_manifest(&original, into);
    ctx(std::fs::write(dest.join("Cargo.toml"), rewritten), format!("{dest_rel}/Cargo.toml"))?;
    let mut changes = format!("renamed to `{into}`");
    if !removed.is_empty() {
        let _ = write!(changes, "; third-party dependencies removed: {}", removed.join(", "));
    }
    let sha256 = sha256::hex(original.as_bytes());
    let manifest_row = Row { source: "Cargo.toml".to_owned(), sha256, state: "adapted".to_owned(), changes };
    rows.insert(format!("{dest_rel}/Cargo.toml"), manifest_row);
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
        assert!(out.contains("name = \"rt-a\""));
        assert!(out.contains("local = { path = \"x\" }"));
        assert!(out.contains("[features]"));
        assert!(!out.contains("serde"));
        assert!(!out.contains("libc"));
    }

    #[test]
    fn only_the_name_key_is_renamed_and_odd_lines_are_kept() {
        let text =
            "[package]\nnamespace = \"x\"\nname = \"a\"\n\n[[bin]]\nname = \"tool\"\n\n[dependencies]\n}\nb = \"1\"\n";
        let (out, removed) = rewrite_manifest(text, "rt-a");
        assert!(out.contains("namespace = \"x\""));
        assert!(out.contains("name = \"rt-a\""));
        assert!(out.contains("[[bin]]\nname = \"tool\""));
        assert!(out.contains("\n}\n"));
        assert_eq!(removed, ["b"]);
    }
}
