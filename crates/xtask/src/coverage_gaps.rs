//! What the tests leave out, by file: `cargo xtask coverage` writes it for each crate and each module of `std/` that is
//! below the minimum.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use crate::coverage::{Position, seen_branches, seen_functions, unit_of};
use crate::json::Value;

/// What did not run of a file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Gaps {
    /// Whether no program loads it, so nothing of it ran.
    pub is_unloaded: bool,
    /// Its lines, in order.
    pub lines: Vec<u64>,
    /// Its functions, by their line, with their name when it is known.
    pub functions: Vec<String>,
    /// The ways of its branches, by the place of the branch.
    pub branches: Vec<String>,
}

impl Gaps {
    /// Whether everything ran.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty() && self.functions.is_empty() && self.branches.is_empty()
    }
}

/// The gaps of each file, by its path from the root of the repository.
pub type FileGaps = BTreeMap<String, Gaps>;

/// The lines that did not run of each file of `lcov`, the text that `llvm-cov export -format=lcov` writes.
fn lines(lcov: &str, prefix: &str) -> BTreeMap<String, Vec<u64>> {
    let mut out: BTreeMap<String, Vec<u64>> = BTreeMap::new();
    let mut file = None;
    for record in lcov.lines() {
        if let Some(path) = record.strip_prefix("SF:") {
            file = path.strip_prefix(prefix).map(str::to_owned);
        }
        let Some((number, "0")) = record.strip_prefix("DA:").and_then(|data| data.split_once(',')) else { continue };
        if let (Some(file), Ok(number)) = (&file, number.parse()) {
            out.entry(file.clone()).or_default().push(number);
        }
    }
    out
}

/// The ways that a branch did not go.
fn missed((position, (is_true, is_false)): (&Position, &(bool, bool))) -> Vec<String> {
    let way = |went: bool, name: &str| (!went).then(|| format!("{}:{} never {name}", position[0], position[1]));
    way(*is_true, "true").into_iter().chain(way(*is_false, "false")).collect()
}

/// The gaps of the crates, from the two reports of `llvm-cov export` over the repository at `root`.
#[must_use]
pub fn of_crates(report: &Value, lcov: &str, root: &Path) -> FileGaps {
    let prefix = format!("{}/", root.to_string_lossy());
    let mut out = FileGaps::new();
    for (file, lines) in lines(lcov, &prefix) {
        out.entry(file).or_default().lines = lines;
    }
    for ((_, file, position), _) in seen_functions(report, root).iter().filter(|(_, ran)| !**ran) {
        let file = file.strip_prefix(&prefix).unwrap_or(file).to_owned();
        out.entry(file).or_default().functions.push(position[0].to_string());
    }
    let files = report.get("data").and_then(Value::as_array).into_iter().flatten().filter_map(|data| data.get("files"));
    for file in files.filter_map(Value::as_array).flatten() {
        let name = file.get("filename").and_then(Value::as_str).and_then(|name| name.strip_prefix(&prefix));
        let Some(name) = name else { continue };
        let missed: Vec<String> = seen_branches(file).iter().flat_map(missed).collect();
        out.entry(name.to_owned()).or_default().branches.extend(missed);
    }
    out.retain(|file, gaps| unit_of(file).is_some() && !gaps.is_empty());
    out
}

/// Lines with those that follow each other together: `3-5, 9`.
fn ranges(lines: &[u64]) -> String {
    let mut together: Vec<(u64, u64)> = Vec::new();
    for &line in lines {
        match together.last_mut() {
            Some((_, last)) if *last + 1 == line => *last = line,
            _ => together.push((line, line)),
        }
    }
    let one = |(first, last): &(u64, u64)| if first == last { first.to_string() } else { format!("{first}-{last}") };
    together.iter().map(one).collect::<Vec<_>>().join(", ")
}

/// The gaps of the units that `is_low` names, a file after another.
#[must_use]
pub fn text(gaps: &FileGaps, is_low: impl Fn(&str) -> bool) -> String {
    let mut out = String::new();
    for (file, gaps) in gaps.iter().filter(|(file, _)| unit_of(file).is_some_and(|unit| is_low(&unit))) {
        let _ = writeln!(out, "gaps {file}");
        if gaps.is_unloaded {
            out.push_str("  no program loads it\n");
            continue;
        }
        let kinds = [
            ("lines", ranges(&gaps.lines)),
            ("functions", gaps.functions.join(", ")),
            ("branches", gaps.branches.join(", ")),
        ];
        for (kind, places) in kinds.iter().filter(|(_, places)| !places.is_empty()) {
            let _ = writeln!(out, "  {kind}: {places}");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{FileGaps, Gaps, of_crates, ranges, text};
    use crate::json::parse;
    use std::path::Path;

    #[test]
    fn lines_that_follow_each_other_go_together() {
        assert_eq!(ranges(&[]), "");
        assert_eq!(ranges(&[3, 4, 5, 9, 11, 12]), "3-5, 9, 11-12");
    }

    #[test]
    fn the_gaps_of_a_crate_are_its_lines_its_functions_and_the_ways_of_its_branches() {
        let report = parse(
            r#"{"data":[{"files":[
            {"filename":"/r/crates/a/src/lib.rs","branches":[[4,8,4,12,3,0,0,0,4],[6,8,6,12,0,0,0,0,4],[7,1,7,2,1,1,0,0,4]]},
            {"filename":"/r/crates/a/tests/t.rs","branches":[[4,8,4,12,3,0,0,0,4]]},
            {"filename":"/elsewhere/lib.rs","branches":[[4,8,4,12,3,0,0,0,4]]}
            ],"functions":[
            {"count":0,"filenames":["/r/crates/a/src/lib.rs"],"regions":[[9,1,9,9]]},
            {"count":2,"filenames":["/r/crates/a/src/lib.rs"],"regions":[[3,1,5,2]]}
            ]}]}"#,
        )
        .expect("json");
        let lcov = "SF:/r/crates/a/src/lib.rs\nDA:3,1\nDA:9,0\nDA:10,0\nend_of_record\nSF:/elsewhere/lib.rs\nDA:1,0\n";
        let gaps = of_crates(&report, lcov, Path::new("/r"));
        assert_eq!(
            gaps,
            FileGaps::from([(
                "crates/a/src/lib.rs".to_owned(),
                Gaps {
                    is_unloaded: false,
                    lines: vec![9, 10],
                    functions: vec!["9".to_owned()],
                    branches: ["4:8 never false", "6:8 never true", "6:8 never false"].map(str::to_owned).to_vec(),
                }
            )])
        );
        assert_eq!(text(&gaps, |unit| unit == "b"), "");
        assert_eq!(
            text(&gaps, |unit| unit == "a"),
            "gaps crates/a/src/lib.rs\n  lines: 9-10\n  functions: 9\n  branches: 4:8 never false, 6:8 never true, 6:8 \
             never false\n"
        );
    }
}
