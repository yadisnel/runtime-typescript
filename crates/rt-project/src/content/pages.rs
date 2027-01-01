//! The modules that a text of Markdown or MDX gives.

use rt_json_core::Value;
use rtc_content::mdx::{Components, Mdx, Problem, markdown, module};
use rtc_content::{Options, frontmatter};
use rtc_diag::Code;
use rtc_swc::ast::{Decl, Expr, Module, ModuleDecl, ModuleItem, Pat, Prop, PropName, PropOrSpread};
use rtc_swc::common::Spanned;
use rtc_syntax::parse::{FIRST, FileKind, parse_file};

use super::{Content, MDX, Wrong, json, line_of, quoted, specifier};

/// The module with the components that write the elements of the texts of its folder and of those inside it.
const COMPONENTS: &str = "mdx-components.tsx";
/// What that module exports.
const EXPORTED: &str = "components";
/// The folder whose texts are pages.
const ROUTES: &str = "src/routes/";
/// What is wrong with a module whose components the build cannot read.
const UNREAD: &str = "write `export const components = { … }` here, each element with its name";
/// What stands for the component of a text that is wrong.
const NOTHING: &str = "export default function MdxContent(): null {\n  return null;\n}\n";

/// A module made from a text.
#[derive(Clone, Debug)]
pub(super) struct Page {
    pub text: String,
    pub code: Mdx,
    /// The line of the file where the text starts, after its head.
    pub first: usize,
    /// The lines of the code before those that say its head.
    pub lines: usize,
}

impl Page {
    /// The bytes of the line of the text that the byte `start` of its module comes from.
    pub fn at(&self, start: usize) -> (usize, usize) {
        let written = self.code.code.as_bytes();
        let line = written[..start.min(written.len())].split(|byte| *byte == b'\n').count();
        let own = if line > self.lines { 1 } else { self.code.source_line(line) + self.first - 1 };
        line_of(&self.text, own)
    }
}

/// The code that gives the head of the page at `path` as its metadata.
fn metadata(path: &str, data: Value) -> String {
    let files = Value::Array(vec![Value::Array(vec![Value::String(path.to_owned()), data])]);
    format!(
        "import type {{ Metadata as MdxMetadata }} from \"rt:http\";\n\
         import {{ metadataOf as mdxMetadata }} from \"rt:content/made\";\n\
         export const metadata: MdxMetadata = comptime(() => mdxMetadata({}));\n",
        quoted(&json(&files))
    )
}

/// The components of a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Folder {
    /// The path of their module in the project.
    pub path: String,
    /// The elements that they write.
    pub names: Vec<String>,
}

impl Content<'_> {
    /// The code of the module of the text at `path`; none when it does not exist.
    pub(super) fn page(&self, path: &str) -> Option<String> {
        let text = self.text(path)?;
        let is_route = path.starts_with(ROUTES);
        let content = match frontmatter::split(&text) {
            Ok(content) => content,
            Err(problem) => {
                // The head of any other file is read with its collection, which tells what is wrong with it.
                if is_route {
                    let wrong = Wrong::in_line(Code::ContentFrontmatter, &problem.message, (path, &text), problem.line);
                    self.found(|found| found.wrong.push(wrong));
                }
                return Some(NOTHING.to_owned());
            }
        };
        let head = content.data.clone().filter(|_| is_route).map(|data| metadata(path, data));
        let (body, first) = (content.body.to_owned(), content.line);
        let folder = self.components(path);
        let own = folder.as_ref().map(|folder| (specifier(path, &folder.path), folder.names.as_slice()));
        let components = own.as_ref().map(|(module, names)| Components { module, names });
        let made = if path.ends_with(MDX) {
            module(&body, Options { colours: true, ..Options::mdx() }, components)
        } else {
            Ok(markdown(&body, self.options, components))
        };
        match made {
            Ok(mut code) => {
                let lines = code.code.lines().count();
                code.code.push_str(&head.unwrap_or_default());
                let written = code.code.clone();
                self.found(|found| {
                    found.pages.insert(path.to_owned(), Page { text, code, first, lines });
                });
                Some(written)
            }
            Err(Problem { message, line }) => {
                let wrong = Wrong::in_line(Code::ContentMdx, &message, (path, &text), first + line - 1);
                self.found(|found| found.wrong.push(wrong));
                Some(NOTHING.to_owned())
            }
        }
    }

    /// The components of the nearest folder of `path`, from its own to that of the project, that has some.
    pub(super) fn components(&self, path: &str) -> Option<Folder> {
        let mut folder = path;
        loop {
            folder = folder.rsplit_once('/').map_or("", |(folder, _)| folder);
            let own = if folder.is_empty() { COMPONENTS.to_owned() } else { format!("{folder}/{COMPONENTS}") };
            if let Some(text) = self.text(&own) {
                // What is wrong with the code is told where the module is checked.
                let module = parse_file(text.as_bytes(), FileKind::Tsx).program;
                let names = module.as_ref().map_or_else(|| Ok(Vec::new()), names).unwrap_or_else(|at| {
                    let line = text.as_bytes()[..at].split(|byte| *byte == b'\n').count();
                    let wrong = Wrong::in_line(Code::ContentMdx, UNREAD, (&own, &text), line);
                    self.found(|found| found.wrong.push(wrong));
                    Vec::new()
                });
                return Some(Folder { path: own, names });
            }
            if folder.is_empty() {
                return None;
            }
        }
    }
}

/// The names in the object that a module exports as `components`; the byte of what the build cannot read.
fn names(module: &Module) -> Result<Vec<String>, usize> {
    let at = |node: &dyn Spanned| node.span().lo.0.saturating_sub(FIRST) as usize;
    let exported = module.body.iter().find_map(|item| {
        let ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) = item else { return None };
        let Decl::Var(variables) = &export.decl else { return None };
        let own = variables.decls.iter().find(|one| matches!(&one.name, Pat::Ident(name) if name.id.sym == *EXPORTED));
        own?.init.as_deref()
    });
    let object = match exported.map(inner) {
        Some(Expr::Object(object)) => object,
        Some(other) => return Err(at(other)),
        None => return Err(0),
    };
    let name = |key: &PropName| match key {
        PropName::Ident(name) => Some(name.sym.to_string()),
        _ => None,
    };
    let names = object.props.iter().map(|prop| {
        let PropOrSpread::Prop(own) = prop else { return Err(at(prop)) };
        let named = match &**own {
            Prop::Shorthand(own) => Some(own.sym.to_string()),
            Prop::KeyValue(pair) => name(&pair.key),
            Prop::Method(method) => name(&method.key),
            _ => None,
        };
        named.ok_or_else(|| at(prop))
    });
    names.collect()
}

/// An expression without the parentheses and the types around it.
pub(super) fn inner(expr: &Expr) -> &Expr {
    match expr {
        Expr::Paren(e) => inner(&e.expr),
        Expr::TsSatisfies(e) => inner(&e.expr),
        Expr::TsAs(e) => inner(&e.expr),
        _ => expr,
    }
}
