//! A text of MDX 3 as a module of TypeScript with JSX, whose default export is the component of its content:
//! its imports and exports, and what `to_html` writes with the tags and the expressions of the text.

use std::ops::Range;

use rtc_swc::ast::{Decl, DefaultDecl, ExportSpecifier, ModuleDecl, ModuleExportName, ModuleItem};
use rtc_swc::common::Spanned;
use rtc_syntax::parse::FIRST;

use crate::html::{Overrides, RAW, quoted, to_jsx};
use crate::scan::{self, JsxTag};
use crate::{Event, Options, Tag, Tags, parse};

/// The component of the content.
const CONTENT: &str = "MdxContent";
/// The component that a text exports by default, which has the content inside.
const LAYOUT: &str = "MdxLayout";

/// The module of the library that the code of a text uses, as the code writes it.
const MADE: &str = "\"rt:content/made\"";

/// The name that the code gives the types of JSX, which the text may import with theirs.
const TYPES: &str = "MdxJsx";

/// The elements that a folder writes with components of its own.
#[derive(Clone, Copy, Debug)]
pub struct Components<'c> {
    /// The module that exports them, as `components`.
    pub module: &'c str,
    /// The names of the elements.
    pub names: &'c [String],
}

/// What is wrong with a text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// What is wrong.
    pub message: String,
    /// The line of the text, from 1.
    pub line: usize,
}

impl Problem {
    fn new(message: impl Into<String>, line: usize) -> Self {
        Self { message: message.into(), line }
    }
}

/// The module of a text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mdx {
    /// Its code.
    pub code: String,
    /// The lines of the code that begin with something of the text, and its line there.
    marks: Vec<(usize, usize)>,
    /// How many lines the text has.
    lines: usize,
}

impl Mdx {
    /// A module of `text` without code yet.
    fn of(text: &str) -> Self {
        let text = text.replace("\r\n", "\n");
        let whole = text.strip_suffix(['\n', '\r']).unwrap_or(&text);
        Self { code: String::new(), marks: Vec::new(), lines: whole.split(['\n', '\r']).count() }
    }

    /// The line of the text that a line of the code comes from, both from 1.
    #[must_use]
    pub fn source_line(&self, line: usize) -> usize {
        let next = self.marks.partition_point(|(at, _)| *at <= line);
        let Some((at, source)) = next.checked_sub(1).map(|mark| self.marks[mark]) else { return 1 };
        let found = source + line - at;
        // The code after the last mark that the text does not have is of its last line.
        let limit = self.marks.get(next).map_or(self.lines, |(_, limit)| *limit);
        found.min(limit).max(source)
    }
}

/// The module of `text`. The stack of the thread has to be [`rtc_syntax::parse::PARSER_STACK`], as for any code.
///
/// ```
/// use rtc_content::{Options, mdx::module};
///
/// let made = module("# Hi {name}\n", Options::mdx(), None).unwrap();
/// assert!(made.code.contains("<h1 id=\"hi\">{\"Hi \"}{name}</h1>"));
/// ```
///
/// # Errors
///
/// The first mistake of its code, or a tag that is not closed where it was opened.
pub fn module(text: &str, options: Options, components: Option<Components<'_>>) -> Result<Mdx, Problem> {
    let options = Options { tags: Tags::Mdx, ..options };
    let events = parse(text, options);
    if let Some(Event::Wrong { message, line }) = events.iter().find(|event| matches!(event, Event::Wrong { .. })) {
        return Err(Problem::new(message, *line));
    }
    balance(&events)?;
    let mut made = Mdx::of(text);
    let mut has_layout = false;
    for event in &events {
        if let Event::Module { text, line } = event {
            let (code, is_layout) = with_layout(text, *line)?;
            if is_layout && has_layout {
                return Err(Problem::new("the text has two default exports", *line));
            }
            has_layout |= is_layout;
            made.add(&code, &[(0, *line)]);
        }
    }
    let events = without_lone_paragraphs(&events);
    // A text that says `props` gets them.
    let takes = if says_props(&events) { "props: object" } else { "" };
    made.add_content(&events, options, components, (takes, if has_layout { LAYOUT } else { "" }));
    Ok(made)
}

/// The module of a text of Markdown whose folder writes some elements with components.
///
/// ```
/// use rtc_content::{Options, mdx::{Components, markdown}};
///
/// let names = ["em".to_owned()];
/// let components = Components { module: "../mdx-components.tsx", names: &names };
/// let made = markdown("a *b* {c}", Options::default(), Some(components));
/// assert!(made.code.contains("<p>{\"a \"}<mdxComponents.em>{\"b\"}</mdxComponents.em>{\" {c}\"}</p>"));
/// ```
#[must_use]
pub fn markdown(text: &str, options: Options, components: Option<Components<'_>>) -> Mdx {
    let mut made = Mdx::of(text);
    if options.tags == Tags::Html {
        made.add(&format!("import {{ unsafeHTML as {RAW} }} from \"rt:ui\";"), &[]);
    }
    made.add_content(&parse(text, options), options, components, ("", ""));
    made
}

impl Mdx {
    /// Adds the component of the content, which `takes` some parameters and has the component `layout` around it.
    fn add_content(
        &mut self,
        events: &[Event],
        options: Options,
        components: Option<Components<'_>>,
        (takes, layout): (&str, &str),
    ) {
        self.add(&format!("import type {{ JSX as {TYPES} }} from \"rt:ui\";"), &[]);
        if let Some(Components { module, names }) = components {
            self.add(&format!("import {{ components as mdxGiven }} from {};", quoted(module)), &[]);
            self.add(&format!("import {{ given as mdxComponent }} from {MADE};"), &[]);
            let one = |name: &String| format!("{name}: mdxComponent(mdxGiven.{name})");
            let all: Vec<String> = names.iter().map(one).collect();
            self.add(&format!("const mdxComponents = {{ {} }};", all.join(", ")), &[]);
        }
        let names = components.map_or(&[][..], |components| components.names);
        let (body, marks) = to_jsx(events, options, Overrides { object: "mdxComponents", names });
        self.add(&format!("export default function {CONTENT}({takes}): {TYPES}.Element {{\nreturn <{layout}>"), &[]);
        self.add(&body, &marks);
        self.add(&format!("</{layout}>;\n}}"), &[]);
    }

    /// Adds some lines of code; `marks` are the lines of the code, from 0, that come from a line of the text.
    fn add(&mut self, code: &str, marks: &[(usize, usize)]) {
        let first = self.code.lines().count() + 1;
        self.marks.extend(marks.iter().map(|(at, line)| (first + at, *line)));
        self.code.push_str(code);
        self.code.push('\n');
    }
}

fn says_props(events: &[Event]) -> bool {
    events.iter().any(|event| {
        let (Event::Expression { text, .. } | Event::Jsx { text, .. }) = event else { return false };
        text.split(|c: char| !c.is_alphanumeric() && c != '_' && c != '$').any(|word| word == "props")
    })
}

/// The code of some imports and exports, whose default export is the constant [`LAYOUT`], and whether it has one.
fn with_layout(text: &str, line: usize) -> Result<(String, bool), Problem> {
    let Some(module) = scan::module(text) else {
        return Err(Problem::new("the imports and the exports that start here are not whole", line));
    };
    let mut place: Option<Range<usize>> = None;
    for item in &module.body {
        let ModuleItem::ModuleDecl(item) = item else { continue };
        let start = |span: rtc_swc::common::Span| (span.lo.0 - FIRST) as usize;
        match item {
            ModuleDecl::ExportDefaultExpr(export) => {
                place = Some(start(export.span)..start(export.expr.span()));
            }
            ModuleDecl::ExportDefaultDecl(export) => {
                let own = match &export.decl {
                    DefaultDecl::Class(class) => class.class.span,
                    DefaultDecl::Fn(function) => function.function.span,
                    DefaultDecl::TsInterfaceDecl(_) => {
                        return Err(Problem::new("the default export of a text is a component", line));
                    }
                };
                place = Some(start(export.span)..start(own));
            }
            ModuleDecl::ExportNamed(export) if export.specifiers.iter().any(is_default) => {
                return Err(Problem::new("import the layout, and then write `export default` with its name", line));
            }
            ModuleDecl::ExportDecl(export) if is_named_content(&export.decl) => {
                return Err(Problem::new(format!("`{CONTENT}` is the name of the content"), line));
            }
            _ => {}
        }
    }
    let Some(place) = place else { return Ok((text.to_owned(), false)) };
    let (before, after) = (&text[..place.start], &text[place.end..]);
    // The lines of the text stay where they are.
    let lines = "\n".repeat(text[place].matches('\n').count());
    Ok((format!("{before}const {LAYOUT} = {lines}{after}"), true))
}

/// Whether `{ a as default }` or `{ default }` is what is exported.
fn is_default(specifier: &ExportSpecifier) -> bool {
    let ExportSpecifier::Named(named) = specifier else { return false };
    let name = named.exported.as_ref().unwrap_or(&named.orig);
    matches!(name, ModuleExportName::Ident(name) if name.sym == *"default")
}

fn is_named_content(decl: &Decl) -> bool {
    match decl {
        Decl::Class(class) => class.ident.sym == *CONTENT,
        Decl::Fn(function) => function.ident.sym == *CONTENT,
        _ => false,
    }
}

/// What is open where a tag is read.
enum Open<'e> {
    Tag(&'e str, usize),
    Block,
}

/// Checks that each element ends inside the same thing where it begins.
fn balance(events: &[Event]) -> Result<(), Problem> {
    let mut open = Vec::new();
    let unclosed = |open: Option<&Open<'_>>| match open {
        Some(Open::Tag(name, line)) => {
            Err(Problem::new(format!("the element `<{name}>` has no `</{name}>` where it begins"), *line))
        }
        _ => Ok(()),
    };
    for event in events {
        match event {
            Event::Start(_) => open.push(Open::Block),
            Event::End(_) => {
                unclosed(open.last())?;
                open.pop();
            }
            Event::Jsx { name, tag: JsxTag::Open, line, .. } => open.push(Open::Tag(name, *line)),
            Event::Jsx { name, tag: JsxTag::Close, line, .. } => match open.pop() {
                Some(Open::Tag(before, _)) if before == name => {}
                Some(Open::Tag(before, _)) => {
                    return Err(Problem::new(format!("found `</{name}>` instead of `</{before}>`"), *line));
                }
                _ => return Err(Problem::new(format!("`</{name}>` closes no element that begins here"), *line)),
            },
            _ => {}
        }
    }
    unclosed(open.last())
}

/// The events without the paragraphs that have nothing but elements and expressions: those are not text.
fn without_lone_paragraphs(events: &[Event]) -> Vec<Event> {
    let mut out = Vec::with_capacity(events.len());
    let mut at = 0;
    while at < events.len() {
        let length = events[at..].iter().position(|event| *event == Event::End(Tag::Paragraph));
        match length.filter(|_| events[at] == Event::Start(Tag::Paragraph)) {
            Some(length) if let Some(lone) = lone(&events[at + 1..at + length]) => {
                out.extend(lone);
                at += length + 1;
            }
            _ => {
                out.push(events[at].clone());
                at += 1;
            }
        }
    }
    out
}

fn is_blank(event: &Event) -> bool {
    *event == Event::SoftBreak || matches!(event, Event::Text(text) if text.trim().is_empty())
}

/// The elements and the expressions of some events that have nothing else but spaces between them.
fn lone(events: &[Event]) -> Option<Vec<Event>> {
    let mut depth = 0_usize;
    let mut out = Vec::new();
    for event in events {
        match event {
            Event::Jsx { tag: JsxTag::Open, .. } => depth += 1,
            Event::Jsx { tag: JsxTag::Close, .. } => depth = depth.saturating_sub(1),
            Event::Jsx { .. } | Event::Expression { .. } => {}
            _ if depth > 0 => {}
            _ if is_blank(event) => continue,
            _ => return None,
        }
        out.push(event.clone());
    }
    (!out.is_empty()).then_some(out)
}
