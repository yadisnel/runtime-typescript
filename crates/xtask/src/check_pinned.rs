//! `cargo xtask check-pinned` (001 FR-024): the rows of `contracts/pinned-tools.md` that a started specification uses
//! are pinned where the `Key` column says.

use std::collections::BTreeSet;
use std::path::Path;

use crate::ctx;

const CONTRACT: &str = "specs/001-foundation/contracts/pinned-tools.md";

/// Specifications with at least one ticked task.
///
/// # Errors
///
/// The I/O error of reading `specs/`.
pub fn started(root: &Path) -> Result<BTreeSet<String>, String> {
    let mut out = BTreeSet::new();
    let dir = root.join("specs");
    for entry in ctx(std::fs::read_dir(&dir), dir.display())?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let tasks = std::fs::read_to_string(entry.path().join("tasks.md")).unwrap_or_default();
        if name.len() > 3 && tasks.lines().any(|l| l.starts_with("- [x] ") || l.starts_with("- [X] ")) {
            out.insert(name[..3].to_owned());
        }
    }
    Ok(out)
}

fn is_sha256(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| b.is_ascii_hexdigit())
}

fn fetch_pinned(script: &str, name: &str) -> bool {
    ["x86_64", "aarch64"].iter().all(|arch| {
        script.lines().any(|line| {
            let fields: Vec<&str> = line.trim().trim_matches('"').split('|').collect();
            matches!(fields.as_slice(), [n, _, a, sha, _] if n == &name && a == arch && is_sha256(sha))
        })
    })
}

fn image_pinned(files: &str, name: &str) -> bool {
    files.match_indices(name).any(|(at, _)| {
        let before = files[..at].chars().next_back();
        let rest = &files[at + name.len()..];
        let rest = rest
            .strip_prefix(':')
            .map_or(rest, |tag| tag.trim_start_matches(|c: char| c.is_alphanumeric() || ".-_".contains(c)));
        matches!(before, Some(' ' | '\n' | '/'))
            && rest.strip_prefix("@sha256:").is_some_and(|digest| digest.get(..64).is_some_and(is_sha256))
    })
}

fn apt_pinned(dockerfile: &str, package: &str) -> bool {
    dockerfile.contains("SNAPSHOT")
        && dockerfile.contains("apt-get install")
        && dockerfile.split_whitespace().any(|word| word == package)
}

fn key_pinned(key: &str, script: &str, dockerfile: &str, images: &str) -> bool {
    match key.split_once(':') {
        Some(("fetch", name)) => fetch_pinned(script, name),
        Some(("toolchain", name)) => dockerfile.contains(&format!("rustup toolchain install {name} ")),
        Some(("apt", package)) => apt_pinned(dockerfile, package),
        Some(("image", name)) => image_pinned(images, name),
        _ => key == "none",
    }
}

/// One message per key of a started row that is not pinned.
///
/// # Errors
///
/// When the contract or `specs/` cannot be read.
pub fn check(root: &Path) -> Result<Vec<String>, String> {
    let contract = ctx(std::fs::read_to_string(root.join(CONTRACT)), CONTRACT)?;
    let started = started(root)?;
    let read = |rel: &str| std::fs::read_to_string(root.join(rel)).unwrap_or_default();
    let (script, dockerfile) = (read("scripts/fetch-pinned.sh"), read("docker/dev.Dockerfile"));
    let images = format!("{dockerfile}\n{}", read("e2e/compose.yaml"));
    let mut out = Vec::new();
    for line in contract.lines().filter(|l| l.starts_with("| ") && !l.starts_with("| ---")) {
        let cells: Vec<&str> = line.trim().trim_matches('|').split('|').map(str::trim).collect();
        let [what, used_by, _, keys] = cells.as_slice() else { continue };
        let users: Vec<&str> = used_by.split(|c: char| !c.is_ascii_digit()).filter(|s| s.len() == 3).collect();
        if !users.iter().any(|spec| started.contains(*spec)) {
            continue;
        }
        for key in keys.split(',').map(|k| k.trim().trim_matches('`')) {
            if !key_pinned(key, &script, &dockerfile, &images) {
                out.push(format!("{CONTRACT}: `{key}` of \"{what}\" is not pinned"));
            }
        }
    }
    Ok(out)
}
