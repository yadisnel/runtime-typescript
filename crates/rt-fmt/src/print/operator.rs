//! Operators: they end the lines they break, so that no line can end a statement before its time.

use rtc_swc::ast::{AssignExpr, AssignTarget, AssignTargetPat, BinExpr, CondExpr, Expr, SimpleAssignTarget, UnaryExpr};
use rtc_swc::ast::{UnaryOp, UpdateExpr, UpdateOp};

use crate::doc::{Doc, cat, group, indent};
use crate::print::Printer;
use crate::source::{end, start};

/// How the right side of an assignment breaks.
fn moves(value: &Expr) -> bool {
    match value {
        Expr::Bin(_) | Expr::Ident(_) | Expr::Lit(_) | Expr::Member(_) => true,
        Expr::Unary(unary) => moves(&unary.arg),
        Expr::TsNonNull(inner) => moves(&inner.expr),
        _ => false,
    }
}

impl<'a> Printer<'a> {
    /// A chain of operators of the same precedence, with the lines after the first as they are given.
    fn operands(&mut self, bin: &'a BinExpr) -> (Doc<'a>, Doc<'a>) {
        let mut links = vec![bin];
        let mut left = bin.left.as_ref();
        while let Expr::Bin(inner) = left {
            if inner.op.precedence() != bin.op.precedence() {
                break;
            }
            links.push(inner);
            left = inner.left.as_ref();
        }
        let first = self.expr(left);
        let mut rest = Vec::with_capacity(links.len() * 4);
        for link in links.into_iter().rev() {
            rest.extend([
                self.before_operator(&link.left),
                Doc::Text(link.op.as_str()),
                Doc::Line,
                self.expr(&link.right),
            ]);
        }
        (first, cat(rest))
    }

    fn before_operator(&self, left: &Expr) -> Doc<'a> {
        match left {
            Expr::TsAs(_) | Expr::TsSatisfies(_) | Expr::TsInstantiation(_) => self.after_types(end(left)),
            _ => Doc::Text(" "),
        }
    }

    /// What goes between a type that ends at `from` and an operator: a line break when there was one, because on the
    /// same line some operators would be part of the type.
    fn after_types(&self, from: usize) -> Doc<'a> {
        if self.source.breaks(from, self.source.token(from)) > 0 { Doc::Hard } else { Doc::Text(" ") }
    }

    /// Operators whose lines after the first are indented.
    pub fn bin(&mut self, bin: &'a BinExpr) -> Doc<'a> {
        let (first, rest) = self.operands(bin);
        group(cat(vec![first, indent(rest)]))
    }

    /// An expression that something around it already indents.
    pub fn level(&mut self, expr: &'a Expr) -> Doc<'a> {
        let lead = self.lead(start(expr));
        let doc = match expr {
            Expr::Bin(bin) => {
                let (first, rest) = self.operands(bin);
                group(cat(vec![first, rest]))
            }
            other => self.expr(other),
        };
        cat(vec![lead, doc])
    }

    /// An expression between the brackets of a statement.
    pub fn condition(&mut self, expr: &'a Expr, close: usize) -> Doc<'a> {
        let inner = cat(vec![Doc::Soft, self.level(expr), self.tail(close)]);
        group(cat(vec![Doc::Text("("), indent(inner), Doc::Soft, Doc::Text(")")]))
    }

    /// ` = ` and a value, which moves to the next line when it does not fit and cannot be broken better.
    pub fn assigned(&mut self, operator: &'static str, value: &'a Expr) -> Doc<'a> {
        let commented = self.commented(start(value));
        let doc = self.level(value);
        if moves(value) || commented && doc.breaks() {
            return group(cat(vec![Doc::Text(operator), group(indent(cat(vec![Doc::Line, doc])))]));
        }
        cat(vec![Doc::Text(operator), Doc::Text(" "), doc])
    }

    pub fn assign(&mut self, assign: &'a AssignExpr) -> Doc<'a> {
        let left = match &assign.left {
            AssignTarget::Simple(target) => self.target(target),
            AssignTarget::Pat(AssignTargetPat::Array(pat)) => self.array_pat(pat),
            AssignTarget::Pat(AssignTargetPat::Object(pat)) => self.object_pat(pat),
            AssignTarget::Pat(AssignTargetPat::Invalid(_)) => Doc::Nil,
        };
        let gap = match &assign.left {
            AssignTarget::Simple(SimpleAssignTarget::TsInstantiation(inner)) => self.after_types(end(inner)),
            _ => Doc::Text(" "),
        };
        cat(vec![left, gap, self.assigned(assign.op.as_str(), &assign.right)])
    }

    fn target(&mut self, target: &'a SimpleAssignTarget) -> Doc<'a> {
        match target {
            SimpleAssignTarget::Ident(ident) => self.ident(&ident.id),
            SimpleAssignTarget::Member(member) => self.chain(member.into()),
            SimpleAssignTarget::SuperProp(prop) => self.super_prop(prop),
            SimpleAssignTarget::Paren(paren) => self.paren(paren),
            SimpleAssignTarget::OptChain(chain) => self.chain(chain.into()),
            SimpleAssignTarget::TsAs(cast) => self.cast(&cast.expr, " as ", &cast.type_ann),
            SimpleAssignTarget::TsSatisfies(cast) => self.cast(&cast.expr, " satisfies ", &cast.type_ann),
            SimpleAssignTarget::TsNonNull(inner) => self.chain(inner.into()),
            SimpleAssignTarget::TsTypeAssertion(cast) => self.assertion(cast),
            SimpleAssignTarget::TsInstantiation(inner) => self.chain(inner.into()),
            SimpleAssignTarget::Invalid(_) => Doc::Nil,
        }
    }

    pub fn cond(&mut self, cond: &'a CondExpr) -> Doc<'a> {
        let test = self.expr(&cond.test);
        let mut parts = Vec::new();
        let mut cond = cond;
        loop {
            parts.extend([Doc::Line, Doc::Text("? "), indent(self.expr(&cond.cons)), Doc::Line, Doc::Text(": ")]);
            let Expr::Cond(next) = cond.alt.as_ref() else { break };
            parts.push(self.expr(&next.test));
            cond = next;
        }
        parts.push(indent(self.expr(&cond.alt)));
        group(cat(vec![test, indent(cat(parts))]))
    }

    pub fn unary(&mut self, unary: &'a UnaryExpr) -> Doc<'a> {
        let sign = match unary.op {
            UnaryOp::Minus => Some('-'),
            UnaryOp::Plus => Some('+'),
            UnaryOp::Bang | UnaryOp::Tilde => None,
            UnaryOp::TypeOf | UnaryOp::Void | UnaryOp::Delete => {
                return cat(vec![Doc::Text(unary.op.as_str()), Doc::Text(" "), self.expr(&unary.arg)]);
            }
        };
        // Two signs together are another operator.
        let doubled = sign.is_some_and(|sign| self.source.text[start(unary.arg.as_ref())..].starts_with(sign));
        let gap = if doubled { Doc::Text(" ") } else { Doc::Nil };
        cat(vec![Doc::Text(unary.op.as_str()), gap, self.expr(&unary.arg)])
    }

    pub fn update(&mut self, update: &'a UpdateExpr) -> Doc<'a> {
        let operator = Doc::Text(match update.op {
            UpdateOp::PlusPlus => "++",
            UpdateOp::MinusMinus => "--",
        });
        let arg = self.expr(&update.arg);
        cat(if update.prefix { vec![operator, arg] } else { vec![arg, operator] })
    }
}
