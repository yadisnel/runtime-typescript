//! What conditions tell of optional chains (007 FR-001): `a?.b` is the same place as `a.b`, and one with a value did not
//! stop on the way.

use rtc_swc::ast::{CallExpr, Callee, Expr, Lit, MemberExpr, MemberProp, OptChainBase};

use crate::binder::Checker;
use crate::flow::{Fact, is_undefined, without_assertions};
use crate::intern::{TypeId, well_known};

/// The property read `expr` is, written `a.b` or `a?.b`.
pub(crate) fn property_read(expr: &Expr) -> Option<&MemberExpr> {
    match without_assertions(expr) {
        Expr::Member(member) => Some(member),
        Expr::OptChain(chain) => match chain.base.as_ref() {
            OptChainBase::Member(member) => Some(member),
            OptChainBase::Call(_) => None,
        },
        _ => None,
    }
}

/// Whether `expr` is an optional chain, which may give `undefined` for an object that is not there.
pub(crate) fn is_chain(expr: &Expr) -> bool {
    matches!(without_assertions(expr), Expr::OptChain(_))
}

impl Checker {
    /// What holds where the link of a chain after `object` runs, its arguments or its computed key: the chain did not stop
    /// before it, nor at it when `stops` says that it is written with `?.`.
    pub(crate) fn link_facts(&mut self, object: &Expr, stops: bool) -> Vec<Fact> {
        let mut facts = self.chain_facts(object);
        if stops && let Some((symbol, ty)) = self.reference(object) {
            let there = self.non_null(ty);
            facts.push((symbol, self.present(there)));
        }
        facts
    }

    /// Checks the link of a chain after `object`, which runs only where `facts` hold.
    pub(crate) fn on_link<T>(&mut self, object: &Expr, facts: Vec<Fact>, check: impl FnOnce(&mut Self) -> T) -> T {
        if facts.is_empty() { check(self) } else { self.checked_on_path(object, (facts, Vec::new()), check) }
    }

    /// What a chain that did not stop tells (`a?.b?.c` with a value): each object read with `?.` is there.
    pub(crate) fn chain_facts(&mut self, expr: &Expr) -> Vec<Fact> {
        let (object, stops) = match expr {
            Expr::Paren(paren) => (paren.expr.as_ref(), false),
            Expr::TsNonNull(asserted) => (asserted.expr.as_ref(), false),
            Expr::Member(member) => (member.obj.as_ref(), false),
            Expr::Call(CallExpr { callee: Callee::Expr(callee), .. }) => (callee.as_ref(), false),
            Expr::OptChain(chain) => match chain.base.as_ref() {
                OptChainBase::Member(member) => (member.obj.as_ref(), chain.optional),
                OptChainBase::Call(call) => (call.callee.as_ref(), chain.optional),
            },
            _ => return Vec::new(),
        };
        self.link_facts(object, stops)
    }

    /// What `left == right` (or `!=`) tells of the chains compared: one compared with a value that is not what a
    /// chain that stops gives did not stop.
    pub(crate) fn compared_chains(&mut self, left: &Expr, right: &Expr, equal: bool, loose: bool) -> Vec<Fact> {
        let mut facts = Vec::new();
        for (chain, other) in [(left, right), (right, left)] {
            let null = matches!(other, Expr::Lit(Lit::Null(_)));
            let stopped = is_undefined(other) || loose && null;
            let holds =
                |ty: TypeId| ty != well_known::ERROR && ty != well_known::UNKNOWN && ty != well_known::UNDEFINED;
            let given = self.ir.type_of(self.file, other);
            let present = null || given.is_some_and(|ty| self.types.members(ty).into_iter().all(holds));
            if if equal { !stopped && present } else { stopped } {
                facts.extend(self.chain_facts(chain));
            }
        }
        facts
    }

    /// What `typeof chain === "tag"` tells of the chain: one of any other kind than `undefined` did not stop.
    pub(crate) fn typed_chains(&mut self, left: &Expr, right: &Expr, equal: bool) -> Vec<Fact> {
        let mut facts = Vec::new();
        for (operand, tag) in [(left, right), (right, left)] {
            if let (Expr::Unary(unary), Expr::Lit(Lit::Str(tag))) = (operand, tag)
                && (&*tag.value.to_string_lossy() == "undefined") != equal
            {
                facts.extend(self.chain_facts(&unary.arg));
            }
        }
        facts
    }

    /// The type a property read has where it is made: of a chain, what the property holds when nothing stops it.
    pub(crate) fn property_read_type(&mut self, expr: &Expr) -> Option<TypeId> {
        let read = self.ir.type_of(self.file, expr);
        let Some(member) = property_read(expr).filter(|_| is_chain(expr)) else { return read };
        let MemberProp::Ident(name) = &member.prop else { return read };
        let object = self.ir.type_of(self.file, &member.obj)?;
        let object = self.non_null(object);
        self.property(object, &name.sym).or(read)
    }
}
