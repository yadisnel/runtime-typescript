//! Uses of symbols (007 FR-001): a symbol turned into a string or a number (TS2731 in a template, TS2469 by an
//! operator), and the computed keys that read `Symbol`, which must name one of its symbols (TS2339, TS2464).

use rtc_swc::ast::{BinExpr, BinaryOp, Expr, MemberProp};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::intern::{Type, TypeId, well_known};

impl Checker {
    /// Whether a value of type `ty` may be a symbol; a type parameter may be what its constraint may.
    fn may_be_symbol(&self, ty: TypeId) -> bool {
        self.types.members(ty).into_iter().any(|m| match self.types.get(m) {
            Type::Symbol => true,
            Type::Param(param) => self.types.constraint(*param).is_some_and(|c| c != m && self.may_be_symbol(c)),
            _ => false,
        })
    }

    /// TS2731 for a part of a template that may be a symbol.
    pub(crate) fn check_template_part(&mut self, part: &Expr, ty: TypeId) {
        if self.may_be_symbol(ty) {
            let message = "Implicit conversion of a 'symbol' to a 'string' will fail at runtime. Consider wrapping this expression in 'String(...)'.";
            self.report_official(2731, part.span(), message.to_owned());
        }
    }

    /// TS2469 for an operand that may be a symbol; whether it may.
    pub(crate) fn check_symbol_operand(&mut self, operator: &str, operand: &Expr, ty: TypeId) -> bool {
        let symbol = self.may_be_symbol(ty);
        if symbol {
            let message = format!("The '{operator}' operator cannot be applied to type 'symbol'.");
            self.report_official(2469, operand.span(), message);
        }
        symbol
    }

    /// `+` with an operand that may be a symbol: TS2469 when the other makes a string or has no known type, TS2365
    /// otherwise. Whether one of them may be a symbol.
    pub(crate) fn check_symbol_addition(&mut self, binary: &BinExpr, left: TypeId, right: TypeId) -> bool {
        if binary.op != BinaryOp::Add || !(self.may_be_symbol(left) || self.may_be_symbol(right)) {
            return false;
        }
        let joins = |checker: &Self, ty: TypeId| ty == well_known::ERROR || checker.assignable_to_string(ty);
        if joins(self, left) || joins(self, right) {
            return self.check_symbol_operand("+", &binary.left, left)
                || self.check_symbol_operand("+", &binary.right, right);
        }
        let (a, b) = (self.types.display(left), self.types.display(right));
        let message = format!("Operator '+' cannot be applied to types '{a}' and '{b}'.");
        self.report_official(2365, binary.span, message);
        true
    }

    fn assignable_to_string(&self, ty: TypeId) -> bool {
        self.types.members(ty).iter().all(|m| match self.types.get(*m) {
            Type::String | Type::Template { .. } | Type::StringLiteral(_) => true,
            Type::Param(param) => {
                self.types.constraint(*param).is_some_and(|c| c != *m && self.assignable_to_string(c))
            }
            _ => false,
        })
    }

    /// The key `[Symbol.name]`, whose `[` is at `at`: TS2339 for a name `Symbol` does not have, TS2464 for one that
    /// is no symbol. A program that declares `Symbol` itself reads its own.
    pub(crate) fn check_symbol_key(&mut self, key: &Expr, at: Span) {
        let Expr::Member(member) = key else { return };
        let (Expr::Ident(object), MemberProp::Ident(name)) = (member.obj.as_ref(), &member.prop) else { return };
        if &*object.sym != "Symbol" || self.lookup("Symbol").is_some() {
            return;
        }
        let Some(symbols) = crate::builtins::global(&mut self.types, "Symbol") else { return };
        match self.property(symbols, &name.sym) {
            Some(ty) => self.check_index_name(ty, at),
            None => self.missing_property(symbols, &name.sym, name.span),
        }
    }
}
