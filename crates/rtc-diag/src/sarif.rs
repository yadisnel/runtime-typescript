//! The SARIF 2.1.0 form (016 FR-003), which code-scanning tools read: one log with one run.

use std::fmt::Write as _;

use rt_json_core::{Object, Value, to_string};

use crate::diagnostic::{Diagnostic, Label, Source, Span};
use crate::json::number;
use crate::report::Report;
use crate::source_map::LineIndex;

const SCHEMA: &str = "https://json.schemastore.org/sarif-2.1.0.json";

/// The report as a SARIF log of the tool `rt` at `version`. `summary` gives the one-line description of a code.
#[must_use]
pub fn render(report: &Report, sources: &[Source], version: &str, summary: &dyn Fn(&str) -> String) -> String {
    let writer = Writer { sources, indexes: sources.iter().map(|s| LineIndex::new(&s.text)).collect() };
    let mut codes: Vec<&str> = Vec::new();
    for d in &report.diagnostics {
        if !codes.contains(&d.code) {
            codes.push(d.code);
        }
    }
    let rules: Vec<Value> =
        codes.iter().map(|c| object([("id", (*c).into()), ("shortDescription", text(&summary(c)))])).collect();
    let results: Vec<Value> = report.diagnostics.iter().map(|d| writer.result(d, &codes)).collect();
    let driver = object([("name", "rt".into()), ("version", version.into()), ("rules", rules.into())]);
    let run = object([
        ("tool", object([("driver", driver)])),
        ("columnKind", "utf16CodeUnits".into()),
        ("results", results.into()),
    ]);
    let log = object([("$schema", SCHEMA.into()), ("version", "2.1.0".into()), ("runs", vec![run].into())]);
    // The log holds finite numbers and strings, which always write.
    to_string(&log).unwrap_or_default() + "\n"
}

fn object<const N: usize>(pairs: [(&str, Value); N]) -> Value {
    Object::from_iter(pairs).into()
}

fn text(text: &str) -> Value {
    object([("text", text.into())])
}

struct Writer<'a> {
    sources: &'a [Source],
    indexes: Vec<LineIndex<'a>>,
}

impl Writer<'_> {
    fn result(&self, d: &Diagnostic, codes: &[&str]) -> Value {
        let mut message = d.message.clone();
        for more in d.help.iter().chain(&d.notes) {
            message.push('\n');
            message.push_str(more);
        }
        let rule = codes.iter().position(|c| *c == d.code).unwrap_or_default();
        let mut out = Object::from_iter([
            ("ruleId", Value::from(d.code)),
            ("ruleIndex", number(rule)),
            ("level", d.severity.name().into()),
            ("message", text(&message)),
        ]);
        if let Some(primary) = &d.primary {
            out.insert("locations", vec![self.location(primary)]);
        }
        if !d.secondary.is_empty() {
            out.insert("relatedLocations", d.secondary.iter().map(|l| self.location(l)).collect::<Vec<Value>>());
        }
        if !d.edits.is_empty() {
            out.insert("fixes", vec![self.fix(d)]);
        }
        out.into()
    }

    fn location(&self, label: &Label) -> Value {
        let place = object([("artifactLocation", self.artifact(label.span.file)), ("region", self.region(label.span))]);
        let mut out = Object::from_iter([("physicalLocation", place)]);
        if !label.text.is_empty() {
            out.insert("message", text(&label.text));
        }
        out.into()
    }

    /// The file by its path as a URI reference: the characters a URI does not take are escaped.
    fn artifact(&self, file: usize) -> Value {
        let mut uri = String::new();
        for byte in self.sources[file].path.bytes() {
            if byte.is_ascii_alphanumeric() || b"-._~/@+=,".contains(&byte) {
                uri.push(char::from(byte));
            } else {
                let _ = write!(uri, "%{byte:02X}");
            }
        }
        object([("uri", uri.into())])
    }

    fn region(&self, span: Span) -> Value {
        let (start, end) = (self.indexes[span.file].position(span.start), self.indexes[span.file].position(span.end));
        object([
            ("startLine", start.line.into()),
            ("startColumn", start.column.into()),
            ("endLine", end.line.into()),
            ("endColumn", end.column.into()),
        ])
    }

    fn fix(&self, d: &Diagnostic) -> Value {
        let changes = d.edits.iter().map(|e| {
            let replacement = object([("deletedRegion", self.region(e.span)), ("insertedContent", text(&e.text))]);
            object([("artifactLocation", self.artifact(e.span.file)), ("replacements", vec![replacement].into())])
        });
        object([
            ("description", text(d.help.as_deref().unwrap_or("rewrite it"))),
            ("artifactChanges", changes.collect::<Vec<Value>>().into()),
        ])
    }
}
