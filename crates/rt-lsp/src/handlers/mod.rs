//! What the server answers to each method, one file per method.

pub mod actions;
pub mod completion;
pub mod diagnostics;
pub mod formatting;
pub mod hints;
pub mod hover;
pub mod imports;
pub mod lenses;
pub mod manifest;
pub mod messages;
pub mod navigation;
pub mod ranges;
pub mod rename;
pub mod routes;
pub mod signature;
pub mod symbols;
pub mod tokens;

use std::ops::Range;

use rt_json_core::Value;
use rtc_diag::Edit;
use rtc_diag::source_map::LineIndex;
use rtc_swc::common::{BytePos, Spanned};
use rtc_syntax::parse::FIRST;

use crate::language::{Asked, Checked};
use crate::message::object;
use crate::overlay::range;
use crate::server::Refusal;

/// What gives the URI of a path.
pub type UriOf<'a> = &'a dyn Fn(&str) -> String;

/// What answers a request about a document.
pub type Handler = fn(Asked<'_>, &Value, UriOf<'_>) -> Result<Value, Refusal>;

/// A `TextEdit`.
#[must_use]
pub fn text_edit(index: &LineIndex<'_>, bytes: (u32, u32), text: &str) -> Value {
    object([("range", range(index, bytes)), ("newText", text.into())])
}

/// The `WorkspaceEdit` of some edits.
#[must_use]
pub fn workspace_edit(project: &Checked, edits: &[Edit], uri: UriOf<'_>) -> Value {
    let mut files: Vec<usize> = edits.iter().map(|edit| edit.span.file).collect();
    files.sort_unstable();
    files.dedup();
    let changes = files.into_iter().map(|file| {
        let index = LineIndex::new(&project.sources[file].text);
        let own = edits.iter().filter(|edit| edit.span.file == file);
        let own = own.map(|edit| text_edit(&index, (edit.span.start, edit.span.end), &edit.text)).collect();
        (uri(&project.paths[file]), Value::Array(own))
    });
    object([("changes", Value::Object(changes.collect()))])
}

/// Where two texts differ: the bytes of the first that change, and what comes in their place. None when they are equal.
#[must_use]
pub fn difference<'t>(from: &str, to: &'t str) -> Option<((u32, u32), &'t str)> {
    if from == to {
        return None;
    }
    let same = |(a, b): &(char, char)| a == b;
    let start: usize = from.chars().zip(to.chars()).take_while(same).map(|(c, _)| c.len_utf8()).sum();
    let ends = from[start..].chars().rev().zip(to[start..].chars().rev());
    let end: usize = ends.take_while(same).map(|(c, _)| c.len_utf8()).sum();
    let place = (u32::try_from(start).ok()?, u32::try_from(from.len() - end).ok()?);
    Some((place, &to[start..to.len() - end]))
}

/// The bytes of a node in its file.
#[must_use]
pub fn bytes_of(node: &impl Spanned) -> Range<usize> {
    let offset = |at: BytePos| at.0.saturating_sub(FIRST) as usize;
    let span = node.span();
    offset(span.lo)..offset(span.hi)
}
