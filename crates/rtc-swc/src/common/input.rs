use crate::common::BytePos;

pub type SourceFileInput<'a> = StringInput<'a>;

/// Implementation of [Input].
#[derive(Clone)]
pub struct StringInput<'a> {
    last_pos: BytePos,
    /// The byte offset in `orig` of the next byte. The lexer moves it a byte at a time through regular expressions
    /// and templates, so it may sit inside a character; text is only cut at character boundaries.
    pos: usize,
    orig: &'a str,
    orig_start: BytePos,
    orig_end: BytePos,
}

impl<'a> StringInput<'a> {
    /// `start` and `end` can be arbitrary value, but start should be less than or equal to end.
    pub fn new(src: &'a str, start: BytePos, end: BytePos) -> Self {
        assert!(start <= end);

        StringInput {
            last_pos: start,
            pos: 0,
            orig: src,
            orig_start: start,
            orig_end: end,
        }
    }

    /// The rest of the input, from the next character; empty while the position is inside a character.
    #[inline(always)]
    pub fn as_str(&self) -> &'a str {
        self.orig.get(self.pos..).unwrap_or_default()
    }

    /// The rest of the input as bytes.
    #[inline(always)]
    pub(crate) fn as_bytes(&self) -> &'a [u8] {
        &self.orig.as_bytes()[self.pos..]
    }

    /// The text from `start` to `end`.
    #[inline(always)]
    pub(crate) fn slice_str(&self, start: BytePos, end: BytePos) -> &'a str {
        debug_assert!(start <= end, "Cannot slice {start:?}..{end:?}");
        let start_idx = (start - self.orig_start).0 as usize;
        let end_idx = (end - self.orig_start).0 as usize;
        &self.orig[start_idx..end_idx]
    }

    pub(crate) fn start_pos(&self) -> BytePos {
        self.orig_start
    }

    #[inline(always)]
    pub(crate) fn end_pos(&self) -> BytePos {
        self.orig_end
    }
}

impl<'a> Input<'a> for StringInput<'a> {
    #[inline]
    fn cur(&self) -> Option<u8> {
        self.as_bytes().first().copied()
    }

    #[inline]
    fn peek(&self) -> Option<u8> {
        self.as_bytes().get(1).copied()
    }

    #[inline]
    fn peek_ahead(&self) -> Option<u8> {
        self.as_bytes().get(2).copied()
    }

    #[inline]
    fn bump_bytes(&mut self, n: usize) {
        debug_assert!(n <= self.as_bytes().len());
        self.pos += n;
        self.last_pos.0 += n as u32;
    }

    #[inline]
    fn cur_as_ascii(&self) -> Option<u8> {
        self.cur().filter(u8::is_ascii)
    }

    #[inline]
    fn cur_as_char(&self) -> Option<char> {
        self.as_str().chars().next()
    }

    #[inline]
    fn is_at_start(&self) -> bool {
        self.orig_start == self.last_pos
    }

    #[inline]
    fn cur_pos(&self) -> BytePos {
        self.last_pos
    }

    #[inline]
    fn last_pos(&self) -> BytePos {
        self.last_pos
    }

    #[inline]
    fn slice(&mut self, start: BytePos, end: BytePos) -> &'a str {
        let ret = self.slice_str(start, end);
        self.pos = (end - self.orig_start).0 as usize;
        self.last_pos = end;
        ret
    }

    #[inline]
    fn uncons_while<F>(&mut self, mut pred: F) -> &'a str
    where
        F: FnMut(char) -> bool,
    {
        let rest = self.as_str();
        let last = rest
            .char_indices()
            .find(|&(_, c)| !pred(c))
            .map_or(rest.len(), |(i, _)| i);
        let ret = &rest[..last];
        self.last_pos = self.last_pos + BytePos(last as _);
        self.pos += last;
        ret
    }

    #[inline]
    fn reset_to(&mut self, to: BytePos) {
        self.pos = (to - self.orig_start).0 as usize;
        self.last_pos = to;
    }

    #[inline]
    fn is_byte(&self, c: u8) -> bool {
        self.cur() == Some(c)
    }

    #[inline]
    fn is_str(&self, s: &str) -> bool {
        self.as_bytes().starts_with(s.as_bytes())
    }

    #[inline]
    fn eat_byte(&mut self, c: u8) -> bool {
        if self.is_byte(c) {
            self.pos += 1;
            self.last_pos = self.last_pos + BytePos(1_u32);
            true
        } else {
            false
        }
    }
}

pub trait Input<'a>: Clone {
    /// Returns the current byte. Returns [None] if at end of input.
    fn cur(&self) -> Option<u8>;

    /// Returns the next byte without consuming the current byte.
    fn peek(&self) -> Option<u8>;

    /// Returns the byte after the next byte without consuming anything.
    fn peek_ahead(&self) -> Option<u8>;

    /// Advances the input by exactly `n` bytes.
    /// Unlike `bump()`, this does not calculate UTF-8 character boundaries.
    ///
    /// # Safety
    ///
    /// - This should be called only when `cur()` returns `Some`. i.e. when the
    ///   Input is not empty.
    /// - `n` should be the number of bytes of the current character.
    fn bump_bytes(&mut self, n: usize);

    /// Returns the current byte as ASCII if it's valid ASCII (0x00-0x7F).
    /// Returns [None] if it's end of input or if the byte is not ASCII.
    #[inline]
    fn cur_as_ascii(&self) -> Option<u8> {
        self.cur().filter(|&b| b <= 0x7f)
    }

    /// Returns the current position as a UTF-8 char for cases where we need
    /// full character processing (identifiers, strings, etc).
    /// Returns [None] if at end of input or if the bytes don't form valid
    /// UTF-8.
    fn cur_as_char(&self) -> Option<char>;

    fn is_at_start(&self) -> bool;

    fn cur_pos(&self) -> BytePos;

    fn last_pos(&self) -> BytePos;

    /// # Safety
    ///
    /// - start should be less than or equal to end.
    /// - start and end should be in the valid range of input.
    fn slice(&mut self, start: BytePos, end: BytePos) -> &'a str;

    /// Takes items from stream, testing each one with predicate. returns the
    /// range of items which passed predicate.
    fn uncons_while<F>(&mut self, f: F) -> &'a str
    where
        F: FnMut(char) -> bool;

    /// # Safety
    ///
    /// - `to` be in the valid range of input.
    fn reset_to(&mut self, to: BytePos);

    /// Check if the current byte equals the given byte.
    /// `c` should typically be an ASCII byte for performance.
    #[inline]
    #[allow(clippy::wrong_self_convention)]
    fn is_byte(&self, c: u8) -> bool {
        self.cur() == Some(c)
    }

    /// Implementors can override the method to make it faster.
    ///
    /// `s` must be ASCII only.
    fn is_str(&self, s: &str) -> bool;

    /// Implementors can override the method to make it faster.
    ///
    /// # Safety
    ///
    /// `c` must be ASCII (i.e., `c <= 0x7F`). Passing a non-ASCII byte may
    /// advance the input into the middle of a multi-byte UTF-8 sequence,
    /// which would violate the UTF-8 invariant of the underlying `&str`.
    #[inline]
    fn eat_byte(&mut self, c: u8) -> bool {
        if self.is_byte(c) {
            {
                // Safety: We are sure that the input is not empty
                self.bump_bytes(1);
            }
            true
        } else {
            false
        }
    }
}
