//! The members of `Object` that a type declares and the object behind it may only inherit, as in
//! `const shown: { toString(): string } = {}`.

use rtc_analysis::inherited::is_inherited;
use rtc_ir::{Type, Value};
use rtc_swc::common::Span;
use rtc_types::intern::TypeId;

use crate::classes::Member;
use crate::context::{FunctionCx, Lower};
use crate::text::{LOCAL_TEXT, TEXT};

impl FunctionCx<'_, '_> {
    /// Whether `object`, of one of the types `receivers`, may have no member `name` but the one of `Object`.
    pub fn may_inherit(&self, object: Value, receivers: &[TypeId], name: &str) -> bool {
        if !is_inherited(name) || !self.holders(object, receivers, Member::method(name)).others {
            return false;
        }
        let shapes = self.cx.shapes();
        let instances = &self.cx.shared.instances;
        let has_field =
            |shape: usize| shapes.shapes[shape].layout.field(name).is_some_and(|field| !field.absence.has_bit());
        let known = self.exact.get(&object).copied().or_else(|| self.cx.class_of(self.body.type_of(object)));
        if let Some(class) = known {
            return !has_field(instances.classes[class].shape);
        }
        let has_method = |shape: usize| {
            instances.of_shape(shape).is_some_and(|key| self.cx.owner(key, Member::method(name)).is_some())
        };
        self.may_be_dynamic(object, receivers)
            || self.cx.admitted_with(receivers, name).iter().any(|shape| !has_field(*shape) && !has_method(*shape))
    }

    /// Whether the call without arguments of the member `name` of `object` gives a text that `Object` may have to give.
    pub fn is_inherited_text(
        &mut self,
        object: Value,
        (receivers, name): (&[TypeId], &str),
        span: Span,
    ) -> Lower<bool> {
        if name != TEXT && name != LOCAL_TEXT {
            return Ok(false);
        }
        Ok(match self.property_type(receivers, name, span)? {
            None => name == TEXT,
            Some(Type::Closure(signature)) => signature.ret == Type::Str && self.may_inherit(object, receivers, name),
            Some(_) => false,
        })
    }
}
