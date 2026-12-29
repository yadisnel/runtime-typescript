//! The parts of an argument that a `const` type parameter takes (007 T006): `define({ options: { mode: ["a", "b"] } })`
//! for `define<const O>(given: { options: O })` reads what `options` has as with `as const`, and the rest of the object as
//! any other argument.

use rtc_swc::ast::{Expr, ObjectLit, Prop, PropOrSpread};

use crate::binder::Checker;
use crate::flow::unparenthesized;
use crate::intern::{Type, TypeId};

/// The properties `key: value` of an object literal, with their names.
fn written(object: &ObjectLit) -> impl Iterator<Item = (String, &Expr)> {
    object.props.iter().filter_map(|prop| {
        let PropOrSpread::Prop(prop) = prop else { return None };
        let Prop::KeyValue(pair) = prop.as_ref() else { return None };
        Some((crate::classes::prop_name(&pair.key)?, &*pair.value))
    })
}

impl Checker {
    /// The type of `argument`, given for a parameter declared as `declared`, where the context asks for `context`.
    pub(crate) fn check_const_parts(&mut self, argument: &Expr, declared: TypeId, context: Option<TypeId>) -> TypeId {
        if self.takes_const(declared) {
            return self.const_context(argument, context);
        }
        let ty = self.check_expr(argument, context);
        let Expr::Object(object) = unparenthesized(argument) else { return ty };
        let parts: Vec<(String, &Expr, TypeId)> = written(object)
            .filter_map(|(name, value)| {
                let part = self.contextual_property(declared, &name)?;
                self.has_const_part(value, part).then_some((name, value, part))
            })
            .collect();
        let (false, Type::Object { mut properties, calls }) = (parts.is_empty(), self.types.get(ty).clone()) else {
            return ty;
        };
        for (name, value, part) in parts {
            let wanted = context.and_then(|ty| self.contextual_property(ty, &name));
            let reported = self.diagnostics.len();
            let read = self.check_const_parts(value, part, wanted);
            // Its errors were said when the whole object was read.
            self.diagnostics.truncate(reported);
            if let Some(property) = properties.iter_mut().find(|property| property.name == name) {
                property.ty = read;
            }
        }
        let read = self.types.object_like(ty, Type::Object { properties, calls });
        self.ir.expression(self.file, argument, read);
        read
    }

    /// Whether a `const` type parameter takes `value`, given for `declared`, or a property written in it.
    fn has_const_part(&mut self, value: &Expr, declared: TypeId) -> bool {
        if self.takes_const(declared) {
            return true;
        }
        let Expr::Object(object) = unparenthesized(value) else { return false };
        written(object).any(|(name, value)| {
            self.contextual_property(declared, &name).is_some_and(|part| self.has_const_part(value, part))
        })
    }
}
