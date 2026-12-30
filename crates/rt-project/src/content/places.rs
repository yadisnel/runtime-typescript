//! Where the diagnostics of the code that the compiler writes for the content are in the files of the project.

use std::collections::{BTreeMap, HashMap};
use std::sync::PoisonError;

use rtc_diag::{Diagnostic, Label, Source, Span as Place};
use rtc_resolve::graph::{Graph, GraphModule};
use rtc_resolve::rules::Root;
use rtc_swc::ast::{Expr, ExprOrSpread, Ident, Module};
use rtc_swc::common::{BytePos, Span};
use rtc_syntax::parse::FIRST;
use rtc_syntax::walk_mut::change_expressions;

use super::collections::{OWN, Tail, is_of, local_name};
use super::pages::Page;
use super::{Content, Found, MADE, line_of};

/// The place of each module of the graph with code that the compiler wrote.
#[derive(Clone, Debug, Default)]
pub struct Places(HashMap<usize, Tail>);

impl Places {
    /// `found`, where the call of the collection is what is wrong when it points into the function of its entries.
    #[must_use]
    pub fn moved(&self, mut found: Diagnostic) -> Diagnostic {
        for label in found.primary.iter_mut().chain(&mut found.secondary) {
            let Some(tail) = self.0.get(&label.span.file) else { continue };
            let start = label.span.start as usize;
            let call = tail.calls.iter().find(|call| (call.made.0..call.made.1).contains(&start));
            if let Some(call) = call {
                label.span = place(label.span.file, call.at);
            } else if start > tail.start {
                label.span = place(label.span.file, (tail.start, tail.start));
            }
        }
        found
    }
}

fn place(file: usize, (start, end): (usize, usize)) -> Place {
    let number = |at: usize| u32::try_from(at).unwrap_or(u32::MAX);
    Place { file, start: number(start), end: number(end) }
}

/// Gives each call of `defineCollection` the function with its entries, and says where the modules with them are.
pub(crate) fn joined(graph: &mut Graph, content: &Content<'_>) -> Places {
    let found = content.found.lock().unwrap_or_else(PoisonError::into_inner);
    let mut places = Places::default();
    for (id, module) in graph.modules.iter_mut().enumerate().filter(|(_, module)| module.root == Root::Project) {
        let Some(tail) = found.tails.get(&module.path) else { continue };
        if let Some(program) = &mut module.program {
            join(program, tail);
        }
        places.0.insert(id, tail.clone());
    }
    places
}

fn join(program: &mut Module, tail: &Tail) {
    let Some(name) = local_name(program) else { return };
    change_expressions(program, &mut |expr| {
        let Expr::Call(call) = expr else { return };
        let start = (call.span.lo.0 - FIRST) as usize;
        if !is_of(call, &name) || tail.calls.iter().all(|one| one.at.0 != start) {
            return;
        }
        // No other expression is where the call ends, with no text of its own.
        let end = BytePos(call.span.hi.0 - 1);
        let entries = Ident { span: Span::from((end, end)), sym: format!("{OWN}{start}").into(), ..Ident::default() };
        call.args.push(ExprOrSpread { spread: None, expr: Box::new(Expr::Ident(entries)) });
    });
}

/// `found` with what is wrong with the content, each one in the file that somebody wrote. The files that are no module go
/// to `sources`.
pub(crate) fn placed(
    found: Vec<Diagnostic>,
    content: &Content<'_>,
    (graph, places): (&Graph, &Places),
    sources: &mut Vec<Source>,
) -> Vec<Diagnostic> {
    let read = content.found.lock().unwrap_or_else(PoisonError::into_inner);
    let mut files = Files { graph, sources, added: BTreeMap::new() };
    let mut out: Vec<Diagnostic> = Vec::with_capacity(found.len() + read.wrong.len());
    for mut one in found {
        for label in one.primary.iter_mut().chain(&mut one.secondary) {
            files.leave_page(label, &read);
        }
        out.push(places.moved(one));
    }
    out.extend(read.wrong.iter().map(|wrong| {
        let file = files.of(&wrong.path, &wrong.text);
        wrong.code.diagnostic(wrong.message.clone()).at(place(file, wrong.at), "")
    }));
    out
}

/// The files that the diagnostics point into.
struct Files<'s> {
    graph: &'s Graph,
    sources: &'s mut Vec<Source>,
    added: BTreeMap<String, usize>,
}

impl Files<'_> {
    /// The number of the file at `path`, which has this text.
    fn of(&mut self, path: &str, text: &str) -> usize {
        let is_it = |module: &GraphModule| module.root == Root::Project && module.path == path;
        if let Some(id) = self.graph.modules.iter().position(is_it) {
            return id;
        }
        if let Some(file) = self.added.get(path) {
            return *file;
        }
        self.sources.push(Source::project(path, text));
        self.added.insert(path.to_owned(), self.sources.len() - 1);
        self.sources.len() - 1
    }

    /// Takes a place in the module of a text to the line of the text that it comes from.
    fn leave_page(&mut self, label: &mut Label, read: &Found) {
        let Some(module) = self.graph.modules.get(label.span.file).filter(|module| module.root == Root::Project) else {
            return;
        };
        let Some(path) = module.path.strip_suffix(MADE) else { return };
        let Some(Page { text, code, first }) = read.pages.get(path) else { return };
        let written = code.code.as_bytes();
        let before = &written[..(label.span.start as usize).min(written.len())];
        let line = before.split(|byte| *byte == b'\n').count();
        let at = line_of(text, code.source_line(line) + first - 1);
        let file = self.of(path, text);
        label.span = place(file, at);
    }
}
