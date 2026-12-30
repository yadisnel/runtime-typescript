//! The external audit that a release waits for (056 FR-011): every area of `external-scope.md` has the
//! report of an independent auditor, and every finding of those reports is fixed or answered.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// The variable that says in which folder the reports are.
pub const FOLDER_VARIABLE: &str = "RT_AUDITS";
/// What the audit covers.
const SCOPE: &str = "external-scope.md";
/// What the name of the report of an external auditor has after its date.
const REPORT: &str = "-external-";
const AREAS: &str = "Areas";
const FINDINGS: &str = "Findings";
/// How the state of a finding that needs nothing else starts, before the commit or the reason.
const CLOSED: [&str; 2] = ["fixed in ", "answered: "];

/// The rows of the table under the heading `title`, without the one of its names, each with its cells.
fn rows<'a>(text: &'a str, title: &str) -> Vec<Vec<&'a str>> {
    let section = text.lines().skip_while(|line| line.strip_prefix("## ") != Some(title)).skip(1);
    let table = section.take_while(|line| !line.starts_with("## ")).filter(|line| line.starts_with('|'));
    let cells = |line: &'a str| line.trim_matches('|').split('|').map(str::trim).collect();
    table.skip(2).map(cells).collect()
}

/// The first cell of each row under `Areas`.
fn areas(text: &str) -> BTreeSet<&str> {
    rows(text, AREAS).into_iter().filter_map(|row| row.first().copied()).collect()
}

/// Whether nothing is left to do for a finding with this state: it has a commit or an answer.
fn is_closed(state: &str) -> bool {
    CLOSED.iter().any(|start| state.strip_prefix(start).is_some_and(|rest| !rest.trim().is_empty()))
}

/// The findings of a report that nobody has closed, by the first cell of their rows.
fn open(text: &str) -> Vec<&str> {
    let findings = rows(text, FINDINGS).into_iter();
    findings.filter(|row| !row.last().is_some_and(|state| is_closed(state))).map(|row| row[0]).collect()
}

/// Whether the external audit whose reports are in `folder` has ended.
///
/// # Errors
///
/// When the scope has no areas or cannot be read, an area has no report, or a finding is open. The message says which.
pub fn has_ended(folder: &Path) -> Result<(), String> {
    let read = |name: &str| {
        fs::read_to_string(folder.join(name)).map_err(|error| format!("{}: {error}", folder.join(name).display()))
    };
    let scope = read(SCOPE)?;
    let wanted = areas(&scope);
    if wanted.is_empty() {
        return Err(format!("{} has no areas", folder.join(SCOPE).display()));
    }
    let entries = fs::read_dir(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let mut names: Vec<String> =
        entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.retain(|name| name.contains(REPORT));
    names.sort_unstable();
    let (mut covered, mut left) = (BTreeSet::new(), Vec::new());
    for name in names {
        let report = read(&name)?;
        covered.extend(areas(&report).into_iter().map(str::to_owned));
        left.extend(open(&report).into_iter().map(|finding| format!("{finding} of {name} is open")));
    }
    left.extend(wanted.into_iter().filter(|area| !covered.contains(*area)).map(|area| format!("{area} has no report")));
    if left.is_empty() { Ok(()) } else { Err(format!("a release waits for the external audit: {}", left.join(", "))) }
}
