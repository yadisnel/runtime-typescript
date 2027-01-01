//! The head of a file of content: the YAML between two lines `---` at its start.

use rt_json_core::{Value, YamlError, parse_yaml};

const FENCE: &str = "---";

/// A file of content in its parts.
#[derive(Clone, Debug, PartialEq)]
pub struct Content<'t> {
    /// What its head says; nothing when it has none.
    pub data: Option<Value>,
    /// The text after the head.
    pub body: &'t str,
    /// The line of the file, from 1, where that text starts.
    pub line: usize,
}

/// What is wrong with a head, and where in the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// What is wrong.
    pub message: String,
    /// From 1.
    pub line: usize,
    /// In bytes, from 1.
    pub column: usize,
}

/// The parts of a file of content.
///
/// ```
/// let content = rtc_content::frontmatter::split("---\ntitle: One\n---\nText\n").unwrap();
/// assert_eq!((content.body, content.line), ("Text\n", 4));
/// ```
///
/// # Errors
///
/// When the head does not end or is not YAML.
pub fn split(text: &str) -> Result<Content<'_>, Problem> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let whole = Content { data: None, body: text, line: 1 };
    let Some((first, rest)) = text.split_once('\n') else { return Ok(whole) };
    if first.trim_end() != FENCE {
        return Ok(whole);
    }
    let mut at = 0;
    for (count, line) in rest.split_inclusive('\n').enumerate() {
        if line.trim_end() == FENCE {
            let data = parse_yaml(&rest.as_bytes()[..at]).map_err(|error| Problem {
                message: said(&error),
                line: error.line + 1,
                column: error.column,
            })?;
            // The end of the file may be in the line of the fence.
            let after = usize::from(line.ends_with('\n'));
            return Ok(Content { data: Some(data), body: &rest[at + line.len()..], line: count + 2 + after });
        }
        at += line.len();
    }
    Err(Problem { message: "the head of the file has no line `---` at its end".to_owned(), line: 1, column: 1 })
}

/// The data of a file that is only YAML.
///
/// # Errors
///
/// When it is not YAML.
pub fn yaml(text: &str) -> Result<Value, Problem> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    parse_yaml(text.as_bytes()).map_err(|error| Problem {
        message: said(&error),
        line: error.line,
        column: error.column,
    })
}

/// What an error says, without its place in the text.
fn said(error: &YamlError) -> String {
    let said = error.to_string();
    said.split_once(" at line ").map_or(said.as_str(), |(said, _)| said).to_owned()
}
