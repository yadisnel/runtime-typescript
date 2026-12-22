//! `cargo xtask check-rtx` (040 FR-013 to FR-015): the page of each experimental module, the decision that made one
//! stable, and the release notes that announce a removal one minor release before it.

use std::collections::BTreeMap;
use std::path::Path;

use rt_project::rtx::{Experimental, Release, Status, all};

/// The decisions, where a stabilization is recorded.
const DECISIONS: &str = "docs/decisions.md";
/// The release notes, one file per minor release (`1.2.md`).
const RELEASES: &str = "docs/releases";
/// The sections of the release notes.
const ANNOUNCED: &str = "## Experimental modules that leave";
const REMOVED: &str = "## Experimental modules removed";
/// How many minor releases a module may be experimental.
const TERM: u32 = 2;

/// What is wrong with the experimental modules of the repository at `root`, whose next release is `next`.
///
/// # Errors
///
/// When `next` is no version.
pub fn check(root: &Path, next: &str) -> Result<Vec<String>, String> {
    let next = Release::parse(next).ok_or_else(|| format!("`{next}` is not a version"))?;
    let notes = notes(root);
    let decisions = std::fs::read_to_string(root.join(DECISIONS)).unwrap_or_default();
    let mut found = Vec::new();
    for (name, read) in all(root) {
        let folder = format!("std/rtx/{name}");
        if !root.join(&folder).join("mod.ts").is_file() {
            found.push(format!("{folder} has no mod.ts"));
        }
        match read {
            Ok(module) => found.extend(module_findings(root, &module, next, &notes, &decisions)),
            Err(why) => found.push(format!("{folder}/README.md {why}")),
        }
    }
    found.extend(unannounced(&notes));
    Ok(found)
}

fn module_findings(
    root: &Path,
    module: &Experimental,
    next: Release,
    notes: &BTreeMap<Release, String>,
    decisions: &str,
) -> Vec<String> {
    let page = format!("std/rtx/{}/README.md", module.name);
    let mut found = Vec::new();
    let specifications = std::fs::read_dir(root.join("specs")).into_iter().flatten().flatten();
    let owner = format!("{}-", module.specification);
    if !specifications.into_iter().any(|entry| entry.file_name().to_string_lossy().starts_with(&owner)) {
        found.push(format!("{page} names the specification {}, which does not exist", module.specification));
    }
    match module.status {
        Status::Experimental if next.0 > module.since.0 || next.1 > module.since.1 + TERM => found.push(format!(
            "{page} is experimental since {}: after {TERM} minor releases a module becomes stable or leaves",
            module.since
        )),
        Status::Experimental | Status::Stabilizing => {}
        Status::StableIn(_) => {
            if !root.join("std").join(&module.name).join("mod.ts").is_file() {
                found.push(format!("{page} says that it is stable, and there is no std/{}/mod.ts", module.name));
            }
            if !decisions.contains(&format!("Stabilization of `rtx:{}`", module.name)) {
                found.push(format!("{DECISIONS} has no decision \"Stabilization of `rtx:{}`\"", module.name));
            }
        }
        Status::RemovedIn(release) if next >= release => {
            found.push(format!("{page} says that it left in {release}, and the next release is {next}"));
        }
        Status::RemovedIn(release) => {
            let announced = notes.range(..release).any(|(_, text)| names(text, ANNOUNCED).contains(&module.name));
            let last = next.0 == release.0 && next.1 + 1 == release.1;
            if last && !announced {
                found.push(format!("{RELEASES}/{next}.md does not announce that `rtx:{}` leaves", module.name));
            }
        }
    }
    found
}

/// The removals whose previous release did not announce them.
fn unannounced(notes: &BTreeMap<Release, String>) -> Vec<String> {
    let mut found = Vec::new();
    for (release, text) in notes {
        let before = notes.range(..*release).next_back().map(|(_, text)| names(text, ANNOUNCED)).unwrap_or_default();
        let missing = names(text, REMOVED).into_iter().filter(|name| !before.contains(name));
        found.extend(missing.map(|name| {
            format!("{RELEASES}/{release}.md removes `rtx:{name}`, and the release before does not announce it")
        }));
    }
    found
}

/// The modules in the list of a section.
fn names(text: &str, section: &str) -> Vec<String> {
    let lines = text.lines().skip_while(|line| *line != section).skip(1).take_while(|line| !line.starts_with("## "));
    lines.filter_map(|line| line.strip_prefix("- `rtx:")?.split('`').next()).map(str::to_owned).collect()
}

fn notes(root: &Path) -> BTreeMap<Release, String> {
    let entries = std::fs::read_dir(root.join(RELEASES)).into_iter().flatten().flatten();
    entries
        .filter_map(|entry| {
            let release = Release::parse(entry.file_name().to_str()?.strip_suffix(".md")?)?;
            Some((release, std::fs::read_to_string(entry.path()).ok()?))
        })
        .collect()
}
