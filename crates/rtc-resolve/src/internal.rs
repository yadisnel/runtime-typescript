//! The exports marked `@internal` (059 FR-012), which only the modules of their package use: `module::internal`. The
//! mark goes with the export through the modules that export it again.

use std::collections::{BTreeMap, HashSet};

use rtc_swc::ast::{
    Decl, ExportSpecifier, Expr, IdentName, ImportSpecifier, JSXElement, JSXElementName, JSXObject, MemberProp, Module,
    ModuleDecl, ModuleItem, Pat, Stmt, TsEntityName, TsImportType, TsModuleName, TsType,
};
use rtc_swc::common::{Span, Spanned as _};
use rtc_syntax::docs::has_tag;
use rtc_syntax::walk::{Visit, type_args, walk_expr, walk_jsx, walk_module, walk_type};

use crate::codes;
use crate::graph::{Graph, GraphDiagnostic, GraphModule, local_imports, offset};
use crate::rules::Root;
use crate::tdz::name;

/// The tag of the documentation.
const TAG: &str = "@internal";

/// What a module exports.
#[derive(Default)]
struct Exports {
    /// Its own names, and whether each has the mark.
    own: BTreeMap<String, bool>,
    /// Those of other modules: where the specifier of the import starts, the name there, and whether it has the mark here.
    through: BTreeMap<String, (u32, Option<String>, bool)>,
    /// The specifiers of `export * from`.
    all: Vec<u32>,
}

/// What a name of a module is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Found {
    /// The module does not export it.
    Nothing,
    /// Everybody may use it.
    Public,
    /// It has the mark, in this module.
    Internal(usize),
}

/// A name that a module takes from another one.
struct Use {
    /// Where the specifier of the import starts.
    import: u32,
    name: String,
    span: Span,
}

/// The names that a declaration binds.
fn names_of(decl: &Decl) -> Vec<String> {
    let text = |ident: &rtc_swc::ast::Ident| ident.sym.to_string();
    match decl {
        Decl::Class(one) => vec![text(&one.ident)],
        Decl::Fn(one) => vec![text(&one.ident)],
        Decl::TsInterface(one) => vec![text(&one.id)],
        Decl::TsTypeAlias(one) => vec![text(&one.id)],
        Decl::TsEnum(one) => vec![text(&one.id)],
        Decl::TsModule(one) => match &one.id {
            TsModuleName::Ident(ident) => vec![text(ident)],
            TsModuleName::Str(_) => Vec::new(),
        },
        Decl::Var(all) => {
            let name = |pat: &Pat| if let Pat::Ident(ident) = pat { Some(text(&ident.id)) } else { None };
            all.decls.iter().filter_map(|one| name(&one.name)).collect()
        }
        Decl::Using(_) => Vec::new(),
    }
}

/// The names that a module imports: the literal of the import and the name there; none for a whole namespace.
type Imported = BTreeMap<String, (u32, Option<String>)>;

impl Exports {
    fn of(module: &GraphModule) -> Self {
        let mut out = Self::default();
        let Some(program) = &module.program else { return out };
        let is_marked = |span: Span| has_tag(module.text(), offset(span.lo), TAG);
        let mut locals: BTreeMap<String, bool> = BTreeMap::new();
        for item in &program.body {
            let (decl, span) = match item {
                ModuleItem::Stmt(Stmt::Decl(decl)) => (decl, decl.span()),
                ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => (&export.decl, export.span),
                _ => continue,
            };
            for name in names_of(decl) {
                // One of the overloads of a function has the mark for all.
                *locals.entry(name.clone()).or_default() |= is_marked(span);
                if matches!(item, ModuleItem::ModuleDecl(_)) {
                    *out.own.entry(name).or_default() |= is_marked(span);
                }
            }
        }
        let imported = local_imports(program);
        for item in &program.body {
            let ModuleItem::ModuleDecl(decl) = item else { continue };
            match decl {
                ModuleDecl::ExportAll(all) => out.all.push(offset(all.src.span.lo)),
                ModuleDecl::ExportDefaultDecl(one) => {
                    out.own.insert("default".to_owned(), is_marked(one.span));
                }
                ModuleDecl::ExportDefaultExpr(one) => {
                    out.own.insert("default".to_owned(), is_marked(one.span));
                }
                ModuleDecl::ExportNamed(named) => {
                    let from = named.src.as_ref().map(|src| offset(src.span.lo));
                    for spec in &named.specifiers {
                        let marked = is_marked(named.span) || is_marked(spec.span());
                        out.specifier(spec, from, marked, (&locals, &imported));
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// Adds a name of `export { … }`, with the import it comes from when it has one.
    fn specifier(
        &mut self,
        spec: &ExportSpecifier,
        from: Option<u32>,
        marked: bool,
        (locals, imported): (&BTreeMap<String, bool>, &Imported),
    ) {
        match (spec, from) {
            (ExportSpecifier::Named(spec), from) => {
                let orig = name(&spec.orig);
                let exported = spec.exported.as_ref().map_or_else(|| orig.clone(), name);
                let through = from.map(|from| (from, Some(orig.clone()))).or_else(|| imported.get(&orig).cloned());
                if let Some((from, there)) = through {
                    self.through.insert(exported, (from, there, marked));
                } else {
                    let is_marked = marked || locals.get(&orig).copied().unwrap_or(false);
                    self.own.insert(exported, is_marked);
                }
            }
            (ExportSpecifier::Namespace(spec), Some(from)) => {
                self.through.insert(name(&spec.name), (from, None, marked));
            }
            _ => {}
        }
    }
}

/// Where the mark of a name is, through the modules that export it again.
fn find(graph: &Graph, exports: &[Exports], id: usize, name: &str, seen: &mut HashSet<usize>) -> Found {
    if !seen.insert(id) {
        return Found::Nothing;
    }
    let (module, own) = (&graph.modules[id], &exports[id]);
    if let Some(marked) = own.own.get(name) {
        return if *marked { Found::Internal(id) } else { Found::Public };
    }
    if let Some((from, there, marked)) = own.through.get(name) {
        if *marked {
            return Found::Internal(id);
        }
        // The names of a namespace that is exported whole are not followed.
        let next = module.target_at(*from).zip(there.as_ref());
        return next.map_or(Found::Public, |(target, there)| find(graph, exports, target, there, seen));
    }
    if name == "default" {
        return Found::Nothing;
    }
    let mut all = own.all.iter().filter_map(|from| module.target_at(*from));
    all.find_map(|target| Some(find(graph, exports, target, name, seen)).filter(|found| *found != Found::Nothing))
        .unwrap_or(Found::Nothing)
}

/// The names read through a namespace: `catalog.hidden`, in values, in types and in JSX.
struct Members<'n> {
    /// The namespaces of the module, with their imports.
    namespaces: &'n BTreeMap<String, u32>,
    uses: Vec<Use>,
}

impl Members<'_> {
    fn add(&mut self, namespace: &str, member: &IdentName) {
        if let Some(import) = self.namespaces.get(namespace) {
            self.uses.push(Use { import: *import, name: member.sym.to_string(), span: member.span });
        }
    }

    fn entity(&mut self, entity: &TsEntityName) {
        if let TsEntityName::TsQualifiedName(pair) = entity {
            match &pair.left {
                TsEntityName::Ident(left) => self.add(&left.sym, &pair.right),
                left @ TsEntityName::TsQualifiedName(_) => self.entity(left),
            }
        }
    }
}

/// The first name of `a.b.c`.
fn first(entity: &TsEntityName) -> (String, Span) {
    match entity {
        TsEntityName::Ident(ident) => (ident.sym.to_string(), ident.span),
        TsEntityName::TsQualifiedName(pair) => first(&pair.left),
    }
}

impl<'a> Visit<'a> for Members<'_> {
    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Member(member) = expr
            && let (Expr::Ident(namespace), MemberProp::Ident(name)) = (&*member.obj, &member.prop)
        {
            self.add(&namespace.sym, name);
        }
        walk_expr(self, expr);
    }

    fn ts_type(&mut self, ty: &'a TsType) {
        if let TsType::TsTypeRef(reference) = ty {
            self.entity(&reference.type_name);
        }
        walk_type(self, ty);
    }

    fn import_type(&mut self, import: &'a TsImportType) {
        if let Some((name, span)) = import.qualifier.as_ref().map(first) {
            self.uses.push(Use { import: offset(import.arg.span.lo), name, span });
        }
        type_args(self, import.type_args.as_deref());
    }

    fn jsx(&mut self, element: &'a JSXElement) {
        if let JSXElementName::JSXMemberExpr(member) = &element.opening.name
            && let JSXObject::Ident(namespace) = &member.obj
        {
            self.add(&namespace.sym, &member.prop);
        }
        walk_jsx(self, element);
    }
}

/// The names that a module takes from others.
fn uses(program: &Module) -> Vec<Use> {
    let mut uses = Vec::new();
    let mut namespaces = BTreeMap::new();
    for item in &program.body {
        match item {
            ModuleItem::ModuleDecl(ModuleDecl::Import(import)) => {
                let from = offset(import.src.span.lo);
                for spec in &import.specifiers {
                    let (name, span) = match spec {
                        ImportSpecifier::Named(spec) => {
                            (spec.imported.as_ref().map_or_else(|| spec.local.sym.to_string(), name), spec.span)
                        }
                        ImportSpecifier::Default(spec) => ("default".to_owned(), spec.span),
                        ImportSpecifier::Namespace(spec) => {
                            namespaces.insert(spec.local.sym.to_string(), from);
                            continue;
                        }
                    };
                    uses.push(Use { import: from, name, span });
                }
            }
            ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(named)) => {
                let Some(src) = &named.src else { continue };
                for spec in &named.specifiers {
                    if let ExportSpecifier::Named(spec) = spec {
                        uses.push(Use { import: offset(src.span.lo), name: name(&spec.orig), span: spec.span });
                    }
                }
            }
            _ => {}
        }
    }
    let mut members = Members { namespaces: &namespaces, uses };
    walk_module(&mut members, program);
    members.uses
}

/// The uses of the names marked `@internal` outside their package.
#[must_use]
pub fn internal(graph: &Graph) -> Vec<GraphDiagnostic> {
    // The programs without the mark, which are most, are not walked.
    if !graph.modules.iter().any(|module| module.text().contains(TAG)) {
        return Vec::new();
    }
    let exports: Vec<Exports> = graph.modules.iter().map(Exports::of).collect();
    let mut found = Vec::new();
    for (index, module) in graph.modules.iter().enumerate() {
        let Some(program) = &module.program else { continue };
        for one in uses(program) {
            let Some(target) = module.target_at(one.import) else { continue };
            let Found::Internal(owner) = find(graph, &exports, target, &one.name, &mut HashSet::new()) else {
                continue;
            };
            let root = &graph.modules[owner].root;
            if *root == module.root {
                continue;
            }
            let package = match root {
                Root::Project => "the project".to_owned(),
                Root::Std => "the standard library".to_owned(),
                Root::Dependency(name) => format!("`{name}`"),
            };
            found.push(GraphDiagnostic {
                code: codes::INTERNAL,
                message: format!("`{}` is marked `@internal`: only {package} uses it", one.name),
                module: module.path.clone(),
                index,
                start: offset(one.span.lo),
                end: offset(one.span.hi),
            });
        }
    }
    found
}
