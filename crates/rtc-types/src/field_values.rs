//! The types of fields without an annotation (007 FR-004): a field has the type of its initializer.

use rtc_swc::ast::{ClassProp, Expr};

use crate::binder::Checker;
use crate::intern::well_known;

impl Checker {
    /// Checks the initializer of a field without an annotation, whose class value the context may expect to fit a
    /// type, and keeps the type it gives the field for the reads after it.
    pub(crate) fn check_untyped_value(&mut self, id: u32, prop: &ClassProp, value: &Expr) {
        let name = self.class_key_name(&prop.key);
        let context = self.declared.class_context.filter(|_| prop.is_static);
        let context = context.zip(name.as_ref()).and_then(|(expected, name)| self.contextual_property(expected, name));
        let ty = self.check_expr(value, context);
        let Some(name) = name else { return };
        // One of a generic class names its type parameters, which each instance replaces.
        if ty == well_known::ERROR || !self.classes[id as usize].construct.type_params.is_empty() {
            return;
        }
        let keeps_literal = prop.readonly || context.is_some_and(|c| self.assignable(ty, c));
        let ty = if keeps_literal { ty } else { self.widened_value(value, ty) };
        self.declared.inferred_members.insert((id, prop.is_static, name), ty);
        if prop.is_static {
            self.record_class_shape(id);
        }
    }
}
