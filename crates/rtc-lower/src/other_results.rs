//! The functions that an object of another type has under the name that a program calls. A call of `next`
//! asks every shape and class with a `next`, `{ next: async () => "x" }` among them, and the result of some is never what
//! the call gives. Such an object does not get there, so its path throws `ERR_BAD_CAST`.

use rtc_ir::Type;

use crate::context::ModuleCx;
use crate::integers::is_number;

/// What a value is, for the types whose values are never of another kind.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// An object, a list or a function.
    Object,
    Promise,
    Number,
    Boolean,
    Text,
    BigInt,
    Symbol,
    /// `undefined` or `null`.
    Nothing,
}

fn kind(ty: &Type) -> Option<Kind> {
    Some(match ty {
        Type::Ptr | Type::Struct(_) | Type::Array(_) | Type::Closure(_) => Kind::Object,
        Type::Promise(_) => Kind::Promise,
        Type::I1 => Kind::Boolean,
        Type::Str => Kind::Text,
        Type::BigInt => Kind::BigInt,
        Type::Symbol => Kind::Symbol,
        Type::Undefined | Type::Void | Type::Null => Kind::Nothing,
        ty if is_number(ty) => Kind::Number,
        _ => return None,
    })
}

impl ModuleCx<'_> {
    /// Whether a function that gives a `given` never gives a `wanted`. One that gives nothing may be one that never
    /// returns, which goes anywhere, and a promise is an `object` too.
    pub fn never_gives(&self, given: &Type, wanted: &Type) -> bool {
        let (values, wanted_kinds) = (self.values_of(given), self.kinds_of_all(wanted));
        let is_apart = |value: &Type| {
            let own = kind(value);
            let is_object = own == Some(Kind::Promise) && wanted_kinds.contains(&Some(Kind::Object));
            own.is_some() && !is_object && !wanted_kinds.contains(&own) && !self.fits(value, wanted)
        };
        let is_told = !wanted_kinds.contains(&None) && wanted_kinds.iter().any(|kind| *kind != Some(Kind::Nothing));
        is_told && !self.is_unknown(given) && !values.is_empty() && values.iter().all(is_apart)
    }

    /// The same where the call wants an iterator or a step of one, a `wanted`: a promise is neither.
    pub fn never_steps(&self, given: &Type, wanted: &Type) -> bool {
        let values = self.values_of(given);
        let is_promise = |value: &Type| matches!(value, Type::Promise(_));
        !values.is_empty() && values.iter().all(is_promise) || self.never_gives(given, wanted)
    }

    /// Whether every function that `held`, the type of a field, has never gives what the ones of the type `wanted` do.
    pub fn holds_other_function(&self, held: &Type, wanted: &Type) -> bool {
        let Some(wanted) = self.closure_in(wanted) else { return false };
        let values = self.values_of(held);
        let is_other = |value: &Type| match value {
            Type::Closure(signature) => self.never_gives(&signature.ret, &wanted.ret),
            _ => false,
        };
        !values.is_empty() && values.iter().all(is_other)
    }

    /// The members of `ty` besides `undefined` and `null`.
    fn values_of(&self, ty: &Type) -> Vec<Type> {
        self.members(ty).into_iter().filter(|member| kind(member) != Some(Kind::Nothing)).collect()
    }

    fn kinds_of_all(&self, ty: &Type) -> Vec<Option<Kind>> {
        self.members(ty).iter().map(kind).collect()
    }
}
