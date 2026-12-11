//! `cargo xtask check-workflows` (001 FR-016): every action of `.github/workflows/` is pinned by a 40-character
//! commit SHA, and `actionlint` accepts the files.

use std::path::{Path, PathBuf};

use crate::check_deps::files;
use crate::ctx;
use crate::gates::Step;

/// The workflow files of the repository, sorted.
///
/// # Errors
///
/// The I/O error of listing `.github/workflows/`.
pub fn workflow_files(root: &Path) -> Result<Vec<PathBuf>, String> {
    let all = ctx(files(&root.join(".github/workflows")), ".github/workflows")?;
    Ok(all.into_iter().filter(|f| f.extension().is_some_and(|e| e == "yml" || e == "yaml")).collect())
}

/// Whether the value of a `uses:` key is pinned: a local action, a Docker image by digest, or `owner/repo@<sha>`.
#[must_use]
pub fn is_pinned(uses: &str) -> bool {
    let value = uses.split('#').next().unwrap_or("").trim().trim_matches(|c| c == '"' || c == '\'');
    if value.starts_with("./") {
        return true;
    }
    if let Some(image) = value.strip_prefix("docker://") {
        return image
            .split_once("@sha256:")
            .is_some_and(|(_, d)| d.len() == 64 && d.bytes().all(|b| b.is_ascii_hexdigit()));
    }
    value.rsplit_once('@').is_some_and(|(action, sha)| {
        action.contains('/') && sha.len() == 40 && sha.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    })
}

/// One message per `uses:` that is not pinned.
///
/// # Errors
///
/// When a workflow file cannot be read.
pub fn unpinned(root: &Path) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for file in workflow_files(root)? {
        let rel = file.strip_prefix(root).unwrap_or(&file).display().to_string();
        let text = ctx(std::fs::read_to_string(&file), &rel)?;
        for (number, line) in text.lines().enumerate() {
            let trimmed = line.trim_start().trim_start_matches("- ");
            if let Some(uses) = trimmed.strip_prefix("uses:")
                && !is_pinned(uses)
            {
                out.push(format!("{rel}:{}: `{}` is not pinned by a commit SHA", number + 1, uses.trim()));
            }
        }
    }
    Ok(out)
}

/// The `actionlint` step over every workflow file, or none when there is no workflow.
///
/// # Errors
///
/// When the folder cannot be listed.
pub fn steps(root: &Path) -> Result<Vec<Step>, String> {
    let list = workflow_files(root)?;
    if list.is_empty() {
        return Ok(Vec::new());
    }
    let mut step = Step::new("actionlint", &[], root);
    step.args = list.iter().map(|f| f.strip_prefix(root).unwrap_or(f).display().to_string()).collect();
    Ok(vec![step])
}

#[cfg(test)]
mod tests {
    use super::is_pinned;

    #[test]
    fn pinning_rules() {
        assert!(is_pinned(" actions/checkout@08eba0b27e820071cde6df949e0beb9ba4906955 # v4"));
        assert!(is_pinned(" \"./.github/actions/setup\""));
        assert!(is_pinned(&format!(" docker://alpine@sha256:{}", "a".repeat(64))));
        assert!(!is_pinned(" actions/checkout@v4"));
        assert!(!is_pinned(" actions/checkout@08EBA0B27E820071CDE6DF949E0BEB9BA4906955"));
        assert!(!is_pinned(" docker://alpine:3"));
        assert!(!is_pinned(" docker://alpine@sha256:abc"));
        assert!(!is_pinned(&format!(" checkout@{}", "a".repeat(40))));
        assert!(!is_pinned(" actions/checkout"));
    }
}
