//! Parsing of one file (006 FR-001, FR-003): SWC in TypeScript mode with JSX for `.tsx` and standard decorators on, its
//! errors turned into diagnostics with rt's codes, at most [`MAX_ERRORS`] a file.

use rtc_swc::ast::{EsVersion, Module};
use rtc_swc::common::comments::{CommentKind, SingleThreadedComments};
use rtc_swc::common::{BytePos, Span, Spanned};
use rtc_swc::parser::error::{Error, SyntaxError};
use rtc_swc::parser::lexer::Lexer;
use rtc_swc::parser::{Parser, StringInput, Syntax, TsSyntax};

use crate::codes;

/// The most diagnostics one file reports.
pub const MAX_ERRORS: usize = 100;
/// The stack of the parser thread: deep enough for [`rtc_swc::parser::MAX_DEPTH`] levels of nesting in a debug build.
pub const PARSER_STACK: usize = 256 << 20;
/// The ECMAScript version of 003: the `ES2024` target of a project's `tsconfig.json`.
pub const ES_VERSION: EsVersion = EsVersion::Es2024;
/// The largest file SWC's 32-bit positions hold, counting from [`FIRST`].
pub const MAX_SOURCE: usize = (u32::MAX - FIRST - 1) as usize;
/// The byte order mark, which offsets skip.
const BOM: &[u8] = b"\xEF\xBB\xBF";
/// The position SWC gives the first byte of a file, after its byte order mark; 0 is its dummy position. The
/// byte offset of a position of the module is that position minus `FIRST`.
pub const FIRST: u32 = 1;

/// The kind of TypeScript file, from its extension.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    /// `.ts` and `.mts`.
    Ts,
    /// `.tsx`: JSX on.
    Tsx,
    /// `.d.ts`: declarations only.
    Dts,
}

/// One syntax error, its span in byte offsets counted after a byte order mark.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    /// A code of `contracts/syntax-codes.md`.
    pub code: &'static str,
    /// What is wrong.
    pub message: String,
    /// The first byte.
    pub start: u32,
    /// The byte after the last.
    pub end: u32,
}

/// A comment of the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comment {
    /// Whether it is a `/* */` block.
    pub block: bool,
    /// The text between the markers.
    pub text: String,
    /// The first byte of the comment.
    pub start: u32,
    /// The byte after its end.
    pub end: u32,
}

/// What parsing a file gives.
#[derive(Clone, Debug)]
pub struct Parsed {
    /// The module, unless an error stopped the parser.
    pub program: Option<Module>,
    /// The comments, in the order of the file.
    pub comments: Vec<Comment>,
    /// The syntax errors, in the order of the file, at most [`MAX_ERRORS`].
    pub diagnostics: Vec<Diagnostic>,
}

/// Parses a file on the current thread, whose stack must be [`PARSER_STACK`] for code nested near the limit: the
/// module graph parses on threads with that stack (006 FR-003, FR-015).
///
/// SWC stops at some errors. Parsing then goes on: the line of that error is blanked, keeping every byte offset, and
/// the file is parsed again for the errors after it, up to [`MAX_ERRORS`]. A file with such an error has no module.
#[must_use]
pub fn parse_file(bytes: &[u8], kind: FileKind) -> Parsed {
    parse_limited(bytes, kind, MAX_SOURCE)
}

/// The module of `text`, when it has no syntax error: for a text that may not be the whole of its code.
#[must_use]
pub fn parse_whole(text: &str, kind: FileKind) -> Option<Module> {
    if text.len() > MAX_SOURCE {
        return None;
    }
    let pass = parse_text(text, kind);
    pass.result.ok().filter(|_| pass.recovered.is_empty() && pass.too_deep.is_none())
}

/// [`parse_file`] with a size limit, which the unit tests lower.
fn parse_limited(bytes: &[u8], kind: FileKind, max: usize) -> Parsed {
    if bytes.len() > max {
        return one_error(codes::TOO_LARGE, format!("the file is larger than {max} bytes"), 0);
    }
    let skipped = if bytes.starts_with(BOM) { BOM.len() } else { 0 };
    let bytes = &bytes[skipped..];
    let text = match std::str::from_utf8(bytes) {
        Ok(text) => text,
        Err(error) => {
            let valid = error.valid_up_to();
            let message = format!("the file is not valid UTF-8 at byte {}", valid + skipped);
            return one_error(codes::INVALID_UTF8, message, valid);
        }
    };
    let first = parse_text(text, kind);
    if let Some(too_deep) = first.too_deep {
        return Parsed { program: None, comments: first.comments, diagnostics: vec![too_deep] };
    }
    let mut diagnostics = first.recovered;
    let program = match first.result {
        Ok(module) => Some(module),
        Err(fatal) => {
            recover(bytes, kind, fatal, &mut diagnostics);
            None
        }
    };
    diagnostics.sort_by_key(|d| (d.start, d.end));
    // SWC can report one fault twice, as a recovered error and as the one that stopped it, with different ends.
    diagnostics.dedup_by(|b, a| a.start == b.start && a.code == b.code);
    diagnostics.truncate(MAX_ERRORS);
    Parsed { program, comments: first.comments, diagnostics }
}

/// What one pass of SWC over a text gives.
struct Pass {
    /// The module, or the error that stopped the parser.
    result: Result<Module, Diagnostic>,
    /// The errors the parser recovered from.
    recovered: Vec<Diagnostic>,
    /// The nesting limit, when the code passed it.
    too_deep: Option<Diagnostic>,
    /// The comments.
    comments: Vec<Comment>,
}

/// One pass of SWC over a text no longer than `u32::MAX` bytes.
fn parse_text(text: &str, kind: FileKind) -> Pass {
    let syntax = Syntax::Typescript(TsSyntax {
        tsx: kind == FileKind::Tsx,
        decorators: true,
        dts: kind == FileKind::Dts,
        ..TsSyntax::default()
    });
    let length = u32::try_from(text.len()).unwrap_or(u32::MAX - FIRST - 1);
    let comments = SingleThreadedComments::default();
    let input = StringInput::new(text, BytePos(FIRST), BytePos(FIRST + length));
    let mut parser = Parser::new_from(Lexer::new(syntax, ES_VERSION, input, Some(&comments)));
    let result = parser.parse_module_then_comments().map_err(|e| from_error(&e));
    // `strict::with` says it with its alternative.
    let is_ours = |error: &&Error| !matches!(error.kind(), SyntaxError::TS2410 | SyntaxError::WithInStrict);
    let recovered = parser.take_errors().iter().filter(is_ours).map(from_error).collect();
    let too_deep = parser.too_deep().map(|span| diagnostic(codes::TOO_DEEP, SyntaxError::TooDeep.msg().into(), span));
    drop(parser);
    Pass { result, recovered, too_deep, comments: collect_comments(comments) }
}

/// Goes on after `fatal`, an error that stopped the parser: blanks its line and parses again, adding the new errors,
/// until a pass ends without such an error, the line is already blank or there are [`MAX_ERRORS`].
fn recover(bytes: &[u8], kind: FileKind, mut fatal: Diagnostic, diagnostics: &mut Vec<Diagnostic>) {
    let mut blanked = bytes.to_vec();
    loop {
        // Positions are below `MAX_SOURCE`, so they fit a `usize` on the 64-bit targets of D-002.
        let at = (fatal.start as usize).min(blanked.len());
        add(diagnostics, fatal);
        if diagnostics.len() >= MAX_ERRORS || !blank_line(&mut blanked, at) {
            return;
        }
        // Blanking replaces whole lines of UTF-8 with ASCII spaces, so the text stays UTF-8 and nothing is replaced.
        let pass = parse_text(&String::from_utf8_lossy(&blanked), kind);
        for diagnostic in pass.recovered {
            add(diagnostics, diagnostic);
        }
        // Every pass blanks a line that held more than spaces, so the loop ends.
        match pass.result {
            Err(next) => fatal = next,
            Ok(_) => return,
        }
    }
}

/// Adds a diagnostic that a pass before did not give.
fn add(diagnostics: &mut Vec<Diagnostic>, diagnostic: Diagnostic) {
    if !diagnostics.contains(&diagnostic) {
        diagnostics.push(diagnostic);
    }
}

/// Replaces with spaces every byte of the line around `at` but its line breaks; false when there was nothing to blank.
fn blank_line(bytes: &mut [u8], at: usize) -> bool {
    let is_break = |b: &u8| *b == b'\n' || *b == b'\r';
    let start = bytes[..at].iter().rposition(is_break).map_or(0, |i| i + 1);
    let end = bytes[at..].iter().position(is_break).map_or(bytes.len(), |i| at + i);
    let line = &mut bytes[start..end];
    if line.iter().all(u8::is_ascii_whitespace) {
        return false;
    }
    line.fill(b' ');
    true
}

/// The result for a file that cannot be parsed at all: one diagnostic over the byte at `at`, which is below
/// [`MAX_SOURCE`].
fn one_error(code: &'static str, message: String, at: usize) -> Parsed {
    let start = u32::try_from(at).unwrap_or(u32::MAX);
    let diagnostic = Diagnostic { code, message, start, end: start.saturating_add(1) };
    Parsed { program: None, comments: Vec::new(), diagnostics: vec![diagnostic] }
}

/// The diagnostic of an SWC error.
fn from_error(error: &Error) -> Diagnostic {
    diagnostic(codes::code(error.kind()), error.kind().msg().into_owned(), error.span())
}

/// A diagnostic over an SWC span.
fn diagnostic(code: &'static str, message: String, span: Span) -> Diagnostic {
    Diagnostic { code, message, start: offset(span.lo), end: offset(span.hi) }
}

/// The byte offset of an SWC position.
pub(crate) fn offset(pos: BytePos) -> u32 {
    pos.0.saturating_sub(FIRST)
}

/// The comments SWC kept, leading and trailing, in the order of the file.
fn collect_comments(comments: SingleThreadedComments) -> Vec<Comment> {
    let (leading, trailing) = comments.take_all();
    let mut all: Vec<Comment> = [leading, trailing]
        .into_iter()
        .flat_map(|map| map.take().into_values().flatten())
        .map(|c| Comment {
            block: c.kind == CommentKind::Block,
            text: c.text.to_string(),
            start: offset(c.span.lo),
            end: offset(c.span.hi),
        })
        .collect();
    all.sort_by_key(|c| c.start);
    all
}

#[cfg(test)]
mod tests {
    use super::{FileKind, MAX_SOURCE, parse_limited};
    use crate::codes;

    #[test]
    fn a_file_over_the_limit_is_one_diagnostic() {
        let parsed = parse_limited(b"const a = 1;", FileKind::Ts, 4);
        assert!(parsed.program.is_none());
        assert_eq!(parsed.diagnostics.len(), 1);
        assert_eq!(parsed.diagnostics[0].code, codes::TOO_LARGE);
        assert!(parsed.diagnostics[0].message.contains("larger than 4 bytes"));
        assert!(parse_limited(b"const a = 1;", FileKind::Ts, 12).diagnostics.is_empty());
        assert_eq!(MAX_SOURCE, 4_294_967_293);
    }

    #[test]
    fn the_with_statement_is_for_the_rules_of_the_language() {
        let parsed = parse_limited(b"with (Math) {}", FileKind::Ts, MAX_SOURCE);
        assert!(parsed.program.is_some());
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    }
}
