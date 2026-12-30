//! The `fetch` that the server calls (014 FR-001, FR-005): the one of the object that `src/main.ts` exports by default.
//! When only the server has that object, nothing else calls the function, so all it does is of a request.

use std::collections::BTreeSet;

use rtc_swc::ast::{Decl, ExportDefaultExpr, Expr, ModuleDecl, ModuleItem, ObjectLit, Pat, Prop, PropOrSpread, Stmt};
use rtc_types::ir::SymbolId;
use rtc_types::{ANSWERS, APPLICATION, FUNCTIONS};

use crate::model::{Body, FunctionId, FunctionKind, Model, Node, key_name, peel};
use crate::uses::Uses;

/// The member of the application that the server calls.
pub const FETCH: &str = "fetch";
/// The module that calls it. The steps that it gives its functions to, such as the one of the traces, call them before the
/// answer of the request.
pub const SERVE: &str = "rt:web/serve.ts";
const DEFAULT: &str = "default";
/// The function of [`ANSWERS`] that gives the application with the server functions.
const WITH_FUNCTIONS: &str = "withFunctions";

/// A call of `fetch` with one target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Served {
    /// The function.
    pub function: FunctionId,
    /// The file that calls it.
    pub caller: usize,
}

/// The `fetch` that the server calls and, in a program with server functions (044), the one of the application that this
/// one calls. Each is there when nothing else reaches it.
#[must_use]
pub fn find(model: &Model<'_>) -> Vec<Served> {
    let caller = if model.program.functions.is_some() { ANSWERS } else { SERVE };
    of_functions(model).into_iter().chain(of_application(model, caller)).collect()
}

/// The module called `name` of a program.
pub(crate) fn file_of(model: &Model<'_>, name: &str) -> Option<usize> {
    model.program.modules.iter().find(|module| module.name == name).map(|module| module.file)
}

/// The `fetch` between the server and the application, when only the module of the server functions asks for it.
fn of_functions(model: &Model<'_>) -> Option<Served> {
    model.program.functions.as_ref()?;
    let (caller, answers) = (file_of(model, SERVE)?, file_of(model, ANSWERS)?);
    let symbol = model.export(answers, WITH_FUNCTIONS)?;
    if uses_outside(model, symbol, file_of(model, FUNCTIONS)?) != 0 {
        return None;
    }
    let is_own = |id: &FunctionId| {
        let info = &model.functions[*id];
        info.node.file == answers && info.name == FETCH && info.class.is_none()
    };
    let function = (0..model.functions.len()).find(is_own)?;
    Some(Served { function, caller })
}

/// The `fetch` of the application, when it is a function of an object literal that nothing but `caller` reaches.
fn of_application(model: &Model<'_>, caller: &str) -> Option<Served> {
    let (main, application) = (model.program.application?, file_of(model, APPLICATION)?);
    let caller = file_of(model, caller)?;
    let Body::Module(ast) = model.functions[*model.modules.get(&main)?].body else { return None };
    let symbol = model.export(main, DEFAULT)?;
    let uses = uses_outside(model, symbol, application);
    let (literal, own_uses) = match ast.body.iter().find_map(default_value) {
        Some(Expr::Object(literal)) => (literal, 0),
        value => {
            let mut declared = ast.body.iter().filter_map(|item| literal_of(model, main, item, symbol));
            let literal = declared.next().filter(|_| model.is_literal_object(symbol))?;
            // `export default app` names it once more.
            (literal, usize::from(value.is_some()))
        }
    };
    if uses != own_uses {
        return None;
    }
    let is_whole = model.program.symbols.iter().any(|symbol| symbol.namespace == Some(main));
    let functions = functions_of(model, main, literal)?;
    let [(_, function)] = functions.iter().filter(|(name, _)| name == FETCH).collect::<Vec<_>>()[..] else {
        return None;
    };
    let methods: BTreeSet<FunctionId> = functions.iter().map(|(_, function)| *function).collect();
    (!is_whole && !gives_itself(model, &methods)).then_some(Served { function: *function, caller })
}

/// The value of `export default`, when `item` is one of an expression.
fn default_value(item: &ModuleItem) -> Option<&Expr> {
    match item {
        ModuleItem::ModuleDecl(ModuleDecl::ExportDefaultExpr(ExportDefaultExpr { expr, .. })) => Some(peel(expr)),
        _ => None,
    }
}

/// The object literal that `item`, of the module `file`, declares `symbol` with.
fn literal_of<'p>(model: &Model<'_>, file: usize, item: &'p ModuleItem, symbol: SymbolId) -> Option<&'p ObjectLit> {
    let decl = match item {
        ModuleItem::Stmt(Stmt::Decl(decl)) => decl,
        ModuleItem::ModuleDecl(ModuleDecl::ExportDecl(export)) => &export.decl,
        ModuleItem::ModuleDecl(_) | ModuleItem::Stmt(_) => return None,
    };
    let Decl::Var(var) = decl else { return None };
    var.decls.iter().find_map(|declarator| {
        let Pat::Ident(name) = &declarator.name else { return None };
        let Expr::Object(literal) = peel(declarator.init.as_deref()?) else { return None };
        (model.declared(file, name) == Some(symbol)).then_some(literal)
    })
}

/// How many times the program names `symbol` out of the module `application`.
fn uses_outside(model: &Model<'_>, symbol: SymbolId, application: usize) -> usize {
    let named = |uses: &Uses<'_>| uses.names.iter().filter(|(name, _)| model.resolve(*name) == symbol).count();
    let functions = model.functions.iter().zip(&model.uses).filter(|(info, _)| info.node.file != application);
    functions.map(|(_, uses)| named(uses)).chain(model.binding_uses.values().map(named)).sum()
}

/// The functions that `literal` holds, by name; none when it takes the members of another object or has accessors.
fn functions_of(model: &Model<'_>, file: usize, literal: &ObjectLit) -> Option<Vec<(String, FunctionId)>> {
    let mut functions = Vec::new();
    for prop in &literal.props {
        let PropOrSpread::Prop(prop) = prop else { return None };
        let (key, span) = match prop.as_ref() {
            Prop::Method(method) => (&method.key, method.function.span),
            Prop::KeyValue(held) => match peel(&held.value) {
                Expr::Arrow(arrow) => (&held.key, arrow.span),
                Expr::Fn(function) => (&held.key, function.function.span),
                _ => continue,
            },
            Prop::Shorthand(_) => continue,
            Prop::Assign(_) | Prop::Getter(_) | Prop::Setter(_) => return None,
        };
        functions.push((key_name(model, file, key)?, model.function_at(Node::new(file, span))?));
    }
    Some(functions)
}

/// Whether one of `methods`, the functions of an object, uses it as `this`, so that others may get it.
fn gives_itself(model: &Model<'_>, methods: &BTreeSet<FunctionId>) -> bool {
    let is_of_method = |function: FunctionId| {
        // Only an arrow has the `this` of what is around it.
        let outer = |id: &FunctionId| {
            let info = &model.functions[*id];
            info.parent.filter(|_| info.kind == FunctionKind::Arrow)
        };
        std::iter::successors(Some(function), outer).any(|id| methods.contains(&id))
    };
    (0..model.functions.len()).any(|id| model.uses[id].uses_this && is_of_method(id))
}
