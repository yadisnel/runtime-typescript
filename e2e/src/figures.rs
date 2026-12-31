//! The metrics that the contract gives to a program, and the text that a server has of them.

use crate::toolchain::root;

const CONTRACT: &str = "contracts/builtin-metrics.md";

/// The metrics of the contract, each with its type.
///
/// # Panics
///
/// When the contract cannot be read.
#[must_use]
pub fn promised() -> Vec<(String, &'static str)> {
    let contract = std::fs::read_to_string(root().join(CONTRACT)).expect("the contract");
    let rows = contract.lines().filter_map(|line| line.strip_prefix("| `")?.split_once(" | "));
    rows.flat_map(|(names, rest)| {
        let names = names.split('`').filter(|name| name.starts_with("rt_"));
        names.map(|name| (name.to_owned(), kind(name, rest))).collect::<Vec<_>>()
    })
    .collect()
}

/// A row with several metrics has its counters and its histogram.
fn kind(name: &str, rest: &str) -> &'static str {
    if rest.starts_with("gauge") {
        "gauge"
    } else if name.ends_with("_total") {
        "counter"
    } else {
        "histogram"
    }
}

/// Those of `promised` that `text`, what a server answers, does not declare with their type.
#[must_use]
pub fn missing(text: &str, promised: &[(String, &str)]) -> Vec<String> {
    let lines = promised.iter().map(|(name, kind)| format!("# TYPE {name} {kind}"));
    lines.filter(|line| !text.lines().any(|own| own == line)).collect()
}
