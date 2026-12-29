//! `cargo xtask e2e-coverage` (065 FR-005): the success criteria that need a system test, and the ones that no test of
//! `e2e/` names in its comment `// covers 040/FR-012`.

use std::collections::BTreeSet;
use std::path::Path;

use crate::ctx;

/// The table of the criteria that need a system test: `| 014/SC-001 | examples |`.
const CONTRACT: &str = "specs/065-e2e-and-examples/contracts/system-criteria.md";
const TESTS: &str = "e2e";
const COMMENT: &str = "// covers ";

/// What the tests cover, and what is wrong.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Coverage {
    /// The criteria that need a system test and have one.
    pub covered: BTreeSet<String>,
    /// The ones without it.
    pub missing: BTreeSet<String>,
    /// The tests that name nothing, and the names that no specification has.
    pub wrong: Vec<String>,
}

/// The requirements and the success criteria of the specifications, as `040/FR-012`.
fn known(root: &Path) -> Result<BTreeSet<String>, String> {
    let folder = root.join("specs");
    let mut out = BTreeSet::new();
    for entry in ctx(std::fs::read_dir(&folder), folder.display())?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some((number, _)) = name.split_once('-') else { continue };
        let text = std::fs::read_to_string(entry.path().join("spec.md")).unwrap_or_default();
        let names = text.lines().filter_map(|line| line.strip_prefix("- **")?.split_once("**").map(|(name, _)| name));
        out.extend(names.map(|name| format!("{number}/{name}")));
    }
    Ok(out)
}

/// The first cell of each row of the contract that names a criterion.
fn needed(contract: &str) -> BTreeSet<String> {
    let cells = contract.lines().filter_map(|line| line.strip_prefix("| ")?.split(" |").next());
    cells.filter(|cell| cell.contains("/SC-")).map(str::to_owned).collect()
}

/// The name of the function that a line declares.
fn function(line: &str) -> Option<&str> {
    line.strip_prefix("async ").unwrap_or(line).strip_prefix("fn ")?.split('(').next()
}

/// Reads the comments of the tests of a file. Each test has its own, between the test before it and its function.
fn read(file: &str, text: &str, named: &mut BTreeSet<String>, wrong: &mut Vec<String>) {
    let (mut own, mut is_test) = (Vec::new(), false);
    for line in text.lines().map(str::trim) {
        if let Some(names) = line.strip_prefix(COMMENT) {
            own.extend(names.split(", ").map(str::to_owned));
        } else if line == "#[test]" {
            is_test = true;
        } else if let Some(name) = function(line) {
            if is_test && own.is_empty() {
                wrong.push(format!("{file}: `{name}` does not say what it covers"));
            }
            named.extend(own.drain(..));
            is_test = false;
        }
    }
}

/// The files of Rust under `folder`, in the order of their paths.
fn files(folder: &Path) -> Result<Vec<std::path::PathBuf>, String> {
    let mut out = Vec::new();
    let mut entries = ctx(std::fs::read_dir(folder), folder.display())?.flatten().collect::<Vec<_>>();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for path in entries.iter().map(std::fs::DirEntry::path) {
        if path.is_dir() {
            out.extend(files(&path)?);
        } else if path.extension().is_some_and(|kind| kind == "rs") {
            out.push(path);
        }
    }
    Ok(out)
}

/// Compares the contract with the tests of the repository at `root`.
///
/// # Errors
///
/// When the contract, the specifications or the tests cannot be read.
pub fn read_all(root: &Path) -> Result<Coverage, String> {
    let contract = ctx(std::fs::read_to_string(root.join(CONTRACT)), CONTRACT)?;
    let (known, needed) = (known(root)?, needed(&contract));
    let (mut named, mut wrong) = (BTreeSet::new(), Vec::new());
    for path in files(&root.join(TESTS))? {
        let file = path.strip_prefix(root).unwrap_or(&path).display().to_string();
        read(&file, &ctx(std::fs::read_to_string(&path), &file)?, &mut named, &mut wrong);
    }
    let unknown = |names: &BTreeSet<String>, place: &str| {
        names.difference(&known).map(|name| format!("{place}: no specification has `{name}`")).collect::<Vec<_>>()
    };
    wrong.extend(unknown(&named, TESTS));
    wrong.extend(unknown(&needed, CONTRACT));
    Ok(Coverage {
        covered: needed.intersection(&named).cloned().collect(),
        missing: needed.difference(&named).cloned().collect(),
        wrong,
    })
}

/// Prints how many criteria have their system test, and gives a message for each one without it and for what is wrong.
///
/// # Errors
///
/// As [`read_all`].
pub fn check(root: &Path) -> Result<Vec<String>, String> {
    let Coverage { covered, missing, mut wrong } = read_all(root)?;
    println!("e2e-coverage: {} of {} success criteria", covered.len(), covered.len() + missing.len());
    wrong.extend(missing.iter().map(|name| format!("`{name}` has no system test")));
    Ok(wrong)
}
