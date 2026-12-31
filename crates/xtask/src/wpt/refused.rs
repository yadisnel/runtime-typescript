//! The tests that rt does not compile on purpose: each one breaks a rule of the strict subset. They have a table with
//! the rule, `<test>\t<rule>\t<types>`, and each run checks that the same rule still refuses them.

use std::fmt::Write as _;
use std::path::Path;

use super::{Group, HARNESS, groups, module};
use crate::judge::{Types, typed_names};

/// The table, in [`super::FOLDER`].
pub(super) const REFUSED: &str = "refused.tsv";

/// A test that a rule refuses, with the types that its names need.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    /// The name of the test.
    pub name: String,
    /// The code of the rule.
    pub rule: String,
    /// The types of its names.
    pub types: Types,
}

/// The first strict rule that rt's checker finds broken in `module`, written as the entry of a program.
pub(super) fn strict_rule(module: &str, harness: &str) -> Option<String> {
    let files = [rtc_types::File { name: "main.ts", text: module }, rtc_types::File { name: HARNESS, text: harness }];
    let found = rtc_types::check(&files).diagnostics;
    found.iter().find(|d| d.file == 0 && d.code.starts_with("strict::")).map(|d| d.code.to_owned())
}

/// The text of the table.
pub(super) fn table(refused: &[Refused]) -> String {
    let mut text = String::new();
    for Refused { name, rule, types } in refused {
        let _ = writeln!(text, "{}", format!("{name}\t{rule}\t{}", typed_names(types)).trim_end());
    }
    text
}

/// The tests of the text of the table whose name has `filter`, each with its rule.
///
/// # Errors
///
/// A line without a rule.
pub(super) fn listed(table: &str, filter: &str) -> Result<Vec<(Group, String)>, String> {
    let mut listed = Vec::new();
    for line in table.lines() {
        let mut parts = line.splitn(3, '\t');
        let (name, rule, types) = (parts.next(), parts.next(), parts.next());
        let (Some(name), Some(rule)) = (name, rule.filter(|rule| rule.starts_with("strict::"))) else {
            return Err(format!("{REFUSED}: `{line}` has no rule"));
        };
        let test = groups(&format!("{name}\t{}", types.unwrap_or_default()), filter);
        listed.extend(test.into_iter().map(|group| (group, rule.to_owned())));
    }
    Ok(listed)
}

/// Why the test of `group` is no longer one that `rule` refuses.
pub(super) fn changed(suite: &Path, group: &Group, rule: &str, harness: &str) -> Option<String> {
    let found = match module(suite, group, harness) {
        Ok(text) => strict_rule(&text, harness),
        Err(why) => return Some(why),
    };
    match found {
        Some(found) if found == rule => None,
        Some(found) => Some(format!("{found} refuses it, and {REFUSED} says {rule}")),
        None => Some(format!("no strict rule refuses it, and {REFUSED} says {rule}")),
    }
}
