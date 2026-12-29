//! Tokens representing Rust punctuation, keywords, and delimiters.
//!
//! The type names in this module can be difficult to keep straight, so we
//! prefer to use the [`Token!`] macro instead. This is a type-macro that
//! expands to the token type of the given token.
//!
//! [`Token!`]: crate::Token
//!
//! The [`ItemStatic`] syntax tree node is defined like this.
//!
//! [`ItemStatic`]: crate::ItemStatic
//!
//! # Parsing
//!
//! Keywords and punctuation can be parsed through the [`ParseStream::parse`]
//! method. Delimiter tokens are parsed using the [`parenthesized!`],
//! [`bracketed!`] and [`braced!`] macros.
//!
//! [`ParseStream::parse`]: crate::parse::ParseBuffer::parse()
//! [`parenthesized!`]: crate::parenthesized!
//! [`bracketed!`]: crate::bracketed!
//! [`braced!`]: crate::braced!
//!
//! # Other operations
//!
//! Every keyword and punctuation token supports the following operations.
//!
//! - [Peeking] — `input.peek(Token![...])`
//!
//! - [Parsing] — `input.parse::<Token![...]>()?`
//!
//! - [Printing] — `quote!( ... #the_token ... )`
//!
//! - Construction from a [`Span`] — `let the_token = Token![...](sp)`
//!
//! - Field access to its span — `let sp = the_token.span`
//!
//! [Peeking]: crate::parse::ParseBuffer::peek()
//! [Parsing]: crate::parse::ParseBuffer::parse()
//! [Printing]: https://docs.rs/quote/1.0/quote/trait.ToTokens.html
//! [`Span`]: https://docs.rs/proc-macro2/1.0/proc_macro2/struct.Span.html

#![expect(unsafe_code)]

pub(crate) use self::private::CustomToken;
use self::private::WithSpan;
use crate::proc_macro2::Span;
use crate::proc_macro2::TokenStream;
use crate::proc_macro2::extra::DelimSpan;
use crate::proc_macro2::{Delimiter, Ident};
use crate::proc_macro2::{Literal, Punct, TokenTree};
use crate::quote::{ToTokens, TokenStreamExt as _};
use crate::syn::buffer::Cursor;
use crate::syn::error::Result;
use crate::syn::lifetime::Lifetime;
use crate::syn::parse::{Parse, ParseStream};
use crate::syn::span::IntoSpans;
use core::cmp;
use core::fmt::{self, Debug};
use core::hash::{Hash, Hasher};
use core::ops::{Deref, DerefMut};

/// Marker trait for types that represent single tokens.
///
/// This trait is sealed and cannot be implemented for types outside of Syn.
pub trait Token: private::Sealed {
    // Not public API.
    #[doc(hidden)]
    fn peek(cursor: Cursor) -> bool;

    // Not public API.
    #[doc(hidden)]
    fn display() -> &'static str;
}

pub(crate) mod private {
    use crate::proc_macro2::Span;
    use crate::syn::buffer::Cursor;

    pub trait Sealed {}

    /// Support writing `token.span` rather than `token.spans[0]` on tokens that
    /// hold a single span.
    #[repr(transparent)]
    pub struct WithSpan {
        pub span: Span,
    }

    // Not public API.
    #[doc(hidden)]
    pub trait CustomToken {
        fn peek(cursor: Cursor) -> bool;
        fn display() -> &'static str;
    }
}

impl private::Sealed for Ident {}

macro_rules! impl_low_level_token {
    ($display:literal $($path:ident)::+ $get:ident) => {
        impl Token for $($path)::+ {
            fn peek(cursor: Cursor) -> bool {
                cursor.$get().is_some()
            }

            fn display() -> &'static str {
                $display
            }
        }

        impl private::Sealed for $($path)::+ {}
    };
}

impl_low_level_token!("punctuation token" Punct punct);
impl_low_level_token!("literal" Literal literal);
impl_low_level_token!("token" TokenTree token_tree);
impl_low_level_token!("group token" crate::proc_macro2::Group any_group);
impl_low_level_token!("lifetime" Lifetime lifetime);

impl<T: CustomToken> private::Sealed for T {}

impl<T: CustomToken> Token for T {
    fn peek(cursor: Cursor) -> bool {
        <Self as CustomToken>::peek(cursor)
    }

    fn display() -> &'static str {
        <Self as CustomToken>::display()
    }
}

macro_rules! define_keywords {
    ($($token:literal pub struct $name:ident)*) => {
        $(
            #[doc = concat!('`', $token, '`')]
            /// Don't try to remember the name of this type &mdash; use the
            /// [`Token!`] macro instead.
            ///
            /// [`Token!`]: crate::token
            pub struct $name {
                pub span: Span,
            }

            #[doc(hidden)]
            pub fn $name<S: IntoSpans<Span>>(span: S) -> $name {
                $name {
                    span: span.into_spans(),
                }
            }

            impl core::default::Default for $name {
                fn default() -> Self {
                    $name {
                        span: Span::call_site(),
                    }
                }
            }

            impl Copy for $name {}

            impl Clone for $name {
                fn clone(&self) -> Self {
                    *self
                }
            }

            impl Debug for $name {
                fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
                    format_token(f, $token)
                }
            }

            impl cmp::Eq for $name {}

            impl PartialEq for $name {
                fn eq(&self, _other: &$name) -> bool {
                    true
                }
            }

            impl Hash for $name {
                fn hash<H: Hasher>(&self, _state: &mut H) {}
            }

            impl ToTokens for $name {
                fn to_tokens(&self, tokens: &mut TokenStream) {
                    printing::keyword($token, self.span, tokens);
                }
            }

            impl Parse for $name {
                fn parse(input: ParseStream) -> Result<Self> {
                    Ok($name {
                        span: parsing::keyword(input, $token)?,
                    })
                }
            }

            impl Token for $name {
                fn peek(cursor: Cursor) -> bool {
                    cursor.peek_keyword($token)
                }

                fn display() -> &'static str {
                    concat!("`", $token, "`")
                }
            }

            impl private::Sealed for $name {}
        )*
    };
}

macro_rules! impl_deref_if_len_is_1 {
    ($name:ident/1) => {
        impl Deref for $name {
            type Target = WithSpan;

            fn deref(&self) -> &Self::Target {
                // SAFETY: both are `repr(transparent)` over an array of one span, or over that span.
                unsafe { &*(self as *const Self).cast::<WithSpan>() }
            }
        }

        impl DerefMut for $name {
            fn deref_mut(&mut self) -> &mut Self::Target {
                // SAFETY: both are `repr(transparent)` over an array of one span, or over that span.
                unsafe { &mut *(self as *mut Self).cast::<WithSpan>() }
            }
        }
    };

    ($name:ident/$len:literal) => {};
}

macro_rules! define_punctuation_structs {
    ($($token:literal pub struct $name:ident/$len:tt #[doc = $usage:literal])*) => {
        $(
            #[repr(transparent)]
            #[doc = concat!('`', $token, '`')]
            /// Usage:
            #[doc = concat!($usage, '.')]
            /// Don't try to remember the name of this type &mdash; use the
            /// [`Token!`] macro instead.
            ///
            /// [`Token!`]: crate::token
            pub struct $name {
                pub spans: [Span; $len],
            }

            #[doc(hidden)]
            pub fn $name<S: IntoSpans<[Span; $len]>>(spans: S) -> $name {
                $name {
                    spans: spans.into_spans(),
                }
            }

            impl core::default::Default for $name {
                fn default() -> Self {
                    $name {
                        spans: [Span::call_site(); $len],
                    }
                }
            }

            impl Copy for $name {}

            impl Clone for $name {
                fn clone(&self) -> Self {
                    *self
                }
            }

            impl Debug for $name {
                fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
                    format_token(f, $token)
                }
            }

            impl cmp::Eq for $name {}

            impl PartialEq for $name {
                fn eq(&self, _other: &$name) -> bool {
                    true
                }
            }

            impl Hash for $name {
                fn hash<H: Hasher>(&self, _state: &mut H) {}
            }

            impl_deref_if_len_is_1!($name/$len);
        )*
    };
}

macro_rules! define_punctuation {
    ($($token:literal pub struct $name:ident/$len:tt #[doc = $usage:literal])*) => {
        $(
            define_punctuation_structs! {
                $token pub struct $name/$len #[doc = $usage]
            }

            impl ToTokens for $name {
                fn to_tokens(&self, tokens: &mut TokenStream) {
                    printing::punct($token, &self.spans, tokens);
                }
            }

            impl Parse for $name {
                fn parse(input: ParseStream) -> Result<Self> {
                    Ok($name {
                        spans: parsing::punct(input, $token)?,
                    })
                }
            }

            impl Token for $name {
                fn peek(cursor: Cursor) -> bool {
                    cursor.peek_punct($token)
                }

                fn display() -> &'static str {
                    concat!("`", $token, "`")
                }
            }

            impl private::Sealed for $name {}
        )*
    };
}

macro_rules! define_delimiters {
    ($($delim:ident pub struct $name:ident #[$doc:meta])*) => {
        $(
            #[$doc]
            pub struct $name {
                pub span: DelimSpan,
            }

            #[doc(hidden)]
            pub fn $name<S: IntoSpans<DelimSpan>>(span: S) -> $name {
                $name {
                    span: span.into_spans(),
                }
            }

            impl core::default::Default for $name {
                fn default() -> Self {
                    $name(Span::call_site())
                }
            }

            impl Copy for $name {}

            impl Clone for $name {
                fn clone(&self) -> Self {
                    *self
                }
            }

            impl Debug for $name {
                fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
                    f.write_str(stringify!($name))
                }
            }

            impl cmp::Eq for $name {}

            impl PartialEq for $name {
                fn eq(&self, _other: &$name) -> bool {
                    true
                }
            }

            impl Hash for $name {
                fn hash<H: Hasher>(&self, _state: &mut H) {}
            }

            impl $name {
                pub fn surround<F>(&self, tokens: &mut TokenStream, f: F)
                where
                    F: FnOnce(&mut TokenStream),
                {
                    let mut inner = TokenStream::new();
                    f(&mut inner);
                    printing::delim(Delimiter::$delim, self.span.join(), tokens, inner);
                }
            }

            impl private::Sealed for $name {}
        )*
    };
}

define_punctuation_structs! {
    "_" pub struct Underscore/1 /// wildcard patterns, inferred types, unnamed items in constants, extern crates, use declarations, and destructuring assignment
}

impl ToTokens for Underscore {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        tokens.append(Ident::new("_", self.span));
    }
}

impl Parse for Underscore {
    fn parse(input: ParseStream) -> Result<Self> {
        input.step(|cursor| {
            if let Some((ident, rest)) = cursor.ident() {
                if ident == "_" {
                    return Ok((Underscore(ident.span()), rest));
                }
            }
            if let Some((punct, rest)) = cursor.punct() {
                if punct.as_char() == '_' {
                    return Ok((Underscore(punct.span()), rest));
                }
            }
            Err(cursor.error("expected `_`"))
        })
    }
}

impl Token for Underscore {
    fn peek(cursor: Cursor) -> bool {
        if let Some((ident, _rest)) = cursor.ident() {
            return ident == "_";
        }
        if let Some((punct, _rest)) = cursor.punct() {
            return punct.as_char() == '_';
        }
        false
    }

    fn display() -> &'static str {
        "`_`"
    }
}

impl private::Sealed for Underscore {}

/// None-delimited group
pub struct Group {
    pub span: Span,
}

#[doc(hidden)]
pub fn Group<S: IntoSpans<Span>>(span: S) -> Group {
    Group {
        span: span.into_spans(),
    }
}

impl core::default::Default for Group {
    fn default() -> Self {
        Group {
            span: Span::call_site(),
        }
    }
}

impl Copy for Group {}

impl Clone for Group {
    fn clone(&self) -> Self {
        *self
    }
}

impl Debug for Group {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("Group")
    }
}

impl cmp::Eq for Group {}

impl PartialEq for Group {
    fn eq(&self, _other: &Group) -> bool {
        true
    }
}

impl Hash for Group {
    fn hash<H: Hasher>(&self, _state: &mut H) {}
}

impl Group {
    pub fn surround<F>(&self, tokens: &mut TokenStream, f: F)
    where
        F: FnOnce(&mut TokenStream),
    {
        let mut inner = TokenStream::new();
        f(&mut inner);
        printing::delim(Delimiter::None, self.span, tokens, inner);
    }
}

impl private::Sealed for Group {}

impl Token for Paren {
    fn peek(cursor: Cursor) -> bool {
        cursor.group(Delimiter::Parenthesis).is_some()
    }

    fn display() -> &'static str {
        "parentheses"
    }
}

impl Token for Brace {
    fn peek(cursor: Cursor) -> bool {
        cursor.group(Delimiter::Brace).is_some()
    }

    fn display() -> &'static str {
        "curly braces"
    }
}

impl Token for Bracket {
    fn peek(cursor: Cursor) -> bool {
        cursor.group(Delimiter::Bracket).is_some()
    }

    fn display() -> &'static str {
        "square brackets"
    }
}

impl Token for Group {
    fn peek(cursor: Cursor) -> bool {
        cursor.group(Delimiter::None).is_some()
    }

    fn display() -> &'static str {
        "invisible group"
    }
}

define_keywords! {
    "abstract"    pub struct Abstract
    "as"          pub struct As
    "async"       pub struct Async
    "auto"        pub struct Auto
    "await"       pub struct Await
    "become"      pub struct Become
    "box"         pub struct Box
    "break"       pub struct Break
    "const"       pub struct Const
    "continue"    pub struct Continue
    "crate"       pub struct Crate
    "default"     pub struct Default
    "do"          pub struct Do
    "dyn"         pub struct Dyn
    "else"        pub struct Else
    "enum"        pub struct Enum
    "extern"      pub struct Extern
    "final"       pub struct Final
    "fn"          pub struct Fn
    "for"         pub struct For
    "if"          pub struct If
    "impl"        pub struct Impl
    "in"          pub struct In
    "let"         pub struct Let
    "loop"        pub struct Loop
    "macro"       pub struct Macro
    "match"       pub struct Match
    "mod"         pub struct Mod
    "move"        pub struct Move
    "mut"         pub struct Mut
    "override"    pub struct Override
    "priv"        pub struct Priv
    "pub"         pub struct Pub
    "raw"         pub struct Raw
    "ref"         pub struct Ref
    "return"      pub struct Return
    "safe"        pub struct Safe
    "Self"        pub struct SelfType
    "self"        pub struct SelfValue
    "static"      pub struct Static
    "struct"      pub struct Struct
    "super"       pub struct Super
    "trait"       pub struct Trait
    "try"         pub struct Try
    "type"        pub struct Type
    "typeof"      pub struct Typeof
    "union"       pub struct Union
    "unsafe"      pub struct Unsafe
    "unsized"     pub struct Unsized
    "use"         pub struct Use
    "virtual"     pub struct Virtual
    "where"       pub struct Where
    "while"       pub struct While
    "yield"       pub struct Yield
}

define_punctuation! {
    "&"           pub struct And/1        /// bitwise and logical AND, borrow, references, reference patterns
    "&&"          pub struct AndAnd/2     /// lazy AND, borrow, references, reference patterns
    "&="          pub struct AndEq/2      /// bitwise AND assignment
    "@"           pub struct At/1         /// subpattern binding
    "^"           pub struct Caret/1      /// bitwise and logical XOR
    "^="          pub struct CaretEq/2    /// bitwise XOR assignment
    ":"           pub struct Colon/1      /// various separators
    ","           pub struct Comma/1      /// various separators
    "$"           pub struct Dollar/1     /// macros
    "."           pub struct Dot/1        /// field access, tuple index
    ".."          pub struct DotDot/2     /// range, struct expressions, patterns, range patterns
    "..."         pub struct DotDotDot/3  /// variadic functions, range patterns
    "..="         pub struct DotDotEq/3   /// inclusive range, range patterns
    "="           pub struct Eq/1         /// assignment, attributes, various type definitions
    "=="          pub struct EqEq/2       /// equal
    "=>"          pub struct FatArrow/2   /// match arms, macros
    ">="          pub struct Ge/2         /// greater than or equal to, generics
    ">"           pub struct Gt/1         /// greater than, generics, paths
    "<-"          pub struct LArrow/2     /// unused
    "<="          pub struct Le/2         /// less than or equal to
    "<"           pub struct Lt/1         /// less than, generics, paths
    "-"           pub struct Minus/1      /// subtraction, negation
    "-="          pub struct MinusEq/2    /// subtraction assignment
    "!="          pub struct Ne/2         /// not equal
    "!"           pub struct Not/1        /// bitwise and logical NOT, macro calls, inner attributes, never type, negative impls
    "|"           pub struct Or/1         /// bitwise and logical OR, closures, patterns in match, if let, and while let
    "|="          pub struct OrEq/2       /// bitwise OR assignment
    "||"          pub struct OrOr/2       /// lazy OR, closures
    "::"          pub struct PathSep/2    /// path separator
    "%"           pub struct Percent/1    /// remainder
    "%="          pub struct PercentEq/2  /// remainder assignment
    "+"           pub struct Plus/1       /// addition, trait bounds, macro Kleene matcher
    "+="          pub struct PlusEq/2     /// addition assignment
    "#"           pub struct Pound/1      /// attributes
    "?"           pub struct Question/1   /// question mark operator, questionably sized, macro Kleene matcher
    "->"          pub struct RArrow/2     /// function return type, closure return type, function pointer type
    ";"           pub struct Semi/1       /// terminator for various items and statements, array types
    "<<"          pub struct Shl/2        /// shift left, nested generics
    "<<="         pub struct ShlEq/3      /// shift left assignment
    ">>"          pub struct Shr/2        /// shift right, nested generics
    ">>="         pub struct ShrEq/3      /// shift right assignment, nested generics
    "/"           pub struct Slash/1      /// division
    "/="          pub struct SlashEq/2    /// division assignment
    "*"           pub struct Star/1       /// multiplication, dereference, raw pointers, macro Kleene matcher, use wildcards
    "*="          pub struct StarEq/2     /// multiplication assignment
    "~"           pub struct Tilde/1      /// unused since before Rust 1.0
}

define_delimiters! {
    Brace         pub struct Brace        /// `{`&hellip;`}`
    Bracket       pub struct Bracket      /// `[`&hellip;`]`
    Parenthesis   pub struct Paren        /// `(`&hellip;`)`
}

/// A type-macro that expands to the name of the Rust type representation of a
/// given token.
///
/// As a type, `Token!` is commonly used in the type of struct fields, the type
/// of a `let` statement, or in turbofish for a `parse` function.
///
/// As an expression, `Token!` is used for peeking tokens or instantiating
/// tokens from a span.
///
/// See the [token module] documentation for details and examples.
///
/// [token module]: crate::token
#[macro_export]
macro_rules! Token {
    [abstract]    => { $crate::syn::token::Abstract };
    [as]          => { $crate::syn::token::As };
    [async]       => { $crate::syn::token::Async };
    [auto]        => { $crate::syn::token::Auto };
    [await]       => { $crate::syn::token::Await };
    [become]      => { $crate::syn::token::Become };
    [box]         => { $crate::syn::token::Box };
    [break]       => { $crate::syn::token::Break };
    [const]       => { $crate::syn::token::Const };
    [continue]    => { $crate::syn::token::Continue };
    [crate]       => { $crate::syn::token::Crate };
    [default]     => { $crate::syn::token::Default };
    [do]          => { $crate::syn::token::Do };
    [dyn]         => { $crate::syn::token::Dyn };
    [else]        => { $crate::syn::token::Else };
    [enum]        => { $crate::syn::token::Enum };
    [extern]      => { $crate::syn::token::Extern };
    [final]       => { $crate::syn::token::Final };
    [fn]          => { $crate::syn::token::Fn };
    [for]         => { $crate::syn::token::For };
    [if]          => { $crate::syn::token::If };
    [impl]        => { $crate::syn::token::Impl };
    [in]          => { $crate::syn::token::In };
    [let]         => { $crate::syn::token::Let };
    [loop]        => { $crate::syn::token::Loop };
    [macro]       => { $crate::syn::token::Macro };
    [match]       => { $crate::syn::token::Match };
    [mod]         => { $crate::syn::token::Mod };
    [move]        => { $crate::syn::token::Move };
    [mut]         => { $crate::syn::token::Mut };
    [override]    => { $crate::syn::token::Override };
    [priv]        => { $crate::syn::token::Priv };
    [pub]         => { $crate::syn::token::Pub };
    [raw]         => { $crate::syn::token::Raw };
    [ref]         => { $crate::syn::token::Ref };
    [return]      => { $crate::syn::token::Return };
    [safe]        => { $crate::syn::token::Safe };
    [Self]        => { $crate::syn::token::SelfType };
    [self]        => { $crate::syn::token::SelfValue };
    [static]      => { $crate::syn::token::Static };
    [struct]      => { $crate::syn::token::Struct };
    [super]       => { $crate::syn::token::Super };
    [trait]       => { $crate::syn::token::Trait };
    [try]         => { $crate::syn::token::Try };
    [type]        => { $crate::syn::token::Type };
    [typeof]      => { $crate::syn::token::Typeof };
    [union]       => { $crate::syn::token::Union };
    [unsafe]      => { $crate::syn::token::Unsafe };
    [unsized]     => { $crate::syn::token::Unsized };
    [use]         => { $crate::syn::token::Use };
    [virtual]     => { $crate::syn::token::Virtual };
    [where]       => { $crate::syn::token::Where };
    [while]       => { $crate::syn::token::While };
    [yield]       => { $crate::syn::token::Yield };
    [&]           => { $crate::syn::token::And };
    [&&]          => { $crate::syn::token::AndAnd };
    [&=]          => { $crate::syn::token::AndEq };
    [@]           => { $crate::syn::token::At };
    [^]           => { $crate::syn::token::Caret };
    [^=]          => { $crate::syn::token::CaretEq };
    [:]           => { $crate::syn::token::Colon };
    [,]           => { $crate::syn::token::Comma };
    [$]           => { $crate::syn::token::Dollar };
    [.]           => { $crate::syn::token::Dot };
    [..]          => { $crate::syn::token::DotDot };
    [...]         => { $crate::syn::token::DotDotDot };
    [..=]         => { $crate::syn::token::DotDotEq };
    [=]           => { $crate::syn::token::Eq };
    [==]          => { $crate::syn::token::EqEq };
    [=>]          => { $crate::syn::token::FatArrow };
    [>=]          => { $crate::syn::token::Ge };
    [>]           => { $crate::syn::token::Gt };
    [<-]          => { $crate::syn::token::LArrow };
    [<=]          => { $crate::syn::token::Le };
    [<]           => { $crate::syn::token::Lt };
    [-]           => { $crate::syn::token::Minus };
    [-=]          => { $crate::syn::token::MinusEq };
    [!=]          => { $crate::syn::token::Ne };
    [!]           => { $crate::syn::token::Not };
    [|]           => { $crate::syn::token::Or };
    [|=]          => { $crate::syn::token::OrEq };
    [||]          => { $crate::syn::token::OrOr };
    [::]          => { $crate::syn::token::PathSep };
    [%]           => { $crate::syn::token::Percent };
    [%=]          => { $crate::syn::token::PercentEq };
    [+]           => { $crate::syn::token::Plus };
    [+=]          => { $crate::syn::token::PlusEq };
    [#]           => { $crate::syn::token::Pound };
    [?]           => { $crate::syn::token::Question };
    [->]          => { $crate::syn::token::RArrow };
    [;]           => { $crate::syn::token::Semi };
    [<<]          => { $crate::syn::token::Shl };
    [<<=]         => { $crate::syn::token::ShlEq };
    [>>]          => { $crate::syn::token::Shr };
    [>>=]         => { $crate::syn::token::ShrEq };
    [/]           => { $crate::syn::token::Slash };
    [/=]          => { $crate::syn::token::SlashEq };
    [*]           => { $crate::syn::token::Star };
    [*=]          => { $crate::syn::token::StarEq };
    [~]           => { $crate::syn::token::Tilde };
    [_]           => { $crate::syn::token::Underscore };
}

fn format_token(formatter: &mut fmt::Formatter, repr: &str) -> fmt::Result {
    write!(formatter, "Token![{}]", repr)
}

// Not public API.
#[doc(hidden)]
pub(crate) mod parsing {
    use crate::proc_macro2::{Spacing, Span};
    use crate::syn::buffer::Cursor;
    use crate::syn::error::{Error, Result};
    use crate::syn::parse::ParseStream;
    use alloc::format;

    pub(crate) fn keyword(input: ParseStream, token: &str) -> Result<Span> {
        input.step(|cursor| {
            if let Some((ident, rest)) = cursor.ident() {
                if ident == token {
                    return Ok((ident.span(), rest));
                }
            }
            Err(cursor.error(format!("expected `{}`", token)))
        })
    }

    #[doc(hidden)]
    pub fn punct<const N: usize>(input: ParseStream, token: &str) -> Result<[Span; N]> {
        let mut spans = [input.span(); N];
        punct_helper(input, token, &mut spans)?;
        Ok(spans)
    }

    fn punct_helper(input: ParseStream, token: &str, spans: &mut [Span]) -> Result<()> {
        input.step(|cursor| {
            let mut cursor = *cursor;
            assert_eq!(token.len(), spans.len());

            for (i, ch) in token.chars().enumerate() {
                match cursor.punct() {
                    Some((punct, rest)) => {
                        spans[i] = punct.span();
                        if punct.as_char() != ch {
                            break;
                        } else if i == token.len() - 1 {
                            return Ok(((), rest));
                        } else if punct.spacing() != Spacing::Joint {
                            break;
                        }
                        cursor = rest;
                    }
                    None => break,
                }
            }

            Err(Error::new(spans[0], format!("expected `{}`", token)))
        })
    }

    #[doc(hidden)]
    pub fn peek_punct(mut cursor: Cursor, token: &str) -> bool {
        for (i, ch) in token.chars().enumerate() {
            match cursor.punct() {
                Some((punct, rest)) => {
                    if punct.as_char() != ch {
                        break;
                    } else if i == token.len() - 1 {
                        return true;
                    } else if punct.spacing() != Spacing::Joint {
                        break;
                    }
                    cursor = rest;
                }
                None => break,
            }
        }
        false
    }
}

// Not public API.
#[doc(hidden)]
pub(crate) mod printing {
    use crate::proc_macro2::{Delimiter, Group, Ident, Punct, Spacing, Span, TokenStream};
    use crate::quote::TokenStreamExt as _;
    use crate::syn::ext::PunctExt as _;

    #[doc(hidden)]
    pub fn punct(s: &str, spans: &[Span], tokens: &mut TokenStream) {
        assert_eq!(s.len(), spans.len());

        let mut chars = s.chars();
        let mut spans = spans.iter();
        let ch = chars.next_back().unwrap();
        let span = spans.next_back().unwrap();
        for (ch, span) in chars.zip(spans) {
            tokens.append(Punct::new_spanned(ch, Spacing::Joint, *span));
        }

        tokens.append(Punct::new_spanned(ch, Spacing::Alone, *span));
    }

    pub(crate) fn keyword(s: &str, span: Span, tokens: &mut TokenStream) {
        tokens.append(Ident::new(s, span));
    }

    pub(crate) fn delim(
        delim: Delimiter,
        span: Span,
        tokens: &mut TokenStream,
        inner: TokenStream,
    ) {
        let mut g = Group::new(delim, inner);
        g.set_span(span);
        tokens.append(g);
    }
}
