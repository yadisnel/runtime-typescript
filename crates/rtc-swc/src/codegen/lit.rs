use std::{fmt::Write, io, str};

use crate::ast::*;
use crate::atoms::wtf8::{self, CodePoint};
use crate::codegen::number::minify_number;
use crate::common::{DUMMY_SP, Spanned};

use crate::codegen::{CowStr, Emitter, ExprPrecedence, SourceMapperExt, text_writer::WriteJs};

#[derive(Clone, Copy)]
enum NonFiniteNumber {
    NaN,
    PositiveInfinity,
    NegativeInfinity,
}

impl NonFiniteNumber {
    #[inline]
    fn from_value(value: f64) -> Self {
        debug_assert!(!value.is_finite());

        if value.is_nan() {
            Self::NaN
        } else if value.is_sign_positive() {
            Self::PositiveInfinity
        } else {
            Self::NegativeInfinity
        }
    }

    #[inline]
    fn division_text(self, minify: bool) -> &'static str {
        match (self, minify) {
            (Self::NaN, false) => "0 / 0",
            (Self::PositiveInfinity, false) => "1 / 0",
            (Self::NegativeInfinity, false) => "-1 / 0",
            (Self::NaN, true) => "0/0",
            (Self::PositiveInfinity, true) => "1/0",
            (Self::NegativeInfinity, true) => "-1/0",
        }
    }
}

impl crate::codegen::Node for Lit {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        srcmap!(emitter, self, true);

        match self {
            Lit::Bool(Bool { value, .. }) => {
                if *value {
                    keyword!(emitter, "true")
                } else {
                    keyword!(emitter, "false")
                }
            }
            Lit::Null(Null { .. }) => keyword!(emitter, "null"),
            Lit::Str(s) => emit_node_inner!(emitter, true, s),
            Lit::BigInt(s) => emit_node_inner!(emitter, true, s),
            Lit::Num(n) => {
                emitter.emit_num_lit_expr(n, ExprPrecedence::LOWEST, false)?;
            }
            Lit::Regex(n) => {
                punct!(emitter, "/");
                // Encode non-ASCII characters in regex pattern when ascii_only
                // is enabled
                let encoded_exp = encode_regex_for_ascii(&n.exp, emitter.cfg.ascii_only);
                let encoded_exp = if emitter.cfg.inline_script {
                    escape_inline_script_regex(&encoded_exp)
                } else {
                    CowStr::Borrowed(&encoded_exp)
                };
                emitter.wr.write_str(&encoded_exp)?;
                punct!(emitter, "/");
                emitter.wr.write_str(&n.flags)?;
            }
            Lit::JSXText(n) => emit_node_inner!(emitter, true, n),
        }

        Ok(())
    }
}

impl crate::codegen::Node for Str {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.wr.commit_pending_semi()?;

        emitter.emit_leading_comments_of_span(self.span(), false)?;

        srcmap!(emitter, self, true);

        if let Some(raw) = self.raw.as_ref().filter(|raw| {
            self.value == "use strict"
                && raw.contains('\\')
                && (!emitter.cfg.inline_script || !raw.contains("script"))
        }) {
            emitter.wr.write_str_lit(DUMMY_SP, raw)?;

            srcmap!(emitter, self, false);

            return Ok(());
        }

        let target = emitter.cfg.target;

        if !emitter.cfg.minify
            && let Some(raw) = &self.raw
        {
            let es5_safe = match emitter.cfg.target {
                EsVersion::Es3 | EsVersion::Es5 => {
                    // Block raw strings containing ES6+ Unicode escapes
                    // (\u{...}) for ES3/ES5 targets
                    !raw.contains("\\u{")
                }
                _ => true,
            };

            if es5_safe
                && (!emitter.cfg.ascii_only || raw.is_ascii())
                && (!emitter.cfg.inline_script || !self.raw.as_ref().unwrap().contains("script"))
            {
                emitter.wr.write_str_lit(DUMMY_SP, raw)?;
                return Ok(());
            }
        }

        let (quote_char, value) =
            get_quoted_utf16(self.value.as_bytes(), emitter.cfg.ascii_only, target);
        let value = if emitter.cfg.inline_script {
            escape_inline_script(&value)
        } else {
            CowStr::Borrowed(&value)
        };

        let quote_str = [quote_char as u8];
        // `quote_char` is `'` or `"`, which are ASCII.
        let quote_str = str::from_utf8(&quote_str).unwrap_or_default();

        emitter.wr.write_str(quote_str)?;
        emitter.wr.write_str_lit(DUMMY_SP, &value)?;
        emitter.wr.write_str(quote_str)?;

        // srcmap!(emitter,self, false);

        Ok(())
    }
}

impl crate::codegen::Node for Number {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_num_lit_internal(self, false)?;

        Ok(())
    }
}

impl crate::codegen::Node for BigInt {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span, false)?;

        if emitter.cfg.minify {
            let value = if *self.value >= 10000000000000000_i64.into() {
                format!("0x{}", self.value.to_str_radix(16))
            } else if *self.value <= (-10000000000000000_i64).into() {
                format!("-0x{}", (-*self.value.clone()).to_str_radix(16))
            } else {
                self.value.to_string()
            };
            emitter.wr.write_lit(self.span, &value)?;
            emitter.wr.write_lit(self.span, "n")?;
        } else {
            match &self.raw {
                Some(raw) => {
                    if raw.len() > 2 && emitter.cfg.target < EsVersion::Es2021 && raw.contains('_')
                    {
                        emitter.wr.write_str_lit(self.span, &raw.replace('_', ""))?;
                    } else {
                        emitter.wr.write_str_lit(self.span, raw)?;
                    }
                }
                _ => {
                    emitter.wr.write_lit(self.span, &self.value.to_string())?;
                    emitter.wr.write_lit(self.span, "n")?;
                }
            }
        }

        Ok(())
    }
}

impl crate::codegen::Node for Bool {
    fn emit_with<W, S>(
        &self,
        emitter: &mut crate::codegen::Emitter<'_, W, S>,
    ) -> crate::codegen::Result
    where
        W: crate::codegen::text_writer::WriteJs,
        S: crate::common::SourceMapper + crate::ast::SourceMapperExt,
    {
        emitter.emit_leading_comments_of_span(self.span(), false)?;

        if self.value {
            keyword!(emitter, self.span, "true")
        } else {
            keyword!(emitter, self.span, "false")
        }

        Ok(())
    }
}

/// Escape HTML-sensitive sequences after JavaScript string escaping is
/// complete. Borrow the input when no inline-script protection is needed.
pub(crate) fn escape_inline_script(raw: &str) -> CowStr<'_> {
    let value = replace_close_inline_script(raw);
    if value.contains("<!--") || value.contains("-->") {
        CowStr::Owned(value.replace("<!--", "\\x3c!--").replace("-->", "--\\x3e"))
    } else {
        value
    }
}

/// Escape HTML markers without changing regex matching semantics. Escape `!`
/// rather than `<` because `<` can already have an identity escape (`\<`).
fn escape_inline_script_regex(raw: &str) -> CowStr<'_> {
    let value = replace_close_inline_script(raw);
    if value.contains("<!--") || value.contains("-->") {
        CowStr::Owned(value.replace("<!--", "<\\x21--").replace("-->", "--\\x3e"))
    } else {
        value
    }
}

fn replace_close_inline_script(raw: &str) -> CowStr<'_> {
    let chars = raw.as_bytes();
    let pattern_len = 8; // </script>

    let mut matched_indexes = chars
        .iter()
        .enumerate()
        .filter(|(index, byte)| {
            byte == &&b'<'
                && index + pattern_len < chars.len()
                && chars[index + 1..index + pattern_len].eq_ignore_ascii_case(b"/script")
                && matches!(
                    chars[index + pattern_len],
                    b'>' | b'/' | b' ' | b'\t' | b'\n' | b'\x0C' | b'\r'
                )
        })
        .map(|(index, _)| index)
        .peekable();

    if matched_indexes.peek().is_none() {
        return CowStr::Borrowed(raw);
    }

    let mut result = String::from(raw);

    for (offset, i) in matched_indexes.enumerate() {
        result.insert(i + 1 + offset, '\\');
    }

    CowStr::Owned(result)
}

impl<W, S: crate::common::SourceMapper> Emitter<'_, W, S>
where
    W: WriteJs,
    S: SourceMapperExt,
{
    /// Emits a numeric literal in expression position.
    ///
    /// Readable output preserves a non-finite value's raw text when present.
    /// Otherwise, non-finite values use division expressions, with spaces
    /// omitted in minified output. Positive infinity uses an overflow literal
    /// when division would require parentheses, avoiding an opening
    /// parenthesis that could interact with automatic semicolon insertion.
    /// Other generated expressions are parenthesized here because the fixer
    /// cannot see code-generation-only expressions.
    pub(crate) fn emit_num_lit_expr(
        &mut self,
        num: &Number,
        precedence: ExprPrecedence,
        detect_dot: bool,
    ) -> std::result::Result<bool, io::Error> {
        if num.value.is_finite() {
            return self.emit_num_lit_internal(num, detect_dot);
        }

        if !self.cfg.minify && num.raw.is_some() {
            return self.emit_num_lit_internal(num, detect_dot);
        }

        self.wr.commit_pending_semi()?;
        self.emit_leading_comments_of_span(num.span(), false)?;

        srcmap!(self, num, true);

        let kind = NonFiniteNumber::from_value(num.value);
        let requires_parentheses = precedence >= ExprPrecedence::MULTIPLICATIVE;
        let (text, wrap) =
            if requires_parentheses && matches!(kind, NonFiniteNumber::PositiveInfinity) {
                ("2e308", false)
            } else {
                (kind.division_text(self.cfg.minify), requires_parentheses)
            };

        if wrap {
            punct!(self, "(");
        }
        self.wr.write_str_lit(num.span, text)?;
        if wrap {
            punct!(self, ")");
        }

        Ok(false)
    }

    pub(crate) fn non_finite_expr_starts_with_alpha_num(
        &self,
        num: &Number,
        precedence: ExprPrecedence,
    ) -> bool {
        debug_assert!(!num.value.is_finite());

        if !self.cfg.minify
            && let Some(raw) = &num.raw
        {
            return raw
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_alphanumeric);
        }

        if precedence >= ExprPrecedence::MULTIPLICATIVE {
            return num.value == f64::INFINITY;
        }

        !num.value.is_sign_negative() || num.value.is_nan()
    }

    /// `1.toString` is an invalid property access,
    /// should emit a dot after the literal if return true
    pub(crate) fn emit_num_lit_internal(
        &mut self,
        num: &Number,
        mut detect_dot: bool,
    ) -> std::result::Result<bool, io::Error> {
        self.wr.commit_pending_semi()?;

        self.emit_leading_comments_of_span(num.span(), false)?;

        // Handle infinity
        if num.value.is_infinite() && num.raw.is_none() {
            self.wr.write_str_lit(num.span, &num.value.print())?;

            return Ok(false);
        }

        let mut striped_raw = None;
        let mut value = String::default();

        srcmap!(self, num, true);

        if self.cfg.minify {
            if let Some(raw) = &num.raw {
                if num.value.is_infinite() {
                    self.wr.write_str_lit(DUMMY_SP, raw)?;
                } else {
                    value = minify_number(num.value, &mut detect_dot);
                    self.wr.write_str_lit(DUMMY_SP, &value)?;
                }
            } else {
                value = minify_number(num.value, &mut detect_dot);
                self.wr.write_str_lit(DUMMY_SP, &value)?;
            }
        } else {
            match &num.raw {
                Some(raw) => {
                    if raw.len() > 2 && self.cfg.target < EsVersion::Es2015 && {
                        let slice = &raw.as_bytes()[..2];
                        slice == b"0b" || slice == b"0o" || slice == b"0B" || slice == b"0O"
                    } {
                        if num.value.is_infinite() {
                            self.wr.write_str_lit(DUMMY_SP, raw)?;
                        } else {
                            value = num.value.print();
                            self.wr.write_str_lit(DUMMY_SP, &value)?;
                        }
                    } else if raw.len() > 2
                        && self.cfg.target < EsVersion::Es2021
                        && raw.contains('_')
                    {
                        let value = raw.replace('_', "");
                        self.wr.write_str_lit(DUMMY_SP, &value)?;

                        striped_raw = Some(value);
                    } else {
                        self.wr.write_str_lit(DUMMY_SP, raw)?;

                        if !detect_dot {
                            return Ok(false);
                        }

                        striped_raw = Some(raw.replace('_', ""));
                    }
                }
                _ => {
                    value = num.value.print();
                    self.wr.write_str_lit(DUMMY_SP, &value)?;
                }
            }
        }

        // fast return
        if !detect_dot {
            return Ok(false);
        }

        Ok(striped_raw
            .map(|raw| {
                if raw.bytes().all(|c| c.is_ascii_digit()) {
                    // Maybe legacy octal
                    // Do we really need to support pre es5?
                    let slice = raw.as_bytes();
                    if slice.len() >= 2 && slice[0] == b'0' {
                        return false;
                    }

                    return true;
                }

                false
            })
            .unwrap_or_else(|| {
                let bytes = value.as_bytes();

                !bytes.contains(&b'.') && !bytes.contains(&b'e')
            }))
    }
}

/// Encodes non-ASCII characters in regex patterns when ascii_only is enabled.
///
/// This function converts non-ASCII characters to their Unicode escape
/// sequences to ensure the regex can be safely used in ASCII-only contexts.
///
/// # Arguments
/// * `pattern` - The regex pattern string to encode
/// * `ascii_only` - Whether to encode non-ASCII characters
///
/// # Returns
/// A string with non-ASCII characters encoded as Unicode escapes
pub(crate) fn encode_regex_for_ascii(pattern: &str, ascii_only: bool) -> CowStr<'_> {
    if !ascii_only || pattern.is_ascii() {
        return CowStr::Borrowed(pattern);
    }

    let mut buf = String::with_capacity(pattern.len());

    for c in pattern.chars() {
        match c {
            // ASCII characters are preserved as-is
            '\x00'..='\x7e' => buf.push(c),
            // Characters in the \x7f to \xff range use \xHH format
            '\u{7f}'..='\u{ff}' => {
                buf.push_str("\\x");
                write!(&mut buf, "{:02x}", c as u8).unwrap();
            }
            // Line/paragraph separators need escaping in all contexts
            '\u{2028}' => buf.push_str("\\u2028"),
            '\u{2029}' => buf.push_str("\\u2029"),
            // Characters above \xff use \uHHHH format
            _ => {
                if c > '\u{FFFF}' {
                    // Characters beyond BMP are encoded as surrogate pairs for
                    // compatibility
                    let code_point = c as u32;
                    let h = ((code_point - 0x10000) / 0x400) + 0xd800;
                    let l = ((code_point - 0x10000) % 0x400) + 0xdc00;
                    write!(&mut buf, "\\u{h:04x}\\u{l:04x}").unwrap();
                } else {
                    write!(&mut buf, "\\u{:04x}", c as u16).unwrap();
                }
            }
        }
    }

    CowStr::Owned(buf)
}

macro_rules! cp {
    ($c:expr) => {
        CodePoint::from_char($c)
    };
}

const DOUBLE_QUOTE: CodePoint = cp!('"');
const SINGLE_QUOTE: CodePoint = cp!('\'');
const NULL_CHAR: CodePoint = cp!('\x00');
const BACKSPACE: CodePoint = cp!('\u{0008}');
const FORM_FEED: CodePoint = cp!('\u{000c}');
const LINE_FEED: CodePoint = cp!('\n');
const CARRIAGE_RETURN: CodePoint = cp!('\r');
const VERTICAL_TAB: CodePoint = cp!('\u{000b}');
const TAB: CodePoint = cp!('\t');
const BACKSLASH: CodePoint = cp!('\\');
const CTRL_START_1: CodePoint = cp!('\x01');
const CTRL_END_1: CodePoint = cp!('\x0f');
const CTRL_START_2: CodePoint = cp!('\x10');
const CTRL_END_2: CodePoint = cp!('\x1f');
const PRINTABLE_START: CodePoint = cp!('\x20');
const PRINTABLE_END: CodePoint = cp!('\x7e');
const DEL_START: CodePoint = cp!('\u{7f}');
const DEL_END: CodePoint = cp!('\u{ff}');
const LINE_SEPARATOR: CodePoint = cp!('\u{2028}');
const PARAGRAPH_SEPARATOR: CodePoint = cp!('\u{2029}');
const ZERO_WIDTH_NO_BREAK_SPACE: CodePoint = cp!('\u{FEFF}');

/// A code point from a number known to be one.
const fn code_point(value: u32) -> CodePoint {
    match CodePoint::from_u32(value) {
        Some(c) => c,
        None => panic!("not a code point"),
    }
}

const SURROGATE_START: CodePoint = code_point(0xd800);
const SURROGATE_END: CodePoint = code_point(0xdfff);

/// Returns `(quote_char, value)`
pub(crate) fn get_quoted_utf16(
    v: &[u8],
    ascii_only: bool,
    target: EsVersion,
) -> (char, CowStr<'_>) {
    // Fast path: If the string is ASCII and doesn't need escaping, we can avoid
    // allocation
    if v.is_ascii() {
        let mut needs_escaping = false;
        let mut single_quote_count = 0;
        let mut double_quote_count = 0;

        for &b in v {
            match b {
                b'\'' => single_quote_count += 1,
                b'"' => double_quote_count += 1,
                // Control characters and backslash need escaping
                0..=0x1f | b'\\' => {
                    needs_escaping = true;
                    break;
                }
                _ => {}
            }
        }

        if !needs_escaping {
            let quote_char = if double_quote_count > single_quote_count {
                '\''
            } else {
                '"'
            };

            // If there are no quotes to escape, we can return the original
            // string
            if (quote_char == '\'' && single_quote_count == 0)
                || (quote_char == '"' && double_quote_count == 0)
            {
                return (
                    quote_char,
                    // SAFETY: We have checked that the string is ASCII. So it
                    // does not contain any unpaired surrogate.
                    CowStr::Borrowed(std::str::from_utf8(v).unwrap_or_default()),
                );
            }
        }
    }

    // Slow path: Original implementation for strings that need processing
    // Count quotes first to determine which quote character to use
    let (mut single_quote_count, mut double_quote_count) = (0, 0);
    for c in wtf8::code_points(v) {
        match c {
            SINGLE_QUOTE => single_quote_count += 1,
            DOUBLE_QUOTE => double_quote_count += 1,
            _ => {}
        }
    }

    // Pre-calculate capacity to avoid reallocations
    let quote_char = if double_quote_count > single_quote_count {
        '\''
    } else {
        '"'
    };
    let escape_char = if quote_char == '\'' { '\'' } else { '"' };
    let escape_count = if quote_char == '\'' {
        single_quote_count
    } else {
        double_quote_count
    };

    // Add 1 for each escaped quote
    let capacity = v.len() + escape_count;
    let mut buf = String::with_capacity(capacity);

    let mut iter = wtf8::code_points(v).peekable();
    while let Some(c) = iter.next() {
        match c {
            NULL_CHAR => {
                if target < EsVersion::Es5
                    || matches!(iter.peek(), Some(x) if *x >= cp!('0') && *x <= cp!('9'))
                {
                    buf.push_str("\\x00");
                } else {
                    buf.push_str("\\0");
                }
            }
            BACKSPACE => buf.push_str("\\b"),
            FORM_FEED => buf.push_str("\\f"),
            LINE_FEED => buf.push_str("\\n"),
            CARRIAGE_RETURN => buf.push_str("\\r"),
            VERTICAL_TAB => buf.push_str("\\v"),
            TAB => buf.push('\t'),
            BACKSLASH => buf.push_str("\\\\"),
            c if matches!(c.to_char(), Some(c) if c == escape_char) => {
                buf.push('\\');
                // SAFETY: `escape_char` is a valid ASCII character.
                buf.push(c.to_char().unwrap());
            }
            c if c >= CTRL_START_1 && c <= CTRL_END_1 => {
                buf.push_str("\\x0");
                write!(&mut buf, "{:x}", c.to_u32() as u8).unwrap();
            }
            c if c >= CTRL_START_2 && c <= CTRL_END_2 => {
                buf.push_str("\\x");
                write!(&mut buf, "{:x}", c.to_u32() as u8).unwrap();
            }
            c if c >= PRINTABLE_START && c <= PRINTABLE_END => {
                // SAFETY: c is a valid ASCII character.
                buf.push(c.to_char().unwrap())
            }
            c if c >= DEL_START && c <= DEL_END => {
                if ascii_only || target <= EsVersion::Es5 {
                    buf.push_str("\\x");
                    write!(&mut buf, "{:x}", c.to_u32() as u8).unwrap();
                } else {
                    // SAFETY: c is a valid Rust char.
                    buf.push(c.to_char().unwrap());
                }
            }
            LINE_SEPARATOR => buf.push_str("\\u2028"),
            PARAGRAPH_SEPARATOR => buf.push_str("\\u2029"),
            ZERO_WIDTH_NO_BREAK_SPACE => buf.push_str("\\uFEFF"),
            c => {
                if c.is_ascii() {
                    // SAFETY: c is a valid ASCII character.
                    buf.push(c.to_char().unwrap());
                } else if c > cp!('\u{FFFF}') {
                    if target <= EsVersion::Es5 {
                        let h = ((c.to_u32() - 0x10000) / 0x400) + 0xd800;
                        let l = (c.to_u32() - 0x10000) % 0x400 + 0xdc00;
                        write!(&mut buf, "\\u{h:04X}\\u{l:04X}").unwrap();
                    } else if ascii_only {
                        write!(&mut buf, "\\u{{{:04X}}}", c.to_u32()).unwrap();
                    } else {
                        // SAFETY: c is a valid Rust char. (> U+FFFF && <=
                        // U+10FFFF) The latter condition is guaranteed by
                        // CodePoint.
                        buf.push(c.to_char().unwrap());
                    }
                } else if c >= SURROGATE_START && c <= SURROGATE_END {
                    // Unparied Surrogate
                    // Escape as \uXXXX
                    write!(&mut buf, "\\u{:04X}", c.to_u32()).unwrap();
                } else if ascii_only {
                    write!(&mut buf, "\\u{:04X}", c.to_u32() as u16).unwrap();
                } else {
                    // SAFETY: c is a valid Rust char. (>= U+0080 && <= U+FFFF,
                    // excluding surrogates)
                    buf.push(c.to_char().unwrap());
                }
            }
        }
    }

    (quote_char, CowStr::Owned(buf))
}

pub trait Print {
    fn print(&self) -> String;
}

impl Print for f64 {
    fn print(&self) -> String {
        // preserve -0.0
        if *self == 0.0 {
            return self.to_string();
        }

        rt_jsnum::number::to_string(*self)
    }
}
