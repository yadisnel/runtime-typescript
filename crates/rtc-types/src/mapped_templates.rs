//! The template of a mapped type whose keys are not known yet (`{ [K in keyof T]: X }`).

use rtc_swc::ast::TsMappedType;

use crate::binder::Checker;
use crate::intern::{Type, TypeId};

impl Checker {
    /// The same for a mapped type whose `keys` are known, where it is written: what is wrong for any of them is said of the
    /// mapped name, and not of each key.
    pub(crate) fn check_known_template(&mut self, mapped: &TsMappedType, keys: TypeId) {
        if !self.reads_again() && self.deferred_params.is_empty() && self.declared.substituted.is_empty() {
            self.check_mapped_template(mapped, keys);
        }
    }

    /// Reads the template of a mapped type over the `keys` of a type parameter for the errors in it, with the mapped
    /// name standing for any of them. A template inside it is left alone: a type that names itself in its template
    /// has no end.
    pub(crate) fn check_mapped_template(&mut self, mapped: &TsMappedType, keys: TypeId) {
        let Some(template) = mapped.type_ann.as_deref().filter(|_| self.declared.open_templates == 0) else { return };
        self.declared.open_templates += 1;
        let key = self.type_param_id(&mapped.type_param);
        self.types.set_constraint(key, keys);
        let named = self.types.intern(Type::Param(key));
        self.push_scope();
        self.declare_type(&mapped.type_param.name.sym, named);
        self.resolve(template);
        self.pop_scope();
        self.declared.open_templates -= 1;
    }
}
