//! The page of a code in the catalogue (016 FR-004): `catalogue/<family>/<name>.md`, a block of fields between lines
//! `+++` and the explanation in Markdown with its examples. The build script reads the pages with this same module.

/// A page, read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    /// `error`, `warning` or `note`.
    pub severity: String,
    /// What the code means, in one sentence.
    pub summary: String,
    /// What to do, in general.
    pub help: String,
    /// The explanation, in Markdown.
    pub text: String,
}

const FENCE: &str = "+++\n";

/// Reads a page.
///
/// # Errors
///
/// What the page lacks or has wrong, in one line.
pub fn parse(page: &str) -> Result<Page, String> {
    let rest = page.strip_prefix(FENCE).ok_or("the page does not start with `+++`")?;
    let (fields, text) = rest.split_once("\n+++\n").ok_or("the fields have no closing `+++`")?;
    let mut out =
        Page { severity: String::new(), summary: String::new(), help: String::new(), text: text.trim().to_owned() };
    for line in fields.lines() {
        let (key, value) = line.split_once(" = ").ok_or_else(|| format!("`{line}` is not `key = \"value\"`"))?;
        let slot = match key {
            "severity" => &mut out.severity,
            "summary" => &mut out.summary,
            "help" => &mut out.help,
            _ => return Err(format!("`{key}` is not a field")),
        };
        if !slot.is_empty() {
            return Err(format!("`{key}` is given twice"));
        }
        *slot = string(value)?;
    }
    if !["error", "warning", "note"].contains(&out.severity.as_str()) {
        return Err(format!("`{}` is not a severity", out.severity));
    }
    for (name, value) in [("summary", &out.summary), ("help", &out.help), ("explanation", &out.text)] {
        if value.is_empty() {
            return Err(format!("the page has no {name}"));
        }
    }
    Ok(out)
}

/// The text of a string between double quotes, with `\"` and `\\` as its escapes.
fn string(value: &str) -> Result<String, String> {
    let wrong = || format!("{value} is not a string between double quotes");
    let inner = value.strip_prefix('"').and_then(|v| v.strip_suffix('"')).ok_or_else(wrong)?;
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some(escaped @ ('"' | '\\')) => out.push(escaped),
                _ => return Err(wrong()),
            },
            '"' => return Err(wrong()),
            c => out.push(c),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::{Page, parse};

    const FIELDS: &str = "+++\nseverity = \"error\"\nsummary = \"a \\\"b\\\"\"\nhelp = \"c \\\\d\"\n+++\n";

    #[test]
    fn a_page_has_its_fields_and_its_text() {
        let page = parse(&format!("{FIELDS}\nWhy.\n")).expect("a page");
        let expected =
            Page { severity: "error".into(), summary: "a \"b\"".into(), help: "c \\d".into(), text: "Why.".into() };
        assert_eq!(page, expected);
    }

    #[test]
    fn a_page_with_something_wrong_says_what() {
        let error = |page: &str| parse(page).expect_err("a wrong page");
        assert_eq!(error("text"), "the page does not start with `+++`");
        assert_eq!(error("+++\nhelp = \"x\"\n"), "the fields have no closing `+++`");
        assert_eq!(error("+++\nhelp\n+++\nx"), "`help` is not `key = \"value\"`");
        assert_eq!(error("+++\nother = \"x\"\n+++\nx"), "`other` is not a field");
        assert_eq!(error("+++\nhelp = \"x\"\nhelp = \"y\"\n+++\nx"), "`help` is given twice");
        assert_eq!(error("+++\nseverity = \"bad\"\n+++\nx"), "`bad` is not a severity");
        assert_eq!(error("+++\nseverity = \"note\"\n+++\nx"), "the page has no summary");
        assert_eq!(error("+++\nseverity = \"note\"\nsummary = \"s\"\n+++\nx"), "the page has no help");
        assert_eq!(error(FIELDS), "the page has no explanation");
        for value in ["x", "\"x", "\"a\"b\"", "\"a\\n\"", "\"a\\\""] {
            assert_eq!(
                error(&format!("+++\nhelp = {value}\n+++\nx")),
                format!("{value} is not a string between double quotes")
            );
        }
    }
}
