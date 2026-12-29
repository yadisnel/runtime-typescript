//! What the brackets of `#[rt::export(…)]` say.

use rt_export_syn::proc_macro2::{Ident, Span};
use rt_export_syn::syn::parse::{Parse, ParseStream};
use rt_export_syn::syn::punctuated::Punctuated;
use rt_export_syn::syn::{self, Token};

/// The options of a function.
#[derive(Clone, Copy, Default)]
pub(crate) struct Options {
    /// The function runs on a thread of the pool.
    pub(crate) is_blocking: bool,
    /// The function keeps no reference to its arguments.
    pub(crate) is_nocapture: bool,
}

impl Parse for Options {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let mut options = Self::default();
        for word in Punctuated::<Ident, Token![,]>::parse_terminated(input)? {
            match word.to_string().as_str() {
                "blocking" => options.is_blocking = true,
                "nocapture" => options.is_nocapture = true,
                other => {
                    let message =
                        format!("`{other}` is no option of `rt::export`: it takes `blocking` and `nocapture`");
                    return Err(syn::Error::new(word.span(), message));
                }
            }
        }
        Ok(options)
    }
}

impl Options {
    /// Refuses the options on something that is no function.
    pub(crate) fn none(self, item: &str) -> syn::Result<()> {
        if self.is_blocking || self.is_nocapture {
            return Err(syn::Error::new(Span::call_site(), format!("`rt::export` takes no options on {item}")));
        }
        Ok(())
    }
}
