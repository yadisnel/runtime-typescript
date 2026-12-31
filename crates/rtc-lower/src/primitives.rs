//! The primitive value of an object, as the `ToPrimitive` of ECMAScript gives it: what the object's
//! `[Symbol.toPrimitive]` returns, or else its `valueOf` or its `toString`, in the order that the use asks for.

use rtc_ir::{Op, Type, Value};
use rtc_swc::common::Span;
use rtc_types::intern::TypeId;

use crate::alloc::REGION_HEAP;
use crate::classes::Member;
use crate::context::{FunctionCx, Lower};
use crate::instances::ClassKey;
use crate::text::{TEXT, is_no_primitive};

const TO_PRIMITIVE: &str = "[Symbol.toPrimitive]";
const VALUE_OF: &str = "valueOf";

/// What a use wants of an object, which is the argument that its `[Symbol.toPrimitive]` gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hint {
    /// A text: a template or `String(object)`.
    Text,
    /// A number: `+object` or an order.
    Number,
    /// Any of them: a sum.
    Either,
}

impl Hint {
    fn name(self) -> &'static str {
        match self {
            Self::Text => "string",
            Self::Number => "number",
            Self::Either => "default",
        }
    }
}

/// What makes a result of a primitive value.
type Then<'t> = &'t dyn Fn(&mut FunctionCx<'_, '_>, Value) -> Lower<Value>;

impl FunctionCx<'_, '_> {
    /// What `then` makes, as a `result`, of the primitive of `object`, which has one of the types `types`.
    pub fn with_primitive(
        &mut self,
        object: Value,
        (types, hint): (&[TypeId], Hint),
        (result, span): (&Type, Span),
        then: Then<'_>,
    ) -> Lower<Value> {
        let ty = self.ty(object);
        if matches!(ty, Type::Array(_)) || matches!(ty, Type::Struct(shape) if self.is_tuple(shape)) {
            let text = self.text_of(object, types, REGION_HEAP, span)?;
            return then(self, text);
        }
        let value = self.never_a_list(object, "the primitive of an `Iterable` that may be a list", span);
        if self.may_be_list(value, types) {
            return self.as_list_or(
                value,
                (result, span),
                |f, list| {
                    let text = f.text_of_list(list, REGION_HEAP, span)?;
                    then(f, text)
                },
                |f| f.primitive_of_object(value, (types, hint), (result, span), then),
            );
        }
        self.primitive_of_object(value, (types, hint), (result, span), then)
    }

    /// The same for an object that is no list.
    fn primitive_of_object(
        &mut self,
        object: Value,
        (types, hint): (&[TypeId], Hint),
        (result, span): (&Type, Span),
        then: Then<'_>,
    ) -> Lower<Value> {
        let member = Member::method(TO_PRIMITIVE);
        let holders = self.holders(object, types, member);
        let of_method = |f: &mut Self, key| {
            let hint = f.string(hint.name());
            let value = f.returned(object, (key, member), &[hint], span)?;
            then(f, value)
        };
        self.by_class(object, &holders, (result, span), of_method, |f| {
            f.by_property(object, (types, TO_PRIMITIVE, hint), (result, span), then, &|f| {
                f.ordinary_primitive(object, (types, hint), (result, span), then)
            })
        })
    }

    /// The same for one without `[Symbol.toPrimitive]`.
    fn ordinary_primitive(
        &mut self,
        object: Value,
        (types, hint): (&[TypeId], Hint),
        (result, span): (&Type, Span),
        then: Then<'_>,
    ) -> Lower<Value> {
        let of_text = |f: &mut Self| {
            let text = f.text_of_object(object, types, span)?;
            then(f, text)
        };
        if hint == Hint::Text {
            return of_text(self);
        }
        let member = Member::method(VALUE_OF);
        let holders = self.holders(object, types, member);
        let of_method = |f: &mut Self, key| {
            // A date in a sum is its text.
            if hint == Hint::Either && f.derives_from_date(key) {
                return of_text(f);
            }
            let value = f.returned(object, (key, member), &[], span)?;
            f.unless_object(value, result, then, &of_text)
        };
        self.by_class(object, &holders, (result, span), of_method, |f| {
            f.by_property(object, (types, VALUE_OF, hint), (result, span), then, &of_text)
        })
    }

    /// The text of `value`, which the `toString` of `object` returned; when it is an object, that of what the `valueOf`
    /// of `object` returns, which throws when it is one too.
    pub(crate) fn text_or_value(
        &mut self,
        value: Value,
        (object, types): (Value, &[TypeId]),
        span: Span,
    ) -> Lower<Value> {
        let text = |f: &mut FunctionCx<'_, '_>, value| f.text_of(value, &[], REGION_HEAP, span);
        let none = |f: &mut Self| {
            f.wrong_property(TEXT);
            Ok(f.never(Type::Str))
        };
        self.unless_object(value, &Type::Str, &text, &|f| {
            let member = Member::method(VALUE_OF);
            let holders = f.holders(object, types, member);
            let of_method = |f: &mut Self, key| {
                let value = f.returned(object, (key, member), &[], span)?;
                f.unless_object(value, &Type::Str, &text, &none)
            };
            f.by_class(object, &holders, (&Type::Str, span), of_method, |f| {
                f.by_property(object, (types, VALUE_OF, Hint::Text), (&Type::Str, span), &text, &none)
            })
        })
    }

    fn derives_from_date(&self, key: ClassKey) -> bool {
        self.cx.shared.instances.ancestry(key).iter().any(|key| self.is_date(*key))
    }

    /// What `then` makes of `value` when it is a primitive, and what `other` makes when it is an object. An object type
    /// may admit both: a string has every member of `{ valueOf(): unknown }`.
    fn unless_object(
        &mut self,
        value: Value,
        result: &Type,
        then: Then<'_>,
        other: &dyn Fn(&mut Self) -> Lower<Value>,
    ) -> Lower<Value> {
        let ty = self.ty(value);
        if is_no_primitive(&ty) {
            return other(self);
        }
        if !self.cx.members(&ty).iter().any(is_no_primitive) {
            return then(self, value);
        }
        self.per_member(value, result, |f, inner, member| {
            if is_no_primitive(member) { other(f).map(Some) } else { then(f, inner).map(Some) }
        })
    }

    /// What the method `member` of `object`, of the class `key` or of one that extends it, returns.
    pub(crate) fn returned(
        &mut self,
        object: Value,
        (key, member): (ClassKey, Member<'_>),
        values: &[Value],
        span: Span,
    ) -> Lower<Value> {
        let ret = self.cx.member(key, member, span)?.signature.ret;
        self.invoke(object, (key, member), values, (&ret, span))
    }

    /// What `then` makes of what the function that `object` holds in its property `name` returns, and what `other`
    /// makes when there is no such function or it returns an object.
    fn by_property(
        &mut self,
        object: Value,
        (types, name, hint): (&[TypeId], &str, Hint),
        (result, span): (&Type, Span),
        then: Then<'_>,
        other: &dyn Fn(&mut Self) -> Lower<Value>,
    ) -> Lower<Value> {
        self.with_field(object, (types, name, span), result, |f, held| {
            let Some((closure, Type::Closure(signature))) = held.map(|held| (held, f.ty(held))) else {
                return other(f).map(Some);
            };
            let mut args = Vec::new();
            for (position, ty) in signature.params.iter().enumerate() {
                let is_hint = position == 0 && name == TO_PRIMITIVE;
                let value = if is_hint { f.string(hint.name()) } else { f.undefined() };
                args.push(f.convert(value, ty, span)?);
            }
            let value = f.call_op(Op::CallIndirect { closure, args }, signature.ret);
            f.unless_object(value, result, then, other).map(Some)
        })
    }
}
