//! Type predicates (007 T007, FR-003): a function that returns `x is T` narrows the argument given for `x` where its
//! call is tested, to `T` when it returns `true` and to the rest when it returns `false`; `asserts x is T` (and
//! `asserts x`) narrows it after a call that returns at all; `this is T` narrows the receiver of a method.

use rtc_swc::ast::{CallExpr, Callee, Expr, TsThisTypeOrIdent, TsType, TsTypeAnn};
use rtc_swc::common::Spanned;

use crate::binder::Checker;
use crate::flow::Fact;
use crate::intern::{Parameter, Predicate, PredicateTarget, Signature, Type, TypeId, well_known};

impl Checker {
    /// The predicate a return annotation states, about one of `params` or `this`: TS1225 for a name that is no
    /// parameter, TS2677 for a type the parameter's type does not take.
    pub(crate) fn predicate(&mut self, annotation: Option<&TsTypeAnn>, params: &[Parameter]) -> Option<Predicate> {
        let TsType::TsTypePredicate(predicate) = annotation?.type_ann.as_ref() else { return None };
        let ty = predicate.type_ann.as_ref().map(|t| self.resolve(&t.type_ann));
        let target = match &predicate.param_name {
            TsThisTypeOrIdent::TsThisType(_) => PredicateTarget::This,
            TsThisTypeOrIdent::Ident(name) => {
                let Some(index) = params.iter().position(|p| p.name == *name.sym) else {
                    let message = format!("Cannot find parameter '{}'.", name.sym);
                    self.report_official(1225, name.span, message);
                    return None;
                };
                if let Some(ty) = ty
                    && !self.assignable(ty, params[index].ty)
                {
                    let message = format!(
                        "A type predicate's type must be assignable to its parameter's type.\n  {}",
                        self.not_assignable(ty, params[index].ty, false)
                    );
                    let at = predicate.type_ann.as_ref().map_or(predicate.span, |t| t.type_ann.span());
                    self.report_official(2677, at, message);
                }
                PredicateTarget::Param(index)
            }
        };
        Some(Predicate { target, ty, asserts: predicate.asserts })
    }

    /// What a tested call of a function with a type predicate tells (`isText(x)` true or false).
    pub(crate) fn predicate_facts(&mut self, call: &CallExpr, truthy: bool) -> Vec<Fact> {
        let Some((predicate, subject)) = self.call_predicate(call) else { return Vec::new() };
        if predicate.asserts {
            return Vec::new();
        }
        let Some((symbol, ty)) = self.reference(subject) else { return Vec::new() };
        let Some(asked) = predicate.ty else { return Vec::new() };
        let kept = if truthy {
            self.narrowed_to(ty, asked)
        } else {
            let rest: Vec<TypeId> = self
                .types
                .members(ty)
                .into_iter()
                .filter(|m| !self.relations.assignable(&mut self.types, *m, asked))
                .collect();
            self.types.union(&rest)
        };
        vec![(symbol, kept)]
    }

    /// What a call statement of an assertion function tells about the code after it.
    pub(crate) fn assertion_facts(&mut self, call: &CallExpr) -> Vec<Fact> {
        let Some((predicate, subject)) = self.call_predicate(call) else { return Vec::new() };
        if !predicate.asserts {
            return Vec::new();
        }
        let Some(asked) = predicate.ty else {
            let subject = subject.clone();
            return self.facts(&subject, true);
        };
        let Some((symbol, ty)) = self.reference(subject) else { return Vec::new() };
        let narrowed = self.narrowed_to(ty, asked);
        vec![(symbol, narrowed)]
    }

    /// After a call statement of an assertion function, what it asserts holds.
    pub(crate) fn apply_assertion(&mut self, statement: &Expr) {
        if let Expr::Call(call) = statement {
            for (symbol, ty) in self.assertion_facts(call) {
                self.narrow_to(symbol, ty);
            }
        }
    }

    /// `ty` where it is an `asked`: the members of it that are, or `asked` itself when none is.
    fn narrowed_to(&mut self, ty: TypeId, asked: TypeId) -> TypeId {
        let kept: Vec<TypeId> = self
            .types
            .members(ty)
            .into_iter()
            .filter(|m| self.relations.assignable(&mut self.types, *m, asked))
            .collect();
        if kept.is_empty() { asked } else { self.types.union(&kept) }
    }

    /// The predicate of the signature a call uses, instantiated for its arguments, with the expression it is about.
    fn call_predicate<'e>(&mut self, call: &'e CallExpr) -> Option<(Predicate, &'e Expr)> {
        let Callee::Expr(callee) = &call.callee else { return None };
        let callee_type = self.ir.type_of(self.file, callee)?;
        let args: Vec<TypeId> =
            call.args.iter().map(|a| self.ir.type_of(self.file, &a.expr).unwrap_or(well_known::ERROR)).collect();
        let signature = self.predicate_signature(callee_type, &args)?;
        let predicate = signature.predicate?;
        let subject = match predicate.target {
            PredicateTarget::Param(index) => call.args.get(index).map(|a| a.expr.as_ref())?,
            PredicateTarget::This => match crate::flow::unparenthesized(callee) {
                Expr::Member(member) => member.obj.as_ref(),
                _ => return None,
            },
        };
        Some((predicate, subject))
    }

    /// The signature with a predicate a call with arguments of types `args` uses: the only one, or the first
    /// overload they fit; a generic one instantiated by them.
    fn predicate_signature(&mut self, callee_type: TypeId, args: &[TypeId]) -> Option<Signature> {
        let callee_type = self.apparent_callee(callee_type);
        let Type::Object { calls, .. } = self.types.get(callee_type).clone() else { return None };
        let fits = |c: &mut Self, s: &Signature| calls.len() == 1 || c.first_misfit(s, args).is_none();
        let mut chosen = None;
        for signature in &calls {
            let signature = if signature.type_params.is_empty() {
                signature.clone()
            } else {
                self.instantiate_call(signature, &[], args, None)
            };
            if fits(self, &signature) {
                chosen = Some(signature);
                break;
            }
        }
        chosen.filter(|s| s.predicate.is_some())
    }
}
