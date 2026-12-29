//! The tokens of a style sheet (CSS Syntax Level 3, section 4). Each one keeps its text, so nothing of the sheet is lost.

use std::borrow::Cow;

/// What a token is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A name.
    Ident,
    /// A name and its `(`.
    Function,
    /// `@name`.
    At,
    /// `#name`.
    Hash,
    /// A text between quotes.
    Text,
    /// `url(…)` without quotes.
    Url,
    /// A number without a unit.
    Number,
    /// A number and its `%`.
    Percentage,
    /// A number and its unit.
    Dimension,
    /// Spaces and ends of lines.
    Space,
    /// `/* … */`.
    Comment,
    /// `<!--` or `-->`.
    Html,
    /// `:`.
    Colon,
    /// `;`.
    Semicolon,
    /// `,`.
    Comma,
    /// `[`.
    OpenSquare,
    /// `]`.
    CloseSquare,
    /// `(` alone.
    OpenRound,
    /// `)`.
    CloseRound,
    /// `{`.
    OpenCurly,
    /// `}`.
    CloseCurly,
    /// Any other character.
    Delim(u8),
    /// A text, a comment or a URL without its end, or a `\` that escapes nothing.
    Broken,
}

/// A token of a sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token<'a> {
    /// What it is.
    pub kind: Kind,
    /// Its text, as the sheet has it.
    pub text: Cow<'a, str>,
    /// Where it is in the sheet, in bytes.
    pub start: usize,
}

/// The tokens of a sheet.
#[must_use]
pub fn tokens(source: &str) -> Vec<Token<'_>> {
    let mut scanner = Scanner { bytes: source.as_bytes(), at: 0 };
    let mut found = Vec::new();
    while let Some(first) = scanner.peek(0) {
        let start = scanner.at;
        let kind = scanner.token(first);
        found.push(Token { kind, text: Cow::Borrowed(&source[start..scanner.at]), start });
    }
    found
}

/// The name that the text of an identifier stands for, without its escapes.
#[must_use]
pub fn name_of(text: &str) -> String {
    let mut name = String::new();
    let mut rest = text.chars().peekable();
    while let Some(c) = rest.next() {
        if c != '\\' {
            name.push(c);
            continue;
        }
        let mut code = 0;
        let mut digits = 0;
        while let Some(digit) = rest.peek().and_then(|c| c.to_digit(16)).filter(|_| digits < 6) {
            code = code * 16 + digit;
            digits += 1;
            rest.next();
        }
        if digits == 0 {
            name.extend(rest.next());
            continue;
        }
        rest.next_if(char::is_ascii_whitespace);
        name.push(char::from_u32(code).filter(|c| *c != '\0').unwrap_or(char::REPLACEMENT_CHARACTER));
    }
    name
}

struct Scanner<'a> {
    bytes: &'a [u8],
    at: usize,
}

const fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t') || is_line_end(byte)
}

const fn is_line_end(byte: u8) -> bool {
    matches!(byte, b'\n' | b'\r' | 0x0c)
}

const fn starts_name(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_' || byte >= 0x80
}

const fn is_of_name(byte: u8) -> bool {
    starts_name(byte) || byte.is_ascii_digit() || byte == b'-'
}

impl Scanner<'_> {
    fn peek(&self, after: usize) -> Option<u8> {
        self.bytes.get(self.at + after).copied()
    }

    fn has(&self, after: usize, is_right: impl Fn(u8) -> bool) -> bool {
        self.peek(after).is_some_and(is_right)
    }

    fn skip_while(&mut self, is_right: impl Fn(u8) -> bool) {
        while self.has(0, &is_right) {
            self.at += 1;
        }
    }

    fn is_escape(&self, after: usize) -> bool {
        self.peek(after) == Some(b'\\') && self.has(after + 1, |byte| !is_line_end(byte))
    }

    fn is_name(&self, after: usize) -> bool {
        if self.peek(after) == Some(b'-') {
            return self.has(after + 1, |byte| starts_name(byte) || byte == b'-') || self.is_escape(after + 1);
        }
        self.has(after, starts_name) || self.is_escape(after)
    }

    fn is_number(&self) -> bool {
        let after = usize::from(self.has(0, |byte| matches!(byte, b'+' | b'-')));
        let is_digit = |byte: u8| byte.is_ascii_digit();
        self.has(after, is_digit) || self.peek(after) == Some(b'.') && self.has(after + 1, is_digit)
    }

    /// Skips the character after a backslash, or the digits of its code.
    fn escape(&mut self) {
        self.at += 1;
        let start = self.at;
        while self.at < start + 6 && self.has(0, |byte| byte.is_ascii_hexdigit()) {
            self.at += 1;
        }
        if self.at > start {
            self.at += usize::from(self.has(0, is_space));
            return;
        }
        self.at += 1;
        self.skip_while(|byte| byte & 0xc0 == 0x80);
    }

    fn name(&mut self) {
        loop {
            if self.is_escape(0) {
                self.escape();
            } else if self.has(0, is_of_name) {
                self.at += 1;
            } else {
                return;
            }
        }
    }

    fn token(&mut self, first: u8) -> Kind {
        match first {
            _ if is_space(first) => {
                self.skip_while(is_space);
                Kind::Space
            }
            b'/' if self.peek(1) == Some(b'*') => self.comment(),
            b'"' | b'\'' => self.text(first),
            b'#' if self.has(1, is_of_name) || self.is_escape(1) => self.after(1, Kind::Hash),
            b'@' if self.is_name(1) => self.after(1, Kind::At),
            b'<' if self.bytes[self.at..].starts_with(b"<!--") => self.html(4),
            b'-' if self.bytes[self.at..].starts_with(b"-->") => self.html(3),
            _ if self.is_number() => self.number(),
            _ if self.is_name(0) => self.name_or_call(),
            b'\\' => {
                self.at += 1;
                Kind::Broken
            }
            _ => {
                self.at += 1;
                sign(first)
            }
        }
    }

    fn after(&mut self, skipped: usize, kind: Kind) -> Kind {
        self.at += skipped;
        self.name();
        kind
    }

    fn html(&mut self, length: usize) -> Kind {
        self.at += length;
        Kind::Html
    }

    fn comment(&mut self) -> Kind {
        let end = self.bytes[self.at + 2..].windows(2).position(|pair| pair == b"*/");
        self.at = end.map_or(self.bytes.len(), |end| self.at + end + 4);
        if end.is_some() { Kind::Comment } else { Kind::Broken }
    }

    fn text(&mut self, quote: u8) -> Kind {
        self.at += 1;
        while let Some(byte) = self.peek(0) {
            if is_line_end(byte) {
                return Kind::Broken;
            }
            self.at += 1;
            if byte == quote {
                return Kind::Text;
            }
            // An escape may also be the end of a line, which is then no part of the text.
            if byte == b'\\' && self.peek(0).is_some() {
                let is_pair = self.peek(0) == Some(b'\r') && self.peek(1) == Some(b'\n');
                self.at += if is_pair { 2 } else { 1 };
            }
        }
        Kind::Broken
    }

    fn number(&mut self) -> Kind {
        let is_digit = |byte: u8| byte.is_ascii_digit();
        self.at += usize::from(self.has(0, |byte| matches!(byte, b'+' | b'-')));
        self.skip_while(is_digit);
        if self.peek(0) == Some(b'.') && self.has(1, is_digit) {
            self.at += 1;
            self.skip_while(is_digit);
        }
        if self.has(0, |byte| matches!(byte, b'e' | b'E')) {
            let sign = usize::from(self.has(1, |byte| matches!(byte, b'+' | b'-')));
            if self.has(1 + sign, is_digit) {
                self.at += 1 + sign;
                self.skip_while(is_digit);
            }
        }
        if self.is_name(0) {
            self.name();
            return Kind::Dimension;
        }
        if self.peek(0) == Some(b'%') {
            self.at += 1;
            return Kind::Percentage;
        }
        Kind::Number
    }

    fn name_or_call(&mut self) -> Kind {
        let start = self.at;
        self.name();
        if self.peek(0) != Some(b'(') {
            return Kind::Ident;
        }
        let is_url = self.bytes[start..self.at].eq_ignore_ascii_case(b"url");
        self.at += 1;
        let spaces = self.bytes[self.at..].iter().take_while(|byte| is_space(**byte)).count();
        if !is_url || self.has(spaces, |byte| matches!(byte, b'"' | b'\'')) {
            return Kind::Function;
        }
        self.at += spaces;
        self.url()
    }

    /// The rest of a `url(` without quotes.
    fn url(&mut self) -> Kind {
        let mut is_right = true;
        while let Some(byte) = self.peek(0) {
            if byte == b')' {
                self.at += 1;
                return if is_right { Kind::Url } else { Kind::Broken };
            }
            if self.is_escape(0) {
                self.escape();
                continue;
            }
            if is_space(byte) {
                self.skip_while(is_space);
                is_right &= self.peek(0) == Some(b')');
                continue;
            }
            is_right &= !matches!(byte, b'"' | b'\'' | b'(' | b'\\' | 0..=0x1f | 0x7f);
            self.at += 1;
        }
        Kind::Broken
    }
}

/// The kind of a character that is a token alone.
const fn sign(byte: u8) -> Kind {
    match byte {
        b':' => Kind::Colon,
        b';' => Kind::Semicolon,
        b',' => Kind::Comma,
        b'[' => Kind::OpenSquare,
        b']' => Kind::CloseSquare,
        b'(' => Kind::OpenRound,
        b')' => Kind::CloseRound,
        b'{' => Kind::OpenCurly,
        b'}' => Kind::CloseCurly,
        _ => Kind::Delim(byte),
    }
}
