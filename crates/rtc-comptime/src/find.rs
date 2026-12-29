//! The calls of `comptime` in a program (015 FR-001).

use rtc_analysis::model::{FunctionId, Model, Named, Node, peel};
use rtc_analysis::uses::{CallSite, Uses};
use rtc_swc::ast::{Decl, Expr, Pat};
use rtc_swc::common::Spanned;
use rtc_types::intern::{Type, TypeId};
use rtc_types::ir::SymbolId;
use rtc_types::walk::{Visit, walk_decl, walk_module};

/// The global that evaluates a closure during the build.
const COMPTIME: &str = "comptime";

/// A call of `comptime`.
#[derive(Clone, Debug)]
pub struct Site<'p> {
    /// The call.
    pub node: Node,
    /// What it is given; none in a call without arguments, which the checker refuses.
    pub argument: Option<&'p Expr>,
    /// The function it is given, when the program says which one it is.
    pub function: Option<FunctionId>,
    /// The type of its result.
    pub result: Option<TypeId>,
    /// The constant that holds its result.
    pub constant: Option<SymbolId>,
}

/// The variables of a module that are declared with a value, each with the place of the value.
struct Declared<'m, 'p> {
    model: &'m Model<'p>,
    file: usize,
    found: Vec<(Node, SymbolId)>,
}

impl<'a> Visit<'a> for Declared<'_, '_> {
    fn decl(&mut self, decl: &'a Decl) {
        if let Decl::Var(variables) = decl {
            for variable in &variables.decls {
                if let (Pat::Ident(name), Some(value)) = (&variable.name, &variable.init)
                    && let Some(symbol) = self.model.declared(self.file, &name.id)
                {
                    self.found.push((Node::new(self.file, peel(value).span()), symbol));
                }
            }
        }
        walk_decl(self, decl);
    }
}

/// The variables that hold a value for ever, each with the place of the value.
fn constants(model: &Model<'_>) -> Vec<(Node, SymbolId)> {
    let mut found = Vec::new();
    for module in &model.program.modules {
        let mut declared = Declared { model, file: module.file, found: Vec::new() };
        walk_module(&mut declared, &module.ast);
        found.extend(declared.found);
    }
    found.retain(|(_, symbol)| !model.is_assigned(*symbol));
    found
}

/// Whether `call`, a call in `file`, is of the global `comptime`.
fn is_comptime(model: &Model<'_>, call: &CallSite<'_>) -> bool {
    let named = call.callee().and_then(|callee| model.named(call.node.file, callee));
    matches!(named, Some(Named::Native(name)) if name == COMPTIME)
}

/// The function that `expr`, an expression of `file`, always is.
fn function_of(model: &Model<'_>, file: usize, expr: &Expr) -> Option<FunctionId> {
    match peel(expr) {
        Expr::Arrow(arrow) => model.function_at(Node::new(file, arrow.span)),
        Expr::Fn(function) => model.function_at(Node::new(file, function.function.span)),
        other => match model.named(file, other)? {
            Named::Function(function) => Some(function),
            _ => None,
        },
    }
}

/// The calls of `comptime`, in the order of the files and of their places.
#[must_use]
pub fn find<'p>(model: &Model<'p>) -> Vec<Site<'p>> {
    let constants = constants(model);
    let site = |call: &CallSite<'p>| {
        let argument = call.arguments().first().copied();
        let given = argument.and_then(|argument| model.program.type_of(call.node.file, argument));
        Site {
            node: call.node,
            argument,
            function: argument.and_then(|argument| function_of(model, call.node.file, argument)),
            result: given.and_then(|given| returned(model, given)),
            constant: constants.iter().find(|(node, _)| *node == call.node).map(|(_, symbol)| *symbol),
        }
    };
    let calls = |uses: &Uses<'p>| uses.calls.iter().filter(|call| is_comptime(model, call)).map(site).collect();
    let all: Vec<Vec<Site<'p>>> = model.uses.iter().chain(model.binding_uses.values()).map(calls).collect();
    let mut found: Vec<Site<'p>> = all.into_iter().flatten().collect();
    found.sort_by_key(|site| site.node);
    found.dedup_by_key(|site| site.node);
    found
}

/// What a function of the type `ty` returns.
fn returned(model: &Model<'_>, ty: TypeId) -> Option<TypeId> {
    match model.program.types.get(ty) {
        Type::Object { calls, .. } => calls.first().map(|call| call.ret),
        _ => None,
    }
}
