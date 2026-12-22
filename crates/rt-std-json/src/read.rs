//! The reader that the decoders generated for each type drive: they say what they expect and it gives the value.

use std::borrow::Cow;

use crate::error::{Problem, SyntaxError};
use crate::number::Number;
use crate::scan::Index;
use crate::string::{first_escape, push_wtf8, unescape};

/// How many arrays and objects a value may have one inside another (026 FR-003).
pub const MAX_DEPTH: usize = 512;

const WORD: usize = 64;

/// What the next value is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `null`
    Null,
    /// `true` or `false`
    Boolean,
    /// A number.
    Number,
    /// A string.
    String,
    /// An array.
    Array,
    /// An object.
    Object,
}

/// A position in an indexed text.
///
/// A decoder asks [`Reader::kind`] what comes and reads it with the method of that kind, or goes over it with
/// [`Reader::skip`]. Inside an array it calls [`Reader::element`] before each value, and inside an object
/// [`Reader::key`], until they say that there are no more. A method called for another kind of value gives
/// [`Problem::Unexpected`] and does not move.
#[derive(Clone, Debug)]
pub struct Reader<'a> {
    text: &'a [u8],
    index: &'a Index,
    /// The next mark of the index.
    next: usize,
    /// One bit for each open container: 1 for an object.
    open: [u64; MAX_DEPTH / WORD],
    depth: usize,
    /// Whether the innermost container has just been entered.
    fresh: bool,
}

type Result<T> = std::result::Result<T, SyntaxError>;

impl<'a> Reader<'a> {
    /// A reader at the start of `text`, whose index is `index`.
    pub fn new(text: &'a [u8], index: &'a Index) -> Self {
        Self { text, index, next: 0, open: [0; MAX_DEPTH / WORD], depth: 0, fresh: false }
    }

    /// The byte where the next token starts, or the end of the text.
    pub fn position(&self) -> usize {
        self.index.marks.get(self.next).map_or(self.text.len(), |&at| at as usize)
    }

    /// The first byte of the next token.
    fn byte(&self) -> Result<u8> {
        self.text.get(self.position()).copied().ok_or_else(|| self.end())
    }

    /// The error of a text that has no more tokens.
    fn end(&self) -> SyntaxError {
        self.index.fault.unwrap_or(SyntaxError::new(Problem::End, self.text.len()))
    }

    /// The error of a token that cannot be there.
    fn unexpected(&self) -> SyntaxError {
        SyntaxError::new(Problem::Unexpected, self.position())
    }

    /// Goes over the operator `wanted`.
    fn operator(&mut self, wanted: u8) -> Result<()> {
        if self.byte()? != wanted {
            return Err(self.unexpected());
        }
        self.next += 1;
        Ok(())
    }

    /// What the next value is, by its first byte.
    ///
    /// # Errors
    ///
    /// When no value starts there.
    pub fn kind(&self) -> Result<Kind> {
        Ok(match self.byte()? {
            b'n' => Kind::Null,
            b't' | b'f' => Kind::Boolean,
            b'-' | b'0'..=b'9' => Kind::Number,
            b'"' => Kind::String,
            b'[' => Kind::Array,
            b'{' => Kind::Object,
            _ => return Err(self.unexpected()),
        })
    }

    /// The bytes from the next token to the end of the text.
    fn rest(&self) -> &'a [u8] {
        &self.text[self.position()..]
    }

    /// Goes over a literal or a number of `len` bytes, which has to end there.
    fn scalar(&mut self, len: usize, problem: Problem) -> Result<()> {
        let ends = |b: &u8| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'{' | b'}' | b'[' | b']' | b':' | b',' | b'"');
        if !self.rest().get(len).is_none_or(ends) {
            return Err(SyntaxError::new(problem, self.position()));
        }
        self.next += 1;
        Ok(())
    }

    fn literal(&mut self, word: &[u8]) -> Result<()> {
        if self.byte()? != word[0] || !self.rest().starts_with(word) {
            return Err(self.unexpected());
        }
        self.scalar(word.len(), Problem::Unexpected)
    }

    /// Reads `null`.
    ///
    /// # Errors
    ///
    /// When it is not there.
    pub fn null(&mut self) -> Result<()> {
        self.literal(b"null")
    }

    /// Reads `true` or `false`.
    ///
    /// # Errors
    ///
    /// When neither is there.
    pub fn boolean(&mut self) -> Result<bool> {
        let value = self.byte()? == b't';
        self.literal(if value { b"true" } else { b"false" })?;
        Ok(value)
    }

    /// Reads a number.
    ///
    /// # Errors
    ///
    /// [`Problem::Number`] when JSON does not write a number that way, and when there is none.
    pub fn number(&mut self) -> Result<Number<'a>> {
        if self.kind()? != Kind::Number {
            return Err(self.unexpected());
        }
        let malformed = SyntaxError::new(Problem::Number, self.position());
        let number = Number::read(self.rest()).ok_or(malformed)?;
        self.scalar(number.text().len(), Problem::Number)?;
        Ok(number)
    }

    /// Reads a string. It is a part of the text when the text writes it without escapes.
    ///
    /// # Errors
    ///
    /// [`Problem::Escape`], and when there is no string.
    pub fn string(&mut self) -> Result<Cow<'a, [u8]>> {
        let (start, content) = self.raw_string()?;
        let value = match first_escape(content) {
            None => Cow::Borrowed(content),
            Some(first) => {
                let mut out = Vec::with_capacity(content.len());
                unescape(content, first, start, |bytes| push_wtf8(&mut out, bytes))?;
                Cow::Owned(out)
            }
        };
        self.next += 2;
        Ok(value)
    }

    /// Where the content of the next string starts, and its bytes.
    fn raw_string(&self) -> Result<(usize, &'a [u8])> {
        if self.byte()? != b'"' {
            return Err(self.unexpected());
        }
        let start = self.position() + 1;
        // Nothing is marked inside a string, so the next mark is its closing quote.
        let close = *self.index.marks.get(self.next + 1).ok_or_else(|| self.end())?;
        Ok((start, &self.text[start..close as usize]))
    }

    fn enter(&mut self, open: u8) -> Result<()> {
        if self.byte()? != open {
            return Err(self.unexpected());
        }
        if self.depth == MAX_DEPTH {
            return Err(SyntaxError::new(Problem::Depth, self.position()));
        }
        let (word, bit) = (self.depth / WORD, 1 << (self.depth % WORD));
        if open == b'{' {
            self.open[word] |= bit;
        } else {
            self.open[word] &= !bit;
        }
        self.next += 1;
        self.depth += 1;
        self.fresh = true;
        Ok(())
    }

    /// Enters an array.
    ///
    /// # Errors
    ///
    /// [`Problem::Depth`], and when there is no array.
    pub fn array(&mut self) -> Result<()> {
        self.enter(b'[')
    }

    /// Enters an object.
    ///
    /// # Errors
    ///
    /// [`Problem::Depth`], and when there is no object.
    pub fn object(&mut self) -> Result<()> {
        self.enter(b'{')
    }

    /// Whether the innermost container, which ends with `close`, has another entry. When it does not, the reader leaves
    /// the container.
    fn entry(&mut self, close: u8) -> Result<bool> {
        let byte = self.byte()?;
        let fresh = std::mem::replace(&mut self.fresh, false);
        if byte == close {
            self.next += 1;
            self.depth = self.depth.saturating_sub(1);
            return Ok(false);
        }
        if !fresh {
            self.operator(b',')?;
        }
        Ok(true)
    }

    /// Whether the array has another value, which comes next. When it does not, the reader leaves the array.
    ///
    /// # Errors
    ///
    /// When neither a comma nor the end of the array is there.
    pub fn element(&mut self) -> Result<bool> {
        self.entry(b']')
    }

    /// The key of the next entry of the object, whose value comes next, or `None` when there are no more and the reader
    /// has left the object.
    ///
    /// # Errors
    ///
    /// When neither an entry nor the end of the object is there.
    pub fn key(&mut self) -> Result<Option<Cow<'a, [u8]>>> {
        if !self.entry(b'}')? {
            return Ok(None);
        }
        let key = self.string()?;
        self.operator(b':')?;
        Ok(Some(key))
    }

    /// Goes over the next value, which has to be well formed.
    ///
    /// # Errors
    ///
    /// Those of the methods of every kind.
    pub fn skip(&mut self) -> Result<()> {
        let outside = self.depth;
        loop {
            match self.kind()? {
                Kind::Null => self.null()?,
                Kind::Boolean => drop(self.boolean()?),
                Kind::Number => drop(self.number()?),
                Kind::String => self.skip_string()?,
                Kind::Array => self.array()?,
                Kind::Object => self.object()?,
            }
            while self.depth > outside && !self.skip_to_value()? {}
            if self.depth == outside {
                return Ok(());
            }
        }
    }

    /// Whether the innermost container has another value, which comes next. When it does not, the reader leaves it.
    fn skip_to_value(&mut self) -> Result<bool> {
        let innermost = self.depth - 1;
        if self.open[innermost / WORD] >> (innermost % WORD) & 1 == 0 {
            return self.element();
        }
        if !self.entry(b'}')? {
            return Ok(false);
        }
        self.skip_string()?;
        self.operator(b':')?;
        Ok(true)
    }

    fn skip_string(&mut self) -> Result<()> {
        let (start, content) = self.raw_string()?;
        if let Some(first) = first_escape(content) {
            unescape(content, first, start, |_| ())?;
        }
        self.next += 2;
        Ok(())
    }

    /// Checks that nothing follows the value.
    ///
    /// # Errors
    ///
    /// [`Problem::Trailing`]
    pub fn finish(&self) -> Result<()> {
        if self.next < self.index.marks.len() {
            return Err(SyntaxError::new(Problem::Trailing, self.position()));
        }
        Ok(())
    }
}
