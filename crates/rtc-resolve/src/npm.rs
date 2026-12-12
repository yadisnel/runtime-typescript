//! What `module::not-declared` adds for an npm package (006 FR-007): that npm packages are not supported, and the rt
//! modules that cover the package, from `data/npm-top.txt` and `data/npm-alternatives.toml`.

/// The 500 most downloaded npm packages, one per line after the comment lines.
const TOP: &str = include_str!("../data/npm-top.txt");
/// The suggestions per package: `"<package>" = ["<suggestion>", …]`.
const ALTERNATIVES: &str = include_str!("../data/npm-alternatives.toml");

/// The suggestions for `package`, if the table has them.
#[must_use]
pub fn alternatives(package: &str) -> Option<Vec<String>> {
    entries().find(|(name, _)| *name == package).map(|(_, suggestions)| suggestions)
}

/// Every package of the table with its suggestions, in the order of the file.
pub fn entries() -> impl Iterator<Item = (&'static str, Vec<String>)> {
    ALTERNATIVES.lines().filter(|line| line.starts_with('"')).filter_map(parse_line)
}

/// One line of the table: a quoted name, `=`, and a list of quoted suggestions.
fn parse_line(line: &'static str) -> Option<(&'static str, Vec<String>)> {
    let (name, list) = line.split_once(" = ")?;
    let name = name.strip_prefix('"')?.strip_suffix('"')?;
    let list = list.strip_prefix('[')?.strip_suffix(']')?;
    let suggestions: Option<Vec<String>> =
        list.split(", ").map(|s| s.strip_prefix('"')?.strip_suffix('"').map(str::to_owned)).collect();
    suggestions.map(|s| (name, s))
}

/// Whether `package` is one of the 500 most downloaded npm packages.
#[must_use]
pub fn is_top(package: &str) -> bool {
    TOP.lines().filter(|line| !line.starts_with('#')).any(|line| line == package)
}

/// The note `module::not-declared` adds for an npm package, if `package` is one.
#[must_use]
pub fn note(package: &str) -> Option<String> {
    let suggestions = alternatives(package);
    if suggestions.is_none() && !is_top(package) {
        return None;
    }
    let base = format!("`{package}` is an npm package, and rt does not use npm packages");
    Some(match suggestions {
        Some(list) => format!("{base}: for what it does, use {}", list.join(" or ")),
        None => format!("{base}: look for an `rt:` module, or a package of the rt registry"),
    })
}

#[cfg(test)]
mod tests {
    use super::parse_line;

    #[test]
    fn a_malformed_line_is_left_out() {
        for line in ["\"a\" = [\"x\"", "\"a\" [\"x\"]", "a = [\"x\"]", "\"a = [\"x\"]", "\"a\" = [x]", "\"a\" = [\"x]"]
        {
            assert_eq!(parse_line(line), None, "{line}");
        }
        assert_eq!(parse_line("\"a\" = [\"x\", \"y\"]"), Some(("a", vec!["x".to_owned(), "y".to_owned()])));
    }
}
