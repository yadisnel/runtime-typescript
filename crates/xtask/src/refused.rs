//! The tests of the conformance suites ([`crate::test262`] and [`crate::wpt`]) that rt does not compile on purpose: each
//! one breaks a rule of the strict subset. They have a table with the rule, `<test>\t<rule>\t<types>`, and each run
//! checks that the same rule still refuses them.

use std::fmt::Write as _;

use crate::judge::{Judged, Types, kept, typed_names};

/// The table, beside the selection.
pub(crate) const REFUSED: &str = "refused.tsv";
/// The harness, beside the module of a test.
const HARNESS: &str = "harness.ts";
/// What the codes of the rules start with.
const STRICT: &str = "strict::";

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

/// The first strict rule that rt's checker finds broken in `module`, written as the entry of a program, which may wait
/// at its top level.
pub(crate) fn strict_rule(module: &str, harness: &str) -> Option<String> {
    let files = [rtc_types::File { name: "main.ts", text: module }, rtc_types::File { name: HARNESS, text: harness }];
    let found = rtc_types::check(&files).diagnostics;
    found.iter().find(|d| d.file == 0 && d.code.starts_with(STRICT)).map(|d| d.code.to_owned())
}

/// Splits the tests with the types of their names and why each is left out: which are kept, why the others are not, and
/// those of them that a strict rule refuses.
pub(crate) fn split(tests: Vec<(String, Types, Option<String>)>) -> (Vec<Judged>, Vec<Refused>) {
    let (mut judged, mut refused) = (Vec::new(), Vec::new());
    for (name, types, why) in tests {
        if let Some(rule) = why.as_ref().filter(|why| why.starts_with(STRICT)) {
            refused.push(Refused { name: name.clone(), rule: rule.clone(), types: types.clone() });
        }
        judged.push((name, why.map_or(Ok(types), Err)));
    }
    refused.sort_by(|a, b| a.name.cmp(&b.name));
    (judged, refused)
}

/// The text of the table.
pub(crate) fn table(refused: &[Refused]) -> String {
    let mut text = String::new();
    for Refused { name, rule, types } in refused {
        let _ = writeln!(text, "{}", format!("{name}\t{rule}\t{}", typed_names(types)).trim_end());
    }
    text
}

/// The tests of the text of the table whose name has `filter`.
///
/// # Errors
///
/// A line without a rule.
pub(crate) fn listed(table: &str, filter: &str) -> Result<Vec<Refused>, String> {
    let mut listed = Vec::new();
    for line in table.lines() {
        let mut parts = line.splitn(3, '\t');
        let (name, rule, types) = (parts.next(), parts.next(), parts.next());
        let (Some(name), Some(rule)) = (name, rule.filter(|rule| rule.starts_with(STRICT))) else {
            return Err(format!("{REFUSED}: `{line}` has no rule"));
        };
        let test = kept(&format!("{name}\t{}", types.unwrap_or_default()), filter);
        listed.extend(test.into_iter().map(|(name, types)| Refused { name, rule: rule.to_owned(), types }));
    }
    Ok(listed)
}

/// Why the test with the text `module` is no longer one that `rule` refuses.
pub(crate) fn changed(module: Result<String, String>, rule: &str, harness: &str) -> Option<String> {
    let found = match module {
        Ok(text) => strict_rule(&text, harness),
        Err(why) => return Some(why),
    };
    match found {
        Some(found) if found == rule => None,
        Some(found) => Some(format!("{found} refuses it, and {REFUSED} says {rule}")),
        None => Some(format!("no strict rule refuses it, and {REFUSED} says {rule}")),
    }
}
