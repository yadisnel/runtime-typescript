//! JSON with comments and trailing commas, as `tsconfig.json` and the settings of editors have it, with the place of
//! every value: what `rt` reads of the files that belong to other tools.

use std::ops::Range;

/// How many objects and arrays may hold one another.
const MAX_DEPTH: usize = 128;

/// A value and its place in the text.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    /// The value.
    pub value: Value,
    /// Its bytes.
    pub span: Range<usize>,
}

/// A field of an object.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    /// Its name.
    pub name: String,
    /// The bytes of its name.
    pub span: Range<usize>,
    /// Its value.
    pub node: Node,
}

/// What a value is.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// `null`, `true`, `false` or a number, as JSON reads it.
    Plain(rt_json_core::Value),
    /// A text.
    Text(String),
    /// An array.
    List(Vec<Node>),
    /// An object, with its fields in the order of the text.
    Object(Vec<Field>),
}

impl Node {
    /// The field of an object; the last one when the name is repeated, as `JSON.parse` takes it.
    #[must_use]
    pub fn field(&self, name: &str) -> Option<&Field> {
        self.fields().iter().rev().find(|field| field.name == name)
    }

    /// The fields of an object; none of any other value.
    #[must_use]
    pub fn fields(&self) -> &[Field] {
        if let Value::Object(fields) = &self.value { fields } else { &[] }
    }

    /// The texts of a value: itself, or those of a list.
    #[must_use]
    pub fn texts(&self) -> Vec<&str> {
        match &self.value {
            Value::Text(text) => vec![text],
            Value::List(items) => items.iter().flat_map(Self::texts).collect(),
            Value::Plain(_) | Value::Object(_) => Vec::new(),
        }
    }
}

/// Reads a text; the byte where it stops being JSON when it is not.
///
/// # Errors
///
/// The byte where reading failed.
pub fn parse(text: &str) -> Result<Node, usize> {
    let mut reader = Reader { text, at: 0 };
    let node = reader.value(0)?;
    reader.space()?;
    if reader.at == text.len() { Ok(node) } else { Err(reader.at) }
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
}

impl Reader<'_> {
    fn rest(&self) -> &str {
        &self.text[self.at..]
    }

    /// Skips blanks and comments.
    fn space(&mut self) -> Result<(), usize> {
        loop {
            let rest = self.rest();
            let blank = rest.len() - rest.trim_start_matches([' ', '\t', '\n', '\r', '\u{feff}']).len();
            let comment = if rest.starts_with("//") {
                rest.find('\n').unwrap_or(rest.len())
            } else if rest.starts_with("/*") {
                rest.find("*/").ok_or(self.at)? + 2
            } else {
                0
            };
            if blank + comment == 0 {
                return Ok(());
            }
            self.at += blank + comment;
        }
    }

    /// Takes `mark` after the blanks, if it is there.
    fn take(&mut self, mark: char) -> Result<bool, usize> {
        self.space()?;
        let there = self.rest().starts_with(mark);
        self.at += usize::from(there);
        Ok(there)
    }

    fn value(&mut self, depth: usize) -> Result<Node, usize> {
        self.space()?;
        let start = self.at;
        if depth > MAX_DEPTH {
            return Err(start);
        }
        let value = if self.take('{')? {
            Value::Object(self.fields(depth)?)
        } else if self.take('[')? {
            Value::List(self.items(depth)?)
        } else if self.rest().starts_with('"') {
            Value::Text(self.string()?)
        } else {
            let length = self.rest().find([',', ']', '}', ' ', '\t', '\n', '\r', '/']).unwrap_or(self.rest().len());
            self.at += length;
            Value::Plain(rt_json_core::parse(&self.text.as_bytes()[start..self.at]).map_err(|_| start)?)
        };
        Ok(Node { value, span: start..self.at })
    }

    fn string(&mut self) -> Result<String, usize> {
        let start = self.at;
        let mut escaped = false;
        let mut quote = |c: char| {
            let end = c == '"' && !escaped;
            escaped = c == '\\' && !escaped;
            end
        };
        let length = self.text[start + 1..].find(&mut quote).ok_or(start)?;
        self.at = start + length + 2;
        let read = rt_json_core::parse(&self.text.as_bytes()[start..self.at]).map_err(|_| start)?;
        read.as_str().map(str::to_owned).ok_or(start)
    }

    fn fields(&mut self, depth: usize) -> Result<Vec<Field>, usize> {
        let mut fields = Vec::new();
        while !self.take('}')? {
            let start = self.at;
            if !self.rest().starts_with('"') {
                return Err(start);
            }
            let name = self.string()?;
            let span = start..self.at;
            if !self.take(':')? {
                return Err(self.at);
            }
            fields.push(Field { name, span, node: self.value(depth + 1)? });
            self.separator('}')?;
        }
        Ok(fields)
    }

    fn items(&mut self, depth: usize) -> Result<Vec<Node>, usize> {
        let mut items = Vec::new();
        while !self.take(']')? {
            items.push(self.value(depth + 1)?);
            self.separator(']')?;
        }
        Ok(items)
    }

    /// After an item comes a comma or the end, which stays to be read.
    fn separator(&mut self, end: char) -> Result<(), usize> {
        if self.take(',')? || self.rest().starts_with(end) { Ok(()) } else { Err(self.at) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_have_their_places() {
        let text = " { // one\n \"a\": [1, true, null,], /* two */ \"b\\\"\": \"x\\u0041\", } ";
        let root = parse(text).expect("JSON");
        assert_eq!(&text[root.span.clone()], text.trim());
        let a = root.field("a").expect("a");
        assert_eq!((&text[a.span.clone()], &text[a.node.span.clone()]), ("\"a\"", "[1, true, null,]"));
        let b = root.field("b\"").expect("b");
        assert_eq!(b.node.value, Value::Text("xA".to_owned()));
        assert_eq!((b.node.texts(), a.node.texts()), (vec!["xA"], Vec::<&str>::new()));
        assert!(root.field("c").is_none() && b.node.field("a").is_none());
    }

    #[test]
    fn the_last_of_a_repeated_name_counts() {
        let root = parse("{\"a\":[\"1\"],\"a\":[\"2\",\"3\"]}").expect("JSON");
        assert_eq!(root.field("a").expect("a").node.texts(), ["2", "3"]);
    }

    #[test]
    fn what_is_not_json_stops_at_its_byte() {
        let wrong = [
            ("", 0),
            ("{", 1),
            ("{a", 1),
            ("{\"a\" 1}", 5),
            ("{\"a\":1 \"b\":2}", 7),
            ("[1 2]", 3),
            ("[,]", 1),
            ("\"a", 0),
            ("\"\\x\"", 0),
            ("/* a", 0),
            ("1 2", 2),
            ("nul", 0),
        ];
        for (text, at) in wrong {
            assert_eq!(parse(text), Err(at), "{text}");
        }
        assert!(parse(&"[".repeat(1000)).is_err());
        assert!(parse(&format!("{}{}", "[".repeat(100), "]".repeat(100))).is_ok());
    }
}
