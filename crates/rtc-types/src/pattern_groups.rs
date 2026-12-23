//! The named groups of a pattern of `re` (025 FR-003): the tag of `rt:text` has a type parameter, `Groups`, that no
//! argument gives. Its type argument is an object with a property for each name of the pattern: a `string` when the
//! group takes part in every match, or else a `string | undefined`.

use rtc_swc::ast::TaggedTpl;

use crate::binder::{Checker, offset};
use crate::intern::{Property, Signature, Type, TypeId, well_known};

/// The folder of the module of the tag.
const FOLDER: &str = "rt:text/";
/// The type parameter of the tag.
const PARAMETER: &str = "Groups";

impl Checker {
    /// The type arguments of the call of a tag through `signature`: the `given` ones, or the groups of the pattern when
    /// it is the tag of the patterns. Those written have to take the groups.
    pub(crate) fn pattern_type_arguments(
        &mut self,
        tagged: &TaggedTpl,
        signature: &Signature,
        given: &[TypeId],
    ) -> Vec<TypeId> {
        let Some(groups) = self.pattern_groups(tagged, signature) else { return given.to_vec() };
        let Some(written) = given.first().copied() else { return vec![groups] };
        if !self.assignable(groups, written)
            && let Some(at) = self.call_type_arg_spans.first().copied()
        {
            self.report_unsatisfied(groups, written, at);
        }
        given.to_vec()
    }

    /// The type of the named groups of the template of `tagged`, whose errors are reported; none for any other tag.
    fn pattern_groups(&mut self, tagged: &TaggedTpl, signature: &Signature) -> Option<TypeId> {
        let [parameter] = signature.type_params.as_slice() else { return None };
        if !self.is_of_patterns(*parameter) {
            return None;
        }
        let span = tagged.tpl.quasis.first()?.span;
        let text = self.modules[self.file].text.get(offset(span.lo) as usize..offset(span.hi) as usize)?;
        let read = crate::regex_grammar::template(text, span.lo);
        for (official, at, message) in read.errors {
            self.report_official(official, at, message);
        }
        let maybe = self.types.union(&[well_known::STRING, well_known::UNDEFINED]);
        let property = |(name, is_sure)| Property::new(name, if is_sure { well_known::STRING } else { maybe });
        let properties = read.groups.into_iter().map(property).collect();
        Some(self.types.intern(Type::Object { properties, calls: Vec::new() }))
    }

    /// Whether `parameter` is the type parameter of the tag of the patterns.
    fn is_of_patterns(&self, parameter: u32) -> bool {
        let declared = self.types.declared_param(parameter);
        self.type_param(declared).name == PARAMETER
            && self
                .type_param_ids
                .iter()
                .any(|((file, _), id)| *id == declared && self.modules[*file].name.starts_with(FOLDER))
    }
}
