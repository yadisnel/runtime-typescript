//! `textDocument/publishDiagnostics`: what the compiler and the rules find, at its place in each file.

use rt_json_core::Value;
use rtc_diag::source_map::LineIndex;
use rtc_diag::{Diagnostic, Severity, Span};

use crate::language::Checked;
use crate::message::object;
use crate::overlay::range;
use crate::server::Published;

/// Who finds them.
const SOURCE: &str = "rt";

const fn severity(of: Severity) -> i64 {
    match of {
        Severity::Error => 1,
        Severity::Warning => 2,
        Severity::Note => 3,
    }
}

/// The diagnostics of each file of a project that has some. Those of no file are at the start of its manifest.
pub fn of(project: &Checked, manifest: &str, uri: &dyn Fn(&str) -> String) -> Vec<Published> {
    let indexes: Vec<LineIndex<'_>> = project.sources.iter().map(|source| LineIndex::new(&source.text)).collect();
    let mut files: Vec<Published> = Vec::new();
    let mut add = |path: &str, found: Vec<Value>| {
        if found.is_empty() {
            return;
        }
        let uri = uri(path);
        match files.iter_mut().find(|(known, _)| *known == uri) {
            Some((_, known)) => known.extend(found),
            None => files.push((uri, found)),
        }
    };
    for (source, path) in project.paths.iter().enumerate() {
        add(path, project.found(source).map(|d| diagnostic(project, &indexes, d, uri)).collect());
    }
    let whole = project.report.diagnostics.iter().filter(|d| d.primary.is_none());
    add(manifest, whole.map(|d| diagnostic(project, &indexes, d, uri)).collect());
    files
}

/// A diagnostic as the protocol writes it.
pub fn diagnostic(project: &Checked, indexes: &[LineIndex<'_>], d: &Diagnostic, uri: &dyn Fn(&str) -> String) -> Value {
    let place = |span: Span| range(&indexes[span.file], (span.start, span.end));
    let start = || range(&LineIndex::new(""), (0, 0));
    let related = d.secondary.iter().map(|label| {
        let location = object([("uri", uri(&project.paths[label.span.file]).into()), ("range", place(label.span))]);
        object([("location", location), ("message", label.text.as_str().into())])
    });
    let mut message = d.message.clone();
    let help = d.help.iter().map(|help| format!("help: {help}"));
    for more in d.notes.iter().map(|note| format!("note: {note}")).chain(help) {
        message.push('\n');
        message.push_str(&more);
    }
    object([
        ("range", d.primary.as_ref().map_or_else(start, |primary| place(primary.span))),
        ("severity", severity(d.severity).into()),
        ("code", d.code.into()),
        ("source", SOURCE.into()),
        ("message", message.into()),
        ("relatedInformation", Value::Array(related.collect())),
    ])
}
