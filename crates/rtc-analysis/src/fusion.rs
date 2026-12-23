//! The chains of `map` and `filter` over an array that run as one loop (019 FR-012, `contracts/inlining.md`): `xs.map(f)
//! .filter(g)` makes no array between the two. Every function of the chain runs for one element before the next, so a
//! chain is one loop only when nothing can tell the difference.

use std::collections::{BTreeMap, BTreeSet};

use rtc_swc::ast::{
    BinaryOp, CallExpr, Callee, Decl, Expr, Lit, MemberProp, Pat, Prop, PropName, PropOrSpread, Stmt, UnaryOp,
};
use rtc_types::intern::Type;

use crate::devirt::{Target, Targets};
use crate::inline::Inlining;
use crate::model::{Body, FunctionId, FunctionKind, Model, Node, Param, peel};
use crate::purity::{Purities, Purity};
use crate::reach::Reach;
use crate::uses::CallForm;

/// How many calls each chain has, by the node of its last call.
pub type Chains = BTreeMap<Node, usize>;

/// The most parameters that a function of a chain has: the third one is the array that is not made.
const MAX_PARAMS: usize = 2;

/// Whether a call of `name`, a function of the language core, may be part of a chain.
#[must_use]
pub fn is_link(name: &str) -> bool {
    matches!(name, "map" | "filter")
}

/// The chains of the functions `reach` found.
#[must_use]
pub fn chains(
    model: &Model<'_>,
    reach: &Reach,
    (targets, inlining): (&Targets, &Inlining),
    (purity, writers): (&Purities, &BTreeSet<FunctionId>),
) -> Chains {
    let finder = Finder { model, targets, inlining, purity, writers };
    let calls = reach.functions.iter().flat_map(|id| &model.uses[*id].calls);
    let found = calls.filter_map(|call| match call.form {
        CallForm::Call(written) => Some((call.node, finder.length(call.node, written))),
        _ => None,
    });
    found.filter(|(_, length)| *length > 1).collect()
}

struct Finder<'f, 'p> {
    model: &'f Model<'p>,
    targets: &'f Targets,
    inlining: &'f Inlining,
    purity: &'f Purities,
    /// The functions that write to an object they are given.
    writers: &'f BTreeSet<FunctionId>,
}

impl Finder<'_, '_> {
    /// How many calls the chain that ends in `last` has.
    fn length(&self, last: Node, call: &CallExpr) -> usize {
        let (mut length, mut may_stop) = (0, false);
        let (mut node, mut call) = (last, call);
        while let Some(function) = self.function_of(node, call) {
            if !self.is_calm(function) {
                // Two that may throw would throw in another order.
                if may_stop {
                    break;
                }
                may_stop = true;
            }
            length += 1;
            let Expr::Call(before) = peel(&call.args[0].expr) else { break };
            (node, call) = (Node::new(node.file, before.span), before);
        }
        length
    }

    /// The function written as the argument of `call`, when it is a call of `map` or `filter` that a chain may have.
    fn function_of(&self, node: Node, call: &CallExpr) -> Option<FunctionId> {
        let Target::Direct(called) = self.targets.calls.get(&node)?.target else { return None };
        if !is_link(self.model.core_member(called)?) || !matches!(call.callee, Callee::Expr(_)) {
            return None;
        }
        let [list, function] = &call.args[..] else { return None };
        if list.spread.is_some() || function.spread.is_some() {
            return None;
        }
        let span = match peel(&function.expr) {
            Expr::Arrow(arrow) => arrow.span,
            Expr::Fn(written) => written.function.span,
            _ => return None,
        };
        let id = self.model.function_at(Node::new(node.file, span))?;
        let is_inlined = self.inlining.get(&Node::new(node.file, span)).is_some_and(|decision| decision.inline);
        let is_effectless =
            !self.writers.contains(&id) && self.purity.get(&id).is_some_and(|purity| *purity != Purity::Impure);
        let info = &self.model.functions[id];
        let has_rest = info.params.iter().any(|param| matches!(param, Param::Pattern(Pat::Rest(_))));
        (is_inlined && is_effectless && !has_rest && info.params.len() <= MAX_PARAMS).then_some(id)
    }

    /// Whether `function` always ends and never throws, as far as its code shows.
    fn is_calm(&self, function: FunctionId) -> bool {
        let info = &self.model.functions[function];
        let calm = Calm { model: self.model, file: info.node.file };
        let has_plain_params = info.params.iter().all(|param| matches!(param, Param::Pattern(Pat::Ident(_))));
        has_plain_params
            && match info.body {
                Body::Expr(expr) => calm.expr(expr),
                Body::Block(stmts) => stmts.iter().all(|stmt| calm.stmt(stmt)),
                Body::Module(_) | Body::Class(_) => false,
            }
    }
}

/// Reads code that may neither throw nor go on for ever.
struct Calm<'f, 'p> {
    model: &'f Model<'p>,
    file: usize,
}

impl Calm<'_, '_> {
    fn stmt(&self, stmt: &Stmt) -> bool {
        match stmt {
            Stmt::Return(found) => found.arg.as_ref().is_none_or(|arg| self.expr(arg)),
            Stmt::Expr(found) => self.expr(&found.expr),
            Stmt::Block(block) => block.stmts.iter().all(|stmt| self.stmt(stmt)),
            Stmt::If(found) => {
                self.expr(&found.test) && self.stmt(&found.cons) && found.alt.as_ref().is_none_or(|alt| self.stmt(alt))
            }
            Stmt::Decl(Decl::Var(found)) => found.decls.iter().all(|decl| {
                matches!(decl.name, Pat::Ident(_)) && decl.init.as_ref().is_none_or(|init| self.expr(init))
            }),
            Stmt::Empty(_) => true,
            _ => false,
        }
    }

    fn expr(&self, expr: &Expr) -> bool {
        match expr {
            Expr::Lit(lit) => !matches!(lit, Lit::Regex(_)),
            Expr::Ident(_) | Expr::This(_) => true,
            Expr::Paren(e) => self.expr(&e.expr),
            Expr::TsConstAssertion(e) => self.expr(&e.expr),
            Expr::TsSatisfies(e) => self.expr(&e.expr),
            Expr::Unary(e) => match e.op {
                UnaryOp::Bang | UnaryOp::TypeOf | UnaryOp::Void => self.expr(&e.arg),
                UnaryOp::Minus | UnaryOp::Plus | UnaryOp::Tilde => self.expr(&e.arg) && self.is_simple(&e.arg),
                UnaryOp::Delete => false,
            },
            Expr::Bin(e) => {
                let is_known = match e.op {
                    BinaryOp::In | BinaryOp::InstanceOf => false,
                    BinaryOp::EqEqEq
                    | BinaryOp::NotEqEq
                    | BinaryOp::LogicalAnd
                    | BinaryOp::LogicalOr
                    | BinaryOp::NullishCoalescing => true,
                    _ => self.is_simple(&e.left) && self.is_simple(&e.right),
                };
                is_known && self.expr(&e.left) && self.expr(&e.right)
            }
            Expr::Cond(e) => self.expr(&e.test) && self.expr(&e.cons) && self.expr(&e.alt),
            Expr::Tpl(e) => e.exprs.iter().all(|e| self.expr(e) && self.is_simple(e)),
            Expr::Member(e) => {
                let MemberProp::Ident(name) = &e.prop else { return false };
                self.expr(&e.obj) && !self.is_getter(&name.sym)
            }
            Expr::Array(e) => e
                .elems
                .iter()
                .all(|elem| elem.as_ref().is_some_and(|elem| elem.spread.is_none() && self.expr(&elem.expr))),
            Expr::Object(e) => e.props.iter().all(|prop| match prop {
                PropOrSpread::Prop(prop) => match prop.as_ref() {
                    Prop::Shorthand(_) => true,
                    Prop::KeyValue(prop) => !matches!(prop.key, PropName::Computed(_)) && self.expr(&prop.value),
                    _ => false,
                },
                PropOrSpread::Spread(_) => false,
            }),
            _ => false,
        }
    }

    /// Whether `expr` is a text, a number, a boolean, `null` or `undefined`: an operator runs no code on them and never
    /// throws, which it may do with a `bigint` or a symbol.
    fn is_simple(&self, expr: &Expr) -> bool {
        let program = self.model.program;
        let Some(ty) = program.type_of(self.file, expr) else { return false };
        program.types.members(ty).into_iter().all(|member| {
            matches!(
                program.types.get(member),
                Type::String
                    | Type::StringLiteral(_)
                    | Type::Template { .. }
                    | Type::Number
                    | Type::NumberLiteral(_)
                    | Type::Boolean
                    | Type::BooleanLiteral(_)
                    | Type::Null
                    | Type::Undefined
            )
        })
    }

    /// Whether some class has a getter of this name, whose code is not read here.
    fn is_getter(&self, name: &str) -> bool {
        let mut methods = self.model.classes.iter().flatten().flat_map(|class| &class.methods);
        methods.any(|method| method.kind == FunctionKind::Getter && method.name == name)
    }
}
