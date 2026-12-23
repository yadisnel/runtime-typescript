//! Comments that expect an error where there is none (TS2578). No comment turns the checker off (063,
//! `contracts/api-fmt-lint.md`): the error that one expects is reported too.

use rtc_syntax::parse::Comment;

use crate::{Diagnostic, codes};

/// How a comment that expects an error on the next line starts.
const EXPECTS: &str = "@ts-expect-error";

/// How the comment of a file that asks not to be checked starts: what it expects is not looked at.
const UNCHECKED: &str = "@ts-nocheck";

/// The errors of the comments of the file `file`, whose text is `text`, that expect one of `found` and have none.
pub(crate) fn check(file: usize, text: &str, comments: &[Comment], found: &[Diagnostic]) -> Vec<Diagnostic> {
    if comments.iter().any(|comment| starts_with(comment, UNCHECKED)) {
        return Vec::new();
    }
    let lines = Lines::of(text);
    let expecting: Vec<(usize, &Comment)> = comments
        .iter()
        .filter(|c| starts_with(c, EXPECTS))
        .map(|comment| (lines.at(comment.end - 1), comment))
        .collect();
    let mut used = std::collections::HashSet::new();
    for diagnostic in found.iter().filter(|diagnostic| diagnostic.file == file) {
        let mut line = lines.at(diagnostic.start);
        // The lines between that are empty or a comment do not count.
        while line > 0 {
            line -= 1;
            if expecting.iter().any(|(at, _)| *at == line) {
                used.insert(line);
                break;
            }
            let written = lines.text(line).trim();
            if !written.is_empty() && !written.starts_with("//") {
                break;
            }
        }
    }
    let unused = expecting.into_iter().filter(|(line, _)| !used.contains(line));
    unused.map(|(_, comment)| unused_directive(file, comment)).collect()
}

fn unused_directive(file: usize, comment: &Comment) -> Diagnostic {
    Diagnostic {
        code: codes::for_official(2578),
        file,
        start: comment.start,
        end: comment.end,
        message: format!("Unused '{EXPECTS}' directive."),
        label: String::new(),
        official: 2578,
    }
}

/// Whether the last line of `comment` starts with `directive`.
fn starts_with(comment: &Comment, directive: &str) -> bool {
    let last = comment.text.lines().next_back().unwrap_or_default();
    let marks: &[char] = if comment.block { &['/', '*'] } else { &['/'] };
    last.trim_start().trim_start_matches(marks).trim_start().starts_with(directive)
}

/// The lines of a text.
struct Lines<'a> {
    text: &'a str,
    starts: Vec<usize>,
}

impl<'a> Lines<'a> {
    fn of(text: &'a str) -> Self {
        let after_breaks = text.match_indices('\n').map(|(at, _)| at + 1);
        Self { text, starts: std::iter::once(0).chain(after_breaks).collect() }
    }

    /// The line of the byte `offset`, from 0.
    fn at(&self, offset: u32) -> usize {
        self.starts.partition_point(|start| *start <= offset as usize) - 1
    }

    fn text(&self, line: usize) -> &'a str {
        let end = self.starts.get(line + 1).copied().unwrap_or(self.text.len());
        &self.text[self.starts[line]..end]
    }
}
