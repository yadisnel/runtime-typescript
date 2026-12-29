use crate::proc_macro2::{Ident, Span};
use crate::syn::lookahead;
use crate::syn::parse::{ParseStream, Result};
use core::cmp::Ordering;
use core::fmt::{self, Display};
use core::hash::{Hash, Hasher};

/// A Rust lifetime: `'a`.
///
/// Lifetime names must conform to the following rules:
///
/// - Must start with an apostrophe.
/// - Must not consist of just an apostrophe: `'`.
/// - Character after the apostrophe must be `_` or a Unicode code point with
///   the XID_Start property.
/// - All following characters must be Unicode code points with the XID_Continue
///   property.
pub struct Lifetime {
    pub apostrophe: Span,
    pub ident: Ident,
}

impl Lifetime {
    /// # Panics
    ///
    /// Panics if the lifetime does not conform to the bulleted rules above.
    ///
    /// # Invocation
    pub fn new(symbol: &str, span: Span) -> Self {
        let ident = match symbol.strip_prefix('\'') {
            Some(ident) => ident,
            None => panic!(
                "lifetime name must start with apostrophe as in \"'a\", got {:?}",
                symbol,
            ),
        };

        let unraw = ident.strip_prefix("r#");
        let validate = unraw.unwrap_or(ident);
        if validate.is_empty() {
            panic!("lifetime name must not be empty");
        }
        if !crate::syn::ident::xid_ok(validate) {
            panic!("{:?} is not a valid lifetime name", symbol);
        }

        Lifetime {
            apostrophe: span,
            ident: match unraw {
                Some(unraw) => Ident::new_raw(unraw, span),
                None => Ident::new(ident, span),
            },
        }
    }

    pub fn span(&self) -> Span {
        self.apostrophe
            .join(self.ident.span())
            .unwrap_or(self.apostrophe)
    }

    pub fn set_span(&mut self, span: Span) {
        self.apostrophe = span;
        self.ident.set_span(span);
    }

    pub fn parse_any(input: ParseStream) -> Result<Self> {
        input.step(|cursor| match cursor.lifetime() {
            Some((lifetime, rest)) => Ok((lifetime, rest)),
            None => Err(cursor.error("expected lifetime")),
        })
    }
}

impl Display for Lifetime {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        "'".fmt(formatter)?;
        self.ident.fmt(formatter)
    }
}

impl Clone for Lifetime {
    fn clone(&self) -> Self {
        Lifetime {
            apostrophe: self.apostrophe,
            ident: self.ident.clone(),
        }
    }
}

impl PartialEq for Lifetime {
    fn eq(&self, other: &Lifetime) -> bool {
        self.ident.eq(&other.ident)
    }
}

impl Eq for Lifetime {}

impl PartialOrd for Lifetime {
    fn partial_cmp(&self, other: &Lifetime) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Lifetime {
    fn cmp(&self, other: &Lifetime) -> Ordering {
        self.ident.cmp(&other.ident)
    }
}

impl Hash for Lifetime {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.ident.hash(h);
    }
}

pub_if_not_doc! {
    #[doc(hidden)]
    pub fn Lifetime(marker: lookahead::TokenMarker) -> Lifetime {
        match marker {}
    }
}

pub(crate) mod parsing {
    use crate::syn::error::Result;
    use crate::syn::ident;
    use crate::syn::lifetime::Lifetime;
    use crate::syn::parse::{Parse, ParseStream};
    use alloc::string::ToString;

    impl Parse for Lifetime {
        fn parse(input: ParseStream) -> Result<Self> {
            input.step(|cursor| {
                if let Some((lifetime, rest)) = cursor.lifetime() {
                    let repr = lifetime.ident.to_string();
                    if ident::parsing::accept_as_ident(&repr) || repr == "static" || repr == "_" {
                        Ok((lifetime, rest))
                    } else {
                        Err(cursor
                            .error(format_args!("unexpected keyword lifetime \"{}\"", lifetime)))
                    }
                } else {
                    Err(cursor.error("expected lifetime"))
                }
            })
        }
    }

    impl Lifetime {
        pub(crate) fn parse_optional_any(input: ParseStream) -> Option<Self> {
            input
                .step(|cursor| match cursor.lifetime() {
                    Some((lifetime, rest)) => Ok((Some(lifetime), rest)),
                    None => Ok((None, *cursor)),
                })
                .unwrap()
        }
    }
}

mod printing {
    use crate::proc_macro2::{Punct, Spacing, TokenStream};
    use crate::quote::{ToTokens, TokenStreamExt as _};
    use crate::syn::ext::PunctExt as _;
    use crate::syn::lifetime::Lifetime;

    impl ToTokens for Lifetime {
        fn to_tokens(&self, tokens: &mut TokenStream) {
            tokens.append(Punct::new_spanned('\'', Spacing::Joint, self.apostrophe));
            self.ident.to_tokens(tokens);
        }
    }
}
