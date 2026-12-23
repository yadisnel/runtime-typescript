//! `type::not-hashable` (023 FR-003): the keys of a `HashMap` and the values of a `HashSet` of `rt:collections` are
//! told apart by what they have, so their type has to say it. That is a primitive, a tuple or an object type of types
//! that do, or an object with the methods of `Hashable`.

use rtc_swc::common::Span;

use crate::binder::Checker;
use crate::codes;
use crate::intern::{Type, TypeId, well_known};

/// The modules whose type parameter `NAMES` is the type of a key, at the same position.
const MODULES: [&str; 2] = ["rt:collections/structures/hashmap.ts", "rt:collections/structures/hashset.ts"];
const NAMES: [&str; 2] = ["K", "T"];
/// The module of the interface, and its name.
const PROTOCOL: (&str, &str) = ("rt:collections/structures/hashing.ts", "Hashable");
/// The methods that make an object a key by itself.
const METHODS: [&str; 2] = ["hash", "equals"];
/// How deep the types of a key may nest: a generic type that names itself with other arguments never ends.
const MAX_DEPTH: usize = 32;

impl Checker {
    /// Notes the type parameter `id` when it is the type of a key.
    pub(crate) fn note_key_parameter(&mut self, name: &str, id: u32) {
        // The files of the library are not modules of the program.
        let Some(module) = self.modules.get(self.file).map(|module| &module.name) else { return };
        if MODULES.iter().zip(NAMES).any(|(path, parameter)| module == path && name == parameter) {
            self.declared.key_params.insert(id);
        }
    }

    /// Reports the type of a key that the last generic signature took, in the call at `span` with the type arguments
    /// `written`, when it is not hashable.
    pub(crate) fn check_key_type(&mut self, span: Span, written: &[Span]) {
        if self.declared.key_params.is_empty() {
            return;
        }
        let is_key = |(param, _): &(u32, TypeId)| self.declared.key_params.contains(&self.types.declared_param(*param));
        let Some(position) = self.declared.last_inferred.iter().position(is_key) else { return };
        let ty = self.declared.last_inferred[position].1;
        if self.is_hashable(ty, &mut Vec::new()) {
            return;
        }
        let at = written.get(position).copied().unwrap_or(span);
        let message = format!("Values of type '{}' cannot be told apart as keys.", self.types.display(ty));
        self.report(codes::NOT_HASHABLE, at, message);
    }

    /// Whether the values of type `ty` are keys; `inside` has the types that it is a part of.
    fn is_hashable(&mut self, ty: TypeId, inside: &mut Vec<TypeId>) -> bool {
        let opened = self.opened(ty);
        let ty = self.types.expand(opened);
        if inside.contains(&ty) || inside.len() > MAX_DEPTH {
            return false;
        }
        match self.types.get(ty).clone() {
            Type::Unknown
            | Type::NonPrimitive
            | Type::Array { .. }
            | Type::Class(_)
            | Type::Utility { .. }
            | Type::Instance { .. } => false,
            Type::Union(members) => {
                self.is_one_kind_of_object(&members) && members.iter().all(|member| self.is_hashable(*member, inside))
            }
            // A value of all these types is a primitive when one of them is.
            Type::Intersection(parts) => parts.iter().any(|part| self.is_hashable(*part, inside)),
            Type::Tuple { elements, shape, .. } => !shape.rest && self.are_hashable(ty, &elements, inside),
            Type::Object { properties, calls } => {
                if !calls.is_empty() || properties.is_empty() {
                    return false;
                }
                if self.has_own_hash(ty) {
                    return true;
                }
                if properties.iter().any(|property| crate::intern::is_signature_key(&property.name)) {
                    return false;
                }
                let parts: Vec<TypeId> = properties.iter().map(|property| property.ty).collect();
                self.are_hashable(ty, &parts, inside)
            }
            // The type that a generic function gets is looked at where it is lowered.
            Type::Param(param) => self.types.constraint(param).is_none_or(|limit| self.is_hashable(limit, inside)),
            _ => true,
        }
    }

    fn are_hashable(&mut self, whole: TypeId, parts: &[TypeId], inside: &mut Vec<TypeId>) -> bool {
        inside.push(whole);
        let all = parts.iter().all(|part| self.is_hashable(*part, inside));
        inside.pop();
        all
    }

    /// Whether the objects of a union are all without the methods of `Hashable`, or of one type that has them: `equals`
    /// takes an object of its own type.
    fn is_one_kind_of_object(&mut self, members: &[TypeId]) -> bool {
        let opened: Vec<TypeId> = members.iter().map(|member| self.opened(*member)).collect();
        let objects: Vec<TypeId> =
            opened.into_iter().filter(|ty| matches!(self.types.get(*ty), Type::Object { .. })).collect();
        objects.len() < 2 || !objects.iter().any(|object| self.has_own_hash(*object))
    }

    /// Whether an object of type `ty` has the methods of `Hashable`.
    fn has_own_hash(&mut self, ty: TypeId) -> bool {
        if METHODS.iter().any(|name| self.own_property(ty, name).is_none()) {
            return false;
        }
        let module = self.modules.iter().position(|module| module.name == PROTOCOL.0);
        let protocol = module.and_then(|module| self.exported(module, PROTOCOL.1, 0)?.ty);
        protocol.is_some_and(|protocol| protocol != well_known::ERROR && self.assignable(ty, protocol))
    }
}
