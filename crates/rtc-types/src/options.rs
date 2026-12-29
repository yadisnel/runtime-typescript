//! `type::option-undefined` (029): an `Option` of `rt:result` whose value could only be `undefined` says the same with
//! a value as without one, so no program has that type, written or as the result of a call.

use rtc_swc::common::Span;

use crate::binder::Checker;
use crate::codes;
use crate::intern::{TypeId, well_known};

/// The module of the types.
const MODULE: &str = "rt:result/mod.ts";
/// The type of either case, and the class of the case that has a value.
const NAMES: [&str; 2] = ["Option", "Some"];

impl Checker {
    /// Notes `generic`, declared as `name`, when it is one of the types of an option.
    pub(crate) fn note_option_type(&mut self, name: &str, generic: u32) {
        // The files of the library are not modules of the program.
        let Some(module) = self.modules.get(self.file).map(|module| &module.name) else { return };
        if module == MODULE && NAMES.contains(&name) {
            self.declared.option_types.insert(generic);
        }
    }

    /// Reports the option `generic` written at `at` with `value` as the type of its value.
    pub(crate) fn check_written_option(&mut self, generic: u32, value: Option<TypeId>, at: Span) {
        if value == Some(well_known::UNDEFINED) && self.declared.option_types.contains(&generic) {
            self.report_option(at);
        }
    }

    /// Reports `ty`, the result of the call at `at`, when it is an option of `undefined`.
    pub(crate) fn check_option_result(&mut self, ty: TypeId, at: Span) {
        if self.declared.option_types.is_empty() {
            return;
        }
        let is_option = |member: TypeId| {
            let reference = self.types.reference_of(member);
            reference.is_some_and(|(generic, args)| {
                self.declared.option_types.contains(&generic) && args == [well_known::UNDEFINED]
            })
        };
        if self.types.members(ty).into_iter().any(is_option) {
            self.report_option(at);
        }
    }

    fn report_option(&mut self, at: Span) {
        let message = "An 'Option' of 'undefined' is the same with a value as without one.".to_owned();
        self.report(codes::OPTION_UNDEFINED, at, message);
    }
}
