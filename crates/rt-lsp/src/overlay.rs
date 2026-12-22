//! The open documents, whose text is that of the editor and not that of the disk (FR-002), and the positions of the
//! protocol: lines and UTF-16 units, both from 0 (FR-006).

use std::collections::BTreeMap;

use rt_json_core::Value;
use rtc_diag::source_map::{LineIndex, Position};

use crate::message::object;

/// The byte of a text at a position of the protocol. A line the text has not is its end, and a character after the end
/// of a line is the end of that line.
#[must_use]
pub fn offset(index: &LineIndex<'_>, position: &Value) -> Option<u32> {
    let from_one = |name: &str| {
        let number = position.get(name)?.as_u64()?;
        Some(u32::try_from(number).unwrap_or(u32::MAX).saturating_add(1))
    };
    Some(index.offset(Position { line: from_one("line")?, column: from_one("character")? }))
}

/// The position of the protocol of a byte.
#[must_use]
pub fn position(index: &LineIndex<'_>, offset: u32) -> Value {
    let Position { line, column } = index.position(offset);
    object([("line", (line - 1).into()), ("character", (column - 1).into())])
}

/// The range of the protocol of some bytes.
#[must_use]
pub fn range(index: &LineIndex<'_>, (start, end): (u32, u32)) -> Value {
    object([("start", position(index, start)), ("end", position(index, end))])
}

/// The bytes of a range of the protocol; none when it ends before it starts.
#[must_use]
pub fn bytes(index: &LineIndex<'_>, range: &Value) -> Option<(u32, u32)> {
    let (start, end) = (offset(index, range.get("start")?)?, offset(index, range.get("end")?)?);
    (start <= end).then_some((start, end))
}

/// An open document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Document {
    /// The number the editor gives to this text.
    pub version: i64,
    /// Its text.
    pub text: String,
}

impl Document {
    /// The document after the changes of a notification, each one made on the text the one before leaves; none when one
    /// of them is not a change of the protocol.
    #[must_use]
    pub fn changed(&self, version: i64, changes: &[Value]) -> Option<Self> {
        let text = changes.iter().try_fold(self.text.clone(), |text, change| {
            let new = change.get("text")?.as_str()?;
            let Some(range) = change.get("range") else { return Some(new.to_owned()) };
            let index = LineIndex::new(&text);
            let (start, end) = bytes(&index, range)?;
            let of = index.text();
            Some([&of[..start as usize], new, &of[end as usize..]].concat())
        })?;
        Some(Self { version, text })
    }
}

/// The open documents, by the path the editor gives them.
#[derive(Clone, Debug, Default)]
pub struct Overlay {
    documents: BTreeMap<String, Document>,
}

impl Overlay {
    /// The document of a path, when it is open.
    #[must_use]
    pub fn get(&self, path: &str) -> Option<&Document> {
        self.documents.get(path)
    }

    /// The documents with one opened or changed.
    #[must_use]
    pub fn with(&self, path: &str, document: Document) -> Self {
        let mut documents = self.documents.clone();
        documents.insert(path.to_owned(), document);
        Self { documents }
    }

    /// The documents without one that is closed.
    #[must_use]
    pub fn without(&self, path: &str) -> Self {
        let documents = self.documents.iter().filter(|(open, _)| *open != path);
        Self { documents: documents.map(|(path, document)| (path.clone(), document.clone())).collect() }
    }

    /// The open documents with their paths.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Document)> {
        self.documents.iter().map(|(path, document)| (path.as_str(), document))
    }
}
