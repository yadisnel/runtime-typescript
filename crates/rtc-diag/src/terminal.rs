//! The terminal form of a diagnostic (016 FR-002, `contracts/terminal-format.md`).

use std::fmt::Write as _;

use crate::diagnostic::{Diagnostic, Edit, Label, Origin, Severity, Source};
use crate::fix;
use crate::report::Report;
use crate::source_map::LineIndex;
use crate::width::{columns, printable};

/// How many lines of a span are shown before the rest is elided; its last line always is.
const SPAN_LINES: u32 = 4;

/// Whether the output has colours: when it is a terminal and `NO_COLOR` is unset or empty.
#[must_use]
pub fn colours(is_terminal: bool, no_color: Option<&str>) -> bool {
    is_terminal && no_color.is_none_or(str::is_empty)
}

/// The report as text, each diagnostic followed by an empty line, then what is not shown and the closing count.
#[must_use]
pub fn render(report: &Report, sources: &[Source], colour: bool) -> String {
    let paint = Paint(colour);
    let mut out = String::new();
    for diagnostic in &report.diagnostics {
        out.push_str(&Printer::new(diagnostic, sources, paint).print());
        out.push('\n');
    }
    for (file, count) in &report.hidden {
        let _ = writeln!(out, "{}: {}", paint.severity(Severity::Note, "note"), Report::hidden_note(*count));
        let _ = writeln!(out, " {} {}\n", paint.frame("-->"), printable(&sources[*file].path));
    }
    if let Some(summary) = report.summary() {
        let _ = writeln!(out, "{}", paint.strong(&summary));
    }
    out
}

/// The colours, or none.
#[derive(Clone, Copy)]
struct Paint(bool);

impl Paint {
    fn with(self, code: &str, text: &str) -> String {
        if self.0 && !text.is_empty() { format!("\u{1b}[{code}m{text}\u{1b}[0m") } else { text.to_owned() }
    }

    fn severity(self, severity: Severity, text: &str) -> String {
        let code = match severity {
            Severity::Error => "1;31",
            Severity::Warning => "1;33",
            Severity::Note => "1;32",
        };
        self.with(code, text)
    }

    fn frame(self, text: &str) -> String {
        self.with("1;34", text)
    }

    fn strong(self, text: &str) -> String {
        self.with("1", text)
    }
}

/// A label with its lines, its marks clipped to the text.
struct Marked<'a> {
    label: &'a Label,
    primary: bool,
    first: u32,
    last: u32,
    /// The byte offsets of the span in the text, without the line break it may end with.
    start: usize,
    end: usize,
}

/// One diagnostic being printed.
struct Printer<'a> {
    diagnostic: &'a Diagnostic,
    sources: &'a [Source],
    paint: Paint,
    /// The width of the line numbers.
    gutter: usize,
    out: String,
}

impl<'a> Printer<'a> {
    fn new(diagnostic: &'a Diagnostic, sources: &'a [Source], paint: Paint) -> Self {
        Self { diagnostic, sources, paint, gutter: 0, out: String::new() }
    }

    fn print(mut self) -> String {
        let d = self.diagnostic;
        let head = self.paint.severity(d.severity, &format!("{}[{}]", d.severity.name(), d.code));
        let mut message = d.message.lines();
        let first = self.paint.strong(&format!(": {}", printable(message.next().unwrap_or_default())));
        let _ = writeln!(self.out, "{head}{first}");
        for line in message {
            let _ = writeln!(self.out, "{}", printable(line));
        }
        let groups = self.groups();
        self.gutter = groups.iter().flatten().map(|m| m.last.to_string().len()).max().unwrap_or(0);
        for (i, group) in groups.iter().enumerate() {
            self.file(group, i == 0);
        }
        if !groups.is_empty() && (d.help.is_some() || !d.edits.is_empty() || !d.notes.is_empty()) {
            self.bar("");
        }
        self.advice();
        self.out
    }

    /// The labels by file, the primary's file first, those of a file in order.
    fn groups(&self) -> Vec<Vec<Marked<'a>>> {
        let mut groups: Vec<Vec<Marked<'a>>> = Vec::new();
        let primary = self.diagnostic.primary.iter().map(|l| (l, true));
        for (label, primary) in primary.chain(self.diagnostic.secondary.iter().map(|l| (l, false))) {
            let marked = self.marked(label, primary);
            match groups.iter_mut().find(|g| g[0].label.span.file == label.span.file) {
                Some(group) => group.push(marked),
                None => groups.push(vec![marked]),
            }
        }
        for group in &mut groups {
            group.sort_by_key(|m| (m.first, !m.primary, m.start));
        }
        groups
    }

    fn marked(&self, label: &'a Label, primary: bool) -> Marked<'a> {
        let index = LineIndex::new(&self.sources[label.span.file].text);
        let text = index.text();
        let clip = |offset: u32| {
            let mut offset = usize::try_from(offset).map_or(text.len(), |o| o.min(text.len()));
            while !text.is_char_boundary(offset) {
                offset -= 1;
            }
            offset
        };
        let start = clip(label.span.start);
        let end = start + text[start..clip(label.span.end).max(start)].trim_end_matches(['\r', '\n']).len();
        let line = |offset: usize| index.position(u32::try_from(offset).unwrap_or(u32::MAX)).line;
        Marked { label, primary, first: line(start), last: line(end), start, end }
    }

    /// The pieces of one file, under its path.
    fn file(&mut self, group: &[Marked<'a>], first: bool) {
        let source = &self.sources[group[0].label.span.file];
        let index = LineIndex::new(&source.text);
        let shown = group.iter().find(|m| m.primary).unwrap_or(&group[0]);
        let at = index.position(shown.label.span.start);
        let arrow = self.paint.frame(if first { "-->" } else { ":::" });
        let from = match &source.origin {
            Origin::Project => String::new(),
            Origin::Standard(module) => format!(" (in {module})"),
            Origin::Dependency(name) => format!(" (in dependency {name})"),
        };
        let _ = writeln!(
            self.out,
            "{:g$}{arrow} {}:{}:{}{from}",
            "",
            printable(&source.path),
            at.line,
            at.column,
            g = self.gutter
        );
        self.bar("");
        let mut last: Option<u32> = None;
        let mut rest = group;
        while let Some(next) = rest.first() {
            if last.is_some_and(|line| next.first > line + 1) {
                let _ = writeln!(self.out, "{}", self.paint.frame("..."));
            }
            let taken = if next.first == next.last {
                let same = rest.iter().take_while(|m| m.first == next.first && m.last == next.first).count();
                self.line(&index, &rest[..same]);
                same
            } else {
                self.block(&index, next);
                1
            };
            last = Some(rest[taken - 1].last);
            rest = &rest[taken..];
        }
    }

    /// A source line with the underlines of its labels, each on its own row.
    fn line(&mut self, index: &LineIndex<'_>, marks: &[Marked<'a>]) {
        let number = marks[0].first;
        let (text, start) = (index.line(number), index.line_start(number));
        self.numbered(number, &printable(text));
        for mark in marks {
            let before = columns(&text[..mark.start - start]);
            let width = columns(&text[mark.start - start..mark.end - start]).max(1);
            self.underline(&" ".repeat(before), mark, width);
        }
    }

    /// A span of several lines: carets to the end of the first and a bar beside the others down to the last.
    fn block(&mut self, index: &LineIndex<'_>, mark: &Marked<'a>) {
        let (text, start) = (index.line(mark.first), index.line_start(mark.first));
        self.numbered(mark.first, &format!("  {}", printable(text)));
        let before = columns(&text[..mark.start - start]);
        let carets = mark_of(mark).repeat(columns(&text[mark.start - start..]).max(1));
        let row = format!("  {}{}", " ".repeat(before), self.colour_of(mark, &carets));
        self.bar(&row);
        let side = self.colour_of(mark, "|");
        for number in mark.first + 1..=mark.last {
            if number - mark.first < SPAN_LINES || number == mark.last {
                self.numbered(number, &format!("{side} {}", printable(index.line(number))));
            } else if number - mark.first == SPAN_LINES {
                let _ = writeln!(self.out, "{} {side}", self.paint.frame("..."));
            }
        }
        let (text, start) = (index.line(mark.last), index.line_start(mark.last));
        let across = columns(&text[..mark.end - start]);
        self.underline(&self.colour_of(mark, &format!("|{}", "_".repeat(across))), mark, 1);
    }

    /// A row of marks after `before`, with the label's text: its first line beside them, the others under it.
    fn underline(&mut self, before: &str, mark: &Marked<'a>, width: usize) {
        let mut text = mark.label.text.lines();
        let first = text.next().map(|t| format!(" {}", printable(t))).unwrap_or_default();
        let marks = mark_of(mark).repeat(width);
        let row = format!("{before}{}", self.colour_of(mark, &format!("{marks}{first}")));
        self.bar(&row);
        let indent = if before.starts_with(' ') || before.is_empty() { before.len() + width + 1 } else { 2 };
        for line in text {
            let row = format!("{}{}", " ".repeat(indent), self.colour_of(mark, &printable(line)));
            self.bar(&row);
        }
    }

    fn colour_of(&self, mark: &Marked<'a>, text: &str) -> String {
        if mark.primary { self.paint.severity(self.diagnostic.severity, text) } else { self.paint.frame(text) }
    }

    fn numbered(&mut self, number: u32, text: &str) {
        let gutter = self.paint.frame(&format!("{number:>g$} |", g = self.gutter));
        let _ = writeln!(self.out, "{}", format!("{gutter} {text}").trim_end());
    }

    /// A row without a line number.
    fn bar(&mut self, text: &str) {
        let gutter = self.paint.frame(&format!("{:g$} |", "", g = self.gutter));
        let _ = writeln!(self.out, "{}", format!("{gutter} {text}").trim_end());
    }

    /// The help with its rewrite, then the notes.
    fn advice(&mut self) {
        let d = self.diagnostic;
        let rewrite = self.rewrite();
        if let Some(help) = d.help.as_deref().or(if rewrite.is_empty() { None } else { Some("rewrite it as") }) {
            self.fact("help", help);
        }
        for line in &rewrite {
            self.bar(&format!("  {}", printable(line)));
        }
        for note in &d.notes {
            self.fact("note", note);
        }
    }

    /// `= help: text`, its other lines under the first.
    fn fact(&mut self, word: &str, text: &str) {
        let sign = self.paint.frame(&format!("{:g$} =", "", g = self.gutter));
        let mut lines = text.lines();
        let first = printable(lines.next().unwrap_or_default());
        let _ = writeln!(self.out, "{sign} {}: {first}", self.paint.strong(word));
        for line in lines {
            let _ = writeln!(self.out, "{:i$}{}", "", printable(line), i = self.gutter + word.len() + 5);
        }
    }

    /// The lines the rewrite leaves, file by file, the path before those of another file than the primary's.
    fn rewrite(&self) -> Vec<String> {
        let mut files: Vec<usize> = Vec::new();
        for edit in &self.diagnostic.edits {
            if !files.contains(&edit.span.file) {
                files.push(edit.span.file);
            }
        }
        let home = self.diagnostic.primary.as_ref().map(|p| p.span.file);
        let mut out = Vec::new();
        for file in files {
            let edits: Vec<Edit> = self.diagnostic.edits.iter().filter(|e| e.span.file == file).cloned().collect();
            let index = LineIndex::new(&self.sources[file].text);
            let Some(rewritten) = fix::apply(index.text(), &edits) else { continue };
            if Some(file) != home {
                out.push(format!("{}:", self.sources[file].path));
            }
            out.extend(rewritten.lines().into_iter().map(str::to_owned));
        }
        out
    }
}

/// The character that marks a label: the primary's stands out.
fn mark_of(mark: &Marked<'_>) -> &'static str {
    if mark.primary { "^" } else { "-" }
}
