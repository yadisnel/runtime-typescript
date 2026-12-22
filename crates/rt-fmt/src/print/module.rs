//! Imports, exports and the order of the imports.

use rtc_swc::ast::{
    Decl, DefaultDecl, ExportAll, ExportDecl, ExportDefaultDecl, ExportSpecifier, ImportDecl, ImportPhase,
    ImportSpecifier, ModuleDecl, ModuleExportName, ModuleItem, NamedExport, ObjectLit, Stmt, Str, TsImportEqualsDecl,
    TsModuleRef,
};

use crate::doc::{Doc, cat, join};
use crate::print::Printer;
use crate::print::list::{BRACES, Items};
use crate::print::stmt::lines;
use crate::source::{at, end, start};

/// What a file has at its first level.
#[derive(Clone, Copy)]
enum Piece<'a> {
    /// Comments with an empty line between them and what follows: from the first to the end of the last.
    Comments(usize, usize),
    /// An item, by its place in the file.
    Item(usize, &'a ModuleItem),
}

/// The import an item is, when its place among other imports does not matter: it brings names.
const fn movable(piece: Piece<'_>) -> Option<&ImportDecl> {
    match piece {
        Piece::Item(_, ModuleItem::ModuleDecl(ModuleDecl::Import(import))) if !import.specifiers.is_empty() => {
            Some(import)
        }
        _ => None,
    }
}

/// The group of D-032 of a module: rt's, the project's, packages and relative paths.
fn import_group(module: &str) -> usize {
    match module {
        m if m.starts_with("rt:") => 0,
        m if m.starts_with("crate:") => 1,
        m if m.starts_with('.') => 3,
        _ => 2,
    }
}

/// Where a name of an import starts and ends.
fn specifier_place(specifier: &ImportSpecifier) -> (usize, usize) {
    let span = match specifier {
        ImportSpecifier::Named(name) => name.span,
        ImportSpecifier::Default(name) => name.span,
        ImportSpecifier::Namespace(name) => name.span,
    };
    (at(span.lo), at(span.hi))
}

impl<'a> Printer<'a> {
    /// The items of a file with its imports sorted, and the place each printed item had.
    pub fn module_items(&mut self, body: &'a [ModuleItem], close: usize) -> (Doc<'a>, Vec<usize>) {
        let pieces = self.pieces(body);
        let place = |piece: Piece<'_>| match piece {
            Piece::Comments(from, to) => (from, to),
            Piece::Item(_, item) => (start(item), end(item)),
        };
        let printed = self.items(pieces.iter().copied(), close, place, |printer, piece| match piece {
            Piece::Comments(_, to) => {
                let dangling = printer.dangling(to);
                lines(Items { items: Vec::new(), dangling })
            }
            Piece::Item(_, item) => printer.module_item(item),
        });
        let Items { items, dangling } = printed;
        let mut sorted: Vec<_> = pieces.into_iter().zip(items).collect();
        let mut from = 0;
        while from < sorted.len() {
            let count = sorted[from..].iter().take_while(|(piece, _)| movable(*piece).is_some()).count();
            self.sort(&mut sorted[from..from + count]);
            from += count.max(1);
        }
        let order = sorted.iter().filter_map(|(piece, _)| match piece {
            Piece::Item(at, _) => Some(*at),
            Piece::Comments(..) => None,
        });
        let order = order.collect();
        (lines(Items { items: sorted.into_iter().map(|(_, item)| item).collect(), dangling }), order)
    }

    fn sort(&self, run: &mut [(Piece<'a>, crate::print::list::Item<'a>)]) {
        let Some((_, first)) = run.first() else { return };
        let blank = first.blank;
        let key = |piece: Piece<'a>| {
            let name = movable(piece).map_or("", |import| self.source.slice(import.src.span));
            let name = name.trim_matches(['"', '\'']);
            (import_group(name), name)
        };
        run.sort_by(|(a, _), (b, _)| key(*a).cmp(&key(*b)));
        let mut before = None;
        for (piece, item) in run {
            let (group, _) = key(*piece);
            item.blank = before.map_or(blank, |before| before != group);
            before = Some(group);
        }
    }

    /// The items with the comments that stand by themselves apart, without the empty statements.
    fn pieces(&self, body: &'a [ModuleItem]) -> Vec<Piece<'a>> {
        let mut pieces = Vec::with_capacity(body.len());
        let mut from = 0;
        for (index, item) in body.iter().enumerate() {
            if matches!(item, ModuleItem::Stmt(Stmt::Empty(_))) {
                continue;
            }
            pieces.extend(self.apart(from, start(item)));
            pieces.push(Piece::Item(index, item));
            from = end(item);
        }
        pieces
    }

    /// The comments between two offsets that an empty line separates from the second.
    fn apart(&self, from: usize, to: usize) -> Option<Piece<'a>> {
        let comments = self.source.comments;
        let first = comments.partition_point(|c| (c.start as usize) < from);
        let between = &comments[first..comments.partition_point(|c| (c.start as usize) < to)];
        // A comment on the line of the item before belongs to it.
        let skipped =
            between.iter().take_while(|c| from > 0 && self.source.breaks(from, c.start as usize) == 0).count();
        let between = &between[skipped..];
        let next = |at: usize| between.get(at + 1).map_or(to, |c| c.start as usize);
        let last = (0..between.len()).rfind(|at| self.source.blank_before(next(*at)))?;
        Some(Piece::Comments(between[0].start as usize, between[last].end as usize))
    }

    /// The items of a namespace, in their order.
    pub fn nested_items(&mut self, body: &'a [ModuleItem], close: usize) -> Doc<'a> {
        let kept = body.iter().filter(|item| !matches!(item, ModuleItem::Stmt(Stmt::Empty(_))));
        lines(self.items(kept, close, |item| (start(item), end(item)), Self::module_item))
    }

    fn module_item(&mut self, item: &'a ModuleItem) -> Doc<'a> {
        let decl = match item {
            ModuleItem::Stmt(stmt) => return self.stmt(stmt),
            ModuleItem::ModuleDecl(decl) => decl,
        };
        match decl {
            ModuleDecl::Import(import) => self.import(import),
            ModuleDecl::ExportDecl(export) => self.export_decl(export),
            ModuleDecl::ExportNamed(export) => self.export_named(export),
            ModuleDecl::ExportDefaultDecl(export) => self.export_default(export),
            ModuleDecl::ExportDefaultExpr(export) => {
                cat(vec![Doc::Text("export default "), self.expr(&export.expr), self.end(at(export.span.hi))])
            }
            ModuleDecl::ExportAll(export) => self.export_all(export),
            ModuleDecl::TsImportEquals(import) => self.import_equals(import),
            ModuleDecl::TsExportAssignment(export) => {
                cat(vec![Doc::Text("export = "), self.expr(&export.expr), self.end(at(export.span.hi))])
            }
            ModuleDecl::TsNamespaceExport(export) => {
                let name = self.ident(&export.id);
                cat(vec![Doc::Text("export as namespace "), name, self.end(at(export.span.hi))])
            }
        }
    }

    fn import(&mut self, import: &'a ImportDecl) -> Doc<'a> {
        let word = Doc::Text(if import.type_only { "import type " } else { "import " });
        let phase = Doc::Text(match import.phase {
            ImportPhase::Evaluation => "",
            ImportPhase::Source => "source ",
            ImportPhase::Defer => "defer ",
        });
        let mut names = Vec::new();
        let mut braced = Vec::new();
        for specifier in &import.specifiers {
            match specifier {
                ImportSpecifier::Named(_) => braced.push(specifier),
                ImportSpecifier::Default(name) => {
                    names.push(cat(vec![self.lead(at(name.span.lo)), self.ident(&name.local)]));
                }
                ImportSpecifier::Namespace(name) => {
                    let lead = self.lead(at(name.span.lo));
                    names.push(cat(vec![lead, Doc::Text("* as "), self.ident(&name.local)]));
                }
            }
        }
        let empty = names.is_empty() && braced.is_empty();
        if let Some(last) = braced.last() {
            let close = self.source.closing(specifier_place(last).1);
            names.push(self.list(BRACES, braced, close, specifier_place, Self::import_specifier));
        } else if empty && import.type_only {
            names.push(Doc::Text("{}"));
        }
        let from = if names.is_empty() { Doc::Nil } else { Doc::Text(" from ") };
        let names = join(names, &Doc::Text(", "));
        let module = self.module_name(&import.src, import.with.as_deref());
        cat(vec![word, phase, names, from, module, self.end(at(import.span.hi))])
    }

    fn import_specifier(&mut self, specifier: &'a ImportSpecifier) -> Doc<'a> {
        let ImportSpecifier::Named(named) = specifier else { return Doc::Nil };
        let word = if named.is_type_only { Doc::Text("type ") } else { Doc::Nil };
        let imported =
            named.imported.as_ref().map_or(Doc::Nil, |name| cat(vec![self.export_name(name), Doc::Text(" as ")]));
        let lead = self.lead(start(&named.local));
        cat(vec![word, imported, lead, self.ident(&named.local)])
    }

    fn export_name(&mut self, name: &'a ModuleExportName) -> Doc<'a> {
        let lead = self.lead(start(name));
        let name = match name {
            ModuleExportName::Ident(ident) => self.ident(ident),
            ModuleExportName::Str(str) => self.string(str),
        };
        cat(vec![lead, name])
    }

    /// The module of an import or of an export, with its attributes.
    fn module_name(&mut self, module: &'a Str, with: Option<&'a ObjectLit>) -> Doc<'a> {
        let lead = self.lead(start(module));
        let name = self.string(module);
        let with = with.map_or(Doc::Nil, |with| {
            let word = self.source.token(end(module));
            let word = if self.source.text[word..].starts_with("assert") { " assert " } else { " with " };
            cat(vec![Doc::Text(word), self.lead(start(with)), self.object(with)])
        });
        cat(vec![lead, name, with])
    }

    fn export_named(&mut self, export: &'a NamedExport) -> Doc<'a> {
        let word = Doc::Text(if export.type_only { "export type " } else { "export " });
        let mut names = Vec::new();
        let mut braced = Vec::new();
        for specifier in &export.specifiers {
            match specifier {
                ExportSpecifier::Named(_) => braced.push(specifier),
                ExportSpecifier::Default(name) => names.push(self.ident(&name.exported)),
                ExportSpecifier::Namespace(name) => {
                    names.push(cat(vec![Doc::Text("* as "), self.export_name(&name.name)]));
                }
            }
        }
        if !braced.is_empty() || names.is_empty() {
            let close = match braced.last() {
                Some(last) => self.source.closing(end(*last)),
                None => self.source.seek(at(export.span.lo), b'}'),
            };
            names.push(self.list(BRACES, braced, close, |s| (start(s), end(s)), Self::export_specifier));
        }
        let names = join(names, &Doc::Text(", "));
        let from = export.src.as_ref().map_or(Doc::Nil, |module| {
            cat(vec![Doc::Text(" from "), self.module_name(module, export.with.as_deref())])
        });
        cat(vec![word, names, from, self.end(at(export.span.hi))])
    }

    fn export_specifier(&mut self, specifier: &'a ExportSpecifier) -> Doc<'a> {
        let ExportSpecifier::Named(named) = specifier else { return Doc::Nil };
        let word = if named.is_type_only { Doc::Text("type ") } else { Doc::Nil };
        let name = self.export_name(&named.orig);
        let exported = named
            .exported
            .as_ref()
            .map_or(Doc::Nil, |exported| cat(vec![Doc::Text(" as "), self.export_name(exported)]));
        cat(vec![word, name, exported])
    }

    fn export_all(&mut self, export: &'a ExportAll) -> Doc<'a> {
        let word = Doc::Text(if export.type_only { "export type * from " } else { "export * from " });
        let module = self.module_name(&export.src, export.with.as_deref());
        cat(vec![word, module, self.end(at(export.span.hi))])
    }

    fn import_equals(&mut self, import: &'a TsImportEqualsDecl) -> Doc<'a> {
        let export = if import.is_export { Doc::Text("export ") } else { Doc::Nil };
        let word = Doc::Text(if import.is_type_only { "import type " } else { "import " });
        let name = cat(vec![self.lead(start(&import.id)), self.ident(&import.id)]);
        let lead = self.lead(start(&import.module_ref));
        let module = match &import.module_ref {
            TsModuleRef::TsEntityName(name) => self.entity(name),
            TsModuleRef::TsExternalModuleRef(module) => {
                let lead = self.lead(start(&module.expr));
                cat(vec![Doc::Text("require("), lead, self.string(&module.expr), Doc::Text(")")])
            }
        };
        cat(vec![export, word, name, Doc::Text(" = "), lead, module, self.end(at(import.span.hi))])
    }

    fn export_decl(&mut self, export: &'a ExportDecl) -> Doc<'a> {
        if let Decl::Class(class) = &export.decl
            && self.source.text[start(export)..].starts_with('@')
        {
            let decorators = self.decorators(&class.class.decorators);
            let word = Doc::Text(if class.declare { "export declare " } else { "export " });
            return cat(vec![decorators, word, self.class_rest(Some(&class.ident), &class.class)]);
        }
        cat(vec![Doc::Text("export "), self.exported(&export.decl)])
    }

    fn export_default(&mut self, export: &'a ExportDefaultDecl) -> Doc<'a> {
        let word = Doc::Text("export default ");
        let lead = self.lead(start(export));
        let decl = match &export.decl {
            DefaultDecl::Class(class) if self.source.text[start(export)..].starts_with('@') => {
                let decorators = self.decorators(&class.class.decorators);
                return cat(vec![lead, decorators, word, self.class_rest(class.ident.as_ref(), &class.class)]);
            }
            DefaultDecl::Class(class) => self.class(class.ident.as_ref(), &class.class),
            DefaultDecl::Fn(function) => {
                let end = if function.function.body.is_some() { Doc::Nil } else { Doc::Text(";") };
                cat(vec![self.named_function(function.ident.as_ref(), &function.function), end])
            }
            DefaultDecl::TsInterfaceDecl(interface) => self.interface(interface),
        };
        cat(vec![lead, word, decl])
    }
}
