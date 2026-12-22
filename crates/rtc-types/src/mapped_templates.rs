//! The template of a mapped type whose keys are not known yet (`{ [K in keyof T]: X }`).

use rtc_swc::ast::TsMappedType;

use crate::binder::Checker;
use crate::intern::{Type, TypeId};

impl Checker {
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
