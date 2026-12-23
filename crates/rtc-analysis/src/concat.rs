//! Concatenation in loops (004 FR-016, 008 FR-012): a string that a loop only appends to is built in a buffer. No
//! intermediate string can escape when nothing in the loop reads the variable but the appends themselves.

use std::collections::{BTreeMap, BTreeSet};

use rtc_swc::ast::{AssignOp, AssignTarget, BinaryOp, Expr, Ident, SimpleAssignTarget, Stmt};
use rtc_types::intern::{Type, well_known};
use rtc_types::ir::SymbolId;
use rtc_types::walk::{Visit, walk_expr, walk_stmt};

use crate::model::{Model, Node, peel};
use crate::reach::Reach;

/// A loop that builds a string.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Buffer {
    /// The variable.
    pub variable: SymbolId,
    /// The expressions that make its strings, in order: the assignment in `s += x`, and `s + x` in `s = s + x`.
    pub appends: Vec<Node>,
}

/// The strings each loop builds, by the node of the loop; a variable is in the outermost loop that only appends to
/// it.
pub type Buffers = BTreeMap<Node, Vec<Buffer>>;

/// The buffers of the functions `reach` found.
#[must_use]
pub fn buffers(model: &Model<'_>, reach: &Reach) -> Buffers {
    let mut out = Buffers::new();
    for id in &reach.functions {
        let mut done: BTreeSet<SymbolId> = BTreeSet::new();
        // Outer loops come before the ones inside them.
        for looping in &model.uses[*id].loops {
            let mut scan = Scan { model, file: looping.node.file, appends: BTreeMap::new(), used: BTreeSet::new() };
            scan.looping(looping.stmt);
            let found: Vec<Buffer> = scan
                .appends
                .iter()
                .filter(|(symbol, _)| !scan.used.contains(symbol) && !done.contains(symbol))
                .filter(|(symbol, _)| model.owner(**symbol) == Some(*id) && !model.is_global(**symbol))
                .filter(|(symbol, _)| !is_captured(model, **symbol))
                .map(|(symbol, appends)| Buffer { variable: *symbol, appends: appends.clone() })
                .collect();
            done.extend(found.iter().map(|b| b.variable));
            if !found.is_empty() {
                out.insert(looping.node, found);
            }
        }
    }
    out
}

/// Whether a function other than its own uses `symbol`: it may run between two appends.
fn is_captured(model: &Model<'_>, symbol: SymbolId) -> bool {
    let owner = model.owner(symbol);
    let uses = model.uses.iter().enumerate().filter(|(id, _)| Some(*id) != owner);
    uses.into_iter().any(|(_, uses)| uses.names.iter().any(|(s, _)| *s == symbol))
}

struct Scan<'m, 'p> {
    model: &'m Model<'p>,
    file: usize,
    appends: BTreeMap<SymbolId, Vec<Node>>,
    /// The variables the loop uses in any other way, declares, or gives another value.
    used: BTreeSet<SymbolId>,
}

impl Scan<'_, '_> {
    /// The parts of a loop that run more than once.
    fn looping(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::For(looping) => {
                looping.test.iter().chain(&looping.update).for_each(|e| self.expr(e));
                self.stmt(&looping.body);
            }
            Stmt::ForOf(looping) => self.stmt(&looping.body),
            other => walk_stmt(self, other),
        }
    }

    fn symbol(&self, ident: &Ident) -> Option<SymbolId> {
        self.model.symbol(self.file, ident)
    }

    /// The variable `expr` appends to, the expression that makes its string and what it appends: `s += x`, or
    /// `s = s + x`.
    fn append<'a>(&self, expr: &'a Expr) -> Option<(SymbolId, &'a Expr, Vec<&'a Expr>)> {
        let Expr::Assign(assign) = expr else { return None };
        let AssignTarget::Simple(SimpleAssignTarget::Ident(target)) = &assign.left else { return None };
        let symbol = self.symbol(&target.id)?;
        let types = &self.model.program.types;
        let is_text = |ty| matches!(types.get(ty), Type::String | Type::Template { .. } | Type::StringLiteral(_));
        let ty = self.model.program.symbols[symbol].ty;
        if ty != well_known::STRING && !types.members(ty).into_iter().all(is_text) {
            return None;
        }
        match assign.op {
            AssignOp::AddAssign => Some((symbol, expr, vec![&assign.right])),
            AssignOp::Assign => {
                let mut parts = Vec::new();
                let mut left = peel(&assign.right);
                while let Expr::Bin(binary) = left {
                    if binary.op != BinaryOp::Add {
                        return None;
                    }
                    parts.push(binary.right.as_ref());
                    left = peel(&binary.left);
                }
                let starts = matches!(left, Expr::Ident(first) if self.symbol(first) == Some(symbol));
                (starts && !parts.is_empty()).then_some((symbol, peel(&assign.right), parts))
            }
            _ => None,
        }
    }
}

impl<'a> Visit<'a> for Scan<'_, '_> {
    fn stmt(&mut self, stmt: &'a Stmt) {
        if let Stmt::Expr(statement) = stmt
            && let Some((symbol, text, parts)) = self.append(peel(&statement.expr))
        {
            let node = Node::new(self.file, rtc_swc::common::Spanned::span(text));
            self.appends.entry(symbol).or_default().push(node);
            return parts.into_iter().for_each(|e| self.expr(e));
        }
        walk_stmt(self, stmt);
    }

    fn pat(&mut self, pat: &'a rtc_swc::ast::Pat) {
        if let rtc_swc::ast::Pat::Ident(name) = pat {
            self.used.extend(self.model.declared(self.file, &name.id));
        }
        rtc_types::walk::walk_pat(self, pat);
    }

    fn expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Ident(ident) => self.used.extend(self.symbol(ident)),
            Expr::Object(object) => {
                for prop in &object.props {
                    if let rtc_swc::ast::PropOrSpread::Prop(prop) = prop
                        && let rtc_swc::ast::Prop::Shorthand(ident) = prop.as_ref()
                    {
                        self.used.extend(self.symbol(ident));
                    }
                }
            }
            // An assignment that is not a statement, or that gives the variable another value.
            Expr::Assign(assign) => {
                if let AssignTarget::Simple(SimpleAssignTarget::Ident(name)) = &assign.left {
                    self.used.extend(self.symbol(&name.id));
                }
            }
            _ => {}
        }
        walk_expr(self, expr);
    }
}
