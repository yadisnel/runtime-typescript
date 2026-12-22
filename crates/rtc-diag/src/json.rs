//! The JSON form (016 FR-003, `contracts/json-format.md`): one object per line.

use rt_json_core::{Object, Value, to_string};

use crate::diagnostic::{Diagnostic, Edit, Label, Severity, Source, Span};
use crate::report::Report;
use crate::source_map::LineIndex;

/// The report, a JSON object per line.
#[must_use]
pub fn render(report: &Report, sources: &[Source]) -> String {
    objects(report, sources).iter().map(line).collect()
}

/// The objects of the report: one per diagnostic, and one per file that has more than are shown.
#[must_use]
pub fn objects(report: &Report, sources: &[Source]) -> Vec<Value> {
    let indexes: Vec<LineIndex<'_>> = sources.iter().map(|s| LineIndex::new(&s.text)).collect();
    let shown = report.diagnostics.iter().map(|d| diagnostic(d, sources, &indexes));
    let hidden = report.hidden.iter().map(|(file, count)| {
        Object::from_iter([
            ("severity", Value::from(Severity::Note.name())),
            ("message", Report::hidden_note(*count).into()),
            ("file", sources[*file].path.as_str().into()),
            ("hidden", number(*count)),
        ])
    });
    shown.chain(hidden).map(Value::from).collect()
}

/// A value as a line. The values built here are finite numbers and strings, which always write.
fn line(value: &Value) -> String {
    to_string(value).unwrap_or_default() + "\n"
}

fn diagnostic(d: &Diagnostic, sources: &[Source], indexes: &[LineIndex<'_>]) -> Object {
    let mut out = Object::from_iter([
        ("code", Value::from(d.code)),
        ("severity", d.severity.name().into()),
        ("message", d.message.as_str().into()),
    ]);
    if let Some(primary) = &d.primary {
        let span = primary.span;
        out.insert("file", sources[span.file].path.as_str());
        out.insert("start", position(&indexes[span.file], span.start));
        out.insert("end", position(&indexes[span.file], span.end));
    }
    let labelled = d.primary.iter().filter(|p| !p.text.is_empty()).chain(&d.secondary);
    out.insert("labels", labelled.map(|l| label(l, d, sources)).collect::<Vec<Value>>());
    if let Some(help) = &d.help {
        out.insert("help", help.as_str());
    }
    out.insert("edits", d.edits.iter().map(|e| edit(e, sources)).collect::<Vec<Value>>());
    out.insert("notes", d.notes.iter().map(|n| n.as_str().into()).collect::<Vec<Value>>());
    out
}

fn position(index: &LineIndex<'_>, offset: u32) -> Object {
    let at = index.position(offset);
    Object::from_iter([("line", at.line), ("column", at.column), ("offset", offset)])
}

/// A label; it names its file when that is not the diagnostic's.
fn label(label: &Label, d: &Diagnostic, sources: &[Source]) -> Value {
    let Span { file, start, end } = label.span;
    let mut out = Object::from_iter([("span", Object::from_iter([("start", start), ("end", end)]))]);
    if d.primary.as_ref().is_none_or(|p| p.span.file != file) {
        out.insert("file", sources[file].path.as_str());
    }
    out.insert("text", label.text.as_str());
    out.into()
}

fn edit(edit: &Edit, sources: &[Source]) -> Value {
    let path = Value::from(sources[edit.span.file].path.as_str());
    let (start, end, text) = (edit.span.start.into(), edit.span.end.into(), edit.text.as_str().into());
    Object::from_iter([("file", path), ("start", start), ("end", end), ("text", text)]).into()
}

pub(crate) fn number(n: usize) -> Value {
    Value::from(u64::try_from(n).unwrap_or(u64::MAX))
}
