//! The islands of a program: the exports that `island` of `rt:ui` makes. [`mark`] gives each call a last
//! argument, before the types are checked; [`found`] reads them after; and [`place`] writes there where the browser finds
//! the code of each one.

use rtc_swc::ast::{
    CallExpr, Callee, Decl, ExportSpecifier, Expr, ExprOrSpread, ImportSpecifier, Lit, Module, ModuleDecl,
    ModuleExportName, ModuleItem, NamedExport, Pat, Prop, PropName, PropOrSpread, Stmt, Str,
};
use rtc_swc::common::{BytePos, Span, SyntaxContext};
use rtc_types::intern::{Interner, Type, TypeId};
use rtc_types::ir::Program;

use crate::tree;

/// The module with `island`, and its name there.
const UI: &str = "rt:ui";
const ISLAND: &str = "island";
const DEFAULT: &str = "default";
/// What goes to another page, or changes the one that is on the screen, as an action may.
const NAVIGATION: [&str; 5] = ["Link", "navigate", "useRouter", "useAction", "useActionState"];
/// The module with the routes of the program, and its constant with the address of what follows the links.
const ROUTES: &str = "rt:ui/routes.ts";
const ROUTER: &str = "ROUTER";
/// The module with the source maps of the modules of the browser, and its constant.
const MAPS: &str = "rt:trace/module_maps.ts";
const MODULE_MAPS: &str = "MODULE_MAPS";
/// The option with the strategy of an island, and the one that loads its code with the page, which is the usual one.
const LOAD: &str = "load";
const WITH_PAGE: &str = "load";
/// The one of an island that only the server writes.
const NEVER: &str = "never";
/// How many arguments a program gives at most: the component and the options.
const GIVEN: usize = 2;

/// An island.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Island {
    /// The file of the program that has it.
    pub file: usize,
    /// The name of its export; none when it is not one, so the browser cannot ask for it.
    pub export: Option<String>,
    /// The place of the call.
    pub span: Span,
    /// The type of its props.
    pub props: Option<TypeId>,
    /// Whether its code loads with the page.
    pub loads_with_page: bool,
}

/// Gives each call of `island` in `module` the argument that says where its code is.
pub fn mark(module: &mut Module) {
    let Some(name) = imported(module) else { return };
    each(module, &name, &mut |call, _| {
        // Each node has a place of its own: those of the end of the call are of no other.
        let end = call.span.hi.0;
        let at = |back: u32| Span { lo: BytePos(end - back), hi: BytePos(end) };
        if call.args.len() > GIVEN {
            return;
        }
        if call.args.len() + 1 == GIVEN {
            let nothing = rtc_swc::ast::Ident { span: at(1), ..tree::ident("undefined") };
            call.args.push(argument(Expr::Ident(nothing)));
        }
        call.args.push(argument(Expr::Lit(Lit::Str(Str { span: at(1), ..tree::string("") }))));
    });
}

/// Whether a module of `program` that is not of the library imports a link, or what needs the client router.
#[must_use]
pub fn has_links(program: &Program) -> bool {
    let is_own = |name: &str| !name.starts_with("rt:");
    program
        .modules
        .iter()
        .filter(|module| is_own(&module.name))
        .any(|module| NAVIGATION.iter().any(|name| imported_as(&module.ast, name).is_some()))
}

/// Writes in the module `rt:ui/routes` that the module at `address` follows the links.
pub fn follow(program: &mut Program, address: &str) {
    write_constant(program, (ROUTES, ROUTER), address);
}

/// Gives a program that hears of the errors of its pages the source maps that `text` makes.
pub fn keep_maps(program: &mut Program, text: impl FnOnce(&Program) -> String) {
    if program.modules.iter().any(|module| module.name == MAPS) {
        let text = text(program);
        write_constant(program, (MAPS, MODULE_MAPS), &text);
    }
}

/// Gives the text `value` to the constant `name` that the module `of` exports.
fn write_constant(program: &mut Program, (of, name): (&str, &str), value: &str) {
    let Some(module) = program.modules.iter_mut().find(|module| module.name == of) else { return };
    for item in &mut module.ast.body {
        let ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) = item else { continue };
        let Decl::Var(var) = &mut export.decl else { continue };
        for declarator in &mut var.decls {
            if let (Pat::Ident(declared), Some(Expr::Lit(Lit::Str(text)))) =
                (&declarator.name, declarator.init.as_deref_mut())
                && *declared.id.sym == *name
            {
                text.value = value.into();
            }
        }
    }
}

/// The islands of `program`.
#[must_use]
pub fn found(program: &Program, types: &mut Interner) -> Vec<Island> {
    let mut out = Vec::new();
    for module in &program.modules {
        let Some(name) = imported(&module.ast) else { continue };
        let mut ast = module.ast.clone();
        each(&mut ast, &name, &mut |call, export| {
            let props = call.args.first().and_then(|component| program.type_of(module.file, &component.expr));
            let props = props.and_then(|ty| props_of(types, ty));
            let (export, loads_with_page) = (export.map(str::to_owned), is_with_page(call));
            out.push(Island { file: module.file, export, span: call.span, props, loads_with_page });
        });
    }
    out
}

/// Whether the values that `module` exports are all islands that the browser runs, so that a page has nothing of it but
/// them.
#[must_use]
pub fn has_only_islands(module: &Module) -> bool {
    let Some(name) = imported(module) else { return false };
    let mut islands = Vec::new();
    each(&mut module.clone(), &name, &mut |call, export| {
        islands.extend(export.filter(|_| runs(call)).map(str::to_owned));
    });
    let is_island = |export: &str| islands.iter().any(|island| island == export);
    let is_right = |item: &ModuleItem| {
        let ModuleItem::ModuleDecl(decl) = item else { return true };
        match decl {
            ModuleDecl::Import(_) => true,
            ModuleDecl::ExportDecl(export) if crate::emit::declares_only_type(&export.decl) => {
                !matches!(export.decl, Decl::TsEnum(_))
            }
            ModuleDecl::ExportDecl(export) => {
                let mut declared = Vec::new();
                crate::names::of_decl(&export.decl, &mut declared);
                declared.iter().all(|name| is_island(&name.sym))
            }
            ModuleDecl::ExportDefaultExpr(_) => is_island(DEFAULT),
            ModuleDecl::ExportNamed(export) => {
                export.type_only || export.src.is_none() && exports_of(export).all(|(_, name)| is_island(&name))
            }
            ModuleDecl::ExportAll(export) => export.type_only,
            _ => false,
        }
    };
    !islands.is_empty() && module.body.iter().all(is_right)
}

/// Whether the options of the island that `call` makes load its code sometime. Those that are not written there may say
/// that it never does.
fn runs(call: &CallExpr) -> bool {
    is_with_page(call) || {
        let Some(Expr::Object(object)) = call.args.get(1).map(|options| options.expr.as_ref()) else { return false };
        object.props.iter().any(|option| {
            let PropOrSpread::Prop(option) = option else { return false };
            let Prop::KeyValue(pair) = option.as_ref() else { return false };
            matches!(&pair.key, PropName::Ident(name) if &*name.sym == LOAD)
                && matches!(pair.value.as_ref(), Expr::Lit(Lit::Str(text)) if text.value.to_string_lossy() != NEVER)
        })
    }
}

/// Whether `module` imports what makes islands.
#[must_use]
pub fn has_island(module: &Module) -> bool {
    imported(module).is_some()
}

/// Whether `module` has an island whose code loads with the page.
#[must_use]
pub fn loads_with_page(module: &Module) -> bool {
    let Some(name) = imported(module) else { return false };
    let mut is_any = false;
    each(&mut module.clone(), &name, &mut |call, _| is_any |= is_with_page(call));
    is_any
}

/// Whether the options of the island that `call` makes load its code with the page. Those that are not written there may
/// say anything, so they do not.
fn is_with_page(call: &CallExpr) -> bool {
    let options = match call.args.get(1).map(|options| options.expr.as_ref()) {
        None => return true,
        Some(Expr::Ident(name)) => return &*name.sym == "undefined",
        Some(Expr::Object(object)) => &object.props,
        Some(_) => return false,
    };
    options.iter().all(|option| {
        let PropOrSpread::Prop(option) = option else { return false };
        match option.as_ref() {
            Prop::KeyValue(pair) if matches!(&pair.key, PropName::Ident(name) if &*name.sym == LOAD) => {
                matches!(pair.value.as_ref(), Expr::Lit(Lit::Str(text)) if text.value.to_string_lossy() == WITH_PAGE)
            }
            Prop::KeyValue(pair) => matches!(&pair.key, PropName::Ident(_)),
            Prop::Shorthand(name) => &*name.sym != LOAD,
            _ => false,
        }
    })
}

/// Writes in the call at `span` of `file` that the code of its island is at `place`.
pub fn place(program: &mut Program, file: usize, span: Span, place: &str) {
    let Some(module) = program.modules.iter_mut().find(|module| module.file == file) else { return };
    let Some(name) = imported(&module.ast) else { return };
    each(&mut module.ast, &name, &mut |call, _| {
        if call.span == span
            && let Some(Expr::Lit(Lit::Str(text))) = call.args.get_mut(GIVEN).map(|arg| arg.expr.as_mut())
        {
            text.value = place.into();
        }
    });
}

fn argument(expr: Expr) -> ExprOrSpread {
    ExprOrSpread { spread: None, expr: Box::new(expr) }
}

/// The type of the first parameter of a component.
fn props_of(types: &mut Interner, component: TypeId) -> Option<TypeId> {
    let component = types.expand(component);
    let Type::Object { calls, .. } = types.get(component) else { return None };
    calls.first()?.params.first().map(|param| param.ty)
}

/// The name that `island` has in `module`.
fn imported(module: &Module) -> Option<String> {
    imported_as(module, ISLAND)
}

/// The name that the export `wanted` of `rt:ui` has in `module`.
fn imported_as(module: &Module, wanted: &str) -> Option<String> {
    let imports = module.body.iter().filter_map(|item| match item {
        ModuleItem::ModuleDecl(ModuleDecl::Import(import)) if import.src.value.to_string_lossy() == UI => Some(import),
        _ => None,
    });
    imports.flat_map(|import| &import.specifiers).find_map(|specifier| {
        let ImportSpecifier::Named(named) = specifier else { return None };
        let is_it = match &named.imported {
            None => &*named.local.sym == wanted,
            Some(ModuleExportName::Ident(name)) => &*name.sym == wanted,
            Some(ModuleExportName::Str(_)) => false,
        };
        is_it.then(|| named.local.sym.to_string())
    })
}

/// Gives `f` each call of `name` that is the value of a variable of the top level or of the default export, with the name
/// of its export.
fn each(module: &mut Module, name: &str, f: &mut dyn FnMut(&mut CallExpr, Option<&str>)) {
    let exports = exports(module);
    for item in &mut module.body {
        let (decl, is_exported) = match item {
            ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => (&mut export.decl, true),
            ModuleItem::Stmt(Stmt::Decl(decl)) => (decl, false),
            ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultExpr(export)) => {
                if let Some(call) = call_of(&mut export.expr, name) {
                    f(call, Some(DEFAULT));
                }
                continue;
            }
            _ => continue,
        };
        let Decl::Var(var) = decl else { continue };
        for declarator in &mut var.decls {
            let Pat::Ident(variable) = &declarator.name else { continue };
            let own = variable.id.sym.to_string();
            let export = exports.iter().find(|(local, _)| *local == own).map(|(_, export)| export.as_str());
            let export = if is_exported { Some(own.as_str()) } else { export };
            if let Some(call) = declarator.init.as_mut().and_then(|init| call_of(init, name)) {
                f(call, export);
            }
        }
    }
}

/// The names that `export { local as name }` and `export default local` give to the variables of `module`.
fn exports(module: &Module) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for item in &module.body {
        match item {
            ModuleItem::ModuleDecl(ModuleDecl::ExportNamed(export)) if export.src.is_none() => {
                out.extend(exports_of(export));
            }
            ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultExpr(export)) => {
                if let Expr::Ident(local) = export.expr.as_ref() {
                    out.push((local.sym.to_string(), DEFAULT.to_owned()));
                }
            }
            _ => {}
        }
    }
    out
}

/// The local names and those of the exports of `export { local as name }`, without the types.
fn exports_of(export: &NamedExport) -> impl Iterator<Item = (String, String)> {
    export.specifiers.iter().filter_map(|specifier| {
        let ExportSpecifier::Named(named) = specifier else { return None };
        let ModuleExportName::Ident(local) = named.orig.clone() else { return None };
        let name = match &named.exported {
            Some(ModuleExportName::Ident(name)) => name.sym.to_string(),
            Some(ModuleExportName::Str(text)) => text.value.to_string_lossy().into_owned(),
            None => local.sym.to_string(),
        };
        (!named.is_type_only).then(|| (local.sym.to_string(), name))
    })
}

fn call_of<'e>(expr: &'e mut Expr, name: &str) -> Option<&'e mut CallExpr> {
    let Expr::Call(call) = expr else { return None };
    let is_it = matches!(&call.callee, Callee::Expr(callee) if matches!(callee.as_ref(), Expr::Ident(of) if &*of.sym == name && of.ctxt == SyntaxContext::default()));
    is_it.then_some(call)
}
