//! The form of the arguments and of the answers of the tools: the JSON Schema that the client reads, and what the server
//! checks the arguments with, come from the same declaration.

use rt_json_core::{Object, Value};
use rt_lsp::message::object;

/// The form of a value.
#[derive(Clone, Copy, Debug)]
pub enum Shape {
    /// A string.
    Text,
    /// `true` or `false`.
    Flag,
    /// A whole number, from this one up.
    Whole(i64),
    /// An object of strings, with any names.
    Texts,
    /// A list.
    List(&'static Self),
    /// An object with these members and no other.
    Record(&'static [Field]),
}

/// A member of an object.
#[derive(Clone, Copy, Debug)]
pub struct Field {
    /// Its name.
    pub name: &'static str,
    /// Its form.
    pub shape: Shape,
    /// Whether it is always there.
    pub required: bool,
    /// What it is, for who fills it in or reads it.
    pub help: &'static str,
}

impl Field {
    /// A member that is always there.
    #[must_use]
    pub const fn needed(name: &'static str, shape: Shape, help: &'static str) -> Self {
        Self { name, shape, required: true, help }
    }

    /// A member that may be missing.
    #[must_use]
    pub const fn optional(name: &'static str, shape: Shape, help: &'static str) -> Self {
        Self { name, shape, required: false, help }
    }

    fn schema(&self) -> Value {
        let mut schema = self.shape.members();
        schema.insert("description", self.help);
        schema.into()
    }
}

impl Shape {
    /// Its JSON Schema.
    #[must_use]
    pub fn schema(&self) -> Value {
        self.members().into()
    }

    fn members(&self) -> Object {
        let mut out = Object::new();
        out.insert("type", self.kind());
        match self {
            Self::Text | Self::Flag => {}
            Self::Texts => drop(out.insert("additionalProperties", Self::Text.schema())),
            Self::Whole(least) => drop(out.insert("minimum", *least)),
            Self::List(item) => drop(out.insert("items", item.schema())),
            Self::Record(fields) => {
                out.insert("properties", object(fields.iter().map(|field| (field.name, field.schema()))));
                let required = fields.iter().filter(|field| field.required).map(|field| field.name.into());
                out.insert("required", required.collect::<Vec<Value>>());
                out.insert("additionalProperties", false);
            }
        }
        out
    }

    const fn kind(&self) -> &'static str {
        match self {
            Self::Text => "string",
            Self::Flag => "boolean",
            Self::Whole(_) => "integer",
            Self::List(_) => "array",
            Self::Texts | Self::Record(_) => "object",
        }
    }

    /// Why a value has not this form; none when it has it. `whole` names the value, as "the arguments".
    #[must_use]
    pub fn refuse(&self, value: &Value, whole: &str) -> Option<String> {
        self.wrong(value, whole, "")
    }

    /// `path` is the way from the whole value to this one.
    fn wrong(&self, value: &Value, whole: &str, path: &str) -> Option<String> {
        let subject = if path.is_empty() { whole.to_owned() } else { format!("`{path}`") };
        let has = |is: bool, what: &str| (!is).then(|| format!("{subject} is {what}"));
        match self {
            Self::Text => has(value.as_str().is_some(), "a string"),
            Self::Flag => has(value.as_bool().is_some(), "`true` or `false`"),
            Self::Whole(least) => {
                has(value.as_i64().is_some_and(|n| n >= *least), &format!("a whole number from {least}"))
            }
            Self::Texts => {
                let is_text = |given: &Object| given.iter().all(|(_, one)| one.as_str().is_some());
                has(value.as_object().is_some_and(is_text), "an object of strings")
            }
            Self::List(item) => {
                let Some(all) = value.as_array() else { return has(false, "a list") };
                all.iter().enumerate().find_map(|(at, one)| item.wrong(one, whole, &format!("{path}[{at}]")))
            }
            Self::Record(fields) => {
                let Some(given) = value.as_object() else { return has(false, "an object") };
                let member = |name: &str| if path.is_empty() { name.to_owned() } else { format!("{path}.{name}") };
                let extra = given.iter().find(|(name, _)| !fields.iter().any(|field| field.name == *name));
                let missing = fields.iter().find(|field| field.required && given.get(field.name).is_none());
                let inside = |field: &Field| field.shape.wrong(given.get(field.name)?, whole, &member(field.name));
                extra
                    .map(|(name, _)| format!("{subject} have no `{name}`{}", known(fields)))
                    .or_else(|| missing.map(|field| format!("{subject} need `{}`", field.name)))
                    .or_else(|| fields.iter().find_map(inside))
            }
        }
    }
}

/// The names of the members, after a name that is none of them.
fn known(fields: &[Field]) -> String {
    let names: Vec<String> = fields.iter().map(|field| format!("`{}`", field.name)).collect();
    match names.len() {
        0 => String::new(),
        1 => format!("; there is {}", names[0]),
        _ => format!("; there are {}", names.join(", ")),
    }
}
