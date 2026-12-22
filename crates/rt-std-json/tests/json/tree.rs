//! A tree read with the reader as a generated decoder does, and written again.

use rt_std_json::{Index, Kind, Reader, SyntaxError, Writer};

/// A JSON value. Strings are WTF-8 and objects keep every entry.
#[derive(Clone, Debug, PartialEq)]
pub enum Tree {
    Null,
    Boolean(bool),
    Number(f64),
    String(Vec<u8>),
    Array(Vec<Tree>),
    Object(Vec<(Vec<u8>, Tree)>),
}

pub fn read(text: &[u8]) -> Result<Tree, SyntaxError> {
    let index = Index::from_bytes(text)?;
    let mut reader = Reader::new(text, &index);
    let tree = value(&mut reader)?;
    reader.finish()?;
    Ok(tree)
}

/// Checks a text without giving its values.
pub fn skip(text: &[u8]) -> Result<(), SyntaxError> {
    let index = Index::from_bytes(text)?;
    let mut reader = Reader::new(text, &index);
    reader.skip()?;
    reader.finish()
}

fn value(r: &mut Reader<'_>) -> Result<Tree, SyntaxError> {
    Ok(match r.kind()? {
        Kind::Null => r.null().map(|()| Tree::Null)?,
        Kind::Boolean => Tree::Boolean(r.boolean()?),
        Kind::Number => Tree::Number(r.number()?.to_f64()),
        Kind::String => Tree::String(r.string()?.into_owned()),
        Kind::Array => {
            r.array()?;
            let mut items = Vec::new();
            while r.element()? {
                items.push(value(r)?);
            }
            Tree::Array(items)
        }
        Kind::Object => {
            r.object()?;
            let mut entries = Vec::new();
            while let Some(key) = r.key()? {
                entries.push((key.into_owned(), value(r)?));
            }
            Tree::Object(entries)
        }
    })
}

pub fn write(tree: &Tree, w: &mut Writer) {
    match tree {
        Tree::Null => w.null(),
        Tree::Boolean(b) => w.boolean(*b),
        Tree::Number(x) => w.f64(*x),
        Tree::String(s) => w.string(s),
        Tree::Array(items) => {
            w.array();
            for item in items {
                write(item, w);
            }
            w.end_array();
        }
        Tree::Object(entries) => {
            w.object();
            for (key, item) in entries {
                w.key(key);
                write(item, w);
            }
            w.end_object();
        }
    }
}
