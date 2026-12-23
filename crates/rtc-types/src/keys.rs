//! Reads and writes `object[key]` of an object with declared fields (003 FR-004, 007 FR-001): a key of literal types
//! names fields, and one the object lacks is TS7053; a key known only when the program runs is `strict::dynamic-key`,
//! the official TS7053 too.

use rtc_swc::ast::Expr;
use rtc_swc::common::{Span, Spanned};

use crate::binder::{Checker, offset};
use crate::codes;
use crate::intern::{NUMBER_INDEX_KEY, Property, STRING_INDEX_KEY, Type, TypeId, well_known};

/// The number the official compiler gives a key its object's type does not have.
const NO_INDEX: u32 = 7053;

impl Checker {
    /// The type of the static members of `class` that the names of `key` name; none when one of them is missing.
    fn keyed_static(&mut self, class: TypeId, key: TypeId) -> Option<TypeId> {
        let names = self.literal_keys(key);
        if names.is_empty() || names.len() < self.types.members(key).len() {
            return None;
        }
        let found = names.iter().map(|name| self.property(class, name)).collect::<Option<Vec<_>>>()?;
        Some(self.types.union(&found))
    }

    /// The type of `object[key]` when `object` has declared fields and `key` is made of literals or is a string, a
    /// number or a symbol; `None` for any other pair, which other rules look at.
    pub(crate) fn keyed(&mut self, object: TypeId, key: TypeId, written: &Expr, at: Span) -> Option<TypeId> {
        let expanded = self.receiver(object);
        if let Type::Union(members) = self.types.get(expanded).clone() {
            return self.missing_in_union(object, &members, key, at);
        }
        if matches!(self.types.get(expanded), Type::Class(_)) {
            let is_untyped = key == well_known::ERROR;
            return if is_untyped {
                Some(self.report_untyped_key(object, at))
            } else {
                self.keyed_static(expanded, key)
            };
        }
        let Type::Object { properties, calls } = self.types.get(expanded) else { return None };
        // An object without fields may come from a type with an index signature, reported where it is written.
        // A function takes properties assigned to it, which the checker does not follow.
        let is_open = |checker: &Self| {
            checker.tagged_class(expanded).is_some_and(|id| checker.declared.open_classes.contains(&id))
        };
        if properties.is_empty() || is_open(self) || !calls.is_empty() || self.numeric_enum_objects.contains(&expanded)
        {
            return None;
        }
        // A well-known symbol, or a constant that holds a symbol of its own, names a member too.
        if key == well_known::SYMBOL
            && let Some(name) = self.symbol_key_name(written)
            && let Some(ty) = self.property(expanded, &name)
        {
            return Some(ty);
        }
        // An index signature takes every key of its kind.
        if self.indexed_by_signature(expanded, key).is_some() {
            return None;
        }
        if key == well_known::ERROR {
            return Some(self.report_untyped_key(object, at));
        }
        if self.asks_number(expanded, key) {
            return Some(self.report_not_number(written.span()));
        }
        let names = self.literal_keys(key);
        if names.is_empty() {
            let open = matches!(self.types.get(key), Type::String | Type::Number | Type::Native(_) | Type::Symbol);
            if open {
                self.report_dynamic_key(object, key, at);
            }
            return open.then_some(well_known::ERROR);
        }
        if names.len() < self.types.members(key).len() {
            return None;
        }
        Some(self.keyed_by_names((object, expanded), &names, at))
    }

    /// The type of the properties `names` of `object`, whose expanded type is `expanded`; an error at the first missing.
    fn keyed_by_names(&mut self, (object, expanded): (TypeId, TypeId), names: &[String], at: Span) -> TypeId {
        let mut found = Vec::new();
        for name in names {
            let Some(ty) = self.property(expanded, name) else {
                self.report_no_key((object, expanded), name, at);
                return well_known::ERROR;
            };
            found.push(ty);
        }
        self.types.union(&found)
    }

    /// Whether `key` is a text that names nothing in `object`, which has an index signature of numbers.
    fn asks_number(&mut self, object: TypeId, key: TypeId) -> bool {
        matches!(self.types.get(key), Type::String | Type::Template { .. } | Type::StringLiteral(_))
            && self.own_property(object, NUMBER_INDEX_KEY).is_some()
            && self.literal_name(key).is_none_or(|name| self.property(object, &name).is_none())
    }

    /// TS7015 for a key that is no number where only numbers name something; the type it gives.
    pub(crate) fn report_not_number(&mut self, at: Span) -> TypeId {
        let message = "Element implicitly has an 'any' type because index expression is not of type 'number'.";
        self.report_numbered(codes::IMPLICIT_ANY, 7015, at, message.to_owned());
        well_known::ERROR
    }

    /// TS7053 for a key of any type, which names no property; the type it gives.
    fn report_untyped_key(&mut self, object: TypeId, at: Span) -> TypeId {
        let shown = self.types.display(object);
        let message = format!(
            "Element implicitly has an 'any' type because expression of type 'any' can't be used to index type '{shown}'."
        );
        self.report_numbered(codes::IMPLICIT_ANY, NO_INDEX, at, message);
        well_known::ERROR
    }

    /// TS7053 for a key of literals that one of the object types `members` of the union `object` lacks; `None` when all
    /// have it, or when some member is no object with declared fields.
    fn missing_in_union(&mut self, object: TypeId, members: &[TypeId], key: TypeId, at: Span) -> Option<TypeId> {
        let names = self.literal_keys(key);
        let members: Vec<TypeId> = members.iter().map(|member| self.types.expand(*member)).collect();
        let has_fields = |ty: &TypeId| match self.types.get(*ty) {
            Type::Object { properties, calls } => {
                let is_open = properties.iter().any(|p| crate::intern::is_index_key(&p.name));
                calls.is_empty() && !properties.is_empty() && !is_open
            }
            _ => false,
        };
        if !members.iter().all(has_fields) {
            return None;
        }
        let missing = names.iter().find(|name| members.iter().any(|member| self.property(*member, name).is_none()))?;
        self.report_no_key((object, object), missing, at);
        Some(well_known::ERROR)
    }

    /// TS7053 for `object[name]`, whose members `opened` has; TS2576 when `name` is a static member of its class.
    fn report_no_key(&mut self, (object, opened): (TypeId, TypeId), name: &str, at: Span) {
        let shown = self.types.display(object);
        let class = self.tagged_class(opened).map(|id| &self.classes[id as usize]);
        if let Some(class) = class.filter(|class| class.statics.iter().any(|p| p.name == name)) {
            let message = format!(
                "Property '{name}' does not exist on type '{shown}'. Did you mean to access the static member '{}[\"{name}\"]' instead?",
                class.name
            );
            return self.report_numbered(codes::NO_PROPERTY, 2576, at, message);
        }
        let message = format!(
            "Element implicitly has an 'any' type because expression of type '\"{name}\"' can't be used to index type '{shown}'."
        );
        self.report_numbered(codes::IMPLICIT_ANY, NO_INDEX, at, message);
    }

    /// What a write through a key of literals must fit: every property it may name, by its setter if it has one.
    pub(crate) fn written_by_keys(&mut self, object: TypeId, key: TypeId) -> Option<TypeId> {
        let names = self.literal_keys(key);
        let mut found: Vec<TypeId> = Vec::new();
        for name in &names {
            let taken = self.written_type(object, name);
            found.push(taken.or_else(|| self.property(object, name))?);
        }
        (!found.is_empty()).then(|| self.taken_by_all(&found))
    }

    /// The values that fit every type of `types`: `never` when no value does.
    fn taken_by_all(&mut self, types: &[TypeId]) -> TypeId {
        if types.iter().all(|ty| *ty == types[0]) {
            return types[0];
        }
        let expanded: Vec<TypeId> = types.iter().map(|ty| self.types.expand(*ty)).collect();
        if expanded.iter().all(|ty| matches!(self.types.get(*ty), Type::Object { .. })) {
            return self.intersection(types);
        }
        let members: Vec<TypeId> = types.iter().flat_map(|ty| self.types.members(*ty)).collect();
        let fits = |checker: &mut Self, member: TypeId| types.iter().all(|ty| checker.assignable(member, *ty));
        let taken: Vec<TypeId> = members.into_iter().filter(|member| fits(self, *member)).collect();
        self.types.union(&taken)
    }

    /// TS2540 for a write through a key that names a readonly property.
    pub(crate) fn check_written_keys(&mut self, object: TypeId, key: TypeId, at: Span) {
        let object = self.types.expand(object);
        let names = self.literal_keys(key);
        let Type::Object { properties, .. } = self.types.get(object) else { return };
        let readonly = properties.iter().find(|p| p.readonly && names.contains(&p.name)).map(|p| p.name.clone());
        if let Some(name) = readonly {
            let message = format!("Cannot assign to '{name}' because it is a read-only property.");
            self.report_numbered(codes::READONLY, 2540, at, message);
        }
    }

    /// What a write of the tuple `object` at `index` must fit: the element a literal names, what every one of a union of
    /// literals names, or for any other number one of the elements.
    pub(crate) fn written_position(&mut self, object: TypeId, elements: &[TypeId], index: TypeId, at: Span) -> TypeId {
        let names = self.literal_keys(index);
        if names.is_empty() {
            return if index == well_known::NUMBER { self.types.union(elements) } else { well_known::ERROR };
        }
        self.check_tuple_indexes(object, index, at);
        // There is nothing past the end: `undefined`, as in a read.
        let element = |name: &String| name.parse::<usize>().ok().and_then(|position| elements.get(position).copied());
        let found: Vec<TypeId> = names.iter().map(|name| element(name).unwrap_or(well_known::UNDEFINED)).collect();
        self.taken_by_all(&found)
    }

    /// What `object[index]` gives when `object` is one of the types `members`, all of them lists or texts.
    pub(crate) fn indexed_union(&mut self, members: &[TypeId], index: TypeId, at: Span) -> TypeId {
        let mut read = Vec::new();
        for member in members {
            let list = self.types.expand(*member);
            match self.types.get(list) {
                Type::Array { .. }
                | Type::Tuple { .. }
                | Type::String
                | Type::Template { .. }
                | Type::StringLiteral(_) => {
                    read.push(self.indexed(list, index, at));
                }
                _ => return well_known::ERROR,
            }
        }
        self.types.union(&read)
    }

    /// What a write of an element at `index` must fit when the list is of one of the types `members`: any of them, as the
    /// official compiler has it. A readonly list is reported by the caller, which gets no type.
    pub(crate) fn written_in_union(&mut self, members: &[TypeId], index: TypeId, at: Span) -> Option<TypeId> {
        let mut wanted = Vec::new();
        for member in members {
            let list = self.types.expand(*member);
            wanted.push(match self.types.get(list).clone() {
                Type::Array { element, readonly: false } => element,
                // A tuple too short for the index only matters when it is alone.
                Type::Tuple { readonly: false, .. } => self.indexed(list, index, at),
                Type::Array { .. } | Type::Tuple { .. } => return None,
                _ => return Some(well_known::ERROR),
            });
        }
        Some(self.types.union(&wanted))
    }

    /// TS2493 for each literal of the type `index` past the end of the tuple `object`.
    pub(crate) fn check_tuple_indexes(&mut self, object: TypeId, index: TypeId, at: Span) {
        for member in self.types.members(index) {
            if let Type::NumberLiteral(bits) = self.types.get(member) {
                self.check_tuple_index(object, f64::from_bits(*bits), at);
            }
        }
    }

    /// Whether an index signature by number takes `key`: a number, or its text.
    fn is_number_key(&self, key: TypeId) -> bool {
        match self.types.get(key) {
            Type::Number | Type::NumberLiteral(_) | Type::Native(_) => true,
            Type::StringLiteral(name) => crate::enum_constants::is_number_name(name),
            _ => false,
        }
    }

    /// What the index signature of `object` that takes `key` gives, for a key that names none of its own properties.
    pub(crate) fn indexed_by_signature(&mut self, object: TypeId, key: TypeId) -> Option<TypeId> {
        self.signature_for(object, key).map(|signature| signature.ty)
    }

    /// The index signature of `object` that takes `key`, a key that names none of its own properties.
    fn signature_for(&mut self, object: TypeId, key: TypeId) -> Option<Property> {
        if self.literal_name(key).is_some_and(|name| self.own_property(object, &name).is_some()) {
            return None;
        }
        let object = self.types.expand(object);
        let Type::Object { properties, .. } = self.types.get(object).clone() else { return None };
        if let Some(signature) = self.template_for(&properties, key) {
            return Some(signature.clone());
        }
        let numeric = self.is_number_key(key);
        let textual = matches!(self.types.get(key), Type::String | Type::Template { .. } | Type::StringLiteral(_));
        let find = |fits: bool, name: &str| properties.iter().find(|property| fits && property.name == name);
        find(numeric, NUMBER_INDEX_KEY).or_else(|| find(numeric || textual, STRING_INDEX_KEY)).cloned()
    }

    /// TS2542 at `at` for a write of `object` at `key` that goes through a readonly index signature, and whether it does.
    /// One readonly signature among the types of a union is enough.
    pub(crate) fn writes_readonly_signature(&mut self, object: TypeId, key: TypeId, at: Span) -> bool {
        let apparent = match *self.types.get(object) {
            Type::Param(param) => self.types.constraint(param).unwrap_or(object),
            _ => object,
        };
        let parts: Vec<TypeId> = self.types.members(apparent).into_iter().map(|part| self.types.expand(part)).collect();
        let is_readonly =
            parts.into_iter().any(|part| self.signature_for(part, key).is_some_and(|signature| signature.readonly));
        if is_readonly {
            let shown = self.types.display(apparent);
            let message = format!("Index signature in type '{shown}' only permits reading.");
            self.report_numbered(codes::READONLY, 2542, at, message);
        }
        is_readonly
    }

    fn report_dynamic_key(&mut self, object: TypeId, key: TypeId, at: Span) {
        let (object, key) = (self.types.display(object), self.types.display(key));
        self.diagnostics.push(crate::Diagnostic {
            code: codes::DYNAMIC_KEY,
            file: self.file,
            start: offset(at.lo),
            end: offset(at.hi),
            message: "dynamic key access on an object".to_owned(),
            label: format!("the type '{object}' has no fixed shape for a key of type '{key}'"),
            official: NO_INDEX,
        });
    }
}
