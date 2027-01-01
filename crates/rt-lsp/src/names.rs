//! Where each name of the modules of a project is declared, and where it is used.

use std::collections::HashMap;

use rt_lint::names::{Binding, Kind, Names, export_name, str_text};
use rt_project::analysis::Analysis;
use rtc_swc::ast::{
    Decl, DefaultDecl, ExportSpecifier, Expr, Ident, ImportSpecifier, Module, ModuleDecl, ModuleExportName, ModuleItem,
    NamedExport, Prop, PropOrSpread, Str, TsEntityName,
};
use rtc_swc::common::Spanned;
use rtc_syntax::imports::{import_calls, import_source, import_types};
use rtc_syntax::walk::{self, Visit};

use crate::handlers::bytes_of;
use crate::members::Members;

/// Some bytes of a source of a project.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Place {
    /// The source.
    pub source: usize,
    /// The first byte.
    pub start: u32,
    /// The byte after the last.
    pub end: u32,
}

impl Place {
    /// The place of a node.
    #[must_use]
    pub fn of(source: usize, node: &impl Spanned) -> Self {
        let bytes = bytes_of(node);
        let at = |byte| u32::try_from(byte).unwrap_or(u32::MAX);
        Self { source, start: at(bytes.start), end: at(bytes.end) }
    }

    /// Whether a cursor at `offset` is on it.
    #[must_use]
    pub const fn holds(&self, source: usize, offset: u32) -> bool {
        self.source == source && self.start <= offset && offset <= self.end
    }
}

/// How a name is written, which decides how a new one takes its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Form {
    /// By itself.
    Plain,
    /// The variable of `{ name }`, which is also a property.
    ShorthandVariable,
    /// The property of `{ name }`, which is also a variable.
    ShorthandProperty,
}

/// What a use does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Access {
    /// It declares the name.
    Declaration,
    /// It uses it.
    Use,
}

/// A name in a module.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Mention {
    /// Where it is written.
    pub place: Place,
    /// Where what it names is declared.
    pub declared: Place,
    /// The first declaration of what it names: for a member that a class gives again, that of its interface.
    pub root: Place,
    /// How it is written.
    pub form: Form,
    /// What it does.
    pub access: Access,
}

/// A module of the program, with its names.
pub struct Unit<'a> {
    /// Its source.
    pub source: usize,
    /// Its file in the checked program.
    pub file: usize,
    /// Its tree.
    pub ast: &'a Module,
    /// Its names.
    pub names: Names<'a>,
    /// The sources its imports lead to, by the specifier.
    pub imports: HashMap<&'a str, usize>,
}

impl Unit<'_> {
    /// Where a binding is declared.
    #[must_use]
    pub fn place(&self, binding: &Binding<'_>) -> Place {
        Place::of(self.source, &binding.span)
    }
}

/// The modules of a program, by their source.
pub struct Units<'a>(pub HashMap<usize, Unit<'a>>);

impl<'a> Units<'a> {
    /// The modules of an analysis.
    #[must_use]
    pub fn of(analysis: &'a Analysis) -> Self {
        let unit = |(file, source): (usize, &usize)| {
            let ast = &analysis.checked.program.module(file)?.ast;
            let edges = analysis.graph.modules[*source].imports.iter();
            let imports = edges.filter_map(|edge| Some((edge.specifier.as_str(), edge.target?))).collect();
            Some((*source, Unit { source: *source, file, ast, names: Names::of(ast), imports }))
        };
        Self(analysis.typed.iter().enumerate().filter_map(unit).collect())
    }

    /// Where the export `name` of a module is declared, through the modules that export it again.
    #[must_use]
    pub fn exported(&self, source: usize, name: &str) -> Option<Place> {
        self.exported_past(source, name, &mut Vec::new())
    }

    fn exported_past(&self, source: usize, name: &str, seen: &mut Vec<usize>) -> Option<Place> {
        if seen.contains(&source) {
            return None;
        }
        seen.push(source);
        let unit = self.0.get(&source)?;
        let mut stars = Vec::new();
        for item in &unit.ast.body {
            let ModuleItem::ModuleDecl(decl) = item else { continue };
            let found = match decl {
                ModuleDecl::ExportDecl(export) => declared(&export.decl, name, unit),
                ModuleDecl::ExportNamed(export) => self.given_again(unit, export, name, seen),
                ModuleDecl::ExportDefaultDecl(export) if name == "default" => match &export.decl {
                    DefaultDecl::Class(class) => class.ident.as_ref(),
                    DefaultDecl::Fn(function) => function.ident.as_ref(),
                    DefaultDecl::TsInterfaceDecl(interface) => Some(&interface.id),
                }
                .map_or_else(|| Some(Place::of(source, export)), |ident| Some(Place::of(source, ident))),
                ModuleDecl::ExportDefaultExpr(export) if name == "default" => Some(match export.expr.as_ref() {
                    Expr::Ident(ident) => self.named(unit, ident).unwrap_or_else(|| Place::of(source, ident)),
                    other => Place::of(source, other),
                }),
                ModuleDecl::ExportAll(export) if name != "default" => {
                    stars.extend(unit.imports.get(str_text(&export.src)).copied());
                    None
                }
                _ => None,
            };
            if found.is_some() {
                return found;
            }
        }
        stars.into_iter().find_map(|from| self.exported_past(from, name, seen))
    }

    /// Where the name that `export { … }` gives is declared.
    fn given_again(&self, unit: &Unit<'a>, export: &NamedExport, name: &str, seen: &mut Vec<usize>) -> Option<Place> {
        let from = export.src.as_ref().map(|src| unit.imports.get(str_text(src)).copied());
        export.specifiers.iter().find_map(|specifier| match specifier {
            ExportSpecifier::Named(named) => {
                let own = named.exported.as_ref().unwrap_or(&named.orig);
                if export_name(own) != name {
                    None
                } else if named.exported.is_some() {
                    Some(Place::of(unit.source, own))
                } else if let Some(from) = from {
                    self.exported_past(from?, name, seen)
                } else {
                    self.local(unit, &named.orig)
                }
            }
            ExportSpecifier::Namespace(whole) => {
                (export_name(&whole.name) == name).then(|| Place::of(unit.source, &whole.name))
            }
            ExportSpecifier::Default(_) => None,
        })
    }

    fn local(&self, unit: &Unit<'a>, name: &ModuleExportName) -> Option<Place> {
        match name {
            ModuleExportName::Ident(ident) => self.named(unit, ident),
            ModuleExportName::Str(_) => None,
        }
    }

    /// Where the name a reference writes is declared: an import with no name of its own is the export it brings.
    #[must_use]
    pub fn named(&self, unit: &Unit<'a>, ident: &Ident) -> Option<Place> {
        unit.names.binding(ident).map(|binding| self.of_binding(unit, binding))
    }

    /// Where what a binding names is declared.
    #[must_use]
    pub fn of_binding(&self, unit: &Unit<'a>, binding: &Binding<'_>) -> Place {
        let through = || match binding.kind {
            Kind::Import { module, name: Some(name) } if name == binding.name => {
                self.exported(*unit.imports.get(module)?, name)
            }
            _ => None,
        };
        through().unwrap_or_else(|| unit.place(binding))
    }

    /// The declaration behind an import or an export with a name of its own, through each `as`; none when the place is
    /// the declaration.
    #[must_use]
    pub fn behind(&self, place: Place) -> Option<Place> {
        let mut seen = vec![place];
        while let Some(next) = self.step(seen[seen.len() - 1]).filter(|next| !seen.contains(next)) {
            seen.push(next);
        }
        seen.pop().filter(|last| *last != place)
    }

    fn step(&self, place: Place) -> Option<Place> {
        let unit = self.0.get(&place.source)?;
        if let Some(binding) = unit.names.bindings.iter().find(|binding| unit.place(binding) == place) {
            let Kind::Import { module, name } = binding.kind else { return None };
            let source = *unit.imports.get(module)?;
            return match name {
                Some(name) => self.exported(source, name),
                None => Some(Place { source, start: 0, end: 0 }),
            };
        }
        unit.ast.body.iter().find_map(|item| {
            let ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(export)) = item else { return None };
            let source = export.src.as_ref().and_then(|src| unit.imports.get(str_text(src)).copied());
            export.specifiers.iter().find_map(|specifier| match specifier {
                ExportSpecifier::Named(named) if Place::of(place.source, named.exported.as_ref()?) == place => {
                    match source {
                        Some(source) => self.exported(source, export_name(&named.orig)),
                        None => self.local(unit, &named.orig),
                    }
                }
                ExportSpecifier::Namespace(whole) if Place::of(place.source, &whole.name) == place => {
                    Some(Place { source: source?, start: 0, end: 0 })
                }
                _ => None,
            })
        })
    }
}

/// The name a declaration of a module gives, when it is `name`.
fn declared(decl: &Decl, name: &str, unit: &Unit<'_>) -> Option<Place> {
    let within = Place::of(unit.source, decl);
    let bindings = unit.names.bindings.iter().filter(|binding| binding.scope == 0 && binding.name == name);
    bindings.map(|binding| unit.place(binding)).find(|place| within.start <= place.start && place.end <= within.end)
}

/// Every name of the modules of a project.
#[derive(Debug, Default)]
pub struct Index {
    mentions: Vec<Mention>,
    /// The declaration behind each name given with `as`.
    behind: HashMap<Place, Place>,
    /// The classes of each interface and of each class, those of its own classes included.
    below: HashMap<Place, Vec<Place>>,
}

impl Index {
    /// Gathers the names.
    #[must_use]
    pub fn of(analysis: &Analysis, units: &Units<'_>) -> Self {
        let mut mentions = Vec::new();
        for unit in units.0.values() {
            of_bindings(units, unit, &mut mentions);
            of_items(units, unit, &mut mentions);
            of_inner_imports(units, unit, &mut mentions);
        }
        let members = Members::of(analysis, units);
        members.mentions(&mut mentions);
        mentions.sort_unstable();
        mentions.dedup();
        let named = mentions.iter().map(|mention| mention.declared);
        let behind = named.filter_map(|place| Some((place, units.behind(place)?))).collect();
        Self { mentions, behind, below: members.below() }
    }

    /// The names at a place; the two of `{ name }` when it is one, the variable first.
    #[must_use]
    pub fn at(&self, source: usize, offset: u32) -> Vec<Mention> {
        let found = self.mentions.iter().filter(|mention| mention.place.holds(source, offset)).copied();
        let mut found: Vec<Mention> = found.collect();
        // Between two names that touch, the one that starts there.
        let latest = found.iter().map(|mention| mention.place.start).max();
        found.retain(|mention| Some(mention.place.start) == latest);
        found.sort_by_key(|mention| mention.form == Form::ShorthandProperty);
        found
    }

    /// The names of a source.
    pub fn of_source(&self, source: usize) -> impl Iterator<Item = &Mention> {
        self.mentions.iter().filter(move |mention| mention.place.source == source)
    }

    /// Every mention of what is first declared at a place.
    pub fn of_root(&self, root: Place) -> impl Iterator<Item = &Mention> {
        self.mentions.iter().filter(move |mention| mention.root == root)
    }
}

impl Index {
    /// The declaration behind a name; the same place when it is the declaration.
    #[must_use]
    pub fn behind(&self, place: Place) -> Place {
        self.behind.get(&place).copied().unwrap_or(place)
    }

    /// The classes of an interface or of a class.
    #[must_use]
    pub fn below(&self, place: Place) -> &[Place] {
        self.below.get(&place).map(Vec::as_slice).unwrap_or_default()
    }
}

/// The names of `{ name }` in the objects and the patterns of a module, by where each starts.
#[derive(Default)]
struct Shorthands(Vec<u32>);

impl<'a> Visit<'a> for Shorthands {
    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Object(object) = expr {
            for prop in &object.props {
                if let PropOrSpread::Prop(prop) = prop
                    && let Prop::Shorthand(ident) = prop.as_ref()
                {
                    self.0.push(Place::of(0, ident).start);
                }
            }
        }
        walk::walk_expr(self, expr);
    }

    fn pat(&mut self, pat: &'a rtc_swc::ast::Pat) {
        if let rtc_swc::ast::Pat::Object(object) = pat {
            for prop in &object.props {
                if let rtc_swc::ast::ObjectPatProp::Assign(assign) = prop {
                    self.0.push(Place::of(0, &assign.key.id).start);
                }
            }
        }
        walk::walk_pat(self, pat);
    }
}

/// The bindings of a module and their uses.
fn of_bindings<'a>(units: &Units<'a>, unit: &Unit<'a>, out: &mut Vec<Mention>) {
    let mut shorthands = Shorthands::default();
    walk::walk_module(&mut shorthands, unit.ast);
    let form = |start| if shorthands.0.contains(&start) { Form::ShorthandVariable } else { Form::Plain };
    for binding in &unit.names.bindings {
        let (place, declared) = (unit.place(binding), units.of_binding(unit, binding));
        let access = if place == declared { Access::Declaration } else { Access::Use };
        out.push(Mention { place, declared, root: declared, form: form(place.start), access });
    }
    for (at, binding) in &unit.names.references {
        let binding = &unit.names.bindings[*binding];
        let start = at.saturating_sub(rtc_syntax::parse::FIRST);
        let end = start + u32::try_from(binding.name.len()).unwrap_or(0);
        let place = Place { source: unit.source, start, end };
        let declared = units.of_binding(unit, binding);
        out.push(Mention { place, declared, root: declared, form: form(start), access: Access::Use });
    }
}

/// The path of a module, which leads to its first byte.
fn of_path(unit: &Unit<'_>, path: &Str) -> Option<Mention> {
    let declared = Place { source: *unit.imports.get(str_text(path))?, start: 0, end: 0 };
    let place = Place::of(unit.source, path);
    Some(Mention { place, declared, root: declared, form: Form::Plain, access: Access::Use })
}

/// The paths of the modules that `import("…")` brings in the expressions and in the types of a module, and the names
/// that the types take from them.
fn of_inner_imports<'a>(units: &Units<'a>, unit: &Unit<'a>, out: &mut Vec<Mention>) {
    out.extend(import_calls(unit.ast).into_iter().filter_map(import_source).filter_map(|path| of_path(unit, path)));
    for import in import_types(unit.ast) {
        let Some(path) = of_path(unit, &import.arg) else { continue };
        out.push(path);
        let mut name = import.qualifier.as_ref();
        while let Some(TsEntityName::TsQualifiedName(two)) = name {
            name = Some(&two.left);
        }
        if let Some(TsEntityName::Ident(name)) = name
            && let Some(declared) = units.exported(path.declared.source, &name.sym)
        {
            let place = Place::of(unit.source, name);
            out.push(Mention { place, declared, root: declared, form: Form::Plain, access: Access::Use });
        }
    }
}

/// The names of the imports and the exports of a module, and the paths of the others.
fn of_items<'a>(units: &Units<'a>, unit: &Unit<'a>, out: &mut Vec<Mention>) {
    let mut modules = Vec::new();
    let mut add = |name: &ModuleExportName, declared: Option<Place>, access: Access| {
        let place = Place::of(unit.source, name);
        if let (ModuleExportName::Ident(_), Some(declared)) = (name, declared) {
            out.push(Mention { place, declared, root: declared, form: Form::Plain, access });
        }
    };
    for item in &unit.ast.body {
        let path = match item {
            ModuleItem::ModuleDecl(ModuleDecl::Import(import)) => Some(&import.src),
            ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(export)) => export.src.as_ref(),
            ModuleItem::ModuleDecl(ModuleDecl::ExportAll(export)) => Some(&export.src),
            _ => None,
        };
        modules.extend(path.and_then(|path| of_path(unit, path)));
        match item {
            ModuleItem::ModuleDecl(ModuleDecl::Import(import)) => {
                let from = unit.imports.get(str_text(&import.src));
                for specifier in &import.specifiers {
                    if let (ImportSpecifier::Named(named), Some(from)) = (specifier, from)
                        && let Some(imported) = &named.imported
                    {
                        add(imported, units.exported(*from, export_name(imported)), Access::Use);
                    }
                }
            }
            ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(export)) => {
                let from = export.src.as_ref().and_then(|src| unit.imports.get(str_text(src)));
                for specifier in &export.specifiers {
                    let ExportSpecifier::Named(named) = specifier else { continue };
                    if let Some(from) = from {
                        add(&named.orig, units.exported(*from, export_name(&named.orig)), Access::Use);
                    }
                    if let Some(own) = &named.exported {
                        add(own, Some(Place::of(unit.source, own)), Access::Declaration);
                    }
                }
            }
            _ => {}
        }
    }
    out.append(&mut modules);
}
