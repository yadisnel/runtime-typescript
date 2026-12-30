//! The schemas of Protocol Buffers for `rt:encoding` (027 FR-005): the messages and the enums of the text of a `.proto`
//! file in the language of proto3, with each type found and each number checked.
//!
//! A schema is one file. Options are read and only `packed`, `json_name` and `allow_alias` change something, and a
//! service has nothing for a codec.

pub mod calls;
mod described;
mod names;
mod read;
mod token;

/// The messages and the enums of a file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Schema {
    /// The messages, in the order of the file: each one before those inside it.
    pub messages: Vec<Message>,
    /// The enums, in the order of the file.
    pub enums: Vec<Enum>,
}

/// A message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    /// Its name with those of the package and of the messages around it: `shop.v1.Order.Line`.
    pub name: String,
    /// Its fields, in the order of the file.
    pub fields: Vec<Field>,
    /// The names of its `oneof`.
    pub one_ofs: Vec<String>,
}

/// A field of a message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    /// Its name.
    pub name: String,
    /// Its name in JSON.
    pub json_name: String,
    /// The number that names it in the bytes.
    pub number: u32,
    /// How many values it has.
    pub label: Label,
    /// The type of its values.
    pub kind: Kind,
}

/// How many values a field has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Label {
    /// One, which is not written when it is the one that its type has by default.
    One,
    /// One or none, `optional`.
    Optional,
    /// Any number of them.
    Repeated {
        /// Whether they go together, without the number of the field before each one.
        packed: bool,
    },
    /// One when it is the field in use of this `oneof` of the message.
    OneOf(usize),
}

/// The type of a value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A float of 64 bits.
    Double,
    /// A float of 32 bits.
    Float,
    /// An integer of 32 bits in as few bytes as it needs, ten when it is negative.
    Int32,
    /// The same with 64 bits.
    Int64,
    /// An integer without a sign of 32 bits in as few bytes as it needs.
    Uint32,
    /// The same with 64 bits.
    Uint64,
    /// An integer of 32 bits with its sign in the lowest bit.
    Sint32,
    /// The same with 64 bits.
    Sint64,
    /// An integer without a sign in four bytes.
    Fixed32,
    /// An integer without a sign in eight bytes.
    Fixed64,
    /// An integer in four bytes.
    Sfixed32,
    /// An integer in eight bytes.
    Sfixed64,
    /// `true` or `false`.
    Bool,
    /// A text in UTF-8.
    String,
    /// Any bytes.
    Bytes,
    /// The enum at this place of the schema.
    Enum(usize),
    /// The message at this place of the schema.
    Message(usize),
    /// A map, by the types of its keys and of its values.
    Map(Box<Kind>, Box<Kind>),
}

impl Kind {
    /// The type that a word of the language names.
    fn of_word(word: &str) -> Option<Self> {
        Some(match word {
            "double" => Self::Double,
            "float" => Self::Float,
            "int32" => Self::Int32,
            "int64" => Self::Int64,
            "uint32" => Self::Uint32,
            "uint64" => Self::Uint64,
            "sint32" => Self::Sint32,
            "sint64" => Self::Sint64,
            "fixed32" => Self::Fixed32,
            "fixed64" => Self::Fixed64,
            "sfixed32" => Self::Sfixed32,
            "sfixed64" => Self::Sfixed64,
            "bool" => Self::Bool,
            "string" => Self::String,
            "bytes" => Self::Bytes,
            _ => return None,
        })
    }

    /// Whether several values of the type can go together.
    fn is_packable(&self) -> bool {
        !matches!(self, Self::String | Self::Bytes | Self::Message(_) | Self::Map(..))
    }

    /// Whether the keys of a map can be of the type.
    fn is_key(&self) -> bool {
        !matches!(self, Self::Double | Self::Float | Self::Bytes | Self::Enum(_) | Self::Message(_) | Self::Map(..))
    }
}

/// An enum.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Enum {
    /// Its name with those of the package and of the messages around it.
    pub name: String,
    /// The names of its values and their numbers, in the order of the file.
    pub values: Vec<(String, i32)>,
}

/// Why a text is no schema.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    /// The byte of the text where the problem is.
    pub at: usize,
    /// What the problem is.
    pub message: String,
}

impl Error {
    fn new(at: usize, message: impl Into<String>) -> Self {
        Self { at, message: message.into() }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} at {}", self.message, self.at)
    }
}

impl std::error::Error for Error {}

/// The schema that the text of a `.proto` file is.
///
/// # Errors
///
/// What is wrong in the text and where.
pub fn parse(text: &str) -> Result<Schema, Error> {
    names::resolved(read::file(text)?)
}
