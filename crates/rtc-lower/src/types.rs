//! The IR types of the checker's types.

use rtc_analysis::subst::{Env, apply, open};
use rtc_ir::Type;
use rtc_swc::common::Span;
use rtc_types::intern::{CONSTRUCT_KEY, Parameter, Property, Signature, Type as Checked, TypeId, well_known};

use crate::context::{Lower, ModuleCx};
use crate::integers::{ir_type, may_widen};
use crate::ssa::index;

impl ModuleCx<'_> {
    /// The structure of the type `id`.
    pub fn structure(&self, id: TypeId) -> Checked {
        self.shared.types.borrow().get(id).clone()
    }

    /// The members of the checker's type `id`: those of a union, or itself.
    pub fn type_members(&self, id: TypeId) -> Vec<TypeId> {
        self.shared.types.borrow().members(id)
    }

    /// `id` with the type arguments in force, and with the generic types it names replaced by what they are.
    pub fn concrete(&self, id: TypeId) -> TypeId {
        self.concrete_in(id, &self.env)
    }

    /// The same, with the type arguments `env`.
    pub fn concrete_in(&self, id: TypeId, env: &Env) -> TypeId {
        let id = self.stored_texts(id);
        let types = &mut *self.shared.types.borrow_mut();
        let mut id = apply(types, id, env);
        // What a generic alias expands to may be a union of instances of other generics.
        loop {
            let members = types.members(id);
            if !members.iter().any(|m| matches!(types.get(*m), Checked::Instance { .. })) {
                return id;
            }
            let members: Vec<TypeId> = members.into_iter().map(|m| open(types, m)).collect();
            id = types.union(&members);
        }
    }

    /// The type of a function whose checker's type is `id` when its own type parameters are those of `env`.
    pub fn instantiated(&self, id: TypeId, env: &Env) -> TypeId {
        let Checked::Object { properties, mut calls } = self.structure(id) else { return self.concrete_in(id, env) };
        for call in &mut calls {
            call.type_params.clear();
        }
        let id = self.shared.types.borrow_mut().intern(Checked::Object { properties, calls });
        self.concrete_in(id, env)
    }

    /// The type of the generic function `id` called with the type arguments `given`; any other type as it is.
    pub fn called_with(&self, id: TypeId, given: &[TypeId]) -> TypeId {
        let Checked::Object { properties, mut calls } = self.structure(id) else { return id };
        let [call] = calls.as_mut_slice() else { return id };
        let map: Vec<(u32, TypeId)> = call.type_params.drain(..).zip(given.iter().copied()).collect();
        if map.is_empty() {
            return id;
        }
        let types = &mut *self.shared.types.borrow_mut();
        let id = types.intern(Checked::Object { properties, calls });
        types.substitute(id, &map)
    }

    /// The property `name` of each object type among `receivers`.
    pub fn properties(&self, receivers: &[TypeId], name: &str) -> Vec<Property> {
        let types = self.shared.types.borrow();
        let members = receivers.iter().flat_map(|r| types.members(*r)).flat_map(|m| types.conjuncts(m));
        let named = members.filter_map(|m| match types.get(m) {
            Checked::Object { properties, .. } => properties.iter().find(|p| p.name == name).cloned(),
            _ => None,
        });
        let found: Vec<Property> = named.collect();
        drop(types);
        found.into_iter().map(|p| Property { ty: self.concrete(p.ty), ..p }).collect()
    }

    /// What a value of all the types `members` is stored as.
    fn stored_part(&mut self, members: &[TypeId], span: Span) -> Lower<Type> {
        let mut stored = Type::Ptr;
        for member in members {
            match self.value_type(*member, span)? {
                Type::Ptr => {}
                part => stored = part,
            }
        }
        Ok(stored)
    }

    /// The type of a value of the checker's type `id`. The result of a `void` function is `undefined` as a value, and
    /// a place of type `never` holds no value at all.
    pub fn value_type(&mut self, id: TypeId, span: Span) -> Lower<Type> {
        let id = self.concrete(id);
        if let Some(value) = self.promised(id) {
            return self.naming_itself(id, span, |cx| Ok(Type::promise(cx.settled_type(value, span)?)));
        }
        Ok(match self.structure(id) {
            Checked::Void | Checked::Undefined | Checked::Never => Type::Undefined,
            Checked::Null => Type::Null,
            Checked::Boolean | Checked::BooleanLiteral(_) => Type::I1,
            Checked::Number | Checked::NumberLiteral(_) => Type::F64,
            Checked::Native(native) => ir_type(native),
            Checked::String | Checked::StringLiteral(_) => Type::Str,
            Checked::BigInt => Type::BigInt,
            // Only the library writes `any`: what an iterator gives with `done: true`, for one.
            Checked::Unknown | Checked::Error => self.unknown(),
            Checked::EnumMember { value, .. } => self.value_type(value, span)?,
            Checked::Union(members) => {
                let members = self.without_empty_lists(&members).into_iter();
                let members = members.map(|m| self.value_type(m, span)).collect::<Lower<Vec<_>>>()?;
                self.union(&members)
            }
            Checked::Object { properties, calls } if properties.is_empty() && calls.len() == 1 => {
                self.naming_itself(id, span, |cx| Ok(Type::Closure(Box::new(cx.signature(&calls[0], span)?))))?
            }
            Checked::NonPrimitive => Type::Ptr,
            // A value is stored as the part that says how: the primitive of `string & { tag: 1 }`.
            Checked::Intersection(members) => self.stored_part(&members, span)?,
            Checked::Object { properties, calls } if calls.is_empty() => {
                // A type of construct signatures alone is the one of a function that makes an object.
                match properties.as_slice() {
                    [only] if only.name == CONSTRUCT_KEY => self.value_type(only.ty, span)?,
                    _ => self
                        .naming_itself(id, span, |cx| Ok(cx.view_type(id, &properties, span)?.unwrap_or(Type::Ptr)))?,
                }
            }
            Checked::Class(_) => {
                let class = self.program().classes.iter().find(|c| c.value == id);
                let Some(class) = class else { return self.fail(span, "a class of the library as a value") };
                let construct = class.construct.clone();
                Type::Closure(Box::new(self.signature(&construct, span)?))
            }
            Checked::Array { element, .. } => {
                self.naming_itself(id, span, |cx| Ok(Type::array(cx.value_type(element, span)?)))?
            }
            Checked::Tuple { shape, .. } if !shape.is_fixed() => {
                return self.fail(span, "a tuple with optional or rest elements");
            }
            Checked::Tuple { elements, .. } => self.naming_itself(id, span, |cx| cx.tuple(&elements, span))?,
            _ => {
                let shown = self.shared.types.borrow().display(id);
                return self.fail(span, format!("a value of type `{shown}`"));
            }
        })
    }

    /// The type of the result of a function: `void` when it gives no value.
    pub fn return_type(&mut self, id: TypeId, span: Span) -> Lower<Type> {
        match self.structure(self.concrete(id)) {
            Checked::Void | Checked::Never => Ok(Type::Void),
            _ => self.value_type(id, span),
        }
    }

    /// The signature of the calls of a function: an optional parameter also takes `undefined`.
    pub fn signature(&mut self, signature: &Signature, span: Span) -> Lower<rtc_ir::Signature> {
        if !signature.type_params.is_empty() {
            return self.fail(span, "a generic function as a value");
        }
        let mut params = Vec::new();
        for param in &self.taken(&signature.params) {
            let ty = self.value_type(param.ty, span)?;
            if param.rest && !matches!(ty, Type::Array(_)) {
                return self.fail(span, "this type of a rest parameter");
            }
            params.push(if param.optional { self.union(&[ty, Type::Undefined]) } else { ty });
        }
        Ok(rtc_ir::Signature { params, ret: self.return_type(signature.ret, span)? })
    }

    /// The signature of a function whose checker's type is `id`, which has one.
    pub fn signature_of(&mut self, id: TypeId, span: Span) -> Lower<rtc_ir::Signature> {
        match self.structure(self.concrete(id)) {
            Checked::Object { calls, .. } if calls.len() == 1 => self.signature(&calls[0], span),
            _ => self.fail(span, "a function with overloads"),
        }
    }

    /// Whether the values of the type `id` are functions.
    pub fn is_callable(&self, id: TypeId) -> bool {
        matches!(self.structure(self.concrete(id)), Checked::Object { calls, .. } if !calls.is_empty())
    }

    /// The parameters `params` as a call passes them: a rest parameter whose type is a tuple is one for each element.
    pub fn taken(&self, params: &[Parameter]) -> Vec<Parameter> {
        let mut out = params.to_vec();
        let Some(rest) = params.last().filter(|param| param.rest) else { return out };
        let Checked::Tuple { elements, shape, .. } = self.structure(self.concrete(rest.ty)) else { return out };
        out.pop();
        let named = elements.len() - usize::from(shape.rest);
        for (place, ty) in elements.into_iter().enumerate() {
            let is_rest = place >= named;
            let ty = if is_rest {
                self.shared.types.borrow_mut().intern(Checked::Array { element: ty, readonly: false })
            } else {
                ty
            };
            let optional = !is_rest && place >= named - shape.optional;
            out.push(Parameter { name: rest.name.clone(), ty, optional, rest: is_rest });
        }
        out
    }

    /// The types of the parameters of a function whose checker's type is `id`.
    pub fn parameter_types(&self, id: TypeId) -> Vec<TypeId> {
        match self.structure(self.concrete(id)) {
            Checked::Object { calls, .. } => {
                calls.iter().take(1).flat_map(|c| self.taken(&c.params)).map(|p| self.concrete(p.ty)).collect()
            }
            _ => Vec::new(),
        }
    }

    /// The checker's type of the result of a function whose checker's type is `id`.
    pub fn result_of(&self, id: TypeId) -> Option<TypeId> {
        match self.structure(self.concrete(id)) {
            Checked::Object { calls, .. } => calls.first().map(|call| self.concrete(call.ret)),
            _ => None,
        }
    }

    /// The part of the checker's type `ty` that has a signature to call.
    pub fn callable(&self, ty: TypeId) -> Option<TypeId> {
        let calls = |id: &TypeId| matches!(self.structure(*id), Checked::Object { calls, .. } if !calls.is_empty());
        self.type_members(ty).into_iter().find(calls)
    }

    /// Whether the function whose checker's type is `id` ends in a rest parameter.
    pub fn has_rest(&self, id: TypeId) -> bool {
        self.type_members(id).into_iter().any(|member| match self.structure(member) {
            Checked::Object { calls, .. } => {
                calls.iter().any(|c| self.taken(&c.params).last().is_some_and(|param| param.rest))
            }
            _ => false,
        })
    }

    /// The types of the element at `position` of the arrays and the tuples among `types`.
    pub fn element_types(&self, types: &[TypeId], position: usize) -> Vec<TypeId> {
        let members = types.iter().flat_map(|ty| self.type_members(*ty));
        let elements = members.filter_map(|member| match self.structure(member) {
            Checked::Array { element, .. } => Some(element),
            Checked::Tuple { elements, .. } => elements.get(position).copied(),
            _ => None,
        });
        elements.map(|ty| self.concrete(ty)).collect()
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

    /// The member of `ty` that is a promise; a union has one at most.
    pub fn promise_in(&self, ty: &Type) -> Option<Type> {
        self.members(ty).into_iter().find(|member| matches!(member, Type::Promise(_)))
    }

    /// Whether a value of type `member` can be a `target`: as it is, a function through an adapter, or a promise shown
    /// as another.
    pub fn fits(&self, member: &Type, target: &Type) -> bool {
        self.members(target).contains(member)
            || (matches!(member, Type::Closure(_)) && self.closure_in(target).is_some())
            || (matches!(member, Type::Promise(_)) && self.promise_in(target).is_some())
            || self.fits_held(member, target)
            || self.fits_view(member, target)
            || self.members(target).iter().any(|to| may_widen(member, to))
            || (member.is_object() && self.is_unknown(target))
    }

    /// The type of a value whose type is not known: a union with a member for each way to hold one. An object is a
    /// `ptr`, and a function has a signature that no function of the program has, since nothing can call it.
    pub fn unknown(&mut self) -> Type {
        let members =
            [Type::I1, Type::F64, Type::Str, Type::BigInt, Type::Ptr, any_closure(), Type::Null, Type::Undefined];
        self.union(&members)
    }

    /// Whether `ty` is [`Self::unknown`].
    pub fn is_unknown(&self, ty: &Type) -> bool {
        matches!(ty, Type::Union(_)) && self.members(ty).contains(&any_closure())
    }

    /// The text of `ty`, the same one in every module: the number of a shape or of a union is of this module only.
    pub fn identity(&self, ty: &Type) -> String {
        self.out.identity(ty)
    }

    /// `members` without the type of the literal `[]` when another one is an array, which that literal becomes.
    fn without_empty_lists(&self, members: &[TypeId]) -> Vec<TypeId> {
        let element = |ty: &TypeId| match self.structure(*ty) {
            Checked::Array { element, .. } => Some(element),
            _ => None,
        };
        let has_list = members.iter().any(|ty| element(ty).is_some_and(|of| of != well_known::NEVER));
        members.iter().copied().filter(|ty| !has_list || element(ty) != Some(well_known::NEVER)).collect()
    }

    /// The type of a value of one of `members`: the only one, or the union of all, the same one whatever their
    /// order and in every module. `null` and `undefined` come last. The promises are one, of any of their values.
    pub fn union(&mut self, members: &[Type]) -> Type {
        let mut flat: Vec<Type> = members.iter().flat_map(|m| self.members(m)).collect();
        let by_text = |cx: &Self, flat: &mut Vec<Type>| {
            flat.sort_by_cached_key(|ty| (is_unit(ty), cx.identity(ty)));
            flat.dedup();
        };
        by_text(self, &mut flat);
        let values = promised_values(&flat);
        if values.len() > 1 {
            flat.retain(|ty| !matches!(ty, Type::Promise(_)));
            flat.push(Type::promise(self.settled_with(&values)));
            by_text(self, &mut flat);
        }
        let flat = self.without_viewed(flat);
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

/// The type of a function in a value whose type is not known.
pub(crate) fn any_closure() -> Type {
    Type::closure(vec![Type::RawPtr], Type::Void)
}

/// The values of the promises among `types`.
fn promised_values(types: &[Type]) -> Vec<Type> {
    types.iter().filter_map(|ty| if let Type::Promise(value) = ty { Some((**value).clone()) } else { None }).collect()
}

/// Whether the type has a single value.
pub(crate) fn is_unit(ty: &Type) -> bool {
    matches!(ty, Type::Null | Type::Undefined)
}
