//! Whether the literal type of a value widens where a type is inferred from it (007 FR-002).

use rtc_swc::ast::Expr;

use crate::binder::Checker;
use crate::intern::{Type, TypeId};

impl Checker {
    /// The literal type of what `expr` gives, widened when `expr` writes the literal itself.
    pub(crate) fn widened_value(&mut self, expr: &Expr, ty: TypeId) -> TypeId {
        if self.widens(expr) { self.types.widen(ty) } else { ty }
    }

    /// Whether the literal type of an expression widens where a type is inferred from it: one the expression writes
    /// does, or a `const` without an annotation holds; one a property, an assertion, an annotated name or a declared
    /// return type gives stays.
    pub(crate) fn widens(&mut self, expr: &Expr) -> bool {
        match expr {
            Expr::Paren(paren) => self.widens(&paren.expr),
            Expr::Cond(cond) => self.widens(&cond.cons) || self.widens(&cond.alt),
            Expr::Ident(name) => self
                .lookup(&name.sym)
                .map(|s| self.symbols[s].alias.unwrap_or(s))
                .is_none_or(|s| self.declared.widening_consts.contains(&s)),
            Expr::Member(_) | Expr::TsAs(_) | Expr::TsTypeAssertion(_) | Expr::TsConstAssertion(_) => false,
            // What a type parameter alone takes from a literal argument is still that literal.
            Expr::Call(call) => {
                let rtc_swc::ast::Callee::Expr(callee) = &call.callee else { return true };
                let callee = self.ir.type_of(self.file, callee);
                let signature = callee.and_then(|ty| self.first_signature(ty));
                signature.is_none_or(|s| matches!(self.types.get(s.ret), Type::Param(_)))
            }
            _ => true,
        }
    }
}
