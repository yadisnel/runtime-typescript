//! The reader that the decoders generated for each type drive: they say what they expect and it gives the value.

use std::borrow::{BorrowMut, Cow};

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

/// Where a reader is: what has to be kept of it from one call to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
pub struct State {
    /// The next mark of the index.
    next: usize,
    depth: usize,
    /// One bit for each open container: 1 for an object.
    open: [u64; MAX_DEPTH / WORD],
    /// Whether the innermost container has just been entered.
    fresh: bool,
}

impl State {
    /// How many marks of the index are before the next token.
    #[must_use]
    pub fn mark(&self) -> usize {
        self.next
    }

    /// Goes back to where the reader had `mark` marks before it. The containers that were open there still are.
    pub fn go_back(&mut self, mark: usize, depth: usize) {
        (self.next, self.depth, self.fresh) = (mark, depth, false);
    }

    /// How many containers are open.
    #[must_use]
    pub fn depth(&self) -> usize {
        self.depth
    }
}

/// A position in an indexed text.
///
/// A decoder asks [`Reader::kind`] what comes and reads it with the method of that kind, or goes over it with
/// [`Reader::skip`]. Inside an array it calls [`Reader::element`] before each value, and inside an object
/// [`Reader::key`], until they say that there are no more. A method called for another kind of value gives
/// [`Problem::Unexpected`] and does not move.
///
/// The state is in the reader, or where [`Reader::over`] is told.
#[derive(Clone, Debug)]
pub struct Reader<'a, S = State> {
    text: &'a [u8],
    marks: &'a [u32],
    state: S,
}

type Result<T> = std::result::Result<T, SyntaxError>;

impl<'a> Reader<'a> {
    /// A reader at the start of `text`, whose index is `index`.
    pub fn new(text: &'a [u8], index: &'a Index) -> Self {
        Self { text, marks: &index.marks, state: State::default() }
    }
}

impl<'a> Reader<'a, &'a mut State> {
    /// A reader at `state` of `text`, whose index has the marks `marks`.
    pub fn over(text: &'a [u8], marks: &'a [u32], state: &'a mut State) -> Self {
        Self { text, marks, state }
    }
}

impl<'a, S: BorrowMut<State>> Reader<'a, S> {
    fn at(&self) -> &State {
        self.state.borrow()
    }

    fn at_mut(&mut self) -> &mut State {
        self.state.borrow_mut()
    }

    /// How many marks of the index are before the next token.
    pub fn mark(&self) -> usize {
        self.at().next
    }

    /// How many marks of the index are before the next token, and how many containers are open.
    pub fn place(&self) -> (usize, usize) {
        (self.at().next, self.at().depth)
    }

    /// Goes back to a place where the reader was.
    pub fn go_back(&mut self, mark: usize, depth: usize) {
        self.at_mut().go_back(mark, depth);
    }

    /// The byte where the next token starts, or the end of the text.
    pub fn position(&self) -> usize {
        self.marks.get(self.at().next).map_or(self.text.len(), |&at| at as usize)
    }

    /// The first byte of the next token.
    fn byte(&self) -> Result<u8> {
        self.text.get(self.position()).copied().ok_or_else(|| self.end())
    }

    /// The error of a text that has no more tokens.
    fn end(&self) -> SyntaxError {
        // The index stops at what only it sees, which is found again here.
        let fault = Index::new(self.text).map_or_else(Some, |index| index.fault);
        fault.unwrap_or(SyntaxError::new(Problem::End, self.text.len()))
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
        self.at_mut().next += 1;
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
        self.at_mut().next += 1;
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
        self.at_mut().next += 2;
        Ok(value)
    }

    /// Where the content of the next string starts, and its bytes.
    fn raw_string(&self) -> Result<(usize, &'a [u8])> {
        if self.byte()? != b'"' {
            return Err(self.unexpected());
        }
        let start = self.position() + 1;
        // Nothing is marked inside a string, so the next mark is its closing quote.
        let close = *self.marks.get(self.at().next + 1).ok_or_else(|| self.end())?;
        Ok((start, &self.text[start..close as usize]))
    }

    fn enter(&mut self, open: u8) -> Result<()> {
        if self.byte()? != open {
            return Err(self.unexpected());
        }
        if self.at().depth == MAX_DEPTH {
            return Err(SyntaxError::new(Problem::Depth, self.position()));
        }
        let (word, bit) = (self.at().depth / WORD, 1 << (self.at().depth % WORD));
        if open == b'{' {
            self.at_mut().open[word] |= bit;
        } else {
            self.at_mut().open[word] &= !bit;
        }
        self.at_mut().next += 1;
        self.at_mut().depth += 1;
        self.at_mut().fresh = true;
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
        let fresh = std::mem::replace(&mut self.at_mut().fresh, false);
        if byte == close {
            self.at_mut().next += 1;
            self.at_mut().depth = self.at().depth.saturating_sub(1);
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
        if self.entry(b'}')? { self.name().map(Some) } else { Ok(None) }
    }

    /// Whether the innermost container has another entry, which comes next: a value in an array and a name in an
    /// object. When it does not, the reader leaves the container.
    ///
    /// # Errors
    ///
    /// Those of [`Reader::element`] and [`Reader::key`].
    pub fn more(&mut self) -> Result<bool> {
        let innermost = self.at().depth.saturating_sub(1);
        let is_object = self.at().open[innermost / WORD] >> (innermost % WORD) & 1 == 1;
        self.entry(if is_object { b'}' } else { b']' })
    }

    /// The key of an entry of an object, whose value comes next.
    ///
    /// # Errors
    ///
    /// When there is no string with a colon after it.
    pub fn name(&mut self) -> Result<Cow<'a, [u8]>> {
        let key = self.string()?;
        self.operator(b':')?;
        Ok(key)
    }

    /// Goes over the next value and gives its text.
    ///
    /// # Errors
    ///
    /// Those of [`Reader::skip`].
    pub fn raw(&mut self) -> Result<&'a [u8]> {
        let start = self.position();
        let kind = self.kind()?;
        let length = if kind == Kind::Number { Some(self.number()?.text().len()) } else { None };
        if length.is_none() {
            self.skip()?;
        }
        let end = match (kind, length) {
            (_, Some(length)) => start + length,
            (Kind::Null, _) => start + b"null".len(),
            (Kind::Boolean, _) => start + if self.text[start] == b't' { b"true".len() } else { b"false".len() },
            // The last token of the others is one byte.
            _ => self.marks[self.at().next - 1] as usize + 1,
        };
        Ok(&self.text[start..end])
    }

    /// Goes over the next value, which has to be well formed.
    ///
    /// # Errors
    ///
    /// Those of the methods of every kind.
    pub fn skip(&mut self) -> Result<()> {
        let outside = self.at().depth;
        loop {
            match self.kind()? {
                Kind::Null => self.null()?,
                Kind::Boolean => drop(self.boolean()?),
                Kind::Number => drop(self.number()?),
                Kind::String => self.skip_string()?,
                Kind::Array => self.array()?,
                Kind::Object => self.object()?,
            }
            while self.at().depth > outside && !self.skip_to_value()? {}
            if self.at().depth == outside {
                return Ok(());
            }
        }
    }

    /// Whether the innermost container has another value, which comes next. When it does not, the reader leaves it.
    fn skip_to_value(&mut self) -> Result<bool> {
        let innermost = self.at().depth - 1;
        if self.at().open[innermost / WORD] >> (innermost % WORD) & 1 == 0 {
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
        self.at_mut().next += 2;
        Ok(())
    }

    /// Checks that nothing follows the value.
    ///
    /// # Errors
    ///
    /// [`Problem::Trailing`]
    pub fn finish(&self) -> Result<()> {
        if self.at().next < self.marks.len() {
            return Err(SyntaxError::new(Problem::Trailing, self.position()));
        }
        Ok(())
    }
}
