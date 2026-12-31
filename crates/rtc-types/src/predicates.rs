//! Type predicates: a function that returns `x is T` narrows the argument given for `x` where its
//! call is tested, to `T` when it returns `true` and to the rest when it returns `false`; `asserts x is T` (and
//! `asserts x`) narrows it after a call that returns at all; `this is T` narrows the receiver of a method.

use rtc_swc::ast::{CallExpr, Callee, Expr, Pat, TsThisTypeOrIdent, TsType, TsTypeAnn};
use rtc_swc::common::Spanned;

use crate::binder::Checker;
use crate::flow::Fact;
use crate::intern::{Parameter, Predicate, PredicateTarget, Signature, Type, TypeId, well_known};

/// What `returned` holds inside its `satisfies`, which the official compiler looks through here and not in a condition.
fn without_satisfies(returned: &Expr) -> &Expr {
    match returned {
        Expr::Paren(paren) => without_satisfies(&paren.expr),
        Expr::TsSatisfies(value) => without_satisfies(&value.expr),
        _ => returned,
    }
}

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

    /// The symbol of a parameter just bound, if it has a name and is no rest parameter.
    pub(crate) fn named_parameter(&self, pat: &Pat) -> Option<usize> {
        match pat {
            Pat::Ident(binding) => self.lookup_local(&binding.id.sym),
            Pat::Assign(assign) => self.named_parameter(&assign.left),
            _ => None,
        }
    }

    /// Keeps the predicate that `returned`, of type `ty`, gives the function being checked: the first parameter that it
    /// narrows when it is true, and that is nothing of that type when it is false.
    pub(crate) fn refine_parameter(&mut self, returned: &Expr, ty: TypeId) {
        let Some(context) = self.returns.last() else { return };
        if ty != well_known::BOOLEAN || context.declared.is_some() || context.kind.is_async || context.kind.is_generator
        {
            return;
        }
        let returned = without_satisfies(returned);
        let parameters = context.parameters.clone();
        let predicate = parameters.into_iter().enumerate().find_map(|(position, symbol)| {
            let told = self.refinement(returned, symbol?)?;
            Some(Predicate { target: PredicateTarget::Param(position), ty: Some(told), asserts: false })
        });
        if let Some(context) = self.returns.last_mut() {
            context.refined = predicate;
        }
    }

    /// The type of the parameter `symbol` where `returned` is true, if it narrows it and tells it apart from the rest.
    fn refinement(&mut self, returned: &Expr, symbol: usize) -> Option<TypeId> {
        let declared = self.symbols[symbol].ty;
        if declared == well_known::BOOLEAN || self.last_assigned(symbol).is_some() {
            return None;
        }
        let before = self.narrowed(symbol).unwrap_or(declared);
        let about = |facts: Vec<Fact>| facts.into_iter().rev().find(|(s, _)| *s == symbol).map(|(_, ty)| ty);
        let told = about(self.facts(returned, true)).unwrap_or(before);
        if told == declared || told == self.opened(declared) {
            return None;
        }
        self.push_facts(vec![(symbol, told)]);
        let rest = about(self.facts(returned, false));
        self.pop_facts();
        (rest == Some(well_known::NEVER)).then_some(told)
    }

    /// What a tested call of a function with a type predicate tells (`isText(x)` true or false).
    pub(crate) fn predicate_facts(&mut self, call: &CallExpr, truthy: bool) -> Vec<Fact> {
        let Some((predicate, subject)) = self.call_predicate(call) else { return Vec::new() };
        if predicate.asserts {
            return Vec::new();
        }
        predicate.ty.map_or_else(Vec::new, |asked| self.facts_of_predicate(subject, asked, truthy))
    }

    /// What a predicate that `subject` is an `asked` tells where it is `truthy`.
    pub(crate) fn facts_of_predicate(&mut self, subject: &Expr, asked: TypeId, truthy: bool) -> Vec<Fact> {
        let Some((symbol, ty)) = self.reference(subject) else { return Vec::new() };
        let kept = if truthy { self.narrowed_to(ty, asked, false) } else { self.narrowed_from(ty, asked, false) };
        // A value of a type without `undefined` comes from a chain that did not stop.
        let is_there = truthy && asked != well_known::ERROR && !self.assignable(well_known::UNDEFINED, asked);
        let mut facts = if is_there { self.chain_facts(subject) } else { Vec::new() };
        facts.push((symbol, kept));
        facts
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
        let narrowed = self.narrowed_to(ty, asked, false);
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

    /// The predicate of the signature a call uses, instantiated for its arguments, with the expression it is about.
    fn call_predicate<'e>(&mut self, call: &'e CallExpr) -> Option<(Predicate, &'e Expr)> {
        let Callee::Expr(callee) = &call.callee else { return None };
        let callee_type = self.ir.type_of(self.file, callee)?;
        let args: Vec<TypeId> =
            call.args.iter().map(|a| self.ir.type_of(self.file, &a.expr).unwrap_or(well_known::ERROR)).collect();
        let signature = self.predicate_signature(callee_type, &self.written_arguments(call), &args)?;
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

    /// The type arguments that `call` writes, with the defaults of those it leaves out; none when it writes none.
    fn written_arguments(&self, call: &CallExpr) -> Vec<TypeId> {
        let given = call.type_args.as_ref().and_then(|_| self.ir.type_arguments_of(self.file, call.span));
        given.map(|given| given.arguments.clone()).unwrap_or_default()
    }

    /// The signature with a predicate that a call with the type arguments `given` and arguments of types `args` uses:
    /// the only one, or the first overload they fit; a generic one instantiated by them.
    fn predicate_signature(&mut self, callee_type: TypeId, given: &[TypeId], args: &[TypeId]) -> Option<Signature> {
        let callee_type = self.apparent_callee(callee_type);
        let Type::Object { calls, .. } = self.types.get(callee_type).clone() else { return None };
        let fits = |c: &mut Self, s: &Signature| calls.len() == 1 || c.first_misfit(s, args).is_none();
        let mut chosen = None;
        for signature in &calls {
            let signature = if signature.type_params.is_empty() {
                signature.clone()
            } else if given.len() == signature.type_params.len() {
                let map: Vec<(u32, TypeId)> =
                    signature.type_params.iter().copied().zip(given.iter().copied()).collect();
                self.types.substitute_signature(&Signature { type_params: Vec::new(), ..signature.clone() }, &map)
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
