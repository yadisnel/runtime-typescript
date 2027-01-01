//! A document as its tables, keys and values, each with where it is written. The parser of this crate gives the
//! physical layout, event by event; this module gives it the logical one and checks what only the whole document
//! tells: keys defined twice, and tables a later header or a dotted key may not extend.

use alloc::borrow::ToOwned as _;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::ops::Range;

use crate::decoder::{Encoding, ScalarKind};
use crate::parser::{EventReceiver, RecursionGuard, ValidateWhitespace, parse_document};
use crate::{ErrorSink, Expected, ParseError, Source, Span, datetime};

/// How deep arrays and inline tables may nest.
const MAX_DEPTH: u32 = 80;

/// Something wrong in a document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    /// What is wrong, in one line.
    pub message: String,
    /// The bytes it is about.
    pub span: Range<usize>,
}

/// A key as it is written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    /// The name, without quotes or escapes.
    pub name: String,
    /// Where it is.
    pub span: Range<usize>,
}

/// A value and where it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// The value.
    pub value: Value,
    /// Where it is; for a table of a header, the header.
    pub span: Range<usize>,
}

/// A value.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// A string.
    String(String),
    /// An integer.
    Integer(i64),
    /// A float, `inf` and `nan` among them.
    Float(f64),
    /// `true` or `false`.
    Boolean(bool),
    /// A date, a time or both, as it is written.
    DateTime(String),
    /// An array, or the tables of a `[[header]]`.
    Array(Vec<Item>),
    /// A table.
    Table(Table),
}

impl Value {
    /// What the value is, for a message: `a string`, `an array`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::String(_) => "a string",
            Self::Integer(_) => "an integer",
            Self::Float(_) => "a float",
            Self::Boolean(_) => "a boolean",
            Self::DateTime(_) => "a date or a time",
            Self::Array(_) => "an array",
            Self::Table(_) => "a table",
        }
    }
}

/// How a table came to be, which says what may still be added to it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Origin {
    /// Named inside a longer header (`a` of `[a.b]`): its own header may still come.
    #[default]
    Implied,
    /// Its own header.
    Header,
    /// The first parts of a dotted key.
    Dotted,
    /// Braces: complete.
    Inline,
}

/// The entries of a table, in the order of the document.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    entries: Vec<(Key, Item)>,
    origin: Origin,
}

impl Table {
    /// The value of a key.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Item> {
        self.entries
            .iter()
            .find(|(key, _)| key.name == name)
            .map(|(_, item)| item)
    }

    /// The entries, in order.
    pub fn iter(&self) -> impl Iterator<Item = (&Key, &Item)> {
        self.entries.iter().map(|(key, item)| (key, item))
    }

    /// The table without what is at the end of a path of keys.
    #[must_use]
    pub fn without(&self, path: &[&str]) -> Self {
        let Some((first, rest)) = path.split_first() else {
            return self.clone();
        };
        let left = |(key, item): &(Key, Item)| match &item.value {
            _ if key.name != *first => Some((key.clone(), item.clone())),
            Value::Table(table) if !rest.is_empty() => {
                let value = Value::Table(table.without(rest));
                let span = item.span.clone();
                Some((key.clone(), Item { value, span }))
            }
            _ if rest.is_empty() => None,
            _ => Some((key.clone(), item.clone())),
        };
        Self {
            entries: self.entries.iter().filter_map(left).collect(),
            origin: self.origin,
        }
    }

    /// Whether the table has no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The entry of `key`, made by `new` when the table has none, and whether it was made.
    fn entry(&mut self, key: &Key, new: impl FnOnce() -> Item) -> (&mut Item, bool) {
        let found = self.entries.iter().position(|(k, _)| k.name == key.name);
        let index = found.unwrap_or_else(|| {
            self.entries.push((key.clone(), new()));
            self.entries.len() - 1
        });
        (&mut self.entries[index].1, found.is_none())
    }
}

/// Reads a document.
///
/// # Errors
///
/// Everything wrong with it, in the order of the text.
pub fn parse(text: &str) -> Result<Table, Vec<Error>> {
    let source = Source::new(text);
    let tokens = source.lex().into_vec();
    let mut builder = Builder {
        source,
        root: Table::default(),
        header: Vec::new(),
        keys: Vec::new(),
        open: Vec::new(),
    };
    let mut errors: Vec<ParseError> = Vec::new();
    {
        let mut guard = RecursionGuard::new(&mut builder, MAX_DEPTH);
        let mut receiver = ValidateWhitespace::new(&mut guard, source);
        parse_document(&tokens, &mut receiver, &mut errors);
    }
    if errors.is_empty() {
        return Ok(builder.root);
    }
    let mut found: Vec<Error> = errors.iter().map(readable).collect();
    found.sort_by_key(|error| (error.span.start, error.span.end));
    found.dedup();
    Err(found)
}

/// An error of the parser with what it expected in its message.
fn readable(error: &ParseError) -> Error {
    let span = error.unexpected().or(error.context()).unwrap_or_default();
    let mut message = error.description().to_owned();
    for (i, expected) in error.expected().into_iter().flatten().enumerate() {
        let what = match expected {
            Expected::Literal("\n") => "a new line".to_owned(),
            Expected::Literal(text) => format!("`{text}`"),
            Expected::Description(text) => (*text).to_owned(),
        };
        message.push_str(if i == 0 { ", expected " } else { " or " });
        message.push_str(&what);
    }
    Error {
        message,
        span: span.start()..span.end(),
    }
}

/// An array or an inline table that has not been closed.
enum Open {
    Array {
        items: Vec<Item>,
        start: usize,
        keys: Vec<Key>,
    },
    Table {
        table: Table,
        start: usize,
        keys: Vec<Key>,
    },
}

struct Builder<'i> {
    source: Source<'i>,
    root: Table,
    /// The header the entries are under.
    header: Vec<Key>,
    /// The parts of the key being read.
    keys: Vec<Key>,
    open: Vec<Open>,
}

impl Builder<'_> {
    /// Puts a finished value where it belongs: in the array being read, or under the key just read.
    fn place(&mut self, item: Item, error: &mut dyn ErrorSink) {
        let keys = core::mem::take(&mut self.keys);
        let placed = match self.open.last_mut() {
            Some(Open::Array { items, .. }) => {
                items.push(item);
                Ok(())
            }
            Some(Open::Table { table, .. }) => insert(table, &keys, item),
            None => {
                under(&mut self.root, &self.header).and_then(|table| insert(table, &keys, item))
            }
        };
        if let Err(wrong) = placed {
            error.report_error(wrong);
        }
    }

    fn close_header(&mut self, end: usize, array: bool, error: &mut dyn ErrorSink) {
        self.header = core::mem::take(&mut self.keys);
        let Some((last, parents)) = self.header.split_last() else {
            return;
        };
        let span = parents.first().unwrap_or(last).span.start..end;
        let defined =
            under(&mut self.root, parents).and_then(|parent| define(parent, last, span, array));
        if let Err(wrong) = defined {
            error.report_error(wrong);
        }
    }
}

/// An error at a key.
fn at(key: &Key, message: &'static str) -> ParseError {
    ParseError::new(message).with_unexpected(Span::new_unchecked(key.span.start, key.span.end))
}

fn table_item(origin: Origin, span: Range<usize>) -> Item {
    Item {
        value: Value::Table(Table {
            entries: Vec::new(),
            origin,
        }),
        span,
    }
}

/// The table a header's parts name, made on the way when it is not there; an array of tables gives its last one.
fn under<'t>(table: &'t mut Table, path: &[Key]) -> Result<&'t mut Table, ParseError> {
    let Some((key, rest)) = path.split_first() else {
        return Ok(table);
    };
    let (item, _) = table.entry(key, || table_item(Origin::Implied, key.span.clone()));
    let next = match &mut item.value {
        Value::Table(next) if next.origin != Origin::Inline => next,
        Value::Table(_) => return Err(at(key, "an inline table cannot be extended")),
        Value::Array(items) => match items.last_mut() {
            Some(Item {
                value: Value::Table(next),
                ..
            }) if next.origin == Origin::Header => next,
            _ => return Err(at(key, "an array of values cannot be extended")),
        },
        _ => return Err(at(key, "this key is not a table")),
    };
    under(next, rest)
}

/// Defines the table of a header, or adds one to the array of a double header.
fn define(
    parent: &mut Table,
    key: &Key,
    span: Range<usize>,
    array: bool,
) -> Result<(), ParseError> {
    let new = || {
        let table = table_item(Origin::Header, span.clone());
        if array {
            Item {
                value: Value::Array(alloc::vec![table]),
                span: span.clone(),
            }
        } else {
            table
        }
    };
    let (item, made) = parent.entry(key, new);
    if made {
        return Ok(());
    }
    match &mut item.value {
        Value::Table(table) if !array && table.origin == Origin::Implied => {
            table.origin = Origin::Header;
            item.span = span;
            Ok(())
        }
        Value::Array(items) if array && items.last().is_some_and(is_header) => {
            items.push(table_item(Origin::Header, span));
            Ok(())
        }
        _ => Err(at(key, "this table is defined twice")),
    }
}

fn is_header(item: &Item) -> bool {
    matches!(&item.value, Value::Table(table) if table.origin == Origin::Header)
}

/// Sets a key, whose first parts name tables only dotted keys make.
fn insert(table: &mut Table, path: &[Key], item: Item) -> Result<(), ParseError> {
    let Some((key, rest)) = path.split_first() else {
        return Ok(());
    };
    if rest.is_empty() {
        let mut item = Some(item);
        let made = table
            .entry(key, || {
                item.take()
                    .unwrap_or_else(|| table_item(Origin::Inline, 0..0))
            })
            .1;
        return if made {
            Ok(())
        } else {
            Err(at(key, "this key is set twice"))
        };
    }
    let (next, _) = table.entry(key, || table_item(Origin::Dotted, key.span.clone()));
    match &mut next.value {
        Value::Table(next) if next.origin == Origin::Dotted => insert(next, rest, item),
        Value::Table(_) => Err(at(
            key,
            "this table is defined elsewhere and a dotted key cannot extend it",
        )),
        _ => Err(at(key, "this key is not a table")),
    }
}

/// Marks a table and those inside it as complete.
fn seal(table: &mut Table) {
    table.origin = Origin::Inline;
    for (_, item) in &mut table.entries {
        if let Value::Table(inner) = &mut item.value {
            seal(inner);
        }
    }
}

impl EventReceiver for Builder<'_> {
    fn std_table_close(&mut self, span: Span, error: &mut dyn ErrorSink) {
        self.close_header(span.end(), false, error);
    }

    fn array_table_close(&mut self, span: Span, error: &mut dyn ErrorSink) {
        self.close_header(span.end(), true, error);
    }

    fn inline_table_open(&mut self, span: Span, _error: &mut dyn ErrorSink) -> bool {
        let keys = core::mem::take(&mut self.keys);
        self.open.push(Open::Table {
            table: Table::default(),
            start: span.start(),
            keys,
        });
        true
    }

    fn inline_table_close(&mut self, span: Span, error: &mut dyn ErrorSink) {
        if let Some(Open::Table {
            mut table,
            start,
            keys,
        }) = self.open.pop()
        {
            seal(&mut table);
            self.keys = keys;
            self.place(
                Item {
                    value: Value::Table(table),
                    span: start..span.end(),
                },
                error,
            );
        }
    }

    fn array_open(&mut self, span: Span, _error: &mut dyn ErrorSink) -> bool {
        let keys = core::mem::take(&mut self.keys);
        self.open.push(Open::Array {
            items: Vec::new(),
            start: span.start(),
            keys,
        });
        true
    }

    fn array_close(&mut self, span: Span, error: &mut dyn ErrorSink) {
        if let Some(Open::Array { items, start, keys }) = self.open.pop() {
            self.keys = keys;
            self.place(
                Item {
                    value: Value::Array(items),
                    span: start..span.end(),
                },
                error,
            );
        }
    }

    fn simple_key(&mut self, span: Span, encoding: Option<Encoding>, error: &mut dyn ErrorSink) {
        let mut name = String::new();
        if let Some(raw) = self.source.get(span) {
            crate::Raw::new_unchecked(raw.as_str(), encoding, span).decode_key(&mut name, error);
        }
        self.keys.push(Key {
            name,
            span: span.start()..span.end(),
        });
    }

    fn scalar(&mut self, span: Span, encoding: Option<Encoding>, error: &mut dyn ErrorSink) {
        let Some(raw) = self.source.get(span) else {
            return;
        };
        let mut text = String::new();
        let kind =
            crate::Raw::new_unchecked(raw.as_str(), encoding, span).decode_scalar(&mut text, error);
        let value = scalar(kind, text).unwrap_or_else(|message| {
            error.report_error(ParseError::new(message).with_unexpected(span));
            Value::Boolean(false)
        });
        self.place(
            Item {
                value,
                span: span.start()..span.end(),
            },
            error,
        );
    }
}

fn scalar(kind: ScalarKind, text: String) -> Result<Value, &'static str> {
    match kind {
        ScalarKind::String => Ok(Value::String(text)),
        ScalarKind::Boolean(value) => Ok(Value::Boolean(value)),
        ScalarKind::DateTime if datetime::is_valid(&text) => Ok(Value::DateTime(text)),
        ScalarKind::DateTime => Err("this date or time does not exist"),
        ScalarKind::Float => text
            .parse()
            .map(Value::Float)
            .map_err(|_| "this is not a number"),
        ScalarKind::Integer(radix) => i64::from_str_radix(&text, radix.value())
            .map(Value::Integer)
            .map_err(|_| "this number does not fit in 64 bits"),
    }
}
