//! The types of `contracts/ffi-types.md`, as they are written in Rust.

use rt_export_syn::syn::{self, GenericArgument, PathArguments, PathSegment, Type};

/// The numbers and the boolean, which a call passes by value.
const SCALARS: [&str; 8] = ["i32", "i64", "u8", "u32", "u64", "f32", "f64", "bool"];

/// A type of Rust that rt has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// `()`.
    Unit,
    /// A number or a boolean, by its name.
    Scalar(&'static str),
    /// `&str`.
    Str,
    /// `String`.
    Text,
    /// `&[u8]`.
    Slice,
    /// `&mut [u8]`.
    SliceMut,
    /// `Vec<u8>` and `rt::Bytes`.
    Bytes,
    /// `Option<T>`.
    Option(Box<Self>),
    /// `Vec<T>`.
    List(Box<Self>),
    /// A struct or an enum with `#[rt::export]`.
    Named(String),
}

impl Kind {
    /// The type in a record.
    pub(crate) fn record(&self) -> String {
        match self {
            Self::Unit => "unit".to_owned(),
            Self::Scalar(name) => (*name).to_owned(),
            Self::Str | Self::Text => "text".to_owned(),
            Self::Slice | Self::Bytes => "bytes".to_owned(),
            Self::SliceMut => "bytes-mut".to_owned(),
            Self::Option(of) => format!("(option {})", of.record()),
            Self::List(of) => format!("(list {})", of.record()),
            Self::Named(name) => format!("(named {name})"),
        }
    }
}

/// The error of a type that rt does not have, with what to use.
fn unsupported(ty: &Type, instead: &str) -> syn::Error {
    syn::Error::new_spanned(ty, format!("ffi::unsupported-type: rt has no type for this one; use {instead}"))
}

/// What to use for the types that people write first.
fn instead_of(name: &str) -> &'static str {
    match name {
        "i8" | "i16" => "`i32`",
        "u16" => "`u32`",
        "isize" => "`i64`",
        "usize" => "`u32`, `i64` or `u64`",
        "i128" | "u128" | "char" => "`String`",
        "HashMap" | "BTreeMap" | "IndexMap" => "`Vec` of a struct with `#[rt::export]` that has the key and the value",
        "HashSet" | "BTreeSet" | "VecDeque" => "`Vec`",
        "Box" | "Rc" | "Arc" | "Cow" | "Cell" | "RefCell" => "the type inside it",
        "Path" | "PathBuf" | "OsStr" | "OsString" => "`&str` or `String`",
        "Result" => "`Result` only as the whole result of a function",
        _ => {
            "a number, `bool`, `&str`, `String`, `&[u8]`, `Vec<u8>`, `rt::Bytes`, `Option`, `Vec`, or a struct or an enum \
             with `#[rt::export]`"
        }
    }
}

/// The type arguments of a part of a path.
pub(crate) fn arguments(segment: &PathSegment) -> Vec<&Type> {
    let PathArguments::AngleBracketed(given) = &segment.arguments else { return Vec::new() };
    let types = given.args.iter().filter_map(|one| if let GenericArgument::Type(ty) = one { Some(ty) } else { None });
    types.collect()
}

/// The type of an argument or of a result, or of something inside it.
pub(crate) fn kind_of(ty: &Type) -> syn::Result<Kind> {
    match ty {
        Type::Paren(inner) => kind_of(&inner.elem),
        Type::Group(inner) => kind_of(&inner.elem),
        Type::Tuple(tuple) if tuple.elems.is_empty() => Ok(Kind::Unit),
        Type::Tuple(_) => Err(unsupported(ty, "a struct with `#[rt::export]`")),
        Type::Reference(reference) => of_reference(ty, &reference.elem, reference.mutability.is_some()),
        Type::Path(path) if path.qself.is_none() => {
            let segment = path.path.segments.last().ok_or_else(|| unsupported(ty, "a type with a name"))?;
            of_path(ty, segment)
        }
        _ => Err(unsupported(ty, instead_of(""))),
    }
}

fn of_reference(whole: &Type, to: &Type, is_mutable: bool) -> syn::Result<Kind> {
    let is = |ty: &Type, name: &str| matches!(ty, Type::Path(path) if path.path.is_ident(name));
    match to {
        Type::Slice(slice) if is(&slice.elem, "u8") => Ok(if is_mutable { Kind::SliceMut } else { Kind::Slice }),
        Type::Slice(_) => Err(unsupported(whole, "`Vec`")),
        to if is(to, "str") && !is_mutable => Ok(Kind::Str),
        _ => Err(unsupported(whole, "the type without `&`")),
    }
}

fn of_path(ty: &Type, segment: &PathSegment) -> syn::Result<Kind> {
    let name = segment.ident.to_string();
    let given = arguments(segment);
    if let Some(scalar) = SCALARS.iter().find(|scalar| **scalar == name) {
        return Ok(Kind::Scalar(scalar));
    }
    match (name.as_str(), given.as_slice()) {
        ("String", []) => Ok(Kind::Text),
        ("Bytes", []) => Ok(Kind::Bytes),
        ("Vec", [of]) => match owned(of)? {
            Kind::Scalar("u8") => Ok(Kind::Bytes),
            of => Ok(Kind::List(Box::new(of))),
        },
        ("Option", [of]) => match owned(of)? {
            Kind::Option(_) => {
                Err(unsupported(ty, "one `Option`, because `undefined` cannot say which of two is empty"))
            }
            of => Ok(Kind::Option(Box::new(of))),
        },
        (name, []) if instead_of(name) == instead_of("") && matches!(segment.arguments, PathArguments::None) => {
            Ok(Kind::Named(name.to_owned()))
        }
        (name, _) => Err(unsupported(ty, instead_of(name))),
    }
}

/// The type of something inside another value, which owns what it has.
pub(crate) fn owned(ty: &Type) -> syn::Result<Kind> {
    match kind_of(ty)? {
        Kind::Str => Err(unsupported(ty, "`String`")),
        Kind::Slice | Kind::SliceMut => Err(unsupported(ty, "`Vec<u8>`")),
        Kind::Unit => Err(unsupported(ty, "a type with a value")),
        kind => Ok(kind),
    }
}

/// The types of a `Result`: the value, and the error when there is one.
pub(crate) fn result(ty: &Type) -> syn::Result<(Kind, bool)> {
    if let Type::Path(path) = ty
        && let Some(segment) = path.path.segments.last()
        && segment.ident == "Result"
    {
        let given = arguments(segment);
        let value = given.first().ok_or_else(|| unsupported(ty, "`Result<T, E>`"))?;
        return Ok((given_back(value)?, true));
    }
    Ok((given_back(ty)?, false))
}

fn given_back(ty: &Type) -> syn::Result<Kind> {
    match kind_of(ty)? {
        Kind::Unit => Ok(Kind::Unit),
        _ => owned(ty),
    }
}
