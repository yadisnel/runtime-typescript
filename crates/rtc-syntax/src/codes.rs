//! The codes of 006 FR-003: every kind of SWC's `SyntaxError` has a family (`SyntaxError::family`, an exhaustive
//! `match` beside the kind's message), and every family one code of `contracts/syntax-codes.md`.

use rtc_swc::parser::error::{ErrorFamily, SyntaxError};

/// A token the grammar does not allow where it stands.
pub const UNEXPECTED_TOKEN: &str = "syntax::unexpected-token";
/// A string with no closing quote.
pub const UNTERMINATED_STRING: &str = "syntax::unterminated-string";
/// A template literal with no closing backtick.
pub const UNTERMINATED_TEMPLATE: &str = "syntax::unterminated-template";
/// A regular expression with no closing `/`.
pub const UNTERMINATED_REGEX: &str = "syntax::unterminated-regex";
/// A number literal that is not valid.
pub const INVALID_NUMBER: &str = "syntax::invalid-number";
/// Code nested more than [`rtc_swc::parser::MAX_DEPTH`] levels.
pub const TOO_DEEP: &str = "syntax::too-deep";
/// An escape sequence that is not valid.
pub const INVALID_ESCAPE: &str = "syntax::invalid-escape";
/// A JSX element that is never closed.
pub const JSX_UNCLOSED: &str = "syntax::jsx-unclosed";
/// A JSX closing tag that does not match its opening tag.
pub const JSX_MISMATCH: &str = "syntax::jsx-mismatch";
/// A reserved word used as a name.
pub const RESERVED_WORD: &str = "syntax::reserved-word";
/// A file that is not valid UTF-8.
pub const INVALID_UTF8: &str = "syntax::invalid-utf8";
/// A file larger than SWC's positions hold.
pub const TOO_LARGE: &str = "syntax::too-large";
/// A JSON module that is not JSON.
pub const INVALID_JSON: &str = "syntax::invalid-json";
/// A name declared twice where only one is allowed.
pub const DUPLICATE_DECLARATION: &str = "syntax::duplicate-declaration";
/// An assignment to something that cannot be assigned.
pub const INVALID_ASSIGNMENT_TARGET: &str = "syntax::invalid-assignment-target";
/// The rarer kinds, with SWC's message.
pub const OTHER: &str = "syntax::other";

/// Every code, in the order of the contract's table.
pub const ALL: [&str; 16] = [
    UNEXPECTED_TOKEN,
    UNTERMINATED_STRING,
    UNTERMINATED_TEMPLATE,
    UNTERMINATED_REGEX,
    INVALID_NUMBER,
    TOO_DEEP,
    INVALID_ESCAPE,
    JSX_UNCLOSED,
    JSX_MISMATCH,
    RESERVED_WORD,
    INVALID_UTF8,
    TOO_LARGE,
    INVALID_JSON,
    DUPLICATE_DECLARATION,
    INVALID_ASSIGNMENT_TARGET,
    OTHER,
];

/// The code of an SWC error kind.
#[must_use]
pub fn code(kind: &SyntaxError) -> &'static str {
    match kind.family() {
        ErrorFamily::UnexpectedToken => UNEXPECTED_TOKEN,
        ErrorFamily::UnterminatedString => UNTERMINATED_STRING,
        ErrorFamily::UnterminatedTemplate => UNTERMINATED_TEMPLATE,
        ErrorFamily::UnterminatedRegex => UNTERMINATED_REGEX,
        ErrorFamily::InvalidNumber => INVALID_NUMBER,
        ErrorFamily::TooDeep => TOO_DEEP,
        ErrorFamily::InvalidEscape => INVALID_ESCAPE,
        ErrorFamily::JsxUnclosed => JSX_UNCLOSED,
        ErrorFamily::JsxMismatch => JSX_MISMATCH,
        ErrorFamily::ReservedWord => RESERVED_WORD,
        ErrorFamily::DuplicateDeclaration => DUPLICATE_DECLARATION,
        ErrorFamily::InvalidAssignmentTarget => INVALID_ASSIGNMENT_TARGET,
        ErrorFamily::Other => OTHER,
    }
}
