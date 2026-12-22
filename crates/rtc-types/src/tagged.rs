//! Tagged templates (007 FR-001): the tag is called with the texts of the template, then with the value of each of its
//! parts. A tag that is no function is TS2349, a wrong number of parts TS2554 and a part that does not fit TS2345.

use rtc_swc::ast::TaggedTpl;
use rtc_swc::common::{Span, Spanned};

use crate::binder::Checker;
use crate::codes;
use crate::intern::{Signature, Type, TypeId, well_known};

impl Checker {
    /// The type of a tagged template: what its tag returns.
    pub(crate) fn tagged_template(&mut self, tagged: &TaggedTpl) -> TypeId {
        self.check_type_arguments(tagged.type_params.as_deref());
        let given: Vec<TypeId> = tagged.type_params.iter().flat_map(|a| &a.params).map(|t| self.resolve(t)).collect();
        let tag = self.check_expr(&tagged.tag, None);
        let signature = if tag == well_known::ERROR { None } else { self.first_signature(tag) };
        let Some(signature) = signature else {
            for part in &tagged.tpl.exprs {
                self.check_expr(part, None);
            }
            if tag != well_known::ERROR {
                let shown = self.types.display(tag);
                let message = format!("This expression is not callable.\n  Type '{shown}' has no call signatures.");
                self.report(codes::NOT_CALLABLE, tagged.tag.span(), message);
            }
            return well_known::ERROR;
        };
        let texts = self.library_type("TemplateStringsArray").unwrap_or(well_known::ERROR);
        let apparent = self.apparent_callee(tag);
        let overloaded = matches!(self.types.get(apparent), Type::Object { calls, .. } if calls.len() > 1);
        self.give_type_arguments(given, tagged.type_params.as_deref());
        let given = std::mem::take(&mut self.call_type_args);
        if let Some(at) = self.call_type_args_span.take().filter(|_| !overloaded)
            && !self.type_argument_count_fits(&signature.type_params, given.len(), at)
        {
            tagged.tpl.exprs.iter().for_each(|part| _ = self.check_expr(part, None));
            return well_known::ERROR;
        }
        // The parts of an overloaded or a generic tag are read before one signature is chosen.
        if overloaded || !signature.type_params.is_empty() {
            let mut types = vec![texts];
            types.extend(tagged.tpl.exprs.iter().map(|part| self.check_expr(part, None)));
            if overloaded {
                return well_known::ERROR;
            }
            let signature = self.instantiate_call(&signature, &given, &types, None);
            self.call_type_arg_spans.clear();
            return self.check_tag_call(tagged, &signature, texts);
        }
        self.check_tag_call(tagged, &signature, texts)
    }

    /// The call of a tag through `signature`, whose first argument is the array of the template's texts.
    fn check_tag_call(&mut self, tagged: &TaggedTpl, signature: &Signature, texts: TypeId) -> TypeId {
        let (least, most) = (signature.min_args(), signature.max_args());
        let given = tagged.tpl.exprs.len() + 1;
        let place = |at: usize| -> Span {
            at.checked_sub(1).and_then(|part| tagged.tpl.exprs.get(part)).map_or(tagged.tpl.span, Spanned::span)
        };
        if given < least || most.is_some_and(|most| given > most) {
            for part in &tagged.tpl.exprs {
                self.check_expr(part, None);
            }
            let expected = match most {
                None => format!("at least {least}"),
                Some(most) if most != least => format!("{least}-{most}"),
                Some(_) => least.to_string(),
            };
            let message = format!("Expected {expected} arguments, but got {given}.");
            let at = if given < least { tagged.tpl.span } else { place(most.unwrap_or(least)) };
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
