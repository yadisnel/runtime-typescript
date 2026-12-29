//! Functions that declare the type of `this` (003 FR-020): it is the first parameter of their code, which a call of a
//! member, `call`, `apply` and `bind` give. The other functions have none: a method read as a value takes the receiver
//! in its environment (see [`crate::function_members`]).

use rtc_analysis::model::Node;
use rtc_ir::{Signature, Type, Value};
use rtc_swc::common::Span;
use rtc_types::intern::{Parameter, Signature as Checked, Type as CheckedType, TypeId, well_known};

use crate::context::{FunctionCx, Lower, ModuleCx, Receiver, Scope};

/// The name of the parameter, which no other has.
const THIS: &str = "this";

/// Whether the first parameter of `call` is `this`.
pub(crate) fn has_receiver(call: &Checked) -> bool {
    call.params.first().is_some_and(|param| param.name == THIS)
}

/// The parameter `this` of type `ty`; a call through a type that declares none gives none.
pub(crate) fn receiver(ty: TypeId) -> Parameter {
    Parameter { name: THIS.to_owned(), ty, optional: true, rest: false }
}

/// The type that `call` declares for `this`; none for `void`, which says that it uses none.
fn declared(call: &Checked) -> Option<TypeId> {
    call.this.filter(|ty| *ty != well_known::VOID)
}

/// `calls` with `this` as the first parameter of each one when one of them declares its type.
pub(crate) fn received(calls: &[Checked]) -> Vec<Checked> {
    if calls.iter().all(|call| declared(call).is_none()) {
        return calls.to_vec();
    }
    let first = |call: &Checked| {
        if has_receiver(call) {
            return call.clone();
        }
        let this = receiver(declared(call).unwrap_or(well_known::UNKNOWN));
        Checked { params: [this].into_iter().chain(call.params.iter().cloned()).collect(), ..call.clone() }
    };
    calls.iter().map(first).collect()
}

impl ModuleCx<'_> {
    /// Whether the functions of the type `id` take `this` as their first parameter.
    pub fn takes_receiver(&self, id: TypeId) -> bool {
        self.call_of(id).is_some_and(|call| has_receiver(&call))
    }

    /// The type `id` of a method of a class, whose object is not one of its parameters although it declares its type.
    pub fn without_receiver(&self, id: TypeId) -> TypeId {
        let CheckedType::Object { properties, calls } = self.structure(self.concrete(id)) else { return id };
        if calls.iter().all(|call| call.this.is_none()) {
            return id;
        }
        let calls = calls.into_iter().map(|call| Checked { this: None, ..call }).collect();
        self.shared.types.borrow_mut().intern(CheckedType::Object { properties, calls })
    }
}

impl FunctionCx<'_, '_> {
    /// Takes the parameter `this`, of type `ty`, of the function at `span`, which is no method of the class around it.
    /// One that uses `this` and is called on nothing throws `ERR_BAD_CAST` (JD-101).
    pub fn take_receiver(&mut self, value: Value, ty: TypeId, span: Span) -> Lower<()> {
        let model = self.cx.shared.model;
        let is_used = model.function_at(Node::new(self.cx.file, span)).is_none_or(|id| model.uses_this(id));
        let value = if is_used {
            let ty = self.cx.value_type(ty, span)?;
            let given = self.taken(value, &ty, true);
            self.convert(given, &ty, span)?
        } else {
            value
        };
        self.this = Some(Receiver::Value(value));
        self.scope = self.scope.map(|scope| Scope { is_static: false, key: None, ..scope });
        Ok(())
    }

    /// `args`, the arguments of a call of a function with the signature `signature`, after `given`, the object it is
    /// called on; `undefined` for a call that has none.
    pub fn after_receiver(
        &mut self,
        given: Option<Value>,
        signature: &Signature,
        args: Vec<Value>,
        span: Span,
    ) -> Lower<Vec<Value>> {
        let Some(ty) = signature.this() else { return Ok(args) };
        let this = self.as_receiver(given, ty, span)?;
        Ok([this].into_iter().chain(args).collect())
    }

    /// `given` as the parameter `this` of type `ty`.
    pub fn as_receiver(&mut self, given: Option<Value>, ty: &Type, span: Span) -> Lower<Value> {
        let given = given.unwrap_or_else(|| self.undefined());
        let given = self.taken(given, ty, true);
        self.convert(given, ty, span)
    }
}
