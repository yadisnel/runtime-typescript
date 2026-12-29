//! The attribute `rt::export` (060 FR-002): it writes the shim that a compiled program calls, and a record of the item
//! from which rt makes the TypeScript that imports it. Authors use it through the crate `rt`, which has what the shims
//! call.
#![forbid(unsafe_code)]

mod functions;
mod options;
mod records;
mod types;
mod values;

use proc_macro::TokenStream;
use rt_export_syn::quote::ToTokens as _;
use rt_export_syn::syn::{self, Item};

/// Makes a function, a struct or an enum visible to the programs of rt that import the crate.
///
/// `#[rt::export]` calls the function on the core, so it must not block. `#[rt::export(blocking)]` calls it on a thread
/// of the pool and gives a promise. `#[rt::export(nocapture)]` says that nothing keeps its arguments after it ends.
#[proc_macro_attribute]
pub fn export(options: TokenStream, item: TokenStream) -> TokenStream {
    let options = match syn::parse::<options::Options>(options) {
        Ok(options) => options,
        Err(error) => return with_error(item, &error),
    };
    let parsed = match syn::parse::<Item>(item.clone()) {
        Ok(parsed) => parsed,
        Err(error) => return error.to_compile_error().into(),
    };
    let made = match &parsed {
        Item::Fn(function) => functions::export(function, options),
        Item::Struct(item) => options.none("a struct").and_then(|()| values::of_struct(item)),
        Item::Enum(item) => options.none("an enum").and_then(|()| values::of_enum(item)),
        other => Err(syn::Error::new_spanned(other, "`rt::export` goes on a function, a struct or an enum")),
    };
    match made.and_then(|made| records::keep(&made.record).map(|()| made.code)) {
        Ok(code) => {
            let mut all = parsed.into_token_stream();
            all.extend(code);
            all.into()
        }
        Err(error) => with_error(item, &error),
    }
}

/// What an item adds to its crate, and what rt reads of it.
struct Exported {
    code: rt_export_syn::proc_macro2::TokenStream,
    record: String,
}

/// The item as it was, with the error after it, so that the compiler says nothing else about it.
fn with_error(item: TokenStream, error: &syn::Error) -> TokenStream {
    let mut all = item;
    all.extend(TokenStream::from(error.to_compile_error()));
    all
}
