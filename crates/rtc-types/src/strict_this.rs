//! What `this` means where the strict-mode rules walk, and `this` without a known type (`strict::free-this`).

use rtc_swc::ast::{Prop, PropOrSpread};
use rtc_swc::common::Span;

use crate::strict_rules::Rules;

/// The official number of `this` whose type is implicitly `any`.
const FREE_THIS_OFFICIAL: u32 = 2683;

/// The official number of a member read from a value that is `undefined`.
const POSSIBLY_UNDEFINED_OFFICIAL: u32 = 2532;

/// What `this` means where the walk is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ThisContext {
    /// The top level of a module.
    Module,
    /// A class member, or an arrow inside one.
    Class,
    /// A plain function.
    Function,
    /// A plain function that declares the type of `this` with a `this` parameter.
    TypedFunction,
    /// A method of an object literal, which another object may call.
    LiteralMethod,
}

impl Rules<'_> {
    /// Whether `this` has a type where the walk is.
    pub(crate) fn has_this(&self) -> bool {
        matches!(self.this.last(), Some(ThisContext::Class | ThisContext::TypedFunction))
    }

    /// `this` outside a class: the official compiler's TS2683 too in a function without a `this` parameter.
    pub(crate) fn free_this(&mut self, span: Span) {
        let context = *self.this.last().unwrap_or(&ThisContext::Module);
        let label = match context {
            ThisContext::Module => "'this' at the top level of a module",
            ThisContext::LiteralMethod => "'this' in a method of an object literal",
            _ => "'this' in a plain function",
        };
        let message = "'this' outside a class has no known type".to_owned();
        self.emit_at("strict::free-this", span, message, label.to_owned());
        if context == ThisContext::Function
            && let Some(last) = self.out.last_mut()
        {
            last.official = FREE_THIS_OFFICIAL;
        }
    }

    /// A member of `this` outside a class. At the top level `this` is `undefined`.
    pub(crate) fn member_of_free_this(&mut self, span: Span) {
        self.free_this(span);
        if self.this.last().is_none_or(|context| *context == ThisContext::Module)
            && let Some(last) = self.out.last_mut()
        {
            last.official = POSSIBLY_UNDEFINED_OFFICIAL;
        }
    }
}

/// The span of the getter or the setter that a property of an object literal is.
pub(crate) fn accessor(prop: &PropOrSpread) -> Option<Span> {
    match prop {
        PropOrSpread::Prop(prop) => match prop.as_ref() {
            Prop::Getter(getter) => Some(getter.function.span),
            Prop::Setter(setter) => Some(setter.function.span),
            _ => None,
        },
        PropOrSpread::Spread(_) => None,
    }
}
