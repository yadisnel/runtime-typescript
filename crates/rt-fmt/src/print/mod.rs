//! From the tree to documents. Every comment is printed once, in the order of the file: a node prints first the
//! comments left before it.

mod class;
mod expr;
mod jsx;
mod list;
mod literal;
mod member;
mod module;
mod operator;
mod pat;
mod stmt;
mod types;
mod types_decl;

use rtc_swc::ast::Module;

use crate::doc::{Doc, cat};
use crate::source::Source;

/// The lines a node takes at most, in columns.
pub const WIDTH: usize = 100;

/// The state of the printing: the comments before `next` are printed.
pub struct Printer<'a> {
    pub source: Source<'a>,
    pub next: usize,
}

/// A module as a document, and the order its items are printed in.
pub fn module<'a>(source: Source<'a>, module: &'a Module) -> (Doc<'a>, Vec<usize>) {
    let mut printer = Printer { source, next: 0 };
    let shebang = module.shebang.as_ref().map_or(Doc::Nil, |_| {
        let line = source.text.lines().next().unwrap_or_default();
        cat(vec![Doc::Text(line), Doc::Hard])
    });
    let (body, order) = printer.module_items(&module.body, source.text.len());
    let end = if body.is_nil() { Doc::Nil } else { Doc::Hard };
    (cat(vec![shebang, body, end]), order)
}
