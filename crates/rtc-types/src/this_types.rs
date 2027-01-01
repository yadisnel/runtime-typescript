//! The `this` type: in the members of a class or of an interface it is the type of the object they are
//! read from. It is a type parameter of the declaration, which the members keep in place in the type's open form: a
//! class or an interface that extends it puts its own there, and the type as the program reads it, itself.

use std::collections::HashSet;

use crate::binder::Checker;
use crate::generics::TypeParamInfo;
use crate::intern::{Type, TypeId, well_known};
use crate::type_order::Declared;

/// A class or an interface whose members name its `this` type.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OpenType {
    /// The type parameter that stands for `this`.
    param: u32,
    /// Its type with that parameter in place.
    open: TypeId,
}

impl Checker {
    /// The type parameter that stands for `this` in the declaration whose generic is `generic`, added on first use.
    fn this_param(&mut self, generic: u32) -> u32 {
        if let Some(param) = self.declared.this_params.get(&generic) {
            return *param;
        }
        let param = u32::try_from(self.type_params.len()).expect("fewer type parameters than u32::MAX");
        self.type_params.push(TypeParamInfo { name: "this".to_owned(), is_const: false, is_infer: false });
        self.types.places.derive(Declared::Param(param), "this", (Some(Declared::Generic(generic)), &[]));
        let ty = self.types.intern(Type::Param(param));
        self.types.set_name(ty, "this");
        let args = self.types.generic_params(generic).into_iter().map(|p| self.types.intern(Type::Param(p))).collect();
        let itself = self.types.intern(Type::Instance { generic, args });
        self.types.set_constraint(param, itself);
        self.declared.this_params.insert(generic, param);
        self.declared.this_types.insert(param);
        param
    }

    /// The `this` type of the declaration whose generic is `generic`.
    pub(crate) fn this_type(&mut self, generic: u32) -> TypeId {
        let param = self.this_param(generic);
        self.types.intern(Type::Param(param))
    }

    /// `ty` with every `this` type it names replaced by the class or the interface it is the `this` of, as the typed IR
    /// gives it: the object a value of type `this` holds is one of that class.
    pub(crate) fn without_this(&mut self, ty: TypeId) -> TypeId {
        let mut params = Vec::new();
        self.add_params(ty, &mut params, &mut HashSet::new());
        params.retain(|param| self.declared.this_types.contains(param));
        if params.is_empty() {
            return ty;
        }
        let of = |param: u32| Some((param, self.types.constraint(param)?));
        let map: Vec<(u32, TypeId)> = params.into_iter().filter_map(of).collect();
        self.types.substitute(ty, &map)
    }

    /// Runs `f` in a declaration whose `this` type is `this`; none where there is no such type.
    pub(crate) fn with_this_type<R>(&mut self, this: Option<TypeId>, f: impl FnOnce(&mut Self) -> R) -> R {
        let outer = std::mem::replace(&mut self.declared.this_type, this);
        let result = f(self);
        self.declared.this_type = outer;
        result
    }

    /// The type the declaration whose generic is `generic` has from its open form: with itself where it names `this`.
    pub(crate) fn close_this(&mut self, generic: u32, open: TypeId) -> TypeId {
        let param = self.this_param(generic);
        let itself = self.types.constraint(param).unwrap_or(well_known::ERROR);
        self.types.begin_origin(generic, open);
        let closed = self.types.substitute(open, &[(param, itself)]);
        if closed != open {
            self.declared.open_types.insert(closed, OpenType { param, open });
        }
        closed
    }

    /// The members of `array`, an array type a class of the library makes, which the classes that extend it inherit with
    /// their own `this`; any other type as it is.
    pub(crate) fn open_list(&mut self, array: TypeId) -> TypeId {
        let Type::Array { readonly, .. } = *self.types.get(array) else { return array };
        let name = if readonly { "ReadonlyArray" } else { "Array" };
        let Some((_, generic)) = self.library_generic_type(name) else { return array };
        let this = self.this_type(generic);
        let param = self.this_param(generic);
        let open = self.array_seen_from(array, this);
        let closed = self.array_seen_from(array, array);
        if closed != open {
            self.declared.open_types.insert(closed, OpenType { param, open });
        }
        closed
    }

    /// The type a declaration inherits from `parent`, whose type parameters take the types of `map`: with the `this`
    /// of the declaration where the parent names its own.
    pub(crate) fn inherit_this(&mut self, parent: TypeId, map: &[(u32, TypeId)]) -> TypeId {
        let Some(OpenType { param, open }) = self.declared.open_types.get(&parent).copied() else {
            // An intersection with an array is kept as its members, and each names its own `this`.
            if let Type::Intersection(members) = self.types.get(parent).clone() {
                let members: Vec<TypeId> = members.into_iter().map(|m| self.inherit_this(m, map)).collect();
                return self.types.intersect(&members);
            }
            return self.types.substitute(parent, map);
        };
        let this = self.declared.this_type.unwrap_or(parent);
        let map: Vec<(u32, TypeId)> = map.iter().copied().chain([(param, this)]).collect();
        self.types.substitute(open, &map)
    }

    /// `ty`, a class or an interface, with `this` where its members name it, for a member read from a value of type
    /// `this`.
    pub(crate) fn seen_from(&mut self, ty: TypeId, this: TypeId) -> TypeId {
        let ty = self.opened(ty);
        let Some(OpenType { param, open }) = self.declared.open_types.get(&ty).copied() else { return ty };
        self.types.substitute(open, &[(param, this)])
    }

    /// The type of the member `name` of the generic type `generic` with the type arguments `args`, for a value of type
    /// `this`: what [`Checker::seen_from`] has there, without the other members. None when that type names no `this` or has
    /// no such member.
    pub(crate) fn open_member(
        &mut self,
        generic: u32,
        args: &[TypeId],
        (this, name): (TypeId, &str),
    ) -> Option<TypeId> {
        let OpenType { param, open } = self.declared.open_types.get(&self.types.generic_body(generic)).copied()?;
        let member = self.own_property(open, name)?;
        let map: Vec<(u32, TypeId)> =
            self.types.generic_params(generic).into_iter().zip(args.iter().copied()).collect();
        let member = self.types.substitute(member, &map);
        Some(self.types.substitute(member, &[(param, this)]))
    }

    /// Records the open form of `opened`, the generic type `generic` with the type arguments `args`.
    pub(crate) fn keep_this(&mut self, generic: u32, args: &[TypeId], opened: TypeId) {
        let body = self.types.generic_body(generic);
        let Some(OpenType { param, open }) = self.declared.open_types.get(&body).copied() else { return };
        if self.declared.open_types.contains_key(&opened) {
            return;
        }
        let map: Vec<(u32, TypeId)> =
            self.types.generic_params(generic).into_iter().zip(args.iter().copied()).collect();
        let open = self.types.substitute(open, &map);
        self.declared.open_types.insert(opened, OpenType { param, open });
    }

    /// The intersection of `members`, some of which name their `this` type: it is a type of its own, which its members
    /// name in turn.
    pub(crate) fn open_intersection(&mut self, members: &[TypeId]) -> TypeId {
        if let Some(known) = self.declared.open_intersections.get(members) {
            return *known;
        }
        let shown: Vec<String> = members.iter().map(|m| self.types.display(*m)).collect();
        let mut params: Vec<u32> = Vec::new();
        for member in members {
            self.add_params(*member, &mut params, &mut HashSet::new());
        }
        let generic = self.types.new_generic(&shown.join(" & "), params);
        self.types.places.derive(Declared::Generic(generic), "&", (None, members));
        let this = self.this_type(generic);
        let parts: Vec<TypeId> = members.iter().map(|m| self.seen_from(*m, this)).collect();
        let open = self.types.intersect(&parts);
        let closed = self.close_this(generic, open);
        self.set_generic_body(generic, closed);
        self.declared.open_intersections.insert(members.to_vec(), closed);
        closed
    }

    /// Adds to `params` the type parameters `ty` names, those of its signatures and its type arguments included.
    fn add_params(&self, ty: TypeId, params: &mut Vec<u32>, seen: &mut HashSet<TypeId>) {
        if !seen.insert(ty) {
            return;
        }
        let parts: Vec<TypeId> = match self.types.get(ty) {
            Type::Param(param) if !params.contains(param) => {
                params.push(*param);
                return;
            }
            Type::Array { element, .. } => vec![*element],
            Type::Tuple { elements, .. } | Type::Union(elements) | Type::Intersection(elements) => elements.clone(),
            Type::Instance { args, .. } | Type::Utility { args, .. } => args.clone(),
            Type::Object { properties, calls } => {
                let given =
                    calls.iter().flat_map(|call| call.params.iter().map(|p| p.ty).chain(call.this).chain([call.ret]));
                properties.iter().map(|p| p.ty).chain(given).collect()
            }
            _ => return,
        };
        for part in parts {
            self.add_params(part, params, seen);
        }
    }

    /// The type arguments `args` given to a generic, with the defaults of those left out.
    pub(crate) fn with_defaults(&mut self, generic: u32, args: &[TypeId]) -> Vec<TypeId> {
        let params = self.types.generic_params(generic);
        let mut map: Vec<(u32, TypeId)> = Vec::new();
        for (i, param) in params.into_iter().enumerate() {
            let default = self.types.type_default(param).unwrap_or(well_known::UNKNOWN);
            let ty = args.get(i).copied().unwrap_or_else(|| self.types.substitute(default, &map));
            map.push((param, ty));
        }
        map.into_iter().map(|(_, ty)| ty).collect()
    }

    /// What a method that returns `ret`, inferred from its body, returns for the class: a reference to it for the type
    /// of its own objects, `instance`.
    pub(crate) fn returned_instance(&mut self, ret: TypeId, instance: TypeId) -> TypeId {
        let itself = self.declared.this_type.and_then(|this| self.itself_of(this)).unwrap_or(instance);
        let members = self.types.members(ret).into_iter().map(|m| if m == instance { itself } else { m });
        let members: Vec<TypeId> = members.collect();
        self.types.union(&members)
    }

    /// The type whose members a value of type `ty` has: the class itself for its `this` type.
    pub(crate) fn receiver(&mut self, ty: TypeId) -> TypeId {
        let ty = self.types.expand(ty);
        let Type::Param(param) = *self.types.get(ty) else { return ty };
        let is_this = self.declared.this_types.contains(&param);
        match self.types.constraint(param).filter(|_| is_this) {
            Some(itself) => self.opened(itself),
            None => ty,
        }
    }

    /// The class or the interface whose `this` type is `ty`; `None` for any other type.
    pub(crate) fn itself_of_this(&self, ty: TypeId) -> Option<TypeId> {
        let Type::Param(param) = self.types.get(ty) else { return None };
        self.itself_of(ty).filter(|_| self.declared.this_types.contains(param))
    }

    /// The class or the interface whose `this` type is `this`.
    pub(crate) fn itself_of(&self, this: TypeId) -> Option<TypeId> {
        let Type::Param(param) = self.types.get(this) else { return None };
        self.types.constraint(*param)
    }
}
