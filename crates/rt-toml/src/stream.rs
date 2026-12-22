//! The input the lexer, the parser and the decoders read from: a text, its bytes or a list of tokens, taken from the
//! front by tokens or by slices. It has the part of `winnow`'s streams that this crate uses.

use core::ops::{Deref, Range, RangeInclusive};

/// An input taken from the front.
pub(crate) trait Stream {
    /// One item of it.
    type Token;
    /// A run of items.
    type Slice;

    /// The next item, without taking it.
    fn peek_token(&self) -> Option<Self::Token>;
    /// Takes the next item.
    fn next_token(&mut self) -> Option<Self::Token>;
    /// Takes the items up to an offset.
    fn next_slice(&mut self, offset: usize) -> Self::Slice;
    /// The offset of the first item the predicate takes.
    fn offset_for<P: Fn(Self::Token) -> bool>(&self, predicate: P) -> Option<usize>;
    /// The offset of the end.
    fn eof_offset(&self) -> usize;

    /// Takes everything that is left.
    fn finish(&mut self) -> Self::Slice {
        self.next_slice(self.eof_offset())
    }
}

impl<'i> Stream for &'i str {
    type Token = char;
    type Slice = &'i str;

    fn peek_token(&self) -> Option<char> {
        self.chars().next()
    }

    fn next_token(&mut self) -> Option<char> {
        let mut chars = self.chars();
        let token = chars.next()?;
        *self = chars.as_str();
        Some(token)
    }

    fn next_slice(&mut self, offset: usize) -> &'i str {
        let (slice, rest) = self.split_at(offset);
        *self = rest;
        slice
    }

    fn offset_for<P: Fn(char) -> bool>(&self, predicate: P) -> Option<usize> {
        self.find(predicate)
    }

    fn eof_offset(&self) -> usize {
        self.len()
    }
}

impl<'i> Stream for &'i [u8] {
    type Token = u8;
    type Slice = &'i [u8];

    fn peek_token(&self) -> Option<u8> {
        self.first().copied()
    }

    fn next_token(&mut self) -> Option<u8> {
        let (token, rest) = self.split_first()?;
        *self = rest;
        Some(*token)
    }

    fn next_slice(&mut self, offset: usize) -> &'i [u8] {
        let (slice, rest) = self.split_at(offset);
        *self = rest;
        slice
    }

    fn offset_for<P: Fn(u8) -> bool>(&self, predicate: P) -> Option<usize> {
        self.iter().position(|b| predicate(*b))
    }

    fn eof_offset(&self) -> usize {
        self.len()
    }
}

/// How far a piece of an input starts after another piece of the same input.
pub(crate) trait Offset {
    /// The items between the start of `start` and the start of `self`.
    fn offset_from(&self, start: &Self) -> usize;
}

impl Offset for &str {
    fn offset_from(&self, start: &Self) -> usize {
        self.as_ptr().addr() - start.as_ptr().addr()
    }
}

impl Offset for &[u8] {
    fn offset_from(&self, start: &Self) -> usize {
        self.as_ptr().addr() - start.as_ptr().addr()
    }
}

/// A set of bytes.
pub(crate) trait ContainsToken {
    /// Whether the byte is in the set.
    fn contains_token(&self, token: u8) -> bool;
}

impl ContainsToken for u8 {
    fn contains_token(&self, token: u8) -> bool {
        *self == token
    }
}

impl ContainsToken for RangeInclusive<u8> {
    fn contains_token(&self, token: u8) -> bool {
        self.contains(&token)
    }
}

impl ContainsToken for [u8] {
    fn contains_token(&self, token: u8) -> bool {
        self.contains(&token)
    }
}

macro_rules! any_of {
    ($($set:ident $part:ident),+) => {
        impl<$($set: ContainsToken),+> ContainsToken for ($($set,)+) {
            fn contains_token(&self, token: u8) -> bool {
                let ($($part,)+) = self;
                $($part.contains_token(token))||+
            }
        }
    };
}

any_of!(A a, B b);
any_of!(A a, B b, C c);
any_of!(A a, B b, C c, D d);
any_of!(A a, B b, C c, D d, E e);

/// Finding a piece of a byte string.
pub(crate) trait FindSlice<P> {
    /// Where the first match is.
    fn find_slice(&self, pattern: P) -> Option<Range<usize>>;
}

impl FindSlice<u8> for &[u8] {
    fn find_slice(&self, pattern: u8) -> Option<Range<usize>> {
        self.iter().position(|b| *b == pattern).map(|at| at..at + 1)
    }
}

impl FindSlice<&str> for &[u8] {
    fn find_slice(&self, pattern: &str) -> Option<Range<usize>> {
        self.windows(pattern.len())
            .position(|w| w == pattern.as_bytes())
            .map(|at| at..at + pattern.len())
    }
}

/// The match that starts first; of two at one place, the first of the list.
impl<A, B> FindSlice<(A, B)> for &[u8]
where
    Self: FindSlice<A> + FindSlice<B>,
{
    fn find_slice(&self, (a, b): (A, B)) -> Option<Range<usize>> {
        match (self.find_slice(a), self.find_slice(b)) {
            (Some(a), Some(b)) => Some(if b.start < a.start { b } else { a }),
            (a, b) => a.or(b),
        }
    }
}

impl FindSlice<(u8, u8, u8)> for &[u8] {
    fn find_slice(&self, (a, b, c): (u8, u8, u8)) -> Option<Range<usize>> {
        self.iter()
            .position(|x| [a, b, c].contains(x))
            .map(|at| at..at + 1)
    }
}

/// A text that knows how far it has been read.
#[derive(Clone, Debug)]
pub(crate) struct LocatingSlice<'i> {
    initial: &'i str,
    input: &'i str,
}

impl<'i> LocatingSlice<'i> {
    /// The whole text, nothing read.
    pub(crate) fn new(input: &'i str) -> Self {
        Self {
            initial: input,
            input,
        }
    }

    /// Where the next token starts.
    pub(crate) fn current_token_start(&self) -> usize {
        self.input.offset_from(&self.initial)
    }

    /// Where the last token taken ends.
    pub(crate) fn previous_token_end(&self) -> usize {
        self.current_token_start()
    }

    /// The bytes that are left.
    pub(crate) fn as_bstr(&self) -> &'i [u8] {
        self.input.as_bytes()
    }
}

impl<'i> Deref for LocatingSlice<'i> {
    type Target = &'i str;

    fn deref(&self) -> &&'i str {
        &self.input
    }
}

impl<'i> Stream for LocatingSlice<'i> {
    type Token = char;
    type Slice = &'i str;

    fn peek_token(&self) -> Option<char> {
        self.input.peek_token()
    }

    fn next_token(&mut self) -> Option<char> {
        self.input.next_token()
    }

    fn next_slice(&mut self, offset: usize) -> &'i str {
        self.input.next_slice(offset)
    }

    fn offset_for<P: Fn(char) -> bool>(&self, predicate: P) -> Option<usize> {
        self.input.offset_for(predicate)
    }

    fn eof_offset(&self) -> usize {
        self.input.eof_offset()
    }
}

/// A list of tokens that can go back to its start.
#[derive(Clone, Debug)]
pub(crate) struct TokenSlice<'t, T> {
    initial: &'t [T],
    input: &'t [T],
}

impl<'t, T> TokenSlice<'t, T> {
    /// The whole list, nothing read.
    pub(crate) fn new(input: &'t [T]) -> Self {
        Self {
            initial: input,
            input,
        }
    }

    /// Goes back to the start and says how many tokens had been taken.
    pub(crate) fn rewind(&mut self) -> usize {
        let taken = self.initial.len() - self.input.len();
        self.input = self.initial;
        taken
    }

    /// The tokens already taken, the last first.
    pub(crate) fn previous_tokens(&self) -> impl Iterator<Item = &'t T> {
        self.initial[..self.initial.len() - self.input.len()]
            .iter()
            .rev()
    }
}

impl<T> Deref for TokenSlice<'_, T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        self.input
    }
}

impl<'t, T> Stream for TokenSlice<'t, T> {
    type Token = &'t T;
    type Slice = &'t [T];

    fn peek_token(&self) -> Option<&'t T> {
        self.input.first()
    }

    fn next_token(&mut self) -> Option<&'t T> {
        let (token, rest) = self.input.split_first()?;
        self.input = rest;
        Some(token)
    }

    fn next_slice(&mut self, offset: usize) -> &'t [T] {
        let (slice, rest) = self.input.split_at(offset);
        self.input = rest;
        slice
    }

    fn offset_for<P: Fn(&'t T) -> bool>(&self, predicate: P) -> Option<usize> {
        self.input.iter().position(predicate)
    }

    fn eof_offset(&self) -> usize {
        self.input.len()
    }
}
