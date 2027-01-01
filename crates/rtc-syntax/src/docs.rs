//! The documentation of a declaration: the `/** … */` before it.

/// The documentation before the byte `start` of a text: what a `/** … */` says there, without its asterisks.
#[must_use]
pub fn documentation(text: &str, start: u32) -> Option<String> {
    let before = text.get(..start as usize)?.trim_end();
    let before = before.strip_suffix("*/")?;
    // An example may have `"/files/*path"`, so the one that begins a line goes before the nearest one.
    let starts_line = |at: &usize| {
        let line = before[..*at].trim_end_matches([' ', '\t']);
        line.is_empty() || line.ends_with('\n')
    };
    let mut starts =
        before.rmatch_indices("/*").map(|(at, _)| at).take_while(|at| !before[*at..].contains("*/")).peekable();
    let nearest = *starts.peek()?;
    let comment = &before[starts.find(starts_line).unwrap_or(nearest)..];
    let lines = comment.strip_prefix("/**")?.lines();
    let lines = lines.map(|line| {
        let line = line.trim();
        line.strip_prefix('*').map_or(line, |line| line.strip_prefix(' ').unwrap_or(line)).trim_end()
    });
    let said = lines.collect::<Vec<_>>().join("\n");
    let said = said.trim();
    (!said.is_empty()).then(|| said.to_owned())
}

/// Whether the documentation before the byte `start` of a text has a tag, as `@internal`.
#[must_use]
pub fn has_tag(text: &str, start: u32, tag: &str) -> bool {
    let is_tag =
        |line: &str| line.trim().strip_prefix(tag).is_some_and(|rest| !rest.starts_with(char::is_alphanumeric));
    documentation(text, start).is_some_and(|said| said.lines().any(is_tag))
}

#[cfg(test)]
mod tests {
    use super::{documentation, has_tag};

    #[test]
    fn a_tag_is_a_line_of_the_documentation() {
        let at = |text: &str| has_tag(text, u32::try_from(text.len()).expect("short"), "@internal");
        assert!(at("/** @internal */ ") && at("/**\n * What.\n * @internal for the tests\n */\n"));
        assert!(
            !at("/* @internal */ ") && !at("/** @internals */") && !at("/** Not @internal */") && !at("// @internal\n")
        );
        assert!(!at("/** @internal */ const a = 1; "));
        let text = "/** What.\n * More. */\n";
        let said = documentation(text, u32::try_from(text.len()).expect("short"));
        assert_eq!(said.as_deref(), Some("What.\nMore."));
    }

    #[test]
    fn a_path_with_an_asterisk_begins_no_comment() {
        let said = |text: &str| documentation(text, u32::try_from(text.len()).expect("short"));
        let text = "/** Other. */\nconst a = 1;\n  /**\n   * One.\n   * route(\"/files/*path\")\n   */\n  ";
        assert_eq!(said(text).as_deref(), Some("One.\nroute(\"/files/*path\")"));
        assert_eq!(said("/** Other. */ f(/** One. */ ").as_deref(), Some("One."));
        assert_eq!(said("/** Other. */ f(/* One. */ "), None);
    }
}
