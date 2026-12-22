//! The IR types of the checker's types.

use rtc_ir::Type;
use rtc_swc::common::Span;
use rtc_types::intern::{Signature, Type as Checked, TypeId};

use crate::context::{Lower, ModuleCx};
use crate::ssa::index;

impl ModuleCx<'_> {
    /// The type of a value of the checker's type `id`. The result of a `void` function is `undefined` as a value, and
    /// a place of type `never` holds no value at all.
    pub fn value_type(&mut self, id: TypeId, span: Span) -> Lower<Type> {
        let types = &self.program().types;
        Ok(match types.get(id) {
            Checked::Void | Checked::Undefined | Checked::Never => Type::Undefined,
            Checked::Null => Type::Null,
            Checked::Boolean | Checked::BooleanLiteral(_) => Type::I1,
            Checked::Number | Checked::NumberLiteral(_) => Type::F64,
            Checked::String | Checked::StringLiteral(_) => Type::Str,
            Checked::BigInt => Type::BigInt,
            Checked::EnumMember { value, .. } => self.value_type(*value, span)?,
            Checked::Union(members) => {
                let members = members.iter().map(|m| self.value_type(*m, span)).collect::<Lower<Vec<_>>>()?;
                self.union(&members)
            }
            Checked::Object { properties, calls } if properties.is_empty() && calls.len() == 1 => {
                let signature = self.signature(&calls[0], span)?;
                Type::Closure(Box::new(signature))
            }
            _ => return self.fail(span, format!("a value of type `{}`", types.display(id))),
        })
    }

    /// The type of the result of a function: `void` when it gives no value.
    pub fn return_type(&mut self, id: TypeId, span: Span) -> Lower<Type> {
        match self.program().types.get(id) {
            Checked::Void | Checked::Never => Ok(Type::Void),
            _ => self.value_type(id, span),
        }
    }

    /// The signature of the calls of a function: an optional parameter also takes `undefined`.
    pub fn signature(&mut self, signature: &Signature, span: Span) -> Lower<rtc_ir::Signature> {
        if !signature.type_params.is_empty() {
            return self.fail(span, "a generic function");
        }
        let mut params = Vec::new();
        for param in &signature.params {
            if param.rest {
                return self.fail(span, "a rest parameter");
            }
            let ty = self.value_type(param.ty, span)?;
            params.push(if param.optional { self.union(&[ty, Type::Undefined]) } else { ty });
        }
        Ok(rtc_ir::Signature { params, ret: self.return_type(signature.ret, span)? })
    }

    /// The signature of a function whose checker's type is `id`, which has one.
    pub fn signature_of(&mut self, id: TypeId, span: Span) -> Lower<rtc_ir::Signature> {
        match self.program().types.get(id) {
            Checked::Object { calls, .. } if calls.len() == 1 => self.signature(&calls[0], span),
            _ => self.fail(span, "a function with overloads"),
        }
    }

    /// The members of `ty`: those of a union, or itself.
    pub fn members(&self, ty: &Type) -> Vec<Type> {
        match ty {
            Type::Union(id) => self.out.unions[*id as usize].clone(),
            ty => vec![ty.clone()],
        }
    }

    /// The type of a value of one of `members`: the only one, or the union of all, the same one whatever their
    /// order. `null` and `undefined` come last.
    pub fn union(&mut self, members: &[Type]) -> Type {
        let mut flat: Vec<Type> = members.iter().flat_map(|m| self.members(m)).collect();
        flat.sort_by_cached_key(|ty| (is_unit(ty), ty.to_string()));
        flat.dedup();
        if let [only] = flat.as_slice() {
            return only.clone();
        }
        let found = self.out.unions.iter().position(|u| *u == flat);
        let id = found.unwrap_or_else(|| {
            self.out.unions.push(flat);
            self.out.unions.len() - 1
        });
        Type::Union(index(id))
    }
}

/// Whether the type has a single value.
pub(crate) fn is_unit(ty: &Type) -> bool {
    matches!(ty, Type::Null | Type::Undefined)
}
