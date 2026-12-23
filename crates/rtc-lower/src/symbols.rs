//! The symbols as values (019 FR-001): the ones that `Symbol(…)` makes, the well-known ones and what describes them.

use rtc_ir::{Field, Type, Value};
use rtc_swc::ast::{Expr, MemberExpr, MemberProp};
use rtc_swc::common::Span;

use crate::alloc::REGION_HEAP;
use crate::assign::Reference;
use crate::context::{FunctionCx, Lower};
use crate::exprs::bare;

/// The member of a symbol that is not a method.
pub(crate) const DESCRIPTION: &str = "description";

/// The names of the well-known symbols, in the order of the runtime.
const WELL_KNOWN: [&str; 15] = [
    "asyncDispose",
    "asyncIterator",
    "dispose",
    "hasInstance",
    "isConcatSpreadable",
    "iterator",
    "match",
    "matchAll",
    "replace",
    "search",
    "species",
    "split",
    "toPrimitive",
    "toStringTag",
    "unscopables",
];

impl FunctionCx<'_, '_> {
    /// The symbol that `member` is, when it is a well-known one: `Symbol.iterator`.
    pub fn known_symbol(&mut self, member: &MemberExpr) -> Option<Value> {
        let (Expr::Ident(object), MemberProp::Ident(name)) = (bare(&member.obj), &member.prop) else { return None };
        if *object.sym != *"Symbol" || self.cx.referred(object).is_some() {
            return None;
        }
        let (at, _) = (0..).zip(WELL_KNOWN).find(|(_, known)| **known == *name.sym)?;
        let at = self.int(Type::I32, at);
        Some(self.call_runtime("rt_symbol_known", vec![at]))
    }

    /// The new symbol that `description`, the argument of `symbolOf` at `span`, describes: `undefined`, or anything with
    /// a text.
    pub fn symbol_of(&mut self, description: &Expr, span: Span) -> Lower<Value> {
        let types = self.cx.given(span);
        let value = self.expr(description)?;
        let text = |f: &mut Self, value| {
            let is_missing = f.ty(value) == Type::Undefined;
            let text = if is_missing { value } else { f.text_of(value, &types, REGION_HEAP, span)? };
            Ok(f.cast(text, &Type::Ptr))
        };
        let text = match self.ty(value) {
            Type::Union(_) => self.per_member(value, &Type::Ptr, |f, inner, _| text(f, inner).map(Some))?,
            _ => text(self, value)?,
        };
        Ok(self.call_runtime("rt_symbol_new", vec![text]))
    }

    /// The place of the text that describes `symbol`, which the runtime writes after its header.
    pub fn description(&mut self, symbol: Value) -> Reference {
        let ty = self.cx.union(&[Type::Str, Type::Undefined]);
        let shape =
            self.cx.shape("@symbol", vec![Field { name: DESCRIPTION.to_owned(), ty: ty.clone(), optional: false }]);
        let object = self.cast(symbol, &Type::Ptr);
        Reference::Position { tuple: self.cast(object, &shape), field: 0, ty }
    }

    /// Throws the `TypeError` of a symbol where a string is needed, or a number, and gives a value of type `ty` for the
    /// code that does not run.
    pub fn never_converted(&mut self, is_number: bool, ty: Type) -> Value {
        let is_number = self.int(Type::I32, is_number.into());
        self.call_runtime("rt_symbol_convert_fail", vec![is_number]);
        self.never(ty)
    }
}
