//! Where a value that does not fit its target is wrong (007 T005): the official compiler puts the error on the part of
//! a literal or on the value an arrow returns when that part alone explains it.

use rtc_swc::ast::{ArrowFunctionBody, Expr, Prop, PropOrSpread};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::classes::prop_name;
use crate::intern::{Signature, Type, TypeId, well_known};

/// A part of a value that does not fit: its type, the type expected there and where it is.
type Misfit = (TypeId, TypeId, Span);

impl Checker {
    /// The parts of `expr`, a value of type `source`, that keep it out of `target`; none when no part alone does.
    pub(crate) fn misfits(&mut self, expr: &Expr, source: TypeId, target: TypeId) -> Vec<Misfit> {
        // What a type parameter's property is depends on its type argument: the whole value is wrong.
        if matches!(self.types.get(target), Type::Param(_) | Type::Utility { .. }) {
            return Vec::new();
        }
        match expr {
            Expr::Paren(paren) => self.misfits(&paren.expr, source, target),
            Expr::Arrow(arrow) => match arrow.body.as_ref() {
                ArrowFunctionBody::Expr(body) if arrow.params.iter().all(crate::generics::untyped) => {
                    self.returned_misfits(body, source, target)
                }
                _ => Vec::new(),
            },
            Expr::Object(object) => {
                let mut found = Vec::new();
                for prop in &object.props {
                    let PropOrSpread::Prop(prop) = prop else { continue };
                    let Prop::KeyValue(kv) = prop.as_ref() else { continue };
                    let Some(name) = prop_name(&kv.key) else { continue };
                    let (Some(own), Some(wanted)) = (self.own_property(source, &name), self.property(target, &name))
                    else {
                        continue;
                    };
                    found.extend(self.part_misfits(&kv.value, own, wanted, kv.key.span()));
                }
                found
            }
            _ => Vec::new(),
        }
    }

    /// The misfits of a part of a value: those inside it, or the part itself at `at`.
    fn part_misfits(&mut self, part: &Expr, source: TypeId, target: TypeId, at: Span) -> Vec<Misfit> {
        if self.assignable(source, target) {
            return Vec::new();
        }
        let inner = self.misfits(part, source, target);
        if inner.is_empty() { vec![(source, target, at)] } else { inner }
    }

    /// The misfit of an arrow's returned expression, when what it returns is what does not fit.
    fn returned_misfits(&mut self, body: &Expr, source: TypeId, target: TypeId) -> Vec<Misfit> {
        let (Some(own), Some(wanted)) = (self.only_signature(source), self.only_signature(target)) else {
            return Vec::new();
        };
        if wanted.ret == well_known::VOID || !wanted.type_params.is_empty() {
            return Vec::new();
        }
        self.part_misfits(body, own.ret, wanted.ret, body.span())
    }

    /// The one call signature of a function type.
    fn only_signature(&mut self, ty: TypeId) -> Option<Signature> {
        let ty = self.non_null(ty);
        let ty = self.types.expand(ty);
        match self.types.get(ty) {
            Type::Object { calls, .. } if calls.len() == 1 => calls.first().cloned(),
            _ => None,
        }
    }
}
