//! The formatter of rt source files (063 FR-002): one style, D-032, with no configuration. The new text is parsed
//! again, and it is given only when it has the same program and the same comments.

#![forbid(unsafe_code)]

mod comments;
mod doc;
mod print;
mod render;
mod same;
mod source;

use rtc_syntax::parse::{Comment, Parsed, parse_file};
pub use rtc_syntax::parse::{Diagnostic, FileKind};

use crate::source::Source;

/// The byte order mark, which a file keeps and offsets skip.
const MARK: char = '\u{feff}';

/// Why a file is left as it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// It has syntax errors.
    Syntax(Vec<Diagnostic>),
    /// The new text would be another program or lose a comment: a defect of the formatter.
    Changed,
}

/// The text of a file in the style of rt. The current thread needs the stack that parsing needs.
///
/// # Errors
///
/// The reason the file is left as it is.
pub fn format(text: &str, kind: FileKind) -> Result<String, Failure> {
    if let Some(text) = text.strip_prefix(MARK) {
        return format(text, kind).map(|formatted| format!("{MARK}{formatted}"));
    }
    // The errors keep the offsets of the text as it was given, and a break of two bytes becomes one after that.
    let unix = text.replace("\r\n", "\n").replace('\r', "\n");
    let Parsed { program, comments, diagnostics } = parse_file(unix.as_bytes(), kind);
    let Some(program) = program.filter(|_| diagnostics.is_empty()) else {
        return Err(Failure::Syntax(parse_file(text.as_bytes(), kind).diagnostics));
    };
    let source = Source { text: &unix, comments: &comments, tsx: kind == FileKind::Tsx };
    let (doc, order) = print::module(source, &program);
    let formatted = render::render(&doc, print::WIDTH);
    let again = parse_file(formatted.as_bytes(), kind);
    let Some(after) = again.program.filter(|_| again.diagnostics.is_empty()) else { return Err(Failure::Changed) };
    if !same::same(&program.body, &order, &after.body) || words(&comments) != words(&again.comments) {
        return Err(Failure::Changed);
    }
    Ok(formatted)
}

/// The texts of the comments without the spaces at the ends of their lines, sorted: sorting imports moves them.
fn words(comments: &[Comment]) -> Vec<String> {
    let text = |comment: &Comment| comment.text.lines().map(str::trim).collect::<Vec<_>>().join("\n").trim().to_owned();
    let mut texts: Vec<String> = comments.iter().map(text).collect();
    texts.sort_unstable();
    texts
}
