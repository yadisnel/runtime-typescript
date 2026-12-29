//! The shim of a function (`contracts/ffi-calls.md`): the symbol that compiled code calls through the C ABI.

use rt_export_syn::proc_macro2::{Ident, TokenStream};
use rt_export_syn::syn::{self, FnArg, ItemFn, Pat, ReturnType, Type};
use rt_export_syn::{format_ident, quote};

use crate::Exported;
use crate::options::Options;
use crate::records::{crate_name, documentation};
use crate::types::{Kind, kind_of, result};

/// A parameter of the function.
struct Param<'a> {
    name: String,
    /// What the shim calls it.
    local: Ident,
    ty: &'a Type,
    kind: Kind,
}

impl Param<'_> {
    /// The parameters of the shim that bring it.
    fn declared(&self) -> TokenStream {
        let Self { local, ty, kind, .. } = self;
        match kind {
            Kind::Scalar("bool") => quote!(#local: u8),
            Kind::Scalar(_) => quote!(#local: #ty),
            Kind::Str | Kind::Text => quote!(#local: *const u8),
            _ => {
                let (start, length) = (format_ident!("{local}_start"), format_ident!("{local}_length"));
                quote!(#local: *const u8, #start: i64, #length: i64)
            }
        }
    }

    /// The statement that makes the argument of what the shim got; `is_kept` when the call goes on after the shim ends.
    fn read(&self, is_kept: bool) -> TokenStream {
        let Self { local, ty, kind, .. } = self;
        let (start, length) = (format_ident!("{local}_start"), format_ident!("{local}_length"));
        let bytes = quote!(unsafe { ::rt::shim::bytes(#local, #start, #length) });
        let value = match kind {
            Kind::Scalar("bool") => quote!(#local != 0),
            Kind::Scalar(_) | Kind::Unit => return TokenStream::new(),
            Kind::Str if !is_kept => quote!(unsafe { ::rt::shim::text(#local) }),
            Kind::Str | Kind::Text => quote!(unsafe { ::rt::shim::text(#local) }.into_owned()),
            Kind::Slice if !is_kept => bytes,
            Kind::Slice => quote!(#bytes.to_vec()),
            Kind::SliceMut => quote!(unsafe { ::rt::shim::bytes_mut(#local, #start, #length) }),
            Kind::Bytes => quote!(<#ty as ::core::convert::From<::std::vec::Vec<u8>>>::from(#bytes.to_vec())),
            Kind::Option(_) | Kind::List(_) | Kind::Named(_) => quote!(::rt::shim::decoded::<#ty>(#bytes)),
        };
        quote!(let #local = #value;)
    }

    /// The argument of the call.
    fn given(&self) -> TokenStream {
        let local = &self.local;
        if matches!(self.kind, Kind::Str | Kind::Slice) { quote!(&#local) } else { quote!(#local) }
    }
}

/// The parameters of a function.
fn params(function: &ItemFn) -> syn::Result<Vec<Param<'_>>> {
    let inputs = function.sig.inputs.iter().enumerate();
    inputs
        .map(|(at, input)| {
            let FnArg::Typed(typed) = input else {
                return Err(syn::Error::new_spanned(input, "`rt::export` goes on a function that is no method"));
            };
            let Pat::Ident(name) = &*typed.pat else {
                return Err(syn::Error::new_spanned(&typed.pat, "a parameter of an exported function has a name"));
            };
            let (kind, name) = (kind_of(&typed.ty)?, name.ident.to_string());
            let name = name.trim_start_matches("r#").to_owned();
            Ok(Param { name, local: format_ident!("rt_{at}"), ty: &typed.ty, kind })
        })
        .collect()
}

/// Refuses what no program of rt can call.
fn checked(function: &ItemFn, options: Options, params: &[Param<'_>]) -> syn::Result<()> {
    let signature = &function.sig;
    if !signature.generics.params.is_empty() {
        let message = "an exported function has no type parameters or lifetimes of its own";
        return Err(syn::Error::new_spanned(&signature.generics, message));
    }
    if signature.asyncness.is_some() && options.is_blocking {
        let message = "an `async fn` runs on the core and gives a promise already: leave out `blocking`";
        return Err(syn::Error::new_spanned(&signature.ident, message));
    }
    let is_kept = options.is_blocking || signature.asyncness.is_some();
    let written = params.iter().find(|param| is_kept && param.kind == Kind::SliceMut);
    if let Some(param) = written {
        let message = "ffi::unsupported-type: a function that gives a promise works on a copy, so `&mut [u8]` would \
                       change nothing; return a `Vec<u8>`";
        return Err(syn::Error::new_spanned(param.ty, message));
    }
    Ok(())
}

/// What the shim gives of the value `given`.
fn give(kind: &Kind) -> (TokenStream, TokenStream) {
    let pointer = quote!(-> *mut u8);
    match kind {
        Kind::Unit => (TokenStream::new(), TokenStream::new()),
        Kind::Scalar("bool") => (quote!(-> u8), quote!(::core::primitive::u8::from(given))),
        Kind::Scalar(name) => {
            let name = format_ident!("{name}");
            (quote!(-> #name), quote!(given))
        }
        Kind::Str | Kind::Text => (pointer, quote!(::rt::shim::give_text(&given, region))),
        Kind::Slice | Kind::SliceMut | Kind::Bytes => (pointer, quote!(::rt::shim::give_bytes(given.as_ref(), region))),
        Kind::Option(_) | Kind::List(_) | Kind::Named(_) => {
            (pointer, quote!(::rt::shim::give_bytes(&::rt::shim::encoded(&given), region)))
        }
    }
}

/// The bytes that a job leaves of the value `given`.
fn left(kind: &Kind) -> TokenStream {
    match kind {
        Kind::Unit => quote!({
            let () = given;
            ::std::vec::Vec::new()
        }),
        Kind::Str | Kind::Text => quote!(given.into_bytes()),
        Kind::Slice | Kind::SliceMut | Kind::Bytes => quote!(::std::vec::Vec::<u8>::from(given)),
        _ => quote!(::rt::shim::encoded(&given)),
    }
}

/// The result of the call `call`, with its error as one that the program catches.
fn settled(call: &TokenStream, fails: bool) -> TokenStream {
    if !fails {
        return quote!(::core::result::Result::<_, ::rt::shim::Thrown>::Ok(#call));
    }
    quote!(match #call {
        ::core::result::Result::Ok(given) => ::core::result::Result::Ok(given),
        ::core::result::Result::Err(error) => {
            use ::rt::shim::codes::*;
            ::core::result::Result::Err((&::rt::shim::Told(&error)).thrown())
        }
    })
}

/// The shim and the record of a function.
pub(crate) fn export(function: &ItemFn, options: Options) -> syn::Result<Exported> {
    let params = params(function)?;
    checked(function, options, &params)?;
    let (kind, fails) = match &function.sig.output {
        ReturnType::Default => (Kind::Unit, false),
        ReturnType::Type(_, ty) => result(ty)?,
    };
    let (is_async, name) = (function.sig.asyncness.is_some(), &function.sig.ident);
    let is_job = is_async || options.is_blocking;
    let symbol = format_ident!("rt_ffi_{}_{}", crate_name(), name.to_string().trim_start_matches("r#"));
    // The arena or the heap of the program, where what the shim gives goes.
    let gives_object = !is_job && !matches!(kind, Kind::Unit | Kind::Scalar(_));
    let region = gives_object.then(|| quote!(region: u8));
    let declared = params.iter().map(Param::declared).chain(region);
    let reads = params.iter().map(|param| param.read(is_job));
    let given = params.iter().map(Param::given);
    let call = if is_async { quote!(#name(#(#given),*).await) } else { quote!(#name(#(#given),*)) };
    let call = settled(&call, fails);
    let (returned, body) = if is_job {
        let left = left(&kind);
        let work = quote!({ #call }.map(|given| #left));
        let start = if is_async {
            quote!(::rt::shim::future(async move { #work }))
        } else {
            quote!(::rt::shim::blocking(move || #work))
        };
        (quote!(-> i64), quote!(::rt::shim::start(::rt::shim::guarded(move || { #(#reads)* Ok(#start) }))))
    } else {
        let (returned, conversion) = give(&kind);
        (returned, quote!({ let given = ::rt::shim::guarded(move || { #(#reads)* #call }); #conversion }))
    };
    let code = quote! {
        const _: () = {
            #[unsafe(no_mangle)]
            pub unsafe extern "C-unwind" fn #symbol(#(#declared),*) #returned {
                #body
            }
        };
    };
    Ok(Exported { code, record: record(function, options, &params, &kind, fails) })
}

/// The record of a function.
fn record(function: &ItemFn, options: Options, params: &[Param<'_>], kind: &Kind, fails: bool) -> String {
    let flags = [
        (options.is_blocking, " blocking"),
        (function.sig.asyncness.is_some(), " async"),
        (fails, " fails"),
        (options.is_nocapture, " nocapture"),
    ];
    let flags: String = flags.iter().filter(|(has, _)| *has).map(|(_, flag)| *flag).collect();
    let all: String = params
        .iter()
        .flat_map(|p| [" (".to_owned(), p.name.clone(), " ".to_owned(), p.kind.record(), ")".to_owned()])
        .collect();
    let name = function.sig.ident.to_string();
    let name = name.trim_start_matches("r#");
    format!("(fn {name} (params{all}) (result {}){flags}{})", kind.record(), documentation(&function.attrs))
}
