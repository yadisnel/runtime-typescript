//! A document as events, with its footnotes at the end.

use std::collections::HashMap;

use crate::blocks::{Blocks, Kind};
use crate::inlines::{Context, code, events};
use crate::references::normal;
use crate::{Align, Event, Options, Tag, scan, tables};

/// What is left to say of the blocks.
enum Step {
    /// A block, which is directly inside an item of a list without empty lines when the second is true.
    Enter(usize, bool),
    Leave(Tag),
}

/// The events of a Markdown text.
///
/// ```
/// use rtc_content::{Options, parse, to_html};
///
/// let options = Options::default();
/// assert_eq!(to_html(&parse("- *one*\n- two", options), options), "<ul>\n<li><em>one</em></li>\n<li>two</li>\n</ul>\n");
/// ```
#[must_use]
pub fn parse(text: &str, options: Options) -> Vec<Event> {
    let blocks = Blocks::of(text, options);
    let notes: HashMap<String, usize> = blocks.notes();
    let has_note = |label: &str| notes.contains_key(&normal(label));
    let context = Context { definitions: &blocks.definitions, has_note: &has_note, options };
    let mut document = Document { blocks: &blocks, context: &context, order: Vec::new(), boxed: None };
    let mut out = document.children(0);
    let mut bodies = Vec::new();
    while let Some((label, _)) = document.order.get(bodies.len()).cloned() {
        let body = notes.get(&normal(&label)).map(|id| document.children(*id)).unwrap_or_default();
        bodies.push(body);
    }
    if bodies.is_empty() {
        return out;
    }
    out.push(Event::Start(Tag::Footnotes));
    for ((label, times), body) in document.order.into_iter().zip(bodies) {
        let tag = Tag::Footnote(label, times);
        out.push(Event::Start(tag.clone()));
        out.extend(body);
        out.push(Event::End(tag));
    }
    out.push(Event::End(Tag::Footnotes));
    out
}

struct Document<'d> {
    blocks: &'d Blocks,
    context: &'d Context<'d>,
    /// The footnotes in the order of their first reference, with how many each one has.
    order: Vec<(String, usize)>,
    /// The paragraph that starts with the box of a task, which is said already.
    boxed: Option<usize>,
}

impl Document<'_> {
    /// The events of the blocks inside another one.
    fn children(&mut self, id: usize) -> Vec<Event> {
        let mut out = Vec::new();
        let inside =
            |id: usize, is_tight| self.blocks.all[id].children.iter().rev().map(move |id| Step::Enter(*id, is_tight));
        let mut steps: Vec<Step> = inside(id, false).collect();
        while let Some(step) = steps.pop() {
            let (id, is_tight) = match step {
                Step::Enter(id, is_tight) => (id, is_tight),
                Step::Leave(tag) => {
                    out.push(Event::End(tag));
                    continue;
                }
            };
            let block = &self.blocks.all[id];
            let (tag, is_tight) = match &block.kind {
                Kind::Quote => (Tag::Quote, false),
                Kind::List { mark, is_tight } => (Tag::List(mark.start), *is_tight),
                Kind::Item(_) => (Tag::Item, is_tight),
                // A footnote is said where the document ends.
                Kind::Footnote(_) | Kind::Document => continue,
                _ => {
                    self.leaf(id, is_tight, &mut out);
                    continue;
                }
            };
            out.push(Event::Start(tag.clone()));
            if let (Tag::Item, Some(is_done)) = (&tag, self.task(id)) {
                out.push(Event::Task(is_done));
                self.boxed = block.children.first().copied();
            }
            steps.push(Step::Leave(tag));
            steps.extend(block.children.iter().rev().map(|id| Step::Enter(*id, is_tight)));
        }
        out
    }

    /// Whether the item `id` is a task, and whether it is done.
    fn task(&self, id: usize) -> Option<bool> {
        let first = &self.blocks.all[*self.blocks.all[id].children.first()?];
        let is_task = self.context.options.github && first.kind == Kind::Paragraph;
        is_task.then(|| task(&first.text))?
    }

    /// The events of a block with text.
    fn leaf(&mut self, id: usize, is_tight: bool, out: &mut Vec<Event>) {
        let block = &self.blocks.all[id];
        let tag = match &block.kind {
            Kind::Rule => {
                out.push(Event::Rule);
                return;
            }
            Kind::Html(_) => {
                out.push(Event::Html(format!("{}\n", block.text)));
                return;
            }
            Kind::Module => {
                out.push(module(block.text.trim_end(), block.line));
                return;
            }
            Kind::Flow(_) => {
                let (mut rest, mut line) = (block.text.trim_end(), block.line);
                while !rest.is_empty() {
                    let (event, length) = code(rest, line);
                    out.push(event);
                    line += rest[..length].matches('\n').count();
                    rest = rest[length..].trim_start();
                }
                return;
            }
            Kind::Fence { info, .. } => Tag::Code(info.clone()),
            Kind::Indented => Tag::Code(String::new()),
            Kind::Table(columns) => {
                self.table(&block.text, columns, block.line, out);
                return;
            }
            Kind::Heading(level) => Tag::Heading(*level),
            _ => Tag::Paragraph,
        };
        if matches!(tag, Tag::Code(_)) {
            out.extend([Event::Start(tag.clone()), Event::Text(block.text.clone()), Event::End(tag)]);
            return;
        }
        let line = block.line + block.text[..block.text.len() - block.text.trim_start().len()].matches('\n').count();
        let text = block.text.trim();
        let text = if self.boxed == Some(id) { &text["[ ]".len()..] } else { text };
        if is_tight && tag == Tag::Paragraph {
            out.extend(self.line(text, line));
        } else {
            out.push(Event::Start(tag.clone()));
            out.extend(self.line(text.trim_start(), line));
            out.push(Event::End(tag));
        }
    }

    /// The events of a text that starts at a line, with the numbers of its footnotes.
    fn line(&mut self, text: &str, line: usize) -> Vec<Event> {
        let mut said = events(text, line, self.context);
        for event in &mut said {
            if let Event::Reference { number, label, nth } = event {
                let same = normal(label);
                let known = self.order.iter().position(|(other, _)| normal(other) == same);
                let at = known.unwrap_or(self.order.len());
                if known.is_none() {
                    self.order.push((label.clone(), 0));
                }
                self.order[at].1 += 1;
                label.clone_from(&self.order[at].0);
                (*number, *nth) = (at + 1, self.order[at].1);
            }
        }
        said
    }

    fn table(&mut self, text: &str, columns: &[Align], first: usize, out: &mut Vec<Event>) {
        out.push(Event::Start(Tag::Table));
        let count = text.lines().count();
        for (at, line) in text.lines().enumerate() {
            // The line that says the columns is after the head.
            let line_number = first + at + usize::from(at > 0);
            let part = if at == 0 { Tag::TableHead } else { Tag::TableBody };
            if at <= 1 {
                out.push(Event::Start(part.clone()));
            }
            out.push(Event::Start(Tag::Row));
            let mut cells = tables::cells(line).into_iter();
            for align in columns {
                let tag = Tag::Cell(at == 0, *align);
                out.push(Event::Start(tag.clone()));
                out.extend(self.line(&cells.next().unwrap_or_default(), line_number));
                out.push(Event::End(tag));
            }
            out.push(Event::End(Tag::Row));
            if at == 0 || at + 1 == count {
                out.push(Event::End(part));
            }
        }
        out.push(Event::End(Tag::Table));
    }
}

/// Whether a text starts with the box of a task, and whether the task is done.
fn task(text: &str) -> Option<bool> {
    let rest = text.trim_start();
    let is_done = match rest.get(.."[ ]".len())? {
        "[ ]" => false,
        "[x]" | "[X]" => true,
        _ => return None,
    };
    let after = &rest["[ ]".len()..];
    (after.starts_with([' ', '\t', '\n']) && !after.trim().is_empty()).then_some(is_done)
}

/// The event of some imports and exports.
fn module(text: &str, line: usize) -> Event {
    if scan::module(text).is_none() {
        let message = "the imports and the exports that start here are not whole".to_owned();
        return Event::Wrong { message, line };
    }
    Event::Module { text: text.to_owned(), line }
}
