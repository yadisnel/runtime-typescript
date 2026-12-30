//! The metrics that `std/` counts are those of the contract, and the other way round (053 FR-003).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

const CONTRACT: &str = "specs/053-observability/contracts/builtin-metrics.md";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The names that begin with `rt_` between two `quote`, but not the text of a constant, such as the name of a bucket.
fn names(text: &str, quote: char) -> BTreeSet<String> {
    let start = format!("{quote}rt_");
    let found = text.match_indices(&start).filter(|(at, _)| !text[..*at].trim_end().ends_with('='));
    found.filter_map(|(at, _)| text[at + 1..].split(quote).next()).map(str::to_owned).collect()
}

fn in_folder(folder: &Path, out: &mut BTreeSet<String>) {
    for entry in fs::read_dir(folder).expect("a folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            in_folder(&path, out);
        } else if path.extension().is_some_and(|kind| kind == "ts") {
            out.extend(names(&fs::read_to_string(&path).expect("a module"), '"'));
        }
    }
}

#[test]
fn the_contract_has_every_metric_of_the_library() {
    let contract = fs::read_to_string(root().join(CONTRACT)).expect("the contract");
    let rows = contract.lines().filter_map(|line| line.strip_prefix("| ")?.split(" | ").next());
    let told: BTreeSet<String> = rows.flat_map(|cell| names(cell, '`')).collect();
    let mut counted = BTreeSet::new();
    in_folder(&root().join("std"), &mut counted);
    assert!(counted.len() > 20, "{counted:?}");
    assert_eq!(told, counted);
}
