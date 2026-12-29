/// Define a type that supports parsing and printing a given identifier as if it
/// were a keyword.
///
/// # Usage
///
/// As a convention, it is recommended that this macro be invoked within a
/// module called `kw` or `keyword` and that the resulting parser be invoked
/// with a `kw::` or `keyword::` prefix.
///
/// The generated syntax tree node supports the following operations just like
/// any built-in keyword token.
///
/// - [Peeking] — `input.peek(kw::whatever)`
///
/// - [Parsing] — `input.parse::<kw::whatever>()?`
///
/// - [Printing] — `quote!( ... #whatever_token ... )`
///
/// - Construction from a [`Span`] — `let whatever_token = kw::whatever(sp)`
///
/// - Field access to its span — `let sp = whatever_token.span`
///
/// [Peeking]: crate::parse::ParseBuffer::peek
/// [Parsing]: crate::parse::ParseBuffer::parse
/// [Printing]: quote::ToTokens
/// [`Span`]: proc_macro2::Span
///
/// This example parses input that looks like `bool = true` or `str = "value"`.
/// The key must be either the identifier `bool` or the identifier `str`. If
/// `bool`, the value may be either `true` or `false`. If `str`, the value may
/// be any string literal.
///
/// The symbols `bool` and `str` are not reserved keywords in Rust so these are
/// not considered keywords in the `syn::token` module. Like any other
/// identifier that is not a keyword, these can be declared as custom keywords
/// by crates that need to use them as such.
#[macro_export]
macro_rules! custom_keyword {
    ($ident:ident) => {
        pub struct $ident {
            pub span: $crate::syn::__private::Span,
        }

        #[doc(hidden)]
        pub fn $ident<__S: $crate::syn::__private::IntoSpans<$crate::syn::__private::Span>>(
            span: __S,
        ) -> $ident {
            $ident {
                span: $crate::syn::__private::IntoSpans::into_spans(span),
            }
        }

        const _: () = {
            impl $crate::syn::__private::Default for $ident {
                fn default() -> Self {
                    $ident {
                        span: $crate::syn::__private::Span::call_site(),
                    }
                }
            }

            $crate::impl_parse_for_custom_keyword!($ident);
            $crate::impl_to_tokens_for_custom_keyword!($ident);
            $crate::impl_clone_for_custom_keyword!($ident);
            $crate::impl_extra_traits_for_custom_keyword!($ident);
        };
    };
}

// Not public API.
#[doc(hidden)]
#[macro_export]
macro_rules! impl_parse_for_custom_keyword {
    ($ident:ident) => {
        // For peek.
        impl $crate::syn::__private::CustomToken for $ident {
            fn peek(cursor: $crate::syn::buffer::Cursor) -> $crate::syn::__private::bool {
                if let $crate::syn::__private::Some((ident, _rest)) = cursor.ident() {
                    ident == $crate::syn::__private::stringify!($ident)
                } else {
                    false
                }
            }

            fn display() -> &'static $crate::syn::__private::str {
                $crate::syn::__private::concat!(
                    "`",
                    $crate::syn::__private::stringify!($ident),
                    "`"
                )
            }
        }

        impl $crate::syn::parse::Parse for $ident {
            fn parse(input: $crate::syn::parse::ParseStream) -> $crate::syn::parse::Result<$ident> {
                input.step(|cursor| {
                    if let $crate::syn::__private::Some((ident, rest)) = cursor.ident() {
                        if ident == $crate::syn::__private::stringify!($ident) {
                            return $crate::syn::__private::Ok((
                                $ident { span: ident.span() },
                                rest,
                            ));
                        }
                    }
                    $crate::syn::__private::Err(cursor.error($crate::syn::__private::concat!(
                        "expected `",
                        $crate::syn::__private::stringify!($ident),
                        "`",
                    )))
                })
            }
        }
    };
}

// Not public API.

// Not public API.
#[doc(hidden)]
#[macro_export]
macro_rules! impl_to_tokens_for_custom_keyword {
    ($ident:ident) => {
        impl $crate::syn::__private::ToTokens for $ident {
            fn to_tokens(&self, tokens: &mut $crate::syn::__private::TokenStream2) {
                let ident =
                    $crate::syn::Ident::new($crate::syn::__private::stringify!($ident), self.span);
                $crate::syn::__private::TokenStreamExt::append(tokens, ident);
            }
        }
    };
}

// Not public API.

// Not public API.
#[doc(hidden)]
#[macro_export]
macro_rules! impl_clone_for_custom_keyword {
    ($ident:ident) => {
        impl $crate::syn::__private::Copy for $ident {}

        impl $crate::syn::__private::Clone for $ident {
            fn clone(&self) -> Self {
                *self
            }
        }
    };
}

// Not public API.

// Not public API.
#[doc(hidden)]
#[macro_export]
macro_rules! impl_extra_traits_for_custom_keyword {
    ($ident:ident) => {
        impl $crate::syn::__private::Debug for $ident {
            fn fmt(
                &self,
                f: &mut $crate::syn::__private::Formatter,
            ) -> $crate::syn::__private::FmtResult {
                $crate::syn::__private::Formatter::write_str(
                    f,
                    $crate::syn::__private::concat!(
                        "Keyword [",
                        $crate::syn::__private::stringify!($ident),
                        "]",
                    ),
                )
            }
        }

        impl $crate::syn::__private::Eq for $ident {}

        impl $crate::syn::__private::PartialEq for $ident {
            fn eq(&self, _other: &Self) -> $crate::syn::__private::bool {
                true
            }
        }

        impl $crate::syn::__private::Hash for $ident {
            fn hash<__H: $crate::syn::__private::Hasher>(&self, _state: &mut __H) {}
        }
    };
}

// Not public API.
