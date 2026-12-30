//! What the passes after the checker read of a module with decorators (003 FR-020): the same module with each decorated
//! class written without them, as the official compiler emits it. The checker has said everything it has to say of the
//! module as it was written; the second text is checked again only for its types.
//!
//! A class keeps the code of its members where it was. A decorated method goes to a private member, the function that
//! the decorators see calls it, and what they give in its place is in a private static field that the public method
//! calls. A static block at the beginning of the class evaluates the decorators and applies them.

mod class;
mod erased;
mod factory;
mod field;
mod member;
mod method;
mod text;
mod types;

use std::collections::{BTreeMap, HashMap};

use rtc_swc::ast::{Class, Decl, DefaultDecl, Expr, Ident, Module, ModuleDecl, ModuleItem, Pat};
use rtc_swc::common::Span;
use rtc_syntax::walk::{self, Visit};

use crate::ir::Program;
use erased::Erased;
use factory::Factories;
use text::Edits;
pub use text::Rewritten;

/// The functions that the rewritten classes of a module call, which go at its end.
const HELPERS: &str = include_str!("decorated/helpers.ts");

/// The modules of `program` that have a decorated class, written without decorators; `texts` has the text of each file.
pub(crate) fn rewrite(program: &mut Program, texts: &[&str]) -> BTreeMap<usize, Rewritten> {
    let mut asts = Vec::new();
    for module in &program.modules {
        let has_one = texts.get(module.file).is_some_and(|text| text.contains('@')) && has_decorators(&module.ast);
        asts.extend(has_one.then(|| (module.file, module.ast.clone())));
    }
    let found: Vec<(usize, Vec<(&Class, Name<'_>)>)> =
        asts.iter().map(|(file, ast)| (*file, decorated_classes(ast))).collect();
    let classes = found.iter().flat_map(|(file, classes)| classes.iter().map(|(class, _)| (*file, *class)));
    let classes: Vec<(usize, &Class)> = classes.collect();
    let mut edits = BTreeMap::new();
    let factories = Factories::new(program, &classes, texts, &mut edits);
    for (file, classes) in found {
        let text = texts[file].strip_prefix('\u{feff}').unwrap_or(texts[file]);
        let edits = edits.entry(file).or_insert_with(|| Edits::new(text));
        for (class, name) in classes {
            class::Rewriter { program, file, text, edits, factories: &factories, types: Erased::default() }
                .class(class, name);
        }
        edits.append(HELPERS);
    }
    edits.into_iter().map(|(file, edits)| (file, edits.finish())).collect()
}

/// Where the parts of a program are in the texts that were written, for what a person reads.
impl Program {
    /// The offset in the text of `file` that was written of the byte at `offset` of the one that is compiled.
    #[must_use]
    pub fn written_at(&self, file: usize, offset: u32) -> u32 {
        self.rewritten.get(&file).map_or(offset, |text| text.before(offset))
    }

    /// Whether somebody wrote the code of `file` that ends at `hi`, as `rtc-swc` numbers the bytes. The code of a
    /// person ends with something of theirs, also when the compiler gives it another name or puts something in it.
    #[must_use]
    pub fn is_written(&self, file: usize, hi: u32) -> bool {
        self.rewritten.get(&file).is_none_or(|text| text.is_written(hi.saturating_sub(2)))
    }

    /// The name that the member `name` of a class of `file` was written with.
    #[must_use]
    pub fn written_name<'n>(&'n self, file: usize, name: &'n str) -> &'n str {
        self.rewritten.get(&file).map_or(name, |text| text.written_name(name))
    }
}

/// Whether a module has a decorated class.
pub(crate) fn has_decorators(module: &Module) -> bool {
    !decorated_classes(module).is_empty()
}

/// The name of a class: the one it is declared with, or that of what holds it.
#[derive(Clone, Copy)]
enum Name<'a> {
    Own(&'a Ident),
    Given(&'a str),
}

/// The classes of a module that have a decorator, or a member with one, with their names.
fn decorated_classes(module: &Module) -> Vec<(&Class, Name<'_>)> {
    let mut finder = Finder { names: HashMap::new(), found: Vec::new() };
    walk::walk_module(&mut finder, module);
    finder.found
}

struct Finder<'a> {
    names: HashMap<Span, Name<'a>>,
    found: Vec<(&'a Class, Name<'a>)>,
}

impl<'a> Finder<'a> {
    fn named(&mut self, value: &'a Expr, name: &'a str) {
        if let Expr::Class(class) = value
            && class.ident.is_none()
        {
            self.names.insert(class.class.span, Name::Given(name));
        }
    }
}

impl<'a> Visit<'a> for Finder<'a> {
    fn item(&mut self, item: &'a ModuleItem) {
        if let ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultDecl(export)) = item
            && let DefaultDecl::Class(class) = &export.decl
        {
            let name = class.ident.as_ref().map_or(Name::Given("default"), Name::Own);
            self.names.insert(class.class.span, name);
        }
        walk::walk_item(self, item);
    }

    fn decl(&mut self, decl: &'a Decl) {
        match decl {
            Decl::Class(class) => {
                self.names.insert(class.class.span, Name::Own(&class.ident));
            }
            Decl::Var(var) => {
                for one in &var.decls {
                    if let (Pat::Ident(name), Some(value)) = (&one.name, &one.init) {
                        self.named(value, &name.id.sym);
                    }
                }
            }
            _ => {}
        }
        walk::walk_decl(self, decl);
    }

    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Class(class) = expr
            && let Some(ident) = &class.ident
        {
            self.names.insert(class.class.span, Name::Own(ident));
        }
        walk::walk_expr(self, expr);
    }

    fn class(&mut self, class: &'a Class) {
        if !class.decorators.is_empty() || class.body.iter().any(|one| !member::decorators(one).is_empty()) {
            let name = self.names.get(&class.span).copied().unwrap_or(Name::Given(""));
            self.found.push((class, name));
        }
        walk::walk_class(self, class);
    }
}
