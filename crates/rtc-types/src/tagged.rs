//! Tagged templates: the tag is called with the texts of the template, then with the value of each of its
//! parts. A tag that is no function is TS2349, a wrong number of parts TS2554 and a part that does not fit TS2345.

use rtc_swc::ast::{Expr, ExprOrSpread, Invalid, TaggedTpl};
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::codes;
use crate::intern::{Signature, Type, TypeId, well_known};
use crate::overloads::Given;

/// The type of the texts of a tagged template, in the library.
pub(crate) const TEMPLATE_TEXTS: &str = "TemplateStringsArray";

impl Checker {
    /// The type of a tagged template: what its tag returns.
    pub(crate) fn tagged_template(&mut self, tagged: &TaggedTpl) -> TypeId {
        self.check_type_arguments(tagged.type_params.as_deref());
        let given: Vec<TypeId> = tagged.type_params.iter().flat_map(|a| &a.params).map(|t| self.resolve(t)).collect();
        let given = if tagged.type_params.is_none() { self.query_row(tagged) } else { given };
        let tag = self.check_expr(&tagged.tag, None);
        self.record_instantiated_callee(&tagged.tag, tagged.span);
        let signature = if tag == well_known::ERROR { None } else { self.first_signature(tag) };
        let Some(signature) = signature else {
            self.check_parts(tagged);
            if tag != well_known::ERROR {
                let shown = self.types.display(tag);
                let message = format!("This expression is not callable.\n  Type '{shown}' has no call signatures.");
                self.report(codes::NOT_CALLABLE, tagged.tag.span(), message);
            }
            return well_known::ERROR;
        };
        let texts = self.library_type(TEMPLATE_TEXTS).unwrap_or(well_known::ERROR);
        self.give_type_arguments(given, tagged.type_params.as_deref());
        let apparent = self.apparent_callee(tag);
        if let Type::Object { calls, .. } = self.types.get(apparent).clone()
            && calls.len() > 1
        {
            return self.overloaded_tag(tagged, &calls, texts);
        }
        let given = std::mem::take(&mut self.call_type_args);
        if let Some(at) = self.call_type_args_span.take()
            && !self.type_argument_count_fits(&signature.type_params, given.len(), at)
        {
            self.check_parts(tagged);
            return well_known::ERROR;
        }
        self.single_tag(tagged, &signature, &given, texts)
    }

    fn check_parts(&mut self, tagged: &TaggedTpl) {
        for part in &tagged.tpl.exprs {
            self.check_expr(part, None);
        }
    }

    /// The call of a tag through its only signature that takes as many parts.
    fn single_tag(&mut self, tagged: &TaggedTpl, signature: &Signature, given: &[TypeId], texts: TypeId) -> TypeId {
        if signature.type_params.is_empty() {
            return self.check_tag_call(tagged, signature, texts);
        }
        // The parts of a generic tag are read before its type parameters are known.
        let mut types = vec![texts];
        for (i, part) in tagged.tpl.exprs.iter().enumerate() {
            let ty = self.check_expr(part, None);
            types.push(self.inferred_argument(signature, i + 1, (part, ty), &[]));
        }
        let is_written = !given.is_empty();
        let given = self.pattern_type_arguments(tagged, signature, given);
        let signature = self.instantiate_call(signature, &given, &types, None);
        self.call_type_arg_spans.clear();
        self.record_type_arguments(tagged.span);
        let arguments = std::mem::take(&mut self.last_type_arguments);
        self.record_instantiation(&tagged.tag, tagged.span, arguments, is_written);
        self.check_tag_call(tagged, &signature, texts)
    }

    /// The call of a tag with several signatures: the first one that takes the parts, chosen as for a call whose first
    /// argument is the array of the texts.
    fn overloaded_tag(&mut self, tagged: &TaggedTpl, calls: &[Signature], texts: TypeId) -> TypeId {
        let calls: Vec<Signature> = calls.iter().map(|call| self.types.spread_params(call)).collect();
        let type_args = std::mem::take(&mut self.call_type_args);
        let takes = |checker: &Self, s: &Signature| checker.takes_type_arguments(&s.type_params, type_args.len());
        if let Some(at) = self.call_type_args_span.take()
            && !calls.iter().any(|s| takes(self, s))
        {
            self.report_overload_type_arguments(&calls, type_args.len(), at);
            self.check_parts(tagged);
            return well_known::ERROR;
        }
        let texts_of = Expr::Invalid(Invalid { span: tagged.tpl.span });
        let argument = |expr: Box<Expr>| ExprOrSpread { spread: None, expr };
        let args: Vec<ExprOrSpread> =
            std::iter::once(Box::new(texts_of)).chain(tagged.tpl.exprs.iter().cloned()).map(argument).collect();
        let candidates: Vec<(usize, &Signature)> = calls
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                args.len() >= self.types.least_arguments(s) && s.max_args().is_none_or(|max| args.len() <= max)
            })
            .filter(|(_, s)| type_args.is_empty() || takes(self, s))
            .collect();
        match candidates.as_slice() {
            [] => {
                self.check_parts(tagged);
                self.report_overload_arity(tagged.span, &calls, &args);
                well_known::ERROR
            }
            [(_, only)] => self.single_tag(tagged, only, &type_args, texts),
            _ => {
                let mut types = vec![texts];
                types.extend(tagged.tpl.exprs.iter().map(|part| self.type_alone(part)));
                let given = Given { args: &args, type_args, types, expected: None };
                self.choose_overload(tagged.span, (&calls, &candidates), &given)
            }
        }
    }

    /// The call of a tag through `signature`, whose first argument is the array of the template's texts.
    fn check_tag_call(&mut self, tagged: &TaggedTpl, signature: &Signature, texts: TypeId) -> TypeId {
        let signature = &self.types.spread_params(signature);
        let (least, most) = (self.types.least_arguments(signature), signature.max_args());
        let given = tagged.tpl.exprs.len() + 1;
        let place = |at: usize| -> Span {
            at.checked_sub(1).and_then(|part| tagged.tpl.exprs.get(part)).map_or(tagged.tpl.span, Spanned::span)
        };
        if given < least || most.is_some_and(|most| given > most) {
            self.check_parts(tagged);
            let expected = match most {
                None => format!("at least {least}"),
                Some(most) if most != least => format!("{least}-{most}"),
                Some(_) => least.to_string(),
            };
            let message = format!("Expected {expected} arguments, but got {given}.");
            let at = if given < least { tagged.span } else { place(most.unwrap_or(least)) };
            let official = if most.is_none() { 2555 } else { 2554 };
            self.report_numbered(codes::WRONG_ARITY, official, at, message);
            return signature.ret;
        }
        let targets: Vec<TypeId> = (0..given).map(|at| self.parameter_target(signature, at)).collect();
        if !self.assignable(texts, targets[0]) {
            let message = self.not_assignable(texts, targets[0], true);
            self.report(codes::NOT_ASSIGNABLE, tagged.tpl.span, message);
        }
        for (part, target) in tagged.tpl.exprs.iter().zip(&targets[1..]) {
            self.check_against(part, *target, part.span(), true);
        }
        signature.ret
    }

    /// The type an argument at position `at` of a call of `signature` meets.
    fn parameter_target(&mut self, signature: &Signature, at: usize) -> TypeId {
        match signature.params.get(at).or_else(|| signature.params.last()) {
            Some(param) if param.rest => self.element_of(param.ty),
            Some(param) if param.optional => self.types.union(&[param.ty, well_known::UNDEFINED]),
            Some(param) => param.ty,
            None => well_known::ERROR,
        }
    }
}
