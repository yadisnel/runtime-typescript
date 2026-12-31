//! The functions that the bindings of a module hold: a module declares `let made: (…) => T` and a block of a
//! class gives it a function that reaches the private members, so that the others of the module may call it.

use std::collections::BTreeMap;

use rtc_swc::ast::{AssignOp, AssignTarget, Decl, Expr, Ident, Pat, SimpleAssignTarget, VarDeclarator};
use rtc_types::ir::SymbolId;
use rtc_types::walk::{Visit, walk_decl, walk_expr, walk_module};

use crate::model::{Body, FunctionId, Model, Named, Node, peel};
use crate::reach::Reach;
use crate::uses::NameUse;

/// The functions of the program that `reach` runs which each module binding may hold: none when the code that gives them
/// never runs. A binding that gets any other value is not here.
pub(crate) fn find(model: &Model<'_>, reach: &Reach) -> BTreeMap<SymbolId, Vec<FunctionId>> {
    let mut found = Found { model, file: 0, declared: BTreeMap::new(), given: BTreeMap::new() };
    for info in &model.functions {
        if let Body::Module(module) = info.body {
            found.file = info.node.file;
            walk_module(&mut found, module);
        }
    }
    let written = written(model);
    let Found { declared, mut given, .. } = found;
    let known = declared.into_iter().filter(|(symbol, is_known)| *is_known && model.is_global(*symbol));
    let functions = known.filter_map(|(symbol, _)| {
        let given = given.remove(&symbol)?;
        // Any other way to write to it is one more than the assignments of a function.
        let (count, mut ids) = (written.get(&symbol).copied().unwrap_or_default(), given.functions);
        let is_known = count == given.assignments && !ids.is_empty();
        ids.retain(|id| reach.functions.contains(id));
        is_known.then_some((symbol, ids))
    });
    functions.collect()
}

/// How many times the program writes to each binding, its declaration apart.
fn written(model: &Model<'_>) -> BTreeMap<SymbolId, usize> {
    let mut out = BTreeMap::new();
    for uses in model.uses.iter().chain(model.binding_uses.values()) {
        for (symbol, _) in uses.names.iter().filter(|(_, how)| *how == NameUse::Written) {
            *out.entry(model.resolve(*symbol)).or_default() += 1;
        }
    }
    out
}

/// The functions that a binding gets.
#[derive(Default)]
struct Given {
    functions: Vec<FunctionId>,
    /// How many assignments give them.
    assignments: usize,
}

struct Found<'m, 'p> {
    model: &'m Model<'p>,
    file: usize,
    /// Whether the declaration of each binding gives it nothing but a function.
    declared: BTreeMap<SymbolId, bool>,
    given: BTreeMap<SymbolId, Given>,
}

impl Found<'_, '_> {
    /// The function that `value` is.
    fn function_in(&self, value: &Expr) -> Option<FunctionId> {
        match peel(value) {
            Expr::Arrow(arrow) => self.model.function_at(Node::new(self.file, arrow.span)),
            Expr::Fn(function) => self.model.function_at(Node::new(self.file, function.function.span)),
            Expr::Ident(_) => match self.model.named(self.file, value)? {
                Named::Function(id) => Some(id),
                _ => None,
            },
            _ => None,
        }
    }

    fn declarator(&mut self, declarator: &VarDeclarator) {
        let Pat::Ident(name) = &declarator.name else { return };
        let Some(symbol) = self.model.declared(self.file, name) else { return };
        let function = declarator.init.as_deref().map(|value| self.function_in(value));
        self.declared.insert(symbol, function != Some(None));
        self.given.entry(symbol).or_default().functions.extend(function.flatten());
    }

    fn assigned(&mut self, name: &Ident, value: &Expr) {
        let Some(function) = self.function_in(value) else { return };
        let Some(symbol) = self.model.program.symbol_of(self.file, name) else { return };
        let given = self.given.entry(self.model.resolve(symbol)).or_default();
        given.functions.push(function);
        given.assignments += 1;
    }
}

impl<'a> Visit<'a> for Found<'_, '_> {
    fn decl(&mut self, decl: &'a Decl) {
        if let Decl::Var(var) = decl
            && !var.declare
        {
            var.decls.iter().for_each(|declarator| self.declarator(declarator));
        }
        walk_decl(self, decl);
    }

    fn expr(&mut self, expr: &'a Expr) {
        if let Expr::Assign(assign) = expr
            && assign.op == AssignOp::Assign
            && let AssignTarget::Simple(SimpleAssignTarget::Ident(name)) = &assign.left
        {
            self.assigned(&name.id, &assign.right);
        }
        walk_expr(self, expr);
    }
}
