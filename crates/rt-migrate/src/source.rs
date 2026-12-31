//! A file of the old project, its syntax tree and the names that its code says.

use std::collections::HashMap;
use std::ops::Range;
use std::path::Path;

use rtc_swc::ast::{Expr, Lit, Module, ModuleDecl, ModuleItem};
use rtc_syntax::parse::{Comment, FileKind, parse_file};
use rtc_syntax::walk::{Visit, walk_expr, walk_item, walk_module};

use crate::File;
use crate::edits::range;

/// A file and its syntax tree.
pub struct Read<'f> {
    pub path: &'f str,
    pub text: &'f str,
    pub ast: Module,
    pub comments: Vec<Comment>,
}

/// Reads a file; nothing when it has a syntax error.
pub fn read(file: &File) -> Option<Read<'_>> {
    let kind =
        if Path::new(&file.path).extension().is_some_and(|end| end == "tsx") { FileKind::Tsx } else { FileKind::Ts };
    let parsed = parse_file(file.text.as_bytes(), kind);
    let ast = parsed.program.filter(|_| parsed.diagnostics.is_empty())?;
    Some(Read { path: &file.path, text: &file.text, ast, comments: parsed.comments })
}

/// The names in a text.
pub fn names(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric() && c != '_' && c != '$')
}

/// The places of the texts of a module, which say no name of its code.
#[derive(Default)]
struct Texts(Vec<Range<usize>>);

impl<'a> Visit<'a> for Texts {
    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Lit(Lit::Str(text)) = expr {
            self.0.push(range(text));
        }
        // What is between the values of a template, whether it has a tag or not.
        let template = match expr {
            Expr::Tpl(own) => Some(own),
            Expr::TaggedTpl(own) => Some(own.tpl.as_ref()),
            _ => None,
        };
        self.0.extend(template.into_iter().flat_map(|own| &own.quasis).map(|part| range(&part.span)));
        walk_expr(self, expr);
    }

    fn item(&mut self, item: &'a ModuleItem) {
        let source = match item {
            ModuleItem::ModuleDecl(ModuleDecl::Import(own)) => Some(&own.src),
            ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(own)) => own.src.as_ref(),
            ModuleItem::ModuleDecl(ModuleDecl::ExportAll(own)) => Some(&own.src),
            _ => None,
        };
        self.0.extend(source.map(|source| range(source.as_ref())));
        walk_item(self, item);
    }
}

/// How many times the code of a module says each name.
pub fn words(text: &str, ast: &Module, comments: &[Comment]) -> HashMap<String, usize> {
    let mut texts = Texts::default();
    walk_module(&mut texts, ast);
    let offset = |at: u32| usize::try_from(at).unwrap_or(usize::MAX);
    texts.0.extend(comments.iter().map(|comment| offset(comment.start)..offset(comment.end)));
    texts.0.sort_unstable_by_key(|at| at.start);
    let mut out = HashMap::new();
    let mut start = 0;
    let end = text.len()..text.len();
    for at in texts.0.into_iter().chain(std::iter::once(end)) {
        for word in names(text.get(start..at.start).unwrap_or_default()) {
            *out.entry(word.to_owned()).or_default() += 1;
        }
        start = start.max(at.end);
    }
    out
}
