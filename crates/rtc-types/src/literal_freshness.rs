//! Whether the literal type of a value widens where a type is inferred from it (007 FR-002).

use rtc_swc::ast::{BinaryOp, Expr};

use crate::binder::Checker;
use crate::intern::{Type, TypeId};

impl Checker {
    /// The literal type of what `expr` gives, widened when `expr` writes the literal itself.
    pub(crate) fn widen_value(&mut self, expr: &Expr, ty: TypeId) -> TypeId {
        if self.widens(expr) { self.types.widen(ty) } else { ty }
    }

    /// Whether the literal type of an expression widens where a type is inferred from it: one the expression writes
    /// does, or a `const` without an annotation holds; one a property, an assertion, an annotated name or a declared
    /// return type gives stays.
    pub(crate) fn widens(&mut self, expr: &Expr) -> bool {
        match expr {
            Expr::Paren(paren) => self.widens(&paren.expr),
            Expr::Cond(cond) => self.widens(&cond.cons) || self.widens(&cond.alt),
            Expr::Bin(bin)
                if matches!(bin.op, BinaryOp::LogicalAnd | BinaryOp::LogicalOr | BinaryOp::NullishCoalescing) =>
            {
                self.widens(&bin.left) || self.widens(&bin.right)
            }
            Expr::Seq(seq) => seq.exprs.last().is_none_or(|last| self.widens(last)),
            Expr::TsNonNull(value) => self.widens(&value.expr),
            Expr::TsSatisfies(value) => self.widens(&value.expr),
            // The value of a promise has the type its declaration gives it.
            Expr::Await(value) => {
                let ty = self.ir.type_of(self.file, &value.arg);
                ty.is_none_or(|ty| self.types.widen(ty) != ty) && self.widens(&value.arg)
            }
            Expr::Ident(name) => self
                .lookup(&name.sym)
                .map(|s| self.symbols[s].alias.unwrap_or(s))
                .is_none_or(|s| self.declared.widening_consts.contains(&s)),
            Expr::Member(_)
            | Expr::OptChain(_)
            | Expr::TsAs(_)
            | Expr::TsTypeAssertion(_)
            | Expr::TsConstAssertion(_) => false,
            // What a type parameter alone takes from a literal argument is still that literal.
            Expr::Call(call) => {
                let rtc_swc::ast::Callee::Expr(callee) = &call.callee else { return true };
                let callee = self.ir.type_of(self.file, callee);
                let signature = callee.and_then(|ty| self.first_signature(ty));
                let is_param = |m: &TypeId| matches!(self.types.get(*m), Type::Param(_));
                signature.is_none_or(|s| self.types.members(s.ret).iter().any(is_param))
            }
            _ => true,
        }
    }
}
