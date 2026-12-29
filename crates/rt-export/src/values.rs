//! The structs and the enums that a call copies by fields (`contracts/ffi-calls.md`).

use rt_export_syn::proc_macro2::{Ident, Literal, TokenStream};
use rt_export_syn::syn::{self, Field, Fields, Generics, ItemEnum, ItemStruct, Variant};
use rt_export_syn::{format_ident, quote};

use crate::Exported;
use crate::records::documentation;
use crate::types::owned;

/// The property that tells the variants of a union apart.
const TAG: &str = "kind";

fn without_generics(generics: &Generics) -> syn::Result<()> {
    if generics.params.is_empty() {
        return Ok(());
    }
    Err(syn::Error::new_spanned(generics, "an exported type has no type parameters or lifetimes"))
}

fn plain(name: &Ident) -> String {
    name.to_string().trim_start_matches("r#").to_owned()
}

/// The fields with their types, for a record.
fn recorded<'a>(fields: impl Iterator<Item = &'a Field>) -> syn::Result<String> {
    let field = |field: &Field| {
        let name = field.ident.as_ref().map(plain).unwrap_or_default();
        Ok(format!(" ({name} {}{})", owned(&field.ty)?.record(), documentation(&field.attrs)))
    };
    fields.map(field).collect()
}

/// The code and the record of a struct.
pub(crate) fn of_struct(item: &ItemStruct) -> syn::Result<Exported> {
    without_generics(&item.generics)?;
    let Fields::Named(fields) = &item.fields else {
        return Err(syn::Error::new_spanned(&item.ident, "an exported struct has fields with names"));
    };
    let (name, written) = (&item.ident, recorded(fields.named.iter())?);
    let names: Vec<&Ident> = fields.named.iter().filter_map(|field| field.ident.as_ref()).collect();
    let code = quote! {
        impl ::rt::shim::Value for #name {
            fn put(&self, out: &mut ::std::vec::Vec<u8>) {
                let _ = &out;
                #(::rt::shim::Value::put(&self.#names, out);)*
            }

            fn take(from: &mut ::rt::shim::Reader<'_>) -> Self {
                let _ = &from;
                Self { #(#names: ::rt::shim::Value::take(from)),* }
            }
        }
    };
    let record = format!("(struct {} (fields{written}){})", plain(name), documentation(&item.attrs));
    Ok(Exported { code, record })
}

/// A variant: how it is matched, made and written in a record.
struct Case {
    matched: TokenStream,
    made: TokenStream,
    record: String,
}

fn case(variant: &Variant, number: &Literal) -> syn::Result<Case> {
    let (name, shown) = (&variant.ident, plain(&variant.ident));
    let take = quote!(::rt::shim::Value::take(from));
    let doc = documentation(&variant.attrs);
    match &variant.fields {
        Fields::Unit => Ok(Case {
            matched: quote!(Self::#name => ::rt::shim::Value::put(&#number, out)),
            made: quote!(#number => Self::#name),
            record: format!(" (unit {shown}{doc})"),
        }),
        Fields::Named(fields) => {
            let names: Vec<&Ident> = fields.named.iter().filter_map(|field| field.ident.as_ref()).collect();
            if let Some(tag) = names.iter().find(|name| plain(name) == TAG) {
                let message = "`kind` is the property that names the variant: give the field another name";
                return Err(syn::Error::new_spanned(tag, message));
            }
            let locals: Vec<Ident> = (0..names.len()).map(|at| format_ident!("rt_{at}")).collect();
            Ok(Case {
                matched: quote!(Self::#name { #(#names: #locals),* } => {
                    ::rt::shim::Value::put(&#number, out);
                    #(::rt::shim::Value::put(#locals, out);)*
                }),
                made: quote!(#number => Self::#name { #(#names: #take),* }),
                record: format!(" (fields {shown}{}{doc})", recorded(fields.named.iter())?),
            })
        }
        Fields::Unnamed(fields) => {
            let mut fields = fields.unnamed.iter();
            let (Some(field), None) = (fields.next(), fields.next()) else {
                let message = "an exported variant has one value, or fields with names";
                return Err(syn::Error::new_spanned(name, message));
            };
            Ok(Case {
                matched: quote!(Self::#name(rt_0) => {
                    ::rt::shim::Value::put(&#number, out);
                    ::rt::shim::Value::put(rt_0, out);
                }),
                made: quote!(#number => Self::#name(#take)),
                record: format!(" (value {shown} {}{doc})", owned(&field.ty)?.record()),
            })
        }
    }
}

/// The code and the record of an enum.
pub(crate) fn of_enum(item: &ItemEnum) -> syn::Result<Exported> {
    without_generics(&item.generics)?;
    if item.variants.is_empty() {
        return Err(syn::Error::new_spanned(&item.ident, "an exported enum has some variant"));
    }
    let numbers = (0_u32..).map(Literal::u32_suffixed);
    let cases = item.variants.iter().zip(numbers).map(|(variant, number)| case(variant, &number));
    let cases = cases.collect::<syn::Result<Vec<Case>>>()?;
    let (matched, made) = (cases.iter().map(|case| &case.matched), cases.iter().map(|case| &case.made));
    let name = &item.ident;
    let code = quote! {
        impl ::rt::shim::Value for #name {
            fn put(&self, out: &mut ::std::vec::Vec<u8>) {
                match self { #(#matched,)* }
            }

            fn take(from: &mut ::rt::shim::Reader<'_>) -> Self {
                match <::core::primitive::u32 as ::rt::shim::Value>::take(from) {
                    #(#made,)*
                    other => ::rt::shim::no_variant(other),
                }
            }
        }
    };
    let written: String = cases.iter().map(|case| case.record.as_str()).collect();
    let record = format!("(enum {} (variants{written}){})", plain(name), documentation(&item.attrs));
    Ok(Exported { code, record })
}
