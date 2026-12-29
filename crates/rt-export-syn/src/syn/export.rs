#[doc(hidden)]
pub use core::clone::Clone;
#[doc(hidden)]
pub use core::cmp::{Eq, PartialEq};
#[doc(hidden)]
pub use core::concat;
#[doc(hidden)]
pub use core::default::Default;
#[doc(hidden)]
pub use core::fmt::Debug;
#[doc(hidden)]
pub use core::hash::{Hash, Hasher};
#[doc(hidden)]
pub use core::marker::Copy;
#[doc(hidden)]
pub use core::option::Option::{None, Some};
#[doc(hidden)]
pub use core::result::Result::{Err, Ok};
#[doc(hidden)]
pub use core::stringify;

#[doc(hidden)]
pub type Formatter<'a> = core::fmt::Formatter<'a>;
#[doc(hidden)]
pub type FmtResult = core::fmt::Result;

#[doc(hidden)]
pub type bool = core::primitive::bool;
#[doc(hidden)]
pub type str = core::primitive::str;

#[doc(hidden)]
pub mod quote {
    pub use crate::quote::*;
}

#[doc(hidden)]
pub type Span = crate::proc_macro2::Span;
#[doc(hidden)]
pub type TokenStream2 = crate::proc_macro2::TokenStream;

#[doc(hidden)]
pub use crate::syn::group::{parse_braces, parse_brackets, parse_parens};

#[doc(hidden)]
pub use crate::syn::span::IntoSpans;

#[doc(hidden)]
pub use crate::syn::parse_quote::parse as parse_quote;

#[doc(hidden)]
pub use crate::syn::token::parsing::{peek_punct, punct as parse_punct};

#[doc(hidden)]
pub use crate::syn::token::printing::punct as print_punct;

#[doc(hidden)]
pub use crate::syn::token::private::CustomToken;

#[doc(hidden)]
pub type TokenStream = proc_macro::TokenStream;

#[doc(hidden)]
pub use crate::quote::{ToTokens, TokenStreamExt};

#[doc(hidden)]
pub struct private(pub(crate) ());
