//! The calls of `defineCollection` in a module, and the function with the entries of each one.

use std::fmt::Write as _;
use std::path::Path;

use rt_json_core::Value;
use rtc_content::{Event, Heading, Options, frontmatter, headings, parse, to_html, words};
use rtc_diag::Code;
use rtc_swc::ast::{
    CallExpr, Callee, Expr, ImportSpecifier, Lit, Module, ModuleDecl, ModuleExportName, ModuleItem, Prop, PropName,
    PropOrSpread,
};
use rtc_swc::common::{Span, Spanned};
use rtc_syntax::parse::{FIRST, FileKind, parse_file};
use rtc_syntax::walk::{Visit, walk_expr, walk_module};

use super::pages::inner;
use super::{Content, MADE, Wrong, json, quoted, specifier};

const MODULE: &str = "rt:content";
const DEFINE: &str = "defineCollection";
/// The start of the names that the compiler writes. The one of a function ends in the place of its call.
pub(super) const OWN: &str = "content$";
/// The milliseconds that a word takes to read, at 200 words per minute.
const MILLIS_PER_WORD: usize = 300;

/// The end of a module, which the compiler writes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Tail {
    /// The byte where it starts.
    pub start: usize,
    /// The calls, by where each one starts and ends.
    pub calls: Vec<Call>,
}

/// A call with the bytes where its function is in the module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Call {
    pub at: (usize, usize),
    pub made: (usize, usize),
}

/// What a file of a collection is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Format {
    Markdown,
    Mdx,
    Json,
    Yaml,
}

impl Format {
    fn of(name: &str) -> Option<Self> {
        Some(match name {
            "md" => Self::Markdown,
            "mdx" => Self::Mdx,
            "json" => Self::Json,
            "yaml" => Self::Yaml,
            _ => return None,
        })
    }

    /// What the names of its files end with.
    fn ends(self) -> &'static [&'static str] {
        match self {
            Self::Markdown => &[".md"],
            Self::Mdx => &[".mdx"],
            Self::Json => &[".json"],
            Self::Yaml => &[".yaml", ".yml"],
        }
    }
}

/// What a call says.
struct Asked<'t> {
    /// The type of the data, as the module writes it.
    data: &'t str,
    /// The validator, as the module writes it.
    schema: Option<&'t str>,
    dir: String,
    format: Format,
}

/// Whether the file at `path` may have collections.
pub(super) fn may_have(path: &str, source: &[u8]) -> bool {
    let has = |word: &str| source.windows(word.len()).any(|part| part == word.as_bytes());
    let is_code = [".ts", ".tsx"].iter().any(|end| path.ends_with(end)) && !path.ends_with(".d.ts");
    is_code && has(MODULE) && has(DEFINE)
}

fn bytes(span: Span) -> (usize, usize) {
    ((span.lo.0 - FIRST) as usize, (span.hi.0 - FIRST) as usize)
}

/// The name that a module gives to `defineCollection`.
pub(super) fn local_name(module: &Module) -> Option<String> {
    let imports = module.body.iter().filter_map(|item| match item {
        ModuleItem::ModuleDecl(ModuleDecl::Import(import)) => Some(import),
        _ => None,
    });
    let of_content = imports.filter(|import| import.src.value.as_str() == Some(MODULE));
    of_content.flat_map(|import| &import.specifiers).find_map(|specifier| {
        let ImportSpecifier::Named(named) = specifier else { return None };
        let is_it = match &named.imported {
            Some(ModuleExportName::Ident(name)) => name.sym == *DEFINE,
            Some(ModuleExportName::Str(_)) => false,
            None => named.local.sym == *DEFINE,
        };
        is_it.then(|| named.local.sym.to_string())
    })
}

/// Whether `call` is of the function called `name`.
pub(super) fn is_of(call: &CallExpr, name: &str) -> bool {
    matches!(&call.callee, Callee::Expr(callee) if matches!(&**callee, Expr::Ident(own) if own.sym == *name))
}

struct Calls<'m> {
    name: String,
    found: Vec<&'m CallExpr>,
}

impl<'m> Visit<'m> for Calls<'m> {
    fn expr(&mut self, expr: &'m Expr) {
        if let Expr::Call(call) = expr
            && is_of(call, &self.name)
        {
            self.found.push(call);
        }
        walk_expr(self, expr);
    }
}

/// What `call` says; what is wrong with it when the build cannot know it.
fn asked<'t>(call: &CallExpr, text: &'t str) -> Result<Asked<'t>, &'static str> {
    let piece = |span: Span| {
        let (start, end) = bytes(span);
        &text[start..end]
    };
    let types = call.type_args.as_ref().map(|types| types.params.as_slice());
    let Some([data]) = types else { return Err("write the type of the data: `defineCollection<Post>({ … })`") };
    let [only] = call.args.as_slice() else { return Err("a collection takes an object with its options") };
    let Expr::Object(options) = inner(&only.expr) else { return Err("write the options in the call, as an object") };
    let value = |name: &str| {
        options.props.iter().find_map(|prop| {
            let PropOrSpread::Prop(prop) = prop else { return None };
            let Prop::KeyValue(pair) = &**prop else { return None };
            matches!(&pair.key, PropName::Ident(key) if key.sym == *name).then_some(&*pair.value)
        })
    };
    let written = |name: &str| match value(name).map(inner) {
        Some(Expr::Lit(Lit::Str(text))) => text.value.as_str().map(str::to_owned),
        _ => None,
    };
    let dir = written("dir").ok_or("write `dir` as a text: the folder of the files, from that of the project")?;
    let format = written("format").and_then(|name| Format::of(&name));
    let format = format.ok_or("write `format` as one of \"md\", \"mdx\", \"json\" and \"yaml\"")?;
    let dir = dir.trim_start_matches("./").trim_end_matches('/').to_owned();
    if dir.is_empty() || dir.split('/').any(|part| part.is_empty() || part == "..") {
        return Err("`dir` is a folder of the project");
    }
    Ok(Asked { data: piece(data.span()), schema: value("schema").map(|schema| piece(schema.span())), dir, format })
}

/// A file of a collection as an element of the array of its function.
struct File {
    data: Value,
    /// An expression with its component.
    body: String,
    headings: Vec<Heading>,
    words: usize,
}

impl Content<'_> {
    /// The module at `path` with the entries of its collections at its end.
    pub(super) fn with_entries(&self, path: &str, source: Vec<u8>) -> Vec<u8> {
        let is_tsx = Path::new(path).extension().is_some_and(|extension| extension == "tsx");
        let kind = if is_tsx { FileKind::Tsx } else { FileKind::Ts };
        let text = crate::analysis::readable(&source);
        // What is wrong with the code is told where the module is checked.
        let Some(module) = parse_file(text.as_bytes(), kind).program else { return source };
        let Some(name) = local_name(&module) else { return source };
        let mut calls = Calls { name, found: Vec::new() };
        walk_module(&mut calls, &module);
        let mut tail = Tail { start: text.len(), calls: Vec::new() };
        let mut out = format!(
            "{text}\nimport {{ dataOf as {OWN}data, entriesOf as {OWN}entries, type Entry as {OWN}Entry }} from \"rt:content/made\";\n\
             import {{ unsafeHTML as {OWN}html }} from \"rt:ui\";\n"
        );
        for call in calls.found {
            let at = bytes(call.span);
            match asked(call, &text) {
                Ok(asked) => {
                    let start = out.len();
                    self.write_entries(path, at.0, &asked, &mut out);
                    tail.calls.push(Call { at, made: (start, out.len()) });
                }
                Err(message) => {
                    let (path, text, code) = (path.to_owned(), text.clone(), Code::ContentCollection);
                    let wrong = Wrong { code, message: message.to_owned(), path, text, at };
                    self.found(|found| found.wrong.push(wrong));
                }
            }
        }
        if tail.calls.is_empty() {
            return source;
        }
        self.found(|found| {
            found.tails.insert(path.to_owned(), tail);
        });
        out.into_bytes()
    }

    /// Writes the function with the entries of the call that starts at the byte `at` of the module `path`.
    fn write_entries(&self, path: &str, at: usize, asked: &Asked<'_>, out: &mut String) {
        let ends = asked.format.ends();
        let mut files = Vec::new();
        self.files_in(&asked.dir, ends, &mut files);
        files.sort_unstable();
        let (mut data, mut entries) = (Vec::new(), String::new());
        for (n, file) in files.iter().enumerate() {
            let Some(read) = self.file((file, asked.format), &format!("{OWN}{at}_{n}")) else { continue };
            if read.body.starts_with(OWN) && !read.body.contains('(') {
                let from = quoted(&specifier(path, &format!("{file}{MADE}")));
                let _ = writeln!(out, "import {} from {from};", read.body);
            }
            let inside = &file[asked.dir.len() + 1..];
            let slug = ends.iter().find_map(|end| inside.strip_suffix(end)).unwrap_or(inside);
            let heading = |Heading { depth, text, id }: &Heading| {
                format!("{{ depth: {depth}, text: {}, id: {} }}", quoted(text), quoted(id))
            };
            let headings: Vec<String> = read.headings.iter().map(heading).collect();
            let millis = read.words * MILLIS_PER_WORD;
            let _ = writeln!(
                entries,
                "    {{ slug: {}, body: {}, headings: [{}], millis: {millis} }},",
                quoted(slug),
                read.body,
                headings.join(", ")
            );
            data.push(Value::Array(vec![Value::String(file.clone()), read.data]));
        }
        let Asked { data: ty, schema, .. } = asked;
        let schema = schema.map(|schema| format!(", {schema}")).unwrap_or_default();
        let text = quoted(&json(&Value::Array(data)));
        let _ = write!(
            out,
            "function {OWN}{at}(): readonly {OWN}Entry<{ty}>[] {{\n  \
             const data = comptime(() => {OWN}data<{ty}>({text}{schema}));\n  \
             return {OWN}entries<{ty}>(data, [\n{entries}  ]);\n}}\n"
        );
    }

    /// The files of a folder, and of those inside it, whose names end with one of `ends`.
    fn files_in(&self, dir: &str, ends: &[&str], found: &mut Vec<String>) {
        let entries = self.files.entries(&format!("{}/{dir}", self.project)).unwrap_or_default();
        for entry in entries.iter().filter(|entry| !entry.name.starts_with('.')) {
            let path = format!("{dir}/{}", entry.name);
            if entry.dir {
                self.files_in(&path, ends, found);
            } else if ends.iter().any(|end| path.ends_with(end)) {
                found.push(path);
            }
        }
    }

    /// The file at `path`; none when it is wrong. `name` is that of the import of its component, if it has one.
    fn file(&self, (path, format): (&str, Format), name: &str) -> Option<File> {
        let text = self.text(path)?;
        let wrong = |message: &str, line| {
            let wrong = Wrong::in_line(Code::ContentFrontmatter, message, (path, &text), line);
            self.found(|found| found.wrong.push(wrong));
        };
        let of_data = |data| File { data, body: "() => null".to_owned(), headings: Vec::new(), words: 0 };
        match format {
            Format::Json => match rt_json_core::parse(text.as_bytes()) {
                Ok(data) => Some(of_data(data)),
                Err(error) => {
                    let before = &text.as_bytes()[..error.offset.min(text.len())];
                    wrong(&error.to_string(), before.split(|byte| *byte == b'\n').count());
                    None
                }
            },
            Format::Yaml => {
                // A file of YAML is a head without its fences.
                let fenced = format!("---\n{text}\n---\n");
                match frontmatter::split(&fenced) {
                    Ok(content) => Some(of_data(content.data.unwrap_or(Value::Null))),
                    Err(problem) => {
                        wrong(&problem.message, problem.line.saturating_sub(1));
                        None
                    }
                }
            }
            Format::Markdown | Format::Mdx => {
                let content = match frontmatter::split(&text) {
                    Ok(content) => content,
                    Err(problem) => {
                        wrong(&problem.message, problem.line);
                        return None;
                    }
                };
                let options = if format == Format::Mdx { Options::mdx() } else { self.options };
                let events: Vec<Event> = parse(content.body, options);
                let is_module = format == Format::Mdx || self.components(path).is_some();
                let html = || quoted(&to_html(&events, self.options));
                let body = if is_module { name.to_owned() } else { format!("() => {OWN}html({})", html()) };
                let empty = || Value::Object(rt_json_core::Object::default());
                let data = content.data.clone().unwrap_or_else(empty);
                Some(File { data, body, headings: headings(&events), words: words(&events) })
            }
        }
    }
}
