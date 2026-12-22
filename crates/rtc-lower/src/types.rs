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
        let shared = self.shared;
        let types = &shared.objects.types;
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
            Checked::Object { calls, .. } if calls.is_empty() => Type::Ptr,
            Checked::Array { element, .. } => Type::array(self.value_type(*element, span)?),
            Checked::Tuple { elements, .. } => self.tuple(elements, span)?,
            _ => return self.fail(span, format!("a value of type `{}`", types.display(id))),
        })
    }

    /// The type of the result of a function: `void` when it gives no value.
    pub fn return_type(&mut self, id: TypeId, span: Span) -> Lower<Type> {
        let shared = self.shared;
        match shared.objects.types.get(id) {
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
            let ty = self.value_type(param.ty, span)?;
            params.push(if param.optional { self.union(&[ty, Type::Undefined]) } else { ty });
        }
        Ok(rtc_ir::Signature { params, ret: self.return_type(signature.ret, span)? })
    }

    /// The signature of a function whose checker's type is `id`, which has one.
    pub fn signature_of(&mut self, id: TypeId, span: Span) -> Lower<rtc_ir::Signature> {
        let shared = self.shared;
        match shared.objects.types.get(id) {
            Checked::Object { calls, .. } if calls.len() == 1 => self.signature(&calls[0], span),
            _ => self.fail(span, "a function with overloads"),
        }
    }

    /// The types of the parameters of a function whose checker's type is `id`.
    pub fn parameter_types(&self, id: TypeId) -> Vec<TypeId> {
        match self.types().get(id) {
            Checked::Object { calls, .. } => calls.iter().take(1).flat_map(|c| &c.params).map(|p| p.ty).collect(),
            _ => Vec::new(),
        }
    }

    /// Whether the function whose checker's type is `id` ends in a rest parameter.
    pub fn has_rest(&self, id: TypeId) -> bool {
        let types = self.types();
        types.members(id).into_iter().any(|member| match types.get(member) {
            Checked::Object { calls, .. } => calls.iter().any(|c| c.params.last().is_some_and(|p| p.rest)),
            _ => false,
        })
    }

    /// The types of the element at `position` of the arrays and the tuples among `types`.
    pub fn element_types(&self, types: &[TypeId], position: usize) -> Vec<TypeId> {
        let members = types.iter().flat_map(|ty| self.types().members(*ty));
        let elements = members.filter_map(|member| match self.types().get(member) {
            Checked::Array { element, .. } => Some(*element),
            Checked::Tuple { elements, .. } => elements.get(position).copied(),
            _ => None,
        });
        elements.collect()
    }

    /// The type of the field at `position` of an object.
    pub fn field_of(&self, object: &Type, position: usize) -> Type {
        match object {
            Type::Struct(shape) => self.out.shapes[*shape as usize].fields[position].ty.clone(),
            other => other.clone(),
        }
    }

    /// The members of `ty`: those of a union, or itself.
    pub fn members(&self, ty: &Type) -> Vec<Type> {
        match ty {
            Type::Union(id) => self.out.unions[*id as usize].clone(),
            ty => vec![ty.clone()],
        }
    }

    /// The signature of the functions `ty` holds, when they all have the same one.
    pub fn closure_in(&self, ty: &Type) -> Option<rtc_ir::Signature> {
        let members = self.members(ty);
        let mut closures = members.iter().filter_map(|m| if let Type::Closure(s) = m { Some(&**s) } else { None });
        closures.next().filter(|_| closures.next().is_none()).cloned()
    }

    /// Whether a value of type `member` can be a `target`: as it is, or a function through an adapter.
    pub fn fits(&self, member: &Type, target: &Type) -> bool {
        self.members(target).contains(member)
            || (matches!(member, Type::Closure(_)) && self.closure_in(target).is_some())
    }

    /// The text of `ty`, the same one in every module: the number of a shape or of a union is of this module only.
    pub fn identity(&self, ty: &Type) -> String {
        let all = |types: &[Type], between| types.iter().map(|ty| self.identity(ty)).collect::<Vec<_>>().join(between);
        match ty {
            Type::Struct(shape) => self.out.shapes[*shape as usize].name.clone(),
            Type::Union(id) => format!("({})", all(&self.out.unions[*id as usize], "|")),
            Type::Array(element) => format!("array<{}>", self.identity(element)),
            Type::Promise(value) => format!("promise<{}>", self.identity(value)),
            Type::Closure(signature) => {
                format!("closure<({})->{}>", all(&signature.params, ","), self.identity(&signature.ret))
            }
            ty => ty.to_string(),
        }
    }

    /// The type of a value of one of `members`: the only one, or the union of all, the same one whatever their
    /// order and in every module. `null` and `undefined` come last.
    pub fn union(&mut self, members: &[Type]) -> Type {
        let mut flat: Vec<Type> = members.iter().flat_map(|m| self.members(m)).collect();
        flat.sort_by_cached_key(|ty| (is_unit(ty), self.identity(ty)));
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
