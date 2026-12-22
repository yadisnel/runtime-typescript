//! `lint::todo-comment` and `lint::disable-comment`.

use rtc_diag::{Code, Diagnostic, Span};
use rtc_syntax::parse::Comment;

use crate::module::Module;
use crate::words;

/// The words that leave work for later.
const UNFINISHED: [&str; 3] = ["TODO", "FIXME", "XXX"];

/// How the comments that silence a tool start.
const SILENCERS: [&str; 17] = [
    "eslint-disable",
    "eslint-enable",
    "@ts-ignore",
    "@ts-nocheck",
    "@ts-expect-error",
    "biome-ignore",
    "deno-lint-ignore",
    "deno-fmt-ignore",
    "prettier-ignore",
    "tslint:disable",
    "oxlint-disable",
    "stylelint-disable",
    "istanbul ignore",
    "c8 ignore",
    "v8 ignore",
    "rt-ignore",
    "rt-disable",
];

/// How many bytes `//` and `/*` take.
pub const MARKER: usize = 2;

/// The place of a piece of the text of a comment.
pub fn piece(module: &Module<'_>, comment: &Comment, at: usize, length: usize) -> Span {
    let end = |bytes: usize| comment.start + u32::try_from(MARKER + bytes).unwrap_or(u32::MAX);
    module.span(end(at), end(at + length))
}

/// The comments that leave work for later.
pub fn unfinished(module: &Module<'_>, out: &mut Vec<Diagnostic>) {
    for comment in &module.comments {
        for (at, word) in words::of_text(&comment.text).into_iter().filter(|(_, word)| UNFINISHED.contains(word)) {
            let span = piece(module, comment, at, word.len());
            let message = format!("a `{word}` leaves work for later");
            out.push(Code::LintTodoComment.diagnostic(message).at(span, "do it now"));
        }
    }
}

/// The comments that turn a tool off, each at the start of a line.
pub fn silencers(module: &Module<'_>, out: &mut Vec<Diagnostic>) {
    for comment in &module.comments {
        let mut line_start = 0;
        for line in comment.text.split_inclusive('\n') {
            let text = line.trim_start_matches(|c: char| c.is_whitespace() || c == '*');
            let at = line_start + line.len() - text.len();
            line_start += line.len();
            let lower = text.to_ascii_lowercase();
            if let Some(silencer) = SILENCERS.iter().find(|silencer| lower.starts_with(**silencer)) {
                let message = format!("`{silencer}` hides a finding instead of fixing it");
                let span = piece(module, comment, at, silencer.len());
                out.push(Code::LintDisableComment.diagnostic(message).at(span, "remove it"));
            }
        }
    }
}
