//! Type operators: `keyof`, `typeof`, indexed access `T[K]`, mapped types, conditional types,
//! template literal types and the utility types of the library that read objects and unions (`Partial`, `Required`,
//! `Readonly`, `Pick`, `Omit`, `Record`, `NonNullable`, `Exclude`, `Extract`; the others in `utility_types.rs`). Over concrete types
//! they are evaluated as the official compiler evaluates them; over a type parameter still open they read as the
//! error type, which relates to everything.

use rtc_swc::ast::{
    TruePlusMinus, TsEntityName, TsIndexedAccessType, TsKeywordTypeKind, TsLit, TsLitType, TsTplLitType, TsType,
    TsTypeElement, TsTypeLit, TsTypeOperatorOp, TsTypeQuery, TsTypeQueryExpr,
};
use rtc_swc::common::Spanned;

use crate::binder::{Checker, Settling};
use crate::indexed_types::INDEXED;
use crate::intern::{Parameter, Property, Signature, Type, TypeId, well_known};
use crate::waiting_places::waits_at_place;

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
            Type::Union(_) => {
                let members = self.types.members_in_order(ty);
                let members: Vec<TypeId> = members.into_iter().map(|m| self.settle_at(m, next)).collect();
                self.types.union_in_order(&members)
            }
            Type::Intersection(members) => {
                let settled: Vec<TypeId> = members.iter().map(|m| self.settle_at(*m, next)).collect();
                // Of `(A & B)[K]` a part without the key says nothing.
                let has_key = |(member, settled): &(&TypeId, &TypeId)| {
                    **settled != well_known::ERROR
                        || !matches!(self.types.get(**member), Type::Utility { name, .. } if name == INDEXED)
                };
                let known: Vec<TypeId> = members.iter().zip(&settled).filter(has_key).map(|(_, ty)| *ty).collect();
                if known.is_empty() { well_known::ERROR } else { self.types.intersect(&known) }
            }
            Type::Instance { generic, args } => {
                let args = args.into_iter().map(|a| self.settle_at(a, next)).collect();
                self.types.intern(Type::Instance { generic, args })
            }
            Type::Template { texts, parts } => {
                let parts: Vec<TypeId> = parts.into_iter().map(|part| self.settle_at(part, next)).collect();
                self.types.text_template(&texts, &parts).unwrap_or(well_known::STRING)
            }
            Type::Array { element, readonly } => {
                let element = self.settle_at(element, next);
                self.types.intern(Type::Array { element, readonly })
            }
            Type::Tuple { elements, readonly, shape } => {
                let elements = elements.into_iter().map(|e| self.settle_at(e, next)).collect();
                let shape = shape.with_ending(|types| self.settle_at(types, next));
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
        if self.types.bounds(ty).is_some() { self.read_as(ty) } else { self.at_constraints(ty) }
    }

    /// `ty` with each of its type parameters given its constraint.
    pub(crate) fn at_constraints(&mut self, ty: TypeId) -> TypeId {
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
            _ if waits_at_place(name) => return Some(self.read_again(name, args)),
            _ if crate::spread_tuples::spread_kinds(name).is_some() => {
                return Some(self.spread_tuple_again(name, args));
            }
            _ => {}
        }
        if args.contains(&well_known::ERROR) {
            return Some(well_known::ERROR);
        }
        if let ("Pick", [object, keys]) = (name, args)
            && self.types.mentions_param(*object)
            && let Some(picked) = self.picked(*object, *keys)
        {
            return Some(picked);
        }
        if let ("NonNullable", [ty]) = (name, args)
            && self.types.mentions_param(*ty)
        {
            let object = self.empty_object();
            return Some(self.types.intersect(&[*ty, object]));
        }
        args.iter()
            .any(|a| self.types.mentions_param(*a))
            .then(|| self.types.intern(Type::Utility { name: name.to_owned(), args: args.to_vec() }))
    }

    /// `Pick<object, keys>` over keys that are all known: each with `object[key]`, which may wait for a type parameter.
    /// None for other keys, and when nothing is known of one of the properties.
    fn picked(&mut self, object: TypeId, keys: TypeId) -> Option<TypeId> {
        let names = self.types.literal_names(keys);
        if names.len() < self.types.members(keys).len() {
            return None;
        }
        let known = self.constraint_of(object);
        let declared = self.types.declared_properties(known);
        let mut properties = Vec::new();
        for name in names {
            let key = self.types.intern(Type::StringLiteral(name.clone()));
            let ty = self.indexed_type(object, key);
            if ty == well_known::ERROR {
                return None;
            }
            let own = declared.iter().find(|property| property.name == name);
            let mut picked = Property::new(&name, ty);
            if let Some(own) = own {
                (picked.optional, picked.readonly, picked.key) = (own.optional, own.readonly, own.key);
            }
            properties.push(picked);
        }
        Some(self.types.object(properties, Vec::new()))
    }

    /// A utility type of the library with its arguments.
    pub(crate) fn utility(&mut self, name: &str, args: &[TypeId]) -> TypeId {
        if let Some(pending) = self.pending_utility(name, args) {
            self.note_waiting(pending);
            return pending;
        }
        let args: Vec<TypeId> = args.iter().map(|a| self.opened(*a)).collect();
        if let Some(known) = self.types.known_utility(name, &args) {
            return known;
        }
        match (name, args.as_slice()) {
            ("Exclude" | "Extract", [ty, other]) => {
                let keep = name == "Extract";
                let members = self.types.members_in_order(*ty).into_iter();
                let kept: Vec<TypeId> = members.filter(|m| self.would_fit(*m, *other) == keep).collect();
                self.types.union_in_order(&kept)
            }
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

    /// The names a union of string or number literal types, or of members of an enum, holds.
    pub(crate) fn literal_keys(&self, keys: TypeId) -> Vec<String> {
        self.types.literal_names(keys)
    }

    /// The property a literal type names; a member of an enum names what its value does.
    pub(crate) fn literal_name(&self, key: TypeId) -> Option<String> {
        self.types.literal_name(key)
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
        if let Some(template) = self.types.template(expanded).cloned() {
            return self.keys_given(&template);
        }
        if let Type::Intersection(parts) = self.types.get(expanded).clone()
            && self.types.waits(expanded)
        {
            let keys: Vec<TypeId> = parts.into_iter().map(|part| self.keyof(part)).collect();
            return self.types.union(&keys);
        }
        if self.types.waits(expanded) {
            return self.deferred_keys(ty);
        }
        self.keys_of(ty)
    }

    /// The keys of what a mapped type gives: those it goes through, by the names it gives them.
    pub(crate) fn keys_given(&mut self, template: &crate::mapped_relations::Template) -> TypeId {
        let Some(name) = template.name else { return template.keys };
        let names = self.types.substitute(name, &[(template.key, template.keys)]);
        self.settle(names)
    }

    /// The names of the properties of an object type, whose own types may wait for a type parameter.
    pub(crate) fn keys_of(&mut self, ty: TypeId) -> TypeId {
        let ty = self.types.expand(ty);
        let ty = self.put_together(ty);
        let properties = match self.types.get(ty).clone() {
            Type::Object { properties, .. } => properties,
            // What every member has.
            Type::Union(members) => {
                let keys: Vec<TypeId> = members.into_iter().map(|member| self.keys_of(member)).collect();
                return self.types.shared_keys(&keys);
            }
            Type::Unknown | Type::Null | Type::Undefined | Type::NonPrimitive => return well_known::NEVER,
            Type::Never => {
                return self.types.union_in_order(&[well_known::STRING, well_known::NUMBER, well_known::SYMBOL]);
            }
            _ => return self.keys_of_primitive(ty),
        };
        // An index signature, an array an interface extends or members left out give keys rt does not list.
        let written = |p: &Property| !crate::intern::is_signature_key(&p.name);
        // Outside its class nothing names a private or a protected member.
        let public = |p: &Property| written(p) && p.access == crate::intern::Access::Public;
        if properties.iter().any(|p| !written(p) && p.name != crate::inferred_members::CLASS) {
            return well_known::ERROR;
        }
        let declared = self.types.declared_properties(ty).into_iter().filter(public);
        let names: Vec<TypeId> = declared.map(|p| self.types.key_of(&p)).collect();
        self.types.union_in_order(&names)
    }

    /// The keys of the objects that stand for the primitives of type `ty`; the error type for any other.
    fn keys_of_primitive(&mut self, ty: TypeId) -> TypeId {
        let names: &[&str] = match self.types.get(ty) {
            text if text.is_text() => crate::builtins::STRING_MEMBERS,
            Type::Number | Type::NumberLiteral(_) => crate::builtins::NUMBER_MEMBERS,
            Type::Boolean | Type::BooleanLiteral(_) => &["valueOf"],
            _ => return well_known::ERROR,
        };
        let is_text = self.types.get(ty).is_text();
        let own = names.iter().map(|name| self.types.intern(Type::StringLiteral((*name).to_owned())));
        let mut keys: Vec<TypeId> = own.collect();
        if is_text {
            // Its characters, and the iterator of them.
            keys.extend([well_known::NUMBER, well_known::SYMBOL]);
        }
        self.types.union_in_order(&keys)
    }

    /// `typeof name` in a type: the type of the value, or of its property for `typeof name.key`; the error type for
    /// a value not declared yet.
    pub(crate) fn type_query(&mut self, query: &TsTypeQuery) -> TypeId {
        let ty = match &query.expr_name {
            TsTypeQueryExpr::TsEntityName(name) => self.entity_value(name),
            TsTypeQueryExpr::Import(import) => self.import_value(import),
        };
        match &query.type_args {
            Some(written) => self.instantiated_query(ty, written),
            None => ty,
        }
    }

    fn entity_value(&mut self, name: &TsEntityName) -> TypeId {
        match name {
            // `typeof a` is the type of `a` where it is written: narrowed by the conditions around it, except inside a
            // type literal.
            TsEntityName::Ident(ident) if &*ident.sym == "this" => self.queried_this(),
            TsEntityName::Ident(ident) => {
                let Some(s) = self.lookup(&ident.sym) else {
                    // `type_names.rs` reports a name nothing declares. One that the library has may still be declared
                    // further down.
                    self.declared.early_queries += 1;
                    return self.global_value(&ident.sym).unwrap_or(well_known::ERROR);
                };
                let target = self.symbols[s].alias.map(|target| self.declared_symbol(target));
                self.type_late(target.unwrap_or(s));
                if let Some(ty) = target.and_then(|target| self.untyped_import(s, target, ident)) {
                    return ty;
                }
                let narrowed = if self.declared.type_literal_depth == 0 { self.narrowed(s) } else { None };
                // An import may be bound before the module that declares it is checked.
                let bound = self.symbols[s].ty;
                let of_declared = target.filter(|_| bound == well_known::ERROR).map(|target| self.symbols[target].ty);
                narrowed.unwrap_or(of_declared.unwrap_or(bound))
            }
            TsEntityName::TsQualifiedName(qualified) => {
                let object = self.entity_value(&qualified.left);
                if let Some(ty) = self.narrowed_entity(name) {
                    return ty;
                }
                let object = self.present_entity(object, &qualified.left);
                if let Some(ty) = self.property(object, &qualified.right.sym) {
                    return ty;
                }
                // While the types of a list of declarations are built, not all that they have is known.
                if !self.building_types && object != well_known::ERROR {
                    self.missing_property(object, &qualified.right.sym, qualified.right.span);
                }
                well_known::ERROR
            }
        }
    }

    /// The type of `this` in `typeof this.name`: that of the value where it is written, or the objects of the class.
    fn queried_this(&self) -> TypeId {
        match self.this_types.last() {
            Some(crate::binder::ThisContext::Typed(ty)) => self.own_this(*ty),
            _ => self.declared.this_type.unwrap_or(well_known::ERROR),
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
        let at = written.span();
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
        let object = match self.chosen_members(access) {
            Some(chosen) => self.resolve(&chosen),
            None => self.resolve(&access.obj_type),
        };
        let object = self.opened(object);
        let index = self.resolve(&access.index_type);
        if self.check_shared_property(object, index, access.index_type.span()) {
            return well_known::ERROR;
        }
        if index == well_known::SYMBOL
            && let TsType::TsTypeQuery(query) = access.index_type.as_ref()
        {
            return self.at_symbol(object, query);
        }
        self.check_index_type(object, index, access.span);
        self.check_known_index(object, index, access);
        self.indexed_type(object, index)
    }

    /// The object literal type of `access`, when that is read again, with the only properties its index names: the others may
    /// read the alias around without end (`{ 0: T; 1: Nested<T[]> }[N]`).
    fn chosen_members(&mut self, access: &TsIndexedAccessType) -> Option<TsType> {
        let TsType::TsTypeLit(literal) = access.obj_type.as_ref() else { return None };
        if self.deferred_depth == 0 && !self.reads_again() {
            return None;
        }
        let index = self.resolve(&access.index_type);
        let names = self.types.literal_names(index);
        if names.is_empty() || names.len() < self.types.members(index).len() {
            return None;
        }
        let mut chosen = Vec::new();
        for member in &literal.members {
            let TsTypeElement::TsPropertySignature(property) = member else { return None };
            let (name, _) = self.signature_name(&property.key, property.computed)?;
            if names.contains(&name) {
                chosen.push(member.clone());
            }
        }
        let found = chosen.len() == names.len();
        found.then_some(TsType::TsTypeLit(TsTypeLit { span: literal.span, members: chosen }))
    }

    /// A template literal type: the texts its holes make, the error type when a hole is an error.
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
        if holes.contains(&well_known::ERROR) {
            return well_known::ERROR;
        }
        self.types.text_template(&quasis, &holes).unwrap_or_else(|| {
            let message = "Expression produces a union type that is too complex to represent.".to_owned();
            self.report_official(2590, template.span, message);
            well_known::ERROR
        })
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
        let at = part.span();
        self.report_numbered(crate::codes::NOT_ASSIGNABLE, 2322, at, message);
    }
}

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
