//! The text of a schema that the program has in place of the `.proto` file, which `std/encoding/protobuf_schema.ts`
//! reads.
//!
//! The first line is the place of the message of the schema. Then each message has a line for each of its fields, by its
//! number, and an empty one after them. A line has the number, the label, the type and the name: `4 of0 message:2 card`.

use std::fmt::Write as _;

use super::{Kind, Label, Message, Schema};

impl Schema {
    /// The message that the type `name` of a program is: the only one of the file with that name, or the only one that is
    /// in no other when there is one.
    #[must_use]
    pub fn message_of(&self, name: &str) -> Option<usize> {
        let whole_names = |message: &&(usize, &Message)| message.1.name.rsplit('.').next() == Some(name);
        let messages: Vec<(usize, &Message)> = self.messages.iter().enumerate().collect();
        let mut named = messages.iter().filter(whole_names);
        if let (Some((place, _)), None) = (named.next(), named.next()) {
            return Some(*place);
        }
        let is_inside = |inner: &Message| {
            let around = inner.name.rsplit_once('.').map(|(around, _)| around);
            around.is_some_and(|around| self.messages.iter().any(|message| message.name == around))
        };
        let mut outer = messages.iter().filter(|(_, message)| !is_inside(message));
        match (outer.next(), outer.next()) {
            (Some((place, _)), None) => Some(*place),
            _ => None,
        }
    }

    /// The text of the schema for the message at `place`.
    #[must_use]
    pub fn described(&self, place: usize) -> String {
        let mut out = format!("{place}\n");
        for message in &self.messages {
            let mut fields: Vec<_> = message.fields.iter().collect();
            fields.sort_by_key(|field| field.number);
            for field in fields {
                let label = match field.label {
                    Label::One => "one".to_owned(),
                    Label::Optional => "optional".to_owned(),
                    Label::Repeated { packed: false } => "list".to_owned(),
                    Label::Repeated { packed: true } => "packed".to_owned(),
                    Label::OneOf(place) => format!("of{place}"),
                };
                writeln!(out, "{} {label} {} {}", field.number, word(&field.kind), field.json_name)
                    .expect("a text takes every line");
            }
            out.push('\n');
        }
        out
    }
}

fn word(kind: &Kind) -> String {
    match kind {
        Kind::Double => "double".to_owned(),
        Kind::Float => "float".to_owned(),
        Kind::Int32 | Kind::Enum(_) => "int32".to_owned(),
        Kind::Int64 => "int64".to_owned(),
        Kind::Uint32 => "uint32".to_owned(),
        Kind::Uint64 => "uint64".to_owned(),
        Kind::Sint32 => "sint32".to_owned(),
        Kind::Sint64 => "sint64".to_owned(),
        Kind::Fixed32 => "fixed32".to_owned(),
        Kind::Fixed64 => "fixed64".to_owned(),
        Kind::Sfixed32 => "sfixed32".to_owned(),
        Kind::Sfixed64 => "sfixed64".to_owned(),
        Kind::Bool => "bool".to_owned(),
        Kind::String => "string".to_owned(),
        Kind::Bytes => "bytes".to_owned(),
        Kind::Message(place) => format!("message:{place}"),
        Kind::Map(key, value) => format!("map:{}:{}", word(key), word(value)),
    }
}
