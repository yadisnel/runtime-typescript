//! RESP3, the protocol of Redis: commands out and values in.

use std::fmt;

/// The most values inside one another.
const DEEPEST: usize = 128;
/// The longest line that is not the content of a string: a number, a simple string or an error, in bytes.
const LONGEST_LINE: usize = 64 * 1024;
/// The longest reply of a server with its own limits, in bytes: `proto-max-bulk-len` is 512 MiB.
pub const LONGEST_REPLY: usize = 512 * 1024 * 1024;

/// An error of the server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerError {
    /// The first word, such as `WRONGTYPE`.
    pub code: String,
    /// The whole text, with the code.
    pub message: String,
}

impl ServerError {
    fn new(text: &[u8]) -> Self {
        let message = String::from_utf8_lossy(text).into_owned();
        Self { code: message.split(' ').next().unwrap_or_default().to_owned(), message }
    }
}

/// A value of the server.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// A null of any version of the protocol.
    Null,
    /// A boolean.
    Boolean(bool),
    /// A number of 64 bits.
    Integer(i64),
    /// A number with decimals.
    Double(f64),
    /// The digits of a number of any length.
    BigNumber(String),
    /// A simple string or one with a length.
    Text(Vec<u8>),
    /// A string with the three letters of its format.
    Verbatim([u8; 3], Vec<u8>),
    /// An error, of the command or of a part of it.
    Error(ServerError),
    /// An array.
    Array(Vec<Value>),
    /// A set, in the order of the server.
    Set(Vec<Value>),
    /// The pairs of a map, in the order of the server.
    Map(Vec<(Value, Value)>),
    /// A message that no command asked for.
    Push(Vec<Value>),
}

impl Value {
    /// The bytes of a string.
    #[must_use]
    pub fn as_bytes(&self) -> Option<&[u8]> {
        if let Value::Text(bytes) | Value::Verbatim(_, bytes) = self { Some(bytes) } else { None }
    }

    /// The text of a string of UTF-8.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        std::str::from_utf8(self.as_bytes()?).ok()
    }

    /// The elements of an array or of a set.
    #[must_use]
    pub fn as_array(&self) -> Option<&[Value]> {
        if let Value::Array(items) | Value::Set(items) = self { Some(items) } else { None }
    }
}

/// Bytes that are not of the protocol. The connection is of no use after them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// A type that RESP3 does not have, or a value with a wrong form.
    Malformed,
    /// More values inside one another than the client takes.
    TooDeep,
    /// A reply longer than the client takes.
    TooLong,
    /// A reply that no command asked for.
    Unasked,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Error::Malformed => "the server sent bytes that are not RESP3",
            Error::TooDeep => "the server sent too many values inside one another",
            Error::TooLong => "the server sent a reply longer than the limit",
            Error::Unasked => "the server sent a reply that no command asked for",
        })
    }
}

impl std::error::Error for Error {}

/// Adds a command to `out`.
pub fn encode(args: &[&[u8]], out: &mut Vec<u8>) {
    out.extend_from_slice(format!("*{}\r\n", args.len()).as_bytes());
    for arg in args {
        out.extend_from_slice(format!("${}\r\n", arg.len()).as_bytes());
        out.extend_from_slice(arg);
        out.extend_from_slice(b"\r\n");
    }
}

/// What an open value is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Array,
    Set,
    Map,
    Push,
    /// Facts about the value that follows, which the client does not use.
    Attribute,
}

/// A value that waits for its elements.
#[derive(Debug)]
struct Open {
    kind: Kind,
    /// The elements that are missing, or `None` when a mark ends them.
    missing: Option<usize>,
    items: Vec<Value>,
}

impl Open {
    fn close(self) -> Option<Value> {
        Some(match self.kind {
            Kind::Array => Value::Array(self.items),
            Kind::Set => Value::Set(self.items),
            Kind::Push => Value::Push(self.items),
            Kind::Attribute => return None,
            Kind::Map => {
                let mut items = self.items.into_iter();
                Value::Map(std::iter::from_fn(|| Some((items.next()?, items.next()?))).collect())
            }
        })
    }
}

/// A string whose content is on its way.
#[derive(Debug)]
struct Content {
    kind: u8,
    length: usize,
}

/// What a line of the protocol is.
enum Line {
    Value(Value),
    Open(Kind, Option<usize>),
    Content(Content),
    /// The start of a string in parts.
    Parts,
    /// The end of the elements.
    End,
}

/// Reads values from the bytes of a connection, in pieces of any length.
#[derive(Debug)]
pub struct Decoder {
    buffer: Vec<u8>,
    /// Where the bytes that were not read start.
    at: usize,
    /// Where the search for the end of a line goes on.
    seen: usize,
    open: Vec<Open>,
    content: Option<Content>,
    parts: Option<Vec<u8>>,
    /// The bytes of the current reply that were read.
    read: usize,
    longest: usize,
}

impl Default for Decoder {
    fn default() -> Self {
        Self::new(LONGEST_REPLY)
    }
}

/// The number of a length: digits only.
fn length(text: &[u8]) -> Result<usize, Error> {
    if text.is_empty() || !text.iter().all(u8::is_ascii_digit) {
        return Err(Error::Malformed);
    }
    std::str::from_utf8(text).ok().and_then(|text| text.parse().ok()).ok_or(Error::TooLong)
}

fn number<T: std::str::FromStr>(text: &[u8]) -> Result<T, Error> {
    std::str::from_utf8(text).ok().and_then(|text| text.parse().ok()).ok_or(Error::Malformed)
}

fn double(text: &[u8]) -> Result<f64, Error> {
    let is_number = text.iter().all(|byte| byte.is_ascii_digit() || b"+-.eE".contains(byte));
    if is_number || [&b"inf"[..], b"-inf", b"nan", b"-nan"].contains(&text) {
        number(text)
    } else {
        Err(Error::Malformed)
    }
}

fn big_number(text: &[u8]) -> Result<Value, Error> {
    let digits = text.strip_prefix(b"-").or(text.strip_prefix(b"+")).unwrap_or(text);
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return Err(Error::Malformed);
    }
    Ok(Value::BigNumber(String::from_utf8_lossy(text).into_owned()))
}

fn aggregate(kind: Kind, rest: &[u8]) -> Result<Line, Error> {
    if rest == b"?" {
        return if matches!(kind, Kind::Push | Kind::Attribute) {
            Err(Error::Malformed)
        } else {
            Ok(Line::Open(kind, None))
        };
    }
    let each = if matches!(kind, Kind::Map | Kind::Attribute) { 2 } else { 1 };
    Ok(Line::Open(kind, Some(length(rest)?.checked_mul(each).ok_or(Error::TooLong)?)))
}

fn line(text: &[u8]) -> Result<Line, Error> {
    let (first, rest) = text.split_first().ok_or(Error::Malformed)?;
    let value = match (first, rest) {
        (b'$' | b'*', b"-1") | (b'_', b"") => Value::Null,
        (b'$', b"?") => return Ok(Line::Parts),
        (b'.', b"") => return Ok(Line::End),
        (b'$' | b'!' | b'=', _) => return Ok(Line::Content(Content { kind: *first, length: length(rest)? })),
        (b'*', _) => return aggregate(Kind::Array, rest),
        (b'~', _) => return aggregate(Kind::Set, rest),
        (b'%', _) => return aggregate(Kind::Map, rest),
        (b'>', _) => return aggregate(Kind::Push, rest),
        (b'|', _) => return aggregate(Kind::Attribute, rest),
        (b'#', b"t") => Value::Boolean(true),
        (b'#', b"f") => Value::Boolean(false),
        (b':', _) => Value::Integer(number(rest)?),
        (b',', _) => Value::Double(double(rest)?),
        (b'(', _) => big_number(rest)?,
        (b'+', _) => Value::Text(rest.to_vec()),
        (b'-', _) => Value::Error(ServerError::new(rest)),
        _ => return Err(Error::Malformed),
    };
    Ok(Line::Value(value))
}

fn content(kind: u8, bytes: &[u8]) -> Result<Value, Error> {
    match (kind, bytes) {
        (b'!', _) => Ok(Value::Error(ServerError::new(bytes))),
        (b'=', [a, b, c, b':', text @ ..]) => Ok(Value::Verbatim([*a, *b, *c], text.to_vec())),
        (b'=', _) => Err(Error::Malformed),
        _ => Ok(Value::Text(bytes.to_vec())),
    }
}

impl Decoder {
    /// A decoder that takes replies of up to `longest` bytes.
    #[must_use]
    pub fn new(longest: usize) -> Self {
        Self { buffer: Vec::new(), at: 0, seen: 0, open: Vec::new(), content: None, parts: None, read: 0, longest }
    }

    /// Adds the bytes that came.
    pub fn feed(&mut self, bytes: &[u8]) {
        // What was read leaves when it is most of the buffer, so each byte moves once at most on average.
        if self.at > self.buffer.len() / 2 {
            self.buffer.drain(..self.at);
            self.seen -= self.at;
            self.at = 0;
        }
        self.buffer.extend_from_slice(bytes);
    }

    /// The next whole value, or `None` when there are bytes to come.
    ///
    /// # Errors
    ///
    /// Any of [`Error`] but [`Error::Unasked`].
    pub fn next_value(&mut self) -> Result<Option<Value>, Error> {
        loop {
            let value = if let Some(waiting) = self.content.take() {
                let Some(bytes) = self.take_content(waiting.length)? else {
                    self.content = Some(waiting);
                    return Ok(None);
                };
                let bytes = &self.buffer[bytes];
                match &mut self.parts {
                    Some(parts) => {
                        parts.extend_from_slice(bytes);
                        continue;
                    }
                    None => content(waiting.kind, bytes)?,
                }
            } else {
                let Some(range) = self.take_line()? else { return Ok(None) };
                let found = if self.parts.is_some() { self.part(range)? } else { self.line(range)? };
                let Some(value) = found else { continue };
                value
            };
            if let Some(value) = self.finish(value) {
                self.read = 0;
                return Ok(Some(value));
            }
        }
    }

    fn count(&mut self, bytes: usize) -> Result<(), Error> {
        self.read = self.read.saturating_add(bytes);
        if self.read > self.longest { Err(Error::TooLong) } else { Ok(()) }
    }

    /// Reads a line, without its end.
    fn take_line(&mut self) -> Result<Option<std::ops::Range<usize>>, Error> {
        let found = self.buffer[self.seen..].iter().position(|byte| *byte == b'\n').map(|at| self.seen + at);
        let start = self.at;
        let end = found.unwrap_or(self.buffer.len());
        if end - start > LONGEST_LINE.min(self.longest) {
            return Err(Error::TooLong);
        }
        self.seen = end;
        if found.is_none() {
            return Ok(None);
        }
        let Some((b'\r', line)) = self.buffer[start..end].split_last() else { return Err(Error::Malformed) };
        if line.contains(&b'\r') {
            return Err(Error::Malformed);
        }
        self.at = end + 1;
        self.seen = self.at;
        self.count(end + 1 - start)?;
        Ok(Some(start..end - 1))
    }

    /// Reads the content of a string and its end.
    fn take_content(&mut self, length: usize) -> Result<Option<std::ops::Range<usize>>, Error> {
        let (start, end) = (self.at, self.at + length);
        let Some(after) = self.buffer.get(end..end + 2) else { return Ok(None) };
        if after != b"\r\n" {
            return Err(Error::Malformed);
        }
        self.at = end + 2;
        self.seen = self.at;
        Ok(Some(start..end))
    }

    /// Waits for the content of a string, whose bytes count at once: a length over the limit ends here.
    fn wait(&mut self, content: Content) -> Result<(), Error> {
        self.count(content.length.saturating_add(2))?;
        self.content = Some(content);
        Ok(())
    }

    /// The line of a part of a string: `;` and a length. That of length 0 ends the string.
    fn part(&mut self, range: std::ops::Range<usize>) -> Result<Option<Value>, Error> {
        let rest = self.buffer[range].strip_prefix(b";").ok_or(Error::Malformed)?;
        match length(rest)? {
            0 => Ok(self.parts.take().map(Value::Text)),
            length => self.wait(Content { kind: b';', length }).map(|()| None),
        }
    }

    fn line(&mut self, range: std::ops::Range<usize>) -> Result<Option<Value>, Error> {
        match line(&self.buffer[range])? {
            Line::Value(value) => return Ok(Some(value)),
            Line::Content(content) => self.wait(content)?,
            Line::Parts => self.parts = Some(Vec::new()),
            Line::End => {
                let last = self.open.pop().filter(|open| open.missing.is_none()).ok_or(Error::Malformed)?;
                if last.kind == Kind::Map && last.items.len() % 2 != 0 {
                    return Err(Error::Malformed);
                }
                return Ok(last.close());
            }
            Line::Open(Kind::Push, _) if !self.open.is_empty() => return Err(Error::Malformed),
            Line::Open(_, _) if self.open.len() == DEEPEST => return Err(Error::TooDeep),
            // Each element takes three bytes at least, so a count over the limit ends here.
            Line::Open(_, Some(missing)) if missing > self.longest / 3 => return Err(Error::TooLong),
            Line::Open(kind, Some(0)) => return Ok(Open { kind, missing: None, items: Vec::new() }.close()),
            Line::Open(kind, missing) => self.open.push(Open { kind, missing, items: Vec::new() }),
        }
        Ok(None)
    }

    /// Puts a value where it goes. Gives it back when nothing waits for it, or gives the value that it completes.
    fn finish(&mut self, mut value: Value) -> Option<Value> {
        while let Some(last) = self.open.last_mut() {
            last.items.push(value);
            let missing = last.missing.as_mut()?;
            *missing -= 1;
            if *missing > 0 {
                return None;
            }
            value = self.open.pop()?.close()?;
        }
        Some(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_read_does_not_stay_in_memory() {
        let mut decoder = Decoder::default();
        for _ in 0..10_000 {
            decoder.feed(b"$5\r\nhello\r\n$5\r\nhe");
            assert!(matches!(decoder.next_value(), Ok(Some(_))));
            assert_eq!(decoder.next_value(), Ok(None));
            decoder.feed(b"llo\r\n");
            assert!(matches!(decoder.next_value(), Ok(Some(_))));
        }
        assert!(decoder.buffer.len() < 100, "{}", decoder.buffer.len());
    }
}
