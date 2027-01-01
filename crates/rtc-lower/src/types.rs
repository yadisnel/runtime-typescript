//! The IR types of the checker's types.

use rtc_analysis::called::{implementing, standing};
use rtc_analysis::model::FunctionId;
use rtc_analysis::subst::{Env, apply_map, open, replaced};
use rtc_analysis::validated::DIGITS_KEY;
use rtc_ir::Type;
use rtc_swc::common::Span;
use rtc_types::intern::{Parameter, Property, Signature, Type as Checked, TypeId, made_by, well_known};

use crate::context::{Lower, ModuleCx};
use crate::integers::{ir_type, may_widen};
use crate::receivers::has_receiver;
use crate::ssa::index;

/// The last `own` type arguments of `env`.
fn own_arguments(env: &Env, own: usize) -> Vec<TypeId> {
    env[env.len() - own..].iter().map(|(_, ty)| *ty).collect()
}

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
        let asked = (id, replaced(&mut self.shared.types.borrow_mut(), id, env));
        if let Some(known) = self.shared.concrete.borrow().get(&asked) {
            return *known;
        }
        let concrete = self.made_concrete(id, asked.1.as_deref());
        self.shared.concrete.borrow_mut().insert(asked, concrete);
        concrete
    }

    /// [`Self::concrete_in`] for the type arguments `map`; none when nothing is generic there.
    fn made_concrete(&self, id: TypeId, map: Option<&[(u32, TypeId)]>) -> TypeId {
        let id = map.map_or(id, |map| apply_map(&mut self.shared.types.borrow_mut(), id, map));
        // A type parameter may stand for the texts of a template too.
        let mut id = self.stored_texts(id);
        let types = &mut *self.shared.types.borrow_mut();
        // What a generic alias expands to may be a union of instances of other generics.
        loop {
            let members = types.members(id);
            let is_named =
                |m: &TypeId| matches!(types.get(*m), Checked::Instance { .. }) || types.names_in_intersection(*m);
            if !members.iter().any(is_named) {
                return id;
            }
            let members: Vec<TypeId> = members.into_iter().map(|m| open(types, m)).collect();
            id = types.union(&members);
        }
    }

    /// The type of the function `function`, whose checker's type is `id`, when its own type parameters are the last ones
    /// of `env`. An overload with others has the types that its implementation has in the places of each one.
    pub fn instantiated(&self, id: TypeId, env: &Env, function: Option<FunctionId>) -> TypeId {
        let own = function.map_or(0, |id| self.shared.model.functions[id].type_params.len());
        let given = own_arguments(env, own);
        let written = self.implementation_with(function, env, &given);
        self.with_each(id, env, |call| match &written {
            Some(written) if !call.type_params.is_empty() => {
                let arguments = standing(&mut self.shared.types.borrow_mut(), call, (&given, Some(written)));
                self.with_arguments(call, &arguments)
            }
            _ => self.with_arguments(call, &given),
        })
    }

    /// The type `id` of a function by itself when its own type parameters are the last ones of `env`.
    pub fn instantiated_alone(&self, id: TypeId, env: &Env) -> TypeId {
        self.with_each(id, env, |call| self.with_arguments(call, &own_arguments(env, call.type_params.len())))
    }

    /// The type `id` of a function with `change` made to its signatures and the type arguments `env`.
    fn with_each(&self, id: TypeId, env: &Env, change: impl Fn(&Signature) -> Signature) -> TypeId {
        let Checked::Object { properties, calls } = self.structure(id) else { return self.concrete_in(id, env) };
        let calls = calls.iter().map(change).collect();
        let id = self.shared.types.borrow_mut().intern(Checked::Object { properties, calls });
        self.concrete_in(id, env)
    }

    /// The signature of the generic implementation of the overloads `function` with its type arguments, `given`.
    fn implementation_with(&self, function: Option<FunctionId>, env: &Env, given: &[TypeId]) -> Option<Signature> {
        let types = &mut *self.shared.types.borrow_mut();
        let own = implementing(self.shared.model, types, function?, env).filter(|own| !own.type_params.is_empty())?;
        let map: Vec<(u32, TypeId)> = own.type_params.iter().copied().zip(given.iter().copied()).collect();
        Some(types.substitute_signature(&Signature { type_params: Vec::new(), ..own }, &map))
    }

    /// The type of the generic function `id` called with the type arguments `given`, at `span` when it has overloads; any
    /// other type as it is.
    pub fn called_with(&self, id: TypeId, given: &[TypeId], span: Span) -> TypeId {
        let Checked::Object { properties, mut calls } = self.structure(id) else { return id };
        let chosen = if calls.len() == 1 { Some(0) } else { self.program().overload_at(self.file, span) };
        let Some(call) = chosen.and_then(|chosen| calls.get_mut(chosen)) else { return id };
        if given.is_empty() || call.type_params.is_empty() {
            return id;
        }
        *call = self.with_arguments(call, given);
        self.shared.types.borrow_mut().intern(Checked::Object { properties, calls })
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
            // `object & { a: 1 }` is an object with a property.
            if self.structure(*member) == Checked::NonPrimitive {
                continue;
            }
            match self.function_or_value(*member, span)? {
                Type::Ptr => {}
                part => stored = part,
            }
        }
        Ok(stored)
    }

    /// The type of a value of one of the types `members`.
    fn stored_union(&mut self, members: &[TypeId], span: Span) -> Lower<Type> {
        let members = self.without_empty_lists(members);
        let is_told = members.iter().any(|member| self.is_callable(*member) && !self.is_untold_function(*member));
        let mut stored = Vec::new();
        for member in members.iter().copied() {
            let part = if is_told { self.function_or_value(member, span)? } else { self.value_type(member, span)? };
            stored.push(part);
        }
        Ok(self.union(&stored))
    }

    /// The type of a value of type `id`, a part of a type that says more of it: where `id` is a function of which nothing
    /// is known, another part may say how it is called, so it is held as a function.
    fn function_or_value(&mut self, id: TypeId, span: Span) -> Lower<Type> {
        if self.is_untold_function(id) {
            return Ok(Type::Closure(Box::new(self.signature_of(id, span)?)));
        }
        self.value_type(id, span)
    }

    /// The type of a value of the checker's type `id`. The result of a `void` function is `undefined` as a value, and
    /// a place of type `never` holds no value at all.
    pub fn value_type(&mut self, id: TypeId, span: Span) -> Lower<Type> {
        let id = self.concrete(id);
        if !self.open_types.is_empty() {
            return self.made_value_type(id, span);
        }
        if let Some(known) = self.value_types.get(&id) {
            return Ok(known.clone());
        }
        let ty = self.made_value_type(id, span)?;
        self.value_types.insert(id, ty.clone());
        Ok(ty)
    }

    fn made_value_type(&mut self, id: TypeId, span: Span) -> Lower<Type> {
        if let Some(value) = self.promised(id) {
            return self.naming_itself(id, span, |cx| Ok(Type::promise(cx.settled_type(value, span)?)));
        }
        Ok(match self.structure(id) {
            Checked::Void | Checked::Undefined | Checked::Never => Type::Undefined,
            Checked::Null => Type::Null,
            Checked::Boolean | Checked::BooleanLiteral(_) => Type::I1,
            Checked::Number | Checked::NumberLiteral(_) => Type::F64,
            Checked::Native(native) => ir_type(native),
            Checked::String | Checked::Template { .. } | Checked::StringLiteral(_) => Type::Str,
            Checked::BigInt | Checked::BigIntLiteral(_) => Type::BigInt,
            Checked::Symbol => Type::Symbol,
            // Only the library writes `any`: what an iterator gives with `done: true`, for one.
            Checked::Unknown | Checked::Error => self.unknown(),
            Checked::EnumMember { value, .. } => self.value_type(value, span)?,
            Checked::Union(members) => self.stored_union(&members, span)?,
            // It is held as an `object`, the type of any function: it can be compared and given on.
            Checked::Object { .. } if self.is_untold_function(id) => self.union(&[Type::Ptr, any_closure()]),
            // The properties of a function live apart from it.
            Checked::Object { calls, .. } if !calls.is_empty() => {
                self.naming_itself(id, span, |cx| Ok(Type::Closure(Box::new(cx.signature(&cx.joined(&calls), span)?))))?
            }
            // A function is an `object` too.
            Checked::NonPrimitive => self.union(&[Type::Ptr, any_closure()]),
            // A value is stored as the part that says how: the primitive of `string & { tag: 1 }`.
            Checked::Intersection(members) => self.stored_part(&members, span)?,
            Checked::Object { properties, .. } => {
                // The type of what makes an object is the one of a function.
                if let Some(construct) = made_by(&properties) {
                    return self.value_type(construct, span);
                }
                match properties.as_slice() {
                    // `{}` is what is left of an `unknown` that is not `null` nor `undefined`: a number is one too.
                    [] => self.unknown(),
                    [only] if only.name == DIGITS_KEY => Type::Decimal,
                    _ => self.naming_itself(id, span, |cx| {
                        Ok(cx.view_type(id, &properties, span)?.unwrap_or_else(|| cx.object_type(id)))
                    })?,
                }
            }
            Checked::Class(_) => self.constructor_type(id, span)?,
            Checked::Array { element, .. } => {
                self.naming_itself(id, span, |cx| Ok(Type::array(cx.value_type(element, span)?)))?
            }
            Checked::Tuple { elements, shape, .. } if !shape.is_fixed() => {
                self.naming_itself(id, span, |cx| cx.open_tuple(&elements, shape.optional > 0, span))?
            }
            Checked::Tuple { elements, .. } => self.naming_itself(id, span, |cx| cx.tuple(&elements, span))?,
            Checked::Utility { .. } if self.shared.types.borrow().is_of_no_property(id) => self.unknown(),
            _ => {
                let shown = self.shared.types.borrow().display(id);
                return self.fail(span, format!("a value of type `{shown}`"));
            }
        })
    }

    /// The type of the values of a tuple with any number of `elements`, which is that of an array: each one is of any of
    /// their types, or `undefined` when one `is_optional`.
    fn open_tuple(&mut self, elements: &[TypeId], is_optional: bool, span: Span) -> Lower<Type> {
        let held: Lower<Vec<Type>> = elements.iter().map(|one| self.value_type(*one, span)).collect();
        let held: Vec<Type> = held?.into_iter().chain(is_optional.then_some(Type::Undefined)).collect();
        Ok(Type::array(self.union(&held)))
    }

    /// The type of the values of the object type `id`: an object, or one of the primitives that have its members.
    fn object_type(&mut self, id: TypeId) -> Type {
        let taken = self.shared.lists.borrow_mut().primitives(&mut self.shared.types.borrow_mut(), id);
        let held = taken.into_iter().map(|primitive| match primitive {
            well_known::STRING => Type::Str,
            well_known::BOOLEAN => Type::I1,
            well_known::BIGINT => Type::BigInt,
            well_known::SYMBOL => Type::Symbol,
            _ => Type::F64,
        });
        let members: Vec<Type> = [Type::Ptr].into_iter().chain(held).collect();
        self.union(&members)
    }

    /// The type of the class whose checker's type is `id`, as the function that makes its objects.
    fn constructor_type(&mut self, id: TypeId, span: Span) -> Lower<Type> {
        let class = self.program().classes.iter().find(|c| c.value == id);
        let Some(class) = class else { return self.fail(span, "a class of the library as a value") };
        let construct =
            if class.overloads.is_empty() { class.construct.clone() } else { self.joined(&class.overloads) };
        if !construct.type_params.is_empty() {
            return Ok(Type::Closure(Box::new(generic_class())));
        }
        Ok(Type::Closure(Box::new(self.signature(&construct, span)?)))
    }

    /// The type of the result of a function: `void` when it gives no value.
    pub fn return_type(&mut self, id: TypeId, span: Span) -> Lower<Type> {
        match self.structure(self.concrete(id)) {
            Checked::Void | Checked::Never => Ok(Type::Void),
            _ => self.value_type(id, span),
        }
    }

    /// The signature that answers for all of `signatures`: each parameter takes what any of them does, and may be absent
    /// where one of them has fewer; from the first rest parameter on, all go in one. The result is one of any of them.
    fn one_signature(&mut self, signatures: &[rtc_ir::Signature]) -> rtc_ir::Signature {
        if signatures.iter().any(|s| s.receiver) {
            let this: Vec<Type> = signatures.iter().map(|s| s.this().cloned().unwrap_or(Type::Undefined)).collect();
            let plain: Vec<rtc_ir::Signature> = signatures.iter().map(rtc_ir::Signature::without_receiver).collect();
            let mut whole = self.one_signature(&plain);
            whole.params.insert(0, self.union(&this));
            return whole.with_receiver(true);
        }
        let rest = signatures.iter().filter(|s| s.rest).map(rtc_ir::Signature::plain).min();
        let plain = rest.unwrap_or_else(|| signatures.iter().map(|s| s.params.len()).max().unwrap_or_default());
        let mut params = Vec::new();
        for position in 0..plain {
            let taken = signatures.iter().map(|s| s.argument(position).cloned().unwrap_or(Type::Undefined));
            let taken: Vec<Type> = taken.collect();
            params.push(self.union(&taken));
        }
        if let Some(rest) = rest {
            let places =
                |s: &rtc_ir::Signature| (rest..s.params.len()).filter_map(|at| s.argument(at).cloned()).collect();
            let taken: Vec<Type> = signatures.iter().flat_map::<Vec<Type>, _>(places).collect();
            params.push(Type::array(self.union(&taken)));
        }
        let result = if signatures.iter().all(|s| s.ret == Type::Void) {
            Type::Void
        } else {
            let rets = signatures.iter().map(|s| if s.ret == Type::Void { Type::Undefined } else { s.ret.clone() });
            let rets: Vec<Type> = rets.collect();
            self.union(&rets)
        };
        rtc_ir::Signature::new(params, result).with_rest(rest.is_some())
    }

    /// The signature of the calls of a function: an optional parameter also takes `undefined`.
    pub fn signature(&mut self, signature: &Signature, span: Span) -> Lower<rtc_ir::Signature> {
        if !signature.type_params.is_empty() {
            let value = self.shared.types.borrow_mut().as_value(signature);
            let Some(value) = value else { return self.fail(span, "a generic function as a value") };
            return self.signature(&value, span);
        }
        let taken = self.taken(&signature.params);
        let mut params = Vec::new();
        for param in &taken {
            let ty = match self.value_type(param.ty, span)? {
                // `...args: any` takes a list of anything.
                ty if param.rest && self.is_unknown(&ty) => Type::array(ty),
                ty if param.rest && !matches!(ty, Type::Array(_)) => {
                    return self.fail(span, "this type of a rest parameter");
                }
                ty => ty,
            };
            params.push(if param.optional { self.union(&[ty, Type::Undefined]) } else { ty });
        }
        let rest = taken.last().is_some_and(|param| param.rest);
        let signature_of = rtc_ir::Signature::new(params, self.return_type(signature.ret, span)?).with_rest(rest);
        Ok(signature_of.with_receiver(has_receiver(signature)))
    }

    /// The signature of a function whose checker's type is `id`, which has one.
    pub fn signature_of(&mut self, id: TypeId, span: Span) -> Lower<rtc_ir::Signature> {
        match self.call_of(id) {
            Some(call) => self.signature(&call, span),
            None => self.fail(span, "a call of this value"),
        }
    }

    /// Whether the values of the type `id` are functions.
    pub fn is_callable(&self, id: TypeId) -> bool {
        matches!(self.structure(self.concrete(id)), Checked::Object { calls, .. } if !calls.is_empty())
    }

    /// Whether `id` is the type of an `unknown` that `typeof` says is a function, which takes and gives anything: nothing
    /// says how it is called.
    fn is_untold_function(&self, id: TypeId) -> bool {
        let Checked::Object { calls, .. } = self.structure(self.concrete(id)) else { return false };
        let [Signature { params, ret, .. }] = calls.as_slice() else { return false };
        let [Parameter { ty, rest: true, .. }] = params.as_slice() else { return false };
        *ret == well_known::ERROR
            && matches!(self.structure(*ty), Checked::Array { element, .. } if element == well_known::ERROR)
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
        let call = self.call_of(id);
        call.iter().flat_map(|call| self.taken(&call.params)).map(|param| self.concrete(param.ty)).collect()
    }

    /// The checker's type of the result of a function whose checker's type is `id`.
    pub fn result_of(&self, id: TypeId) -> Option<TypeId> {
        self.call_of(id).map(|call| self.concrete(call.ret))
    }

    /// The part of the checker's type `ty` that has a signature to call.
    pub fn callable(&self, ty: TypeId) -> Option<TypeId> {
        let calls = |id: &TypeId| matches!(self.structure(*id), Checked::Object { calls, .. } if !calls.is_empty());
        self.type_members(ty).into_iter().find(calls)
    }

    /// Whether the function whose checker's type is `id` ends in a rest parameter.
    pub fn has_rest(&self, id: TypeId) -> bool {
        let calls = self.type_members(id).into_iter().filter_map(|member| self.call_of(member));
        calls.into_iter().any(|call| self.taken(&call.params).last().is_some_and(|param| param.rest))
    }

    /// The types of the element at `position` of the arrays and the tuples among `types`.
    pub fn element_types(&self, types: &[TypeId], position: usize) -> Vec<TypeId> {
        let members = types.iter().flat_map(|ty| self.type_members(*ty));
        let elements = members.filter_map(|member| match self.structure(member) {
            Checked::Array { element, .. } => Some(element),
            Checked::Tuple { elements, shape, .. } => {
                shape.position(elements.len(), position).map(|position| elements[position])
            }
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

    /// Whether a value of type `ty`, a member of a union, may be an array that the type does not tell.
    pub fn is_open_object(&self, ty: &Type) -> bool {
        *ty == Type::Ptr || self.is_view(ty)
    }

    /// The members of `ty`: those of a union, or itself.
    pub fn members(&self, ty: &Type) -> Vec<Type> {
        match ty {
            Type::Union(id) => self.out.unions[*id as usize].clone(),
            ty => vec![ty.clone()],
        }
    }

    /// The signature of the functions `ty` holds; a union has one at most.
    pub fn closure_in(&self, ty: &Type) -> Option<rtc_ir::Signature> {
        let members = self.members(ty);
        members.into_iter().find_map(|m| if let Type::Closure(signature) = m { Some(*signature) } else { None })
    }

    /// The member of `ty` that is a promise; a union has one at most.
    pub fn promise_in(&self, ty: &Type) -> Option<Type> {
        self.members(ty).into_iter().find(|member| matches!(member, Type::Promise(_)))
    }

    /// Whether a value of type `member` can be a `target`: as it is, a function through an adapter, or a promise shown
    /// as another.
    pub fn fits(&self, member: &Type, target: &Type) -> bool {
        self.members(target).contains(member)
            || self.adapts(member, target)
            || (matches!(member, Type::Closure(_)) && self.takes_any_object(target))
            || self.shows(member, target)
            || self.array_in(member, target).is_some()
            || self.tuple_in(member, target).is_some()
            || self.list_of_tuple(member, target).is_some()
            || self.fits_held(member, target)
            || self.adopts(member, target)
            || self.fits_view(member, target)
            || self.members(target).iter().any(|to| may_widen(member, to))
            || (member.is_object() && self.takes_any_object(target))
            || (*member == Type::Ptr && self.takes_unknown_list(target))
            || (self.is_list(member) && self.members(target).contains(&Type::Ptr))
    }

    /// Whether `member` is a promise that can be seen as the one `target` holds: some value of it is one that the other
    /// has. A promise with no value goes where one of any value is asked for, and the other way round.
    fn shows(&self, member: &Type, target: &Type) -> bool {
        let (Type::Promise(own), Some(Type::Promise(asked))) = (member, self.promise_in(target)) else { return false };
        let is_empty = |ty: &Type| matches!(ty, Type::Void | Type::Undefined);
        // A type that names itself may have this same pair of types inside: they meet.
        let is_open = |ty: &Type| matches!(ty, Type::Closure(_) | Type::Promise(_)) || self.held(ty).is_some();
        is_empty(own)
            || is_empty(&asked)
            || self.members(own).iter().any(|value| is_open(value) || self.fits(value, &asked))
    }

    /// Whether `target` takes an object of no known type only as an array of `unknown`, which the program narrowed it to.
    pub fn takes_unknown_list(&self, target: &Type) -> bool {
        let members = self.members(target);
        let is_list = |ty: &Type| matches!(ty, Type::Array(element) if self.is_unknown(element));
        !members.contains(&Type::Ptr) && members.iter().any(is_list)
    }

    /// Whether `target` has an array of `unknown` beside other objects, as `unknown[] | Uint8Array`: an object of no
    /// known type is one or another by what it is when the program runs.
    pub fn takes_unknown_list_or_object(&self, target: &Type) -> bool {
        let members = self.members(target);
        let is_list = |ty: &Type| matches!(ty, Type::Array(element) if self.is_unknown(element));
        members.contains(&Type::Ptr) && members.iter().any(is_list)
    }

    /// Whether `member` is a function that can be called as the one `target` holds: each of its parameters takes some
    /// value of the one given, and its result has some value of the one asked for. What is given as `undefined` where it
    /// does not fit has the type `never`, and nobody calls the function.
    fn adapts(&self, member: &Type, target: &Type) -> bool {
        let (Type::Closure(own), Some(asked)) = (member, self.closure_in(target)) else { return false };
        // A function, and a value of a type that names itself, may have this same pair of types inside: they meet.
        let is_open = |ty: &Type| matches!(ty, Type::Closure(_)) || self.held(ty).is_some();
        let has_open = |ty: &Type| self.members(ty).iter().any(is_open);
        let meets = |from: &Type, to: &Type| {
            (has_open(from) && has_open(to)) || self.members(from).iter().any(|m| !is_open(m) && self.fits(m, to))
        };
        let is_taken = |own: Option<&Type>, given: Option<&Type>| match (own, given) {
            (Some(own), Some(given)) => *given == Type::Undefined || meets(given, own),
            _ => true,
        };
        if !is_taken(own.this(), asked.this()) {
            return false;
        }
        let (own, asked) = (own.without_receiver(), asked.without_receiver());
        let is_given = |place: usize| is_taken(own.argument(place), asked.argument(place));
        let places = own.params.len().max(asked.params.len());
        let is_read = own.ret != Type::Void && asked.ret != Type::Void;
        (0..places).all(is_given) && (!is_read || meets(&own.ret, &asked.ret))
    }

    /// The type of a value whose type is not known: a union with a member for each way to hold one. An object is a
    /// `ptr`, and a function has a signature that no function of the program has, since nothing can call it.
    pub fn unknown(&mut self) -> Type {
        self.union(&unknown_members())
    }

    /// Whether `ty` holds the objects and the functions of any type: `unknown`, `object` and the unions with one.
    pub fn takes_any_object(&self, ty: &Type) -> bool {
        matches!(ty, Type::Union(_)) && self.members(ty).contains(&any_closure())
    }

    /// Whether `ty` is [`Self::unknown`].
    pub fn is_unknown(&self, ty: &Type) -> bool {
        let members = self.members(ty);
        unknown_members().iter().all(|member| members.contains(member))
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
    /// order and in every module. `null` and `undefined` come last. The promises are one, of any of their values, and so
    /// are the functions, since nothing in a function value tells its signature.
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
        let functions = functions(&flat);
        if functions.len() > 1 {
            // Beside a value whose type is not known, any function is one that nothing calls as it is.
            let is_unknown = flat.contains(&any_closure());
            flat.retain(|ty| !matches!(ty, Type::Closure(_)));
            let one = if is_unknown { any_closure() } else { Type::Closure(Box::new(self.one_signature(&functions))) };
            flat.push(one);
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

/// The ways to hold a value whose type is not known.
fn unknown_members() -> [Type; 11] {
    use Type::{BigInt, F64, I1, I64, Null, Ptr, Str, Symbol, U64, Undefined};
    [I1, F64, I64, U64, Str, BigInt, Symbol, Ptr, any_closure(), Null, Undefined]
}

/// The type of a function in a value whose type is not known.
pub(crate) fn any_closure() -> Type {
    Type::closure(vec![Type::RawPtr], Type::Void)
}

/// The signatures of the functions among `types`.
fn functions(types: &[Type]) -> Vec<rtc_ir::Signature> {
    types
        .iter()
        .filter_map(|ty| if let Type::Closure(signature) = ty { Some((**signature).clone()) } else { None })
        .collect()
}

/// The values of the promises among `types`.
fn promised_values(types: &[Type]) -> Vec<Type> {
    types.iter().filter_map(|ty| if let Type::Promise(value) = ty { Some((**value).clone()) } else { None }).collect()
}

/// Whether the type has a single value.
pub(crate) fn is_unit(ty: &Type) -> bool {
    matches!(ty, Type::Null | Type::Undefined)
}

/// The signature of a generic class held as a value without its type arguments. It makes no objects, since which ones they
/// would be is not known: its result is that of no constructor, so nothing takes it for one.
pub(crate) fn generic_class() -> rtc_ir::Signature {
    rtc_ir::Signature::new(Vec::new(), Type::Null)
}
