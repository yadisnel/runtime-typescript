//! The types of `contracts/ffi-types.md`.

use crate::tree::Tree;

/// A type that both languages have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Type {
    /// Nothing.
    Unit,
    /// A number, by its name in both languages.
    Number(Number),
    /// A boolean.
    Boolean,
    /// A text.
    Text,
    /// Bytes.
    Bytes,
    /// Bytes that the function writes.
    BytesMut,
    /// A value or `undefined`.
    Option(Box<Self>),
    /// A list.
    List(Box<Self>),
    /// A struct or an enum of the crate.
    Named(String),
}

/// A number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Number {
    /// `i32`.
    I32,
    /// `i64`.
    I64,
    /// `u8`.
    U8,
    /// `u32`.
    U32,
    /// `u64`.
    U64,
    /// `f32`.
    F32,
    /// `f64`.
    F64,
}

impl Number {
    const ALL: [Self; 7] = [Self::I32, Self::I64, Self::U8, Self::U32, Self::U64, Self::F32, Self::F64];

    /// Its name in both languages.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::I32 => "i32",
            Self::I64 => "i64",
            Self::U8 => "u8",
            Self::U32 => "u32",
            Self::U64 => "u64",
            Self::F32 => "f32",
            Self::F64 => "f64",
        }
    }

    /// The method of `Reader` and of `Writer` for it.
    #[must_use]
    pub const fn method(self) -> &'static str {
        match self {
            Self::I32 => "i32le",
            Self::I64 => "i64le",
            Self::U8 => "u8",
            Self::U32 => "u32le",
            Self::U64 => "u64le",
            Self::F32 => "f32le",
            Self::F64 => "f64le",
        }
    }

    /// The number with a name.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|number| number.name() == name)
    }
}

impl Type {
    /// The type of a part of a record.
    pub(crate) fn read(tree: &Tree) -> Option<Self> {
        if let Some(word) = tree.word() {
            return match word {
                "unit" => Some(Self::Unit),
                "bool" => Some(Self::Boolean),
                "text" => Some(Self::Text),
                "bytes" => Some(Self::Bytes),
                "bytes-mut" => Some(Self::BytesMut),
                number => Number::named(number).map(Self::Number),
            };
        }
        match tree.named()? {
            ("option", [of]) => Some(Self::Option(Box::new(Self::read(of)?))),
            ("list", [of]) => Some(Self::List(Box::new(Self::read(of)?))),
            ("named", [name]) => Some(Self::Named(name.word()?.to_owned())),
            _ => None,
        }
    }

    /// The type of a value that the program gets.
    #[must_use]
    pub fn given(&self) -> String {
        self.given_as(&str::to_owned)
    }

    /// The same, with the name that `named` gives to each struct and enum.
    pub(crate) fn given_as(&self, named: &dyn Fn(&str) -> String) -> String {
        match self {
            Self::Unit => "void".to_owned(),
            Self::Number(number) => number.name().to_owned(),
            Self::Boolean => "boolean".to_owned(),
            Self::Text => "string".to_owned(),
            Self::Bytes => "Bytes".to_owned(),
            Self::BytesMut => "Uint8Array".to_owned(),
            Self::Option(of) => format!("{} | undefined", of.given_as(named)),
            Self::List(of) if matches!(**of, Self::Option(_)) => format!("({})[]", of.given_as(named)),
            Self::List(of) => format!("{}[]", of.given_as(named)),
            Self::Named(name) => named(name),
        }
    }

    /// The type of a parameter, which takes more than the crate gives.
    pub(crate) fn taken_as(&self, named: &dyn Fn(&str) -> String) -> String {
        match self {
            Self::Bytes => "Bytes | Uint8Array".to_owned(),
            Self::List(_) => format!("readonly {}", self.given_as(named)),
            other => other.given_as(named),
        }
    }

    /// The names of the structs and enums in it.
    pub(crate) fn names(&self) -> Option<&str> {
        match self {
            Self::Option(of) | Self::List(of) => of.names(),
            Self::Named(name) => Some(name),
            _ => None,
        }
    }

    /// The end of the names of the functions that copy it.
    pub(crate) fn tag(&self) -> String {
        match self {
            Self::Unit => "Unit".to_owned(),
            Self::Number(number) => number.name().to_uppercase(),
            Self::Boolean => "Boolean".to_owned(),
            Self::Text => "Text".to_owned(),
            Self::Bytes | Self::BytesMut => "Bytes".to_owned(),
            Self::Option(of) => format!("Option{}", of.tag()),
            Self::List(of) => format!("List{}", of.tag()),
            Self::Named(name) => format!("${name}"),
        }
    }
}
