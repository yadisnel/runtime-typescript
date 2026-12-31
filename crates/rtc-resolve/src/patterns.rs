//! The patterns that a program gives to `route` of `rt:http`, as `/users/:id`. `std/web/patterns.ts` has the same rules
//! for those that are not known when the program is checked.

use std::collections::BTreeSet;

use crate::routes;

const PARAMETER: char = ':';
const REST: char = '*';
/// What a pattern may not have: the path of a URL ends at the first two, and the segments are decoded before the search.
const REFUSED: [char; 3] = ['?', '#', '%'];

/// The name of the parameter that `segment` is, if it is one.
fn parameter(segment: &str) -> Option<&str> {
    segment.strip_prefix([PARAMETER, REST])
}

fn is_name(text: &str) -> bool {
    let is_of_name = |char: char| char.is_ascii_alphanumeric() || char == '_' || char == '$' || !char.is_ascii();
    text.chars().next().is_some_and(|first| !first.is_ascii_digit()) && text.chars().all(is_of_name)
}

fn segments(pattern: &str) -> Vec<&str> {
    let path = pattern.strip_prefix('/').unwrap_or(pattern);
    if path.is_empty() { Vec::new() } else { path.split('/').collect() }
}

/// What is wrong with a segment, if anything is.
fn problem_of(segment: &str, is_last: bool) -> Option<String> {
    if segment.is_empty() {
        return Some("it has an empty segment".to_owned());
    }
    if segment == "." || segment == ".." {
        return Some(format!("no path has the segment `{segment}`"));
    }
    if let Some(name) = parameter(segment) {
        if !is_name(name) {
            return Some(format!("`{segment}` has no name of a parameter"));
        }
        return (segment.starts_with(REST) && !is_last).then(|| format!("`{segment}` is not at the end"));
    }
    segment.contains([PARAMETER, REST]).then(|| format!("the parameter in `{segment}` is not a whole segment"))
}

/// What is wrong with `pattern`, if anything is.
#[must_use]
pub fn problem(pattern: &str) -> Option<String> {
    if !pattern.starts_with('/') {
        return Some("it does not begin with `/`".to_owned());
    }
    if let Some(refused) = REFUSED.into_iter().find(|char| pattern.contains(*char)) {
        return Some(format!("it has `{refused}`"));
    }
    let segments = segments(pattern);
    let mut names = BTreeSet::new();
    for (at, segment) in segments.iter().enumerate() {
        let problem = problem_of(segment, at + 1 == segments.len());
        if problem.is_some() {
            return problem;
        }
        if let Some(name) = parameter(segment).filter(|name| !names.insert(*name)) {
            return Some(format!("it has the parameter `{name}` twice"));
        }
    }
    routes::reserved(pattern).map(|prefix| format!("the runtime answers the paths under `{prefix}`"))
}

/// The names of the parameters of a pattern without a [`problem`]; that of a catch-all begins with `*`.
#[must_use]
pub fn parameters(pattern: &str) -> Vec<String> {
    let named = segments(pattern).into_iter().filter(|segment| parameter(segment).is_some());
    named.map(|segment| segment.strip_prefix(PARAMETER).unwrap_or(segment).to_owned()).collect()
}

/// Whether two patterns are of the same paths.
#[must_use]
pub fn are_same(one: &str, other: &str) -> bool {
    routes::is_same(one, other)
}
