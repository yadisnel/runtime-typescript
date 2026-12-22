//! Type operators (007 T016, FR-001): `keyof`, `typeof`, indexed access `T[K]`, mapped types, conditional types,
//! template literal types and the utility types of the library that read objects and unions (`Partial`, `Required`,
//! `Readonly`, `Pick`, `Omit`, `Record`, `NonNullable`, `Exclude`, `Extract`; the others in `utility_types.rs`). Over concrete types
//! they are evaluated as the official compiler evaluates them; over a type parameter still open they read as the
//! error type, which relates to everything.

use rtc_swc::ast::{
    TruePlusMinus, TsConditionalType, TsEntityName, TsIndexedAccessType, TsKeywordTypeKind, TsLit, TsLitType,
    TsMappedType, TsTplLitType, TsType, TsTypeOperatorOp, TsTypeParam, TsTypeQuery, TsTypeQueryExpr,
};

use crate::binder::{Checker, Settling};
use crate::indexed_types::INDEXED;
use crate::intern::{Parameter, Property, Signature, Type, TypeId, well_known};
use crate::mapped_types::MAPPED;

/// The name a deferred `keyof T` is kept under, which no program can spell as a type name.
pub(crate) const KEYOF: &str = "keyof";

/// What `flat` gives an array of, by how many levels it flattens.
pub(crate) const FLAT_ARRAY: &str = "FlatArray";

/// The deepest level the library's `FlatArray` counts; a depth of type `number` goes through all of them.
const MAX_FLAT_DEPTH: u32 = 20;

/// How deep inside a type [`Checker::settle`] looks for utility types.
const SETTLE_DEPTH: usize = 8;

impl Checker {
    /// Whether `name` is a utility type of the library that the program does not declare itself.
    pub(crate) fn is_utility(&self, name: &str) -> bool {
        crate::utility_types::is_utility_name(name) && self.lookup_type_name(name).is_none()
    }

    /// `ty` with the utility types an instantiation gave types to worked out, inside unions, objects, arrays and
    /// tuples too.
    pub(crate) fn settle(&mut self, ty: TypeId) -> TypeId {
        self.settle_at(ty, 0)
    }

    /// [`Self::settle`] for the type a generic of the program stands for. Working a utility type out opens types too:
    /// those are settled only where they are a utility type themselves, since a type whose members name it has no end.
    pub(crate) fn settle_opened(&mut self, ty: TypeId) -> TypeId {
        if self.declared.settling == Settling::Running && !matches!(self.types.get(ty), Type::Utility { .. }) {
            return ty;
        }
        let outer = std::mem::replace(&mut self.declared.settling, Settling::Running);
        let settled = self.settle(ty);
        self.declared.settling = outer;
        settled
    }

    fn settle_at(&mut self, ty: TypeId, depth: usize) -> TypeId {
        if depth > SETTLE_DEPTH || !self.types.mentions_utility(ty) {
            return ty;
        }
        let next = depth + 1;
        match self.types.get(ty).clone() {
            Type::Utility { name, args } => {
                let args: Vec<TypeId> = args.into_iter().map(|a| self.settle_at(a, next)).collect();
                self.utility(&name, &args)
            }
            Type::Union(members) => {
                let members: Vec<TypeId> = members.into_iter().map(|m| self.settle_at(m, next)).collect();
                self.types.union(&members)
            }
            Type::Intersection(members) => {
                let members: Vec<TypeId> = members.into_iter().map(|m| self.settle_at(m, next)).collect();
                self.types.intersect(&members)
            }
            Type::Instance { generic, args } => {
                let args = args.into_iter().map(|a| self.settle_at(a, next)).collect();
                self.types.intern(Type::Instance { generic, args })
            }
            Type::Array { element, readonly } => {
                let element = self.settle_at(element, next);
                self.types.intern(Type::Array { element, readonly })
            }
            Type::Tuple { elements, readonly, shape } => {
                let elements = elements.into_iter().map(|e| self.settle_at(e, next)).collect();
                self.types.intern(Type::Tuple { elements, readonly, shape })
            }
            Type::Object { properties, calls } => {
                let properties =
                    properties.into_iter().map(|p| Property { ty: self.settle_at(p.ty, next), ..p }).collect();
                let calls = calls.into_iter().map(|c| self.settle_signature(c, next)).collect();
                self.types.intern(Type::Object { properties, calls })
            }
            _ => ty,
        }
    }

    fn settle_signature(&mut self, signature: Signature, depth: usize) -> Signature {
        let params = signature.params.into_iter().map(|p| Parameter { ty: self.settle_at(p.ty, depth), ..p }).collect();
        Signature { params, ret: self.settle_at(signature.ret, depth), ..signature }
    }

    /// A utility type over type parameters with each parameter replaced by its constraint (`unknown` without one),
    /// worked out; the utility itself when that still names type parameters.
    pub(crate) fn apparent_utility(&mut self, ty: TypeId) -> TypeId {
        if let Type::Utility { name, args } = self.types.get(ty).clone()
            && name.starts_with(MAPPED)
        {
            return self.apparent_mapped(&name, &args);
        }
        let map: Vec<(u32, TypeId)> = self
            .types
            .params_in(ty)
            .into_iter()
            .map(|param| (param, self.types.constraint(param).unwrap_or(well_known::UNKNOWN)))
            .collect();
        let substituted = self.types.substitute(ty, &map);
        self.settle(substituted)
    }

    /// A type operator, which waits only for the parts it reads, or a utility type that cannot be worked out yet: the error type for an argument that is one, and the utility
    /// itself, waiting for the instantiation, over a type parameter. `FlatArray` waits only for what it looks into.
    fn pending_utility(&mut self, name: &str, args: &[TypeId]) -> Option<TypeId> {
        match (name, args) {
            (INDEXED, [object, index]) => return Some(self.indexed_type(*object, *index)),
            (KEYOF, [object]) => return Some(self.keyof(*object)),
            (FLAT_ARRAY, [array, depth]) => return Some(self.flat_array(*array, *depth)),
            _ if name.starts_with(MAPPED) => return Some(self.mapped_type(name, args)),
            _ => {}
        }
        if args.contains(&well_known::ERROR) {
            return Some(well_known::ERROR);
        }
        args.iter()
            .any(|a| self.types.mentions_param(*a))
            .then(|| self.types.intern(Type::Utility { name: name.to_owned(), args: args.to_vec() }))
    }

    /// A utility type of the library with its arguments.
    pub(crate) fn utility(&mut self, name: &str, args: &[TypeId]) -> TypeId {
        if let Some(pending) = self.pending_utility(name, args) {
            return pending;
        }
        let args: Vec<TypeId> = args.iter().map(|a| self.opened(*a)).collect();
        match (name, args.as_slice()) {
            ("Partial" | "Required" | "Readonly", [object]) => self.modify(*object, name),
            ("Pick" | "Omit", [object, keys]) => {
                let keys = self.literal_keys(*keys);
                let keep = name == "Pick";
                self.select(*object, |p| keys.contains(&p.name) == keep)
            }
            ("Record", [keys, value]) => self.record(*keys, *value),
            ("NonNullable", [ty]) => {
                let kept: Vec<TypeId> = self
                    .types
                    .members(*ty)
                    .into_iter()
                    .filter(|m| *m != well_known::NULL && *m != well_known::UNDEFINED)
                    .collect();
                self.types.union(&kept)
            }
            ("Exclude" | "Extract", [ty, other]) => {
                let keep = name == "Extract";
                let kept: Vec<TypeId> =
                    self.types.members(*ty).into_iter().filter(|m| self.assignable(*m, *other) == keep).collect();
                self.types.union(&kept)
            }
            ("ThisType", [_]) => self.object_of(Vec::new()),
            (_, [ty]) => self.distributed_utility(name, *ty),
            _ => well_known::ERROR,
        }
    }

    /// `FlatArray<A, D>`: what the arrays nested in `array` hold down to `depth` levels below it. With a depth of type
    /// `number`, what they hold at each level.
    fn flat_array(&mut self, array: TypeId, depth: TypeId) -> TypeId {
        let levels = match self.types.get(depth) {
            Type::NumberLiteral(bits) => (0..=MAX_FLAT_DEPTH).find(|d| f64::from(*d).to_bits() == *bits),
            Type::Number => Some(MAX_FLAT_DEPTH),
            Type::Param(_) => {
                return self.types.intern(Type::Utility { name: FLAT_ARRAY.to_owned(), args: vec![array, depth] });
            }
            _ => None,
        };
        let Some(levels) = levels else { return well_known::ERROR };
        let every = depth == well_known::NUMBER;
        let mut found = Vec::new();
        self.flatten(array, levels, every, &mut found);
        self.types.union(&found)
    }

    /// Adds to `found` what is left of `ty`, a value at `levels` levels from the last one, once it is flattened. It
    /// waits for the type of a type parameter it has to look into.
    fn flatten(&mut self, ty: TypeId, levels: u32, every: bool, found: &mut Vec<TypeId>) {
        for member in self.types.members(ty) {
            let opened = self.opened(member);
            let element = match self.types.get(opened).clone() {
                Type::Array { element, .. } => element,
                Type::Tuple { elements, .. } => self.types.union(&elements),
                Type::Param(_) => {
                    let depth = self.types.intern(Type::NumberLiteral(f64::from(levels).to_bits()));
                    let depth = if every { well_known::NUMBER } else { depth };
                    let args = vec![opened, depth];
                    found.push(self.types.intern(Type::Utility { name: FLAT_ARRAY.to_owned(), args }));
                    continue;
                }
                _ => {
                    found.push(member);
                    continue;
                }
            };
            if levels == 0 || every {
                found.push(element);
            }
            if levels > 0 {
                self.flatten(element, levels - 1, every, found);
            }
        }
    }

    /// `Partial`, `Required` or `Readonly` of an object type; a primitive stays as it is, as a mapped type over a
    /// primitive gives the primitive.
    fn modify(&mut self, object: TypeId, how: &str) -> TypeId {
        let Type::Object { properties, calls } = self.types.get(object).clone() else {
            return match self.types.get(object) {
                Type::String
                | Type::Number
                | Type::Native(_)
                | Type::Boolean
                | Type::BigInt
                | Type::Symbol
                | Type::StringLiteral(_)
                | Type::NumberLiteral(_)
                | Type::BooleanLiteral(_)
                | Type::Undefined
                | Type::Null => object,
                _ if how == "Readonly" => self.readonly_of(object),
                _ => well_known::ERROR,
            };
        };
        let properties = properties
            .into_iter()
            .map(|p| match how {
                "Partial" => Property { optional: true, ..p },
                "Required" => Property { optional: false, ..p },
                _ => Property { readonly: true, ..p },
            })
            .collect();
        self.types.object_like(object, Type::Object { properties, calls })
    }

    fn readonly_of(&mut self, ty: TypeId) -> TypeId {
        match self.types.get(ty).clone() {
            Type::Array { element, .. } => self.types.intern(Type::Array { element, readonly: true }),
            Type::Tuple { elements, shape, .. } => self.types.intern(Type::Tuple { elements, readonly: true, shape }),
            _ => well_known::ERROR,
        }
    }

    /// The properties of an object type that `keep` keeps.
    fn select(&mut self, object: TypeId, keep: impl Fn(&Property) -> bool) -> TypeId {
        if !matches!(self.types.get(object), Type::Object { .. }) {
            return well_known::ERROR;
        }
        let properties = self.types.declared_properties(object).into_iter().filter(|p| keep(p)).collect();
        self.object_of(properties)
    }

    pub(crate) fn object_of(&mut self, properties: Vec<Property>) -> TypeId {
        self.types.object(properties, Vec::new())
    }

    /// The names a union of string or number literal types, or of members of an enum, holds.
    pub(crate) fn literal_keys(&self, keys: TypeId) -> Vec<String> {
        self.types.members(keys).into_iter().filter_map(|m| self.literal_name(m)).collect()
    }

    /// The property a literal type names; a member of an enum names what its value does.
    pub(crate) fn literal_name(&self, key: TypeId) -> Option<String> {
        match self.types.get(key) {
            Type::StringLiteral(s) => Some(s.clone()),
            Type::NumberLiteral(bits) => Some(f64::from_bits(*bits).to_string()),
            Type::EnumMember { value, .. } => self.literal_name(*value),
            _ => None,
        }
    }

    /// `keyof T`: the union of the names of an object type's properties.
    pub(crate) fn keyof(&mut self, ty: TypeId) -> TypeId {
        // `keyof T` waits for the instantiation that gives `T` a type.
        let expanded = self.types.expand(ty);
        match self.types.get(expanded).clone() {
            Type::Utility { name, args } if name == "Record" => return args[0],
            Type::Utility { name, args } if ["Partial", "Required", "Readonly"].contains(&&*name) => {
                return self.keyof(args[0]);
            }
            _ => {}
        }
        if self.types.waits(expanded) {
            return self.deferred_keys(ty);
        }
        self.keys_of(ty)
    }

    /// The names of the properties of an object type, whose own types may wait for a type parameter.
    pub(crate) fn keys_of(&mut self, ty: TypeId) -> TypeId {
        let ty = self.types.expand(ty);
        let ty = self.put_together(ty);
        let Type::Object { properties, .. } = self.types.get(ty).clone() else { return well_known::ERROR };
        // An index signature, an array an interface extends or members left out give keys rt does not list.
        let written = |p: &Property| !crate::intern::is_signature_key(&p.name);
        if properties.iter().any(|p| !written(p) && p.name != crate::inferred_members::CLASS) {
            return well_known::ERROR;
        }
        let names: Vec<TypeId> =
            properties.into_iter().filter(written).map(|p| self.types.intern(Type::StringLiteral(p.name))).collect();
        self.types.union(&names)
    }

    /// `typeof name` in a type: the type of the value, or of its property for `typeof name.key`; the error type for
    /// a value not declared yet.
    pub(crate) fn type_query(&mut self, query: &TsTypeQuery) -> TypeId {
        match &query.expr_name {
            TsTypeQueryExpr::TsEntityName(name) => self.entity_value(name),
            TsTypeQueryExpr::Import(import) => self.import_value(import),
        }
    }

    fn entity_value(&mut self, name: &TsEntityName) -> TypeId {
        match name {
            // `typeof a` is the type of `a` where it is written: narrowed by the conditions around it, except inside a
            // type literal.
            TsEntityName::Ident(ident) => {
                let Some(s) = self.lookup(&ident.sym) else {
                    // `type_names.rs` reports a name nothing declares.
                    self.declared.early_queries += 1;
                    return well_known::ERROR;
                };
                self.type_late(self.symbols[s].alias.unwrap_or(s));
                let narrowed = if self.declared.type_literal_depth == 0 { self.narrowed(s) } else { None };
                narrowed.unwrap_or(self.symbols[s].ty)
            }
            TsEntityName::TsQualifiedName(qualified) => {
                let object = self.entity_value(&qualified.left);
                if let Some(ty) = self.narrowed_entity(name) {
                    return ty;
                }
                let object = self.present_entity(object, &qualified.left);
                self.property(object, &qualified.right.sym).unwrap_or(well_known::ERROR)
            }
        }
    }

    /// The type the conditions around it leave the property `a.b` of `typeof a.b`.
    fn narrowed_entity(&self, name: &TsEntityName) -> Option<TypeId> {
        let mut parts: Vec<&str> = Vec::new();
        let mut rest = name;
        let root = loop {
            match rest {
                TsEntityName::Ident(root) => break self.lookup(&root.sym)?,
                TsEntityName::TsQualifiedName(qualified) => {
                    parts.insert(0, &*qualified.right.sym);
                    rest = &qualified.left;
                }
            }
        };
        let symbol = *self.path_symbols.get(&(root, parts.join(".")))?;
        if self.declared.type_literal_depth == 0 { self.narrowed(symbol) } else { None }
    }

    /// The object a property of `typeof a.b` is read from: TS2532 or TS2531 when it may not be there, by its name
    /// TS18048 or TS18047.
    fn present_entity(&mut self, object: TypeId, written: &TsEntityName) -> TypeId {
        let missing = |nullish| self.types.members(object).contains(&nullish);
        let (code, named, what) = match (missing(well_known::NULL), missing(well_known::UNDEFINED)) {
            (false, false) => return object,
            (false, true) => (2532, 18048, "undefined"),
            (true, false) => (2531, 18047, "null"),
            (true, true) => (2533, 18049, "null' or 'undefined"),
        };
        let at = rtc_swc::common::Spanned::span(written);
        match written {
            TsEntityName::Ident(name) => {
                self.report_official(named, at, format!("'{}' is possibly '{what}'.", name.sym));
            }
            TsEntityName::TsQualifiedName(_) => {
                self.report_official(code, at, format!("Object is possibly '{what}'."));
            }
        }
        self.non_null(object)
    }

    /// `T[K]`: the type of the properties of `T` named by the literal types of `K`, the element of an array or a
    /// tuple for `number`.
    pub(crate) fn indexed_access(&mut self, access: &TsIndexedAccessType) -> TypeId {
        let object = self.resolve(&access.obj_type);
        let object = self.opened(object);
        let index = self.resolve(&access.index_type);
        self.check_index_type(object, index, access.span);
        self.indexed_type(object, index)
    }

    /// `{ [K in U]: X }`: an object with a property for each literal of `U`, `X` read with `K` that literal; over
    /// `keyof T` it keeps the modifiers of `T`'s properties, which `?`, `-?`, `readonly` and `-readonly` change.
    pub(crate) fn mapped(&mut self, mapped: &TsMappedType) -> TypeId {
        let Some(constraint) = &mapped.type_param.constraint else { return well_known::ERROR };
        if mapped.name_type.is_some() {
            return well_known::ERROR;
        }
        let source = match constraint.as_ref() {
            TsType::TsTypeOperator(op) if op.op == TsTypeOperatorOp::KeyOf => {
                let source = self.resolve(&op.type_ann);
                Some(self.types.expand(source))
            }
            _ => None,
        };
        if let Some(ty) = source.and_then(|source| self.mapped_over_keys(mapped, source)) {
            return ty;
        }
        let keys = self.resolve(constraint);
        if let Type::Param(_) = self.types.get(keys) {
            return self.mapped_over_parameter(mapped, keys);
        }
        if keys == well_known::ERROR || self.types.mentions_param(keys) {
            return well_known::ERROR;
        }
        let mut properties = Vec::new();
        for key in self.types.members(keys) {
            let Some(name) = self.literal_name(key) else { continue };
            let original = source.and_then(|s| match self.types.get(s) {
                Type::Object { properties, .. } => properties.iter().find(|p| p.name == name).cloned(),
                _ => None,
            });
            self.push_scope();
            self.declare_type(&mapped.type_param.name.sym, key);
            let ty = mapped.type_ann.as_deref().map_or(well_known::ERROR, |t| self.resolve(t));
            self.pop_scope();
            let optional = modifier(mapped.optional, original.as_ref().is_some_and(|p| p.optional));
            let readonly = modifier(mapped.readonly, original.as_ref().is_some_and(|p| p.readonly));
            properties.push(Property { optional, readonly, ..Property::new(name, ty) });
        }
        let object = self.object_of(properties);
        self.declared.mapped_objects.insert(object);
        object
    }

    /// `{ [P in K]: V }` over a type parameter `K` is `Record<K, V>` when `V` does not name `P`.
    fn mapped_over_parameter(&mut self, mapped: &TsMappedType, keys: TypeId) -> TypeId {
        let Some(value) = mapped.type_ann.as_deref().filter(|_| mapped.optional.is_none() && mapped.readonly.is_none())
        else {
            return well_known::ERROR;
        };
        let key = self.type_param_id(&mapped.type_param);
        self.types.set_constraint(key, keys);
        let named = self.types.intern(Type::Param(key));
        self.push_scope();
        self.declare_type(&mapped.type_param.name.sym, named);
        let value = self.resolve(value);
        self.pop_scope();
        if self.types.mentions_any(value, &[key]) { well_known::ERROR } else { self.utility("Record", &[keys, value]) }
    }

    /// `A extends B ? X : Y` over concrete types.
    pub(crate) fn conditional_type(&mut self, conditional: &TsConditionalType) -> TypeId {
        // A bare type parameter of the alias distributes the condition over the members of a union.
        if let TsType::TsTypeRef(reference) = conditional.check_type.as_ref()
            && let TsEntityName::Ident(name) = &reference.type_name
            && reference.type_params.is_none()
            && self.deferred_params.last().is_some_and(|names| names.iter().any(|n| *n == *name.sym))
        {
            let bound = self.resolve(&conditional.check_type);
            if matches!(self.types.get(bound), Type::Union(_)) {
                let mut results = Vec::new();
                for member in self.types.members(bound) {
                    self.push_scope();
                    self.declare_type(&name.sym, member);
                    results.push(self.conditional_once(conditional));
                    self.pop_scope();
                }
                return self.types.union(&results);
            }
        }
        self.conditional_once(conditional)
    }

    fn conditional_once(&mut self, conditional: &TsConditionalType) -> TypeId {
        let inferred = infer_params(&conditional.extends_type);
        if !inferred.is_empty() {
            return self.conditional_with_infer(conditional, &inferred);
        }
        let check = self.resolve(&conditional.check_type);
        let extends = self.resolve(&conditional.extends_type);
        if self.types.mentions_param(check) || self.types.mentions_param(extends) || check == well_known::ERROR {
            return well_known::ERROR;
        }
        if self.assignable(check, extends) {
            self.resolve(&conditional.true_type)
        } else {
            self.resolve(&conditional.false_type)
        }
    }

    /// A conditional type whose `extends` side declares type parameters with `infer`: they are inferred from the
    /// checked type, keeping its literals; one nothing infers is its constraint, or `unknown`. The true branch sees
    /// them as what was inferred.
    fn conditional_with_infer(&mut self, conditional: &TsConditionalType, inferred: &[TsTypeParam]) -> TypeId {
        let check = self.resolve(&conditional.check_type);
        if self.types.mentions_param(check) || check == well_known::ERROR {
            return well_known::ERROR;
        }
        self.push_scope();
        let ids: Vec<u32> = inferred.iter().map(|param| self.type_param_id(param)).collect();
        for (param, id) in inferred.iter().zip(&ids) {
            self.type_params[*id as usize].is_const = true;
            let ty = self.types.intern(Type::Param(*id));
            self.declare_type(&param.name.sym, ty);
        }
        for (param, id) in inferred.iter().zip(&ids) {
            if let Some(constraint) = &param.constraint {
                let constraint = self.resolve(constraint);
                self.types.set_constraint(*id, constraint);
            }
        }
        let extends = self.resolve(&conditional.extends_type);
        self.pop_scope();
        let mut map = Vec::new();
        self.infer(extends, check, &ids, &mut map);
        for id in &ids {
            if map.iter().all(|(p, _)| p != id) {
                map.push((*id, self.types.constraint(*id).unwrap_or(well_known::UNKNOWN)));
            }
        }
        let extends = self.types.substitute(extends, &map);
        if self.types.mentions_param(extends) {
            return well_known::ERROR;
        }
        if !self.assignable(check, extends) {
            return self.resolve(&conditional.false_type);
        }
        self.push_scope();
        for (param, (_, ty)) in inferred.iter().zip(&map) {
            self.declare_type(&param.name.sym, *ty);
        }
        let result = self.resolve(&conditional.true_type);
        self.pop_scope();
        result
    }

    /// A template literal type: the union of the string literals its holes' literals make; `string` when a hole is
    /// not a literal, the error type when a hole is an error.
    pub(crate) fn template_type(&mut self, template: &TsTplLitType) -> TypeId {
        let holes: Vec<TypeId> = template.types.iter().map(|ty| self.resolve(ty)).collect();
        let quasis: Vec<String> = template
            .quasis
            .iter()
            .map(|q| q.cooked.as_ref().map(|c| c.to_string_lossy().into_owned()).unwrap_or_default())
            .collect();
        for (part, hole) in template.types.iter().zip(&holes) {
            self.check_text(part, *hole);
        }
        // Every text the holes' literals can make, one string literal each; a hole that is not a literal makes a
        // string rt does not describe further.
        let mut texts = vec![quasis.first().cloned().unwrap_or_default()];
        for (hole, quasi) in holes.iter().zip(quasis.iter().skip(1)) {
            if *hole == well_known::ERROR {
                return well_known::ERROR;
            }
            let Some(parts) = self.literal_texts(*hole) else { return well_known::STRING };
            if texts.len() * parts.len() > MAX_TEMPLATE_TEXTS {
                let message = "Expression produces a union type that is too complex to represent.".to_owned();
                self.report_official(2590, template.span, message);
                return well_known::ERROR;
            }
            texts =
                texts.iter().flat_map(|text| parts.iter().map(move |part| format!("{text}{part}{quasi}"))).collect();
        }
        let literals: Vec<TypeId> =
            texts.into_iter().map(|text| self.types.intern(Type::StringLiteral(text))).collect();
        self.types.union(&literals)
    }

    /// TS2322 at a part of a template type that has no text: an object, a symbol, `unknown`.
    fn check_text(&mut self, part: &TsType, ty: TypeId) {
        use well_known::{BIGINT, BOOLEAN, NULL, NUMBER, STRING, UNDEFINED};
        let texts = self.types.union(&[STRING, NUMBER, BIGINT, BOOLEAN, NULL, UNDEFINED]);
        let shown = match part {
            TsType::TsKeywordType(keyword) if keyword.kind == TsKeywordTypeKind::TsObjectKeyword => "object".to_owned(),
            // The keys of an array or of a type parameter may be symbols.
            TsType::TsTypeOperator(operator)
                if operator.op == TsTypeOperatorOp::KeyOf
                    && (matches!(operator.type_ann.as_ref(), TsType::TsArrayType(_) | TsType::TsTupleType(_))
                        || self.types.mentions_param(ty)) =>
            {
                "string | number | symbol".to_owned()
            }
            _ if self.assignable(ty, texts) => return,
            _ => self.types.display(ty),
        };
        let message = format!(
            "Type '{shown}' is not assignable to type 'string | number | bigint | boolean | null | undefined'."
        );
        let at = rtc_swc::common::Spanned::span(part);
        self.report_numbered(crate::codes::NOT_ASSIGNABLE, 2322, at, message);
    }

    /// The texts of a literal type or a union of them, as a template literal type writes them; `None` when a member
    /// is not a literal.
    fn literal_texts(&self, ty: TypeId) -> Option<Vec<String>> {
        let mut texts = Vec::new();
        for member in self.types.members(ty) {
            match self.types.get(member) {
                Type::Boolean => texts.extend(["false".to_owned(), "true".to_owned()]),
                Type::Undefined => texts.push("undefined".to_owned()),
                Type::Null => texts.push("null".to_owned()),
                _ => texts.push(self.types.literal_text(member)?),
            }
        }
        Some(texts)
    }
}

/// The most string literals a template literal type is expanded to; past it, the type is too complex (TS2590).
const MAX_TEMPLATE_TEXTS: usize = 100_000;

/// A modifier of a mapped type applied to what the property had: `?` and `+?` set it, `-?` clears it.
pub(crate) fn modifier(modifier: Option<TruePlusMinus>, had: bool) -> bool {
    match modifier {
        Some(TruePlusMinus::True | TruePlusMinus::Plus) => true,
        Some(TruePlusMinus::Minus) => false,
        None => had,
    }
}

/// Whether a type uses a type operator that needs its operands known: `typeof`, `keyof`, an indexed access, a
/// mapped or a conditional type, or a template literal type with holes.
pub(crate) fn uses_operators(ty: &TsType) -> bool {
    struct Finder(bool);
    impl<'a> crate::walk::Visit<'a> for Finder {
        fn ts_type(&mut self, ty: &'a TsType) {
            if matches!(
                ty,
                TsType::TsTypeQuery(_)
                    | TsType::TsIndexedAccessType(_)
                    | TsType::TsMappedType(_)
                    | TsType::TsConditionalType(_)
            ) || matches!(ty, TsType::TsTypeOperator(op) if op.op == TsTypeOperatorOp::KeyOf)
                || matches!(ty, TsType::TsLitType(TsLitType { lit: TsLit::Tpl(template), .. }) if !template.types.is_empty())
            {
                self.0 = true;
            }
            crate::walk::walk_type(self, ty);
        }
    }
    let mut finder = Finder(false);
    crate::walk::Visit::ts_type(&mut finder, ty);
    finder.0
}

/// The type parameters an `extends` side declares with `infer`, outside nested conditional types.
fn infer_params(ty: &TsType) -> Vec<TsTypeParam> {
    struct Finder(Vec<TsTypeParam>);
    impl<'a> crate::walk::Visit<'a> for Finder {
        fn ts_type(&mut self, ty: &'a TsType) {
            match ty {
                TsType::TsInferType(infer) => self.0.push(infer.type_param.clone()),
                TsType::TsConditionalType(_) => {}
                _ => crate::walk::walk_type(self, ty),
            }
        }
    }
    let mut finder = Finder(Vec::new());
    crate::walk::Visit::ts_type(&mut finder, ty);
    finder.0
}
