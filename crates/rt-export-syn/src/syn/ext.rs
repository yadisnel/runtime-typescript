//! Extension traits to provide parsing methods on foreign types.

use crate::proc_macro2::{Ident, Punct, Spacing, Span, TokenStream, TokenTree};
use crate::syn::buffer::Cursor;
use crate::syn::error::Result;
use crate::syn::parse::ParseStream;
use crate::syn::parse::Peek;
use crate::syn::sealed::lookahead;
use crate::syn::token::CustomToken;
use alloc::string::ToString;
use core::iter;

/// Additional methods for `Ident` not provided by proc-macro2 or libproc_macro.
///
/// This trait is sealed and cannot be implemented for types outside of Syn. It
/// is implemented only for `proc_macro2::Ident`.
pub trait IdentExt: Sized + private::Sealed {
    /// Parses any identifier including keywords.
    ///
    /// This is useful when parsing macro input which allows Rust keywords as
    /// identifiers.
    fn parse_any(input: ParseStream) -> Result<Self>;

    /// Peeks any identifier including keywords. Usage:
    /// `input.peek(Ident::peek_any)`
    ///
    /// This is different from `input.peek(Ident)` which only returns true in
    /// the case of an ident which is not a Rust keyword.
    const peek_any: private::PeekFn = private::PeekFn;

    /// Strips the raw marker `r#`, if any, from the beginning of an ident.
    ///
    ///   - unraw(`x`) = `x`
    ///   - unraw(`move`) = `move`
    ///   - unraw(`r#move`) = `move`
    ///
    /// In the case of interop with other languages like Python that have a
    /// different set of keywords than Rust, we might come across macro input
    /// that involves raw identifiers to refer to ordinary variables in the
    /// other language with a name that happens to be a Rust keyword.
    ///
    /// The function below appends an identifier from the caller's input onto a
    /// fixed prefix. Without using `unraw()`, this would tend to produce
    /// invalid identifiers like `__pyo3_get_r#move`.
    fn unraw(&self) -> Ident;
}

impl IdentExt for Ident {
    fn parse_any(input: ParseStream) -> Result<Self> {
        input.step(|cursor| match cursor.ident() {
            Some((ident, rest)) => Ok((ident, rest)),
            None => Err(cursor.error("expected ident")),
        })
    }

    fn unraw(&self) -> Ident {
        let string = self.to_string();
        if let Some(string) = string.strip_prefix("r#") {
            Ident::new(string, self.span())
        } else {
            self.clone()
        }
    }
}

impl Peek for private::PeekFn {
    type Token = private::IdentAny;
}

impl CustomToken for private::IdentAny {
    fn peek(cursor: Cursor) -> bool {
        cursor.ident().is_some()
    }

    fn display() -> &'static str {
        "identifier"
    }
}

impl lookahead::Sealed for private::PeekFn {}

pub(crate) trait TokenStreamExt {
    fn append(&mut self, token: TokenTree);
}

impl TokenStreamExt for TokenStream {
    fn append(&mut self, token: TokenTree) {
        self.extend(iter::once(token));
    }
}

pub(crate) trait PunctExt {
    fn new_spanned(ch: char, spacing: Spacing, span: Span) -> Self;
}

impl PunctExt for Punct {
    fn new_spanned(ch: char, spacing: Spacing, span: Span) -> Self {
        let mut punct = Punct::new(ch, spacing);
        punct.set_span(span);
        punct
    }
}

mod private {
    use crate::proc_macro2::Ident;

    pub trait Sealed {}

    impl Sealed for Ident {}

    pub struct PeekFn;

    pub struct IdentAny;

    impl Copy for PeekFn {}

    impl Clone for PeekFn {
        fn clone(&self) -> Self {
            *self
        }
    }
}
