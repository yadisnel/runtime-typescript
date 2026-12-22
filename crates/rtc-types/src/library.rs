//! The library declarations the checker reads (007 FR-012, FR-001): `data/prelude.d.ts`, a module of its own whose
//! names every module of the program sees unless it declares them. It is read the first time a program names one of
//! its types or values.
//!
//! Members no program can name carry what an object type has no place for: the element an index signature gives, the
//! array or the iterator an interface extends, and the mark of a type with more members than the declarations write.

use rtc_swc::ast::{Expr, Ident, Module, TsIndexSignature};

use crate::binder::{Checker, Generic};
use crate::intern::{Property, Type, TypeId, well_known};

/// The library's declarations.
const PRELUDE: &str = include_str!("../data/prelude.d.ts");

/// The error classes, a module of the programs that name one of them.
pub const ERRORS: &str = include_str!("../data/errors.ts");

/// The name of that module.
pub(crate) const ERRORS_NAME: &str = "rt:errors.ts";

/// The classes it declares.
const ERROR_CLASSES: [&str; 9] = [
    "Error",
    "TypeError",
    "RangeError",
    "SyntaxError",
    "ReferenceError",
    "URIError",
    "EvalError",
    "AggregateError",
    "SuppressedError",
];

/// The member that holds the type a number index gives.
pub(crate) const NUMBER_INDEX: &str = "\u{1}number";

/// The member that holds the type a string index gives.
pub(crate) const STRING_INDEX: &str = "\u{1}string";

/// The member that holds the array type an interface extends.
pub(crate) const ARRAY_BASE: &str = "\u{1}array";

/// The member that marks a type with members the declarations leave out.
const OPEN: &str = "\u{1}open";

/// The member that holds what the `next()` of an iterator an interface extends gives.
pub(crate) const ITERATED: &str = "\u{1}iterated";

/// The member that tells which class an instance is of, for the types its methods' bodies give.
pub(crate) const CLASS: &str = "\u{1}class";

/// Whether a member is one of those no program can name.
pub(crate) fn is_hidden(name: &str) -> bool {
    name.starts_with('\u{1}')
}

/// The members of the library's objects that a later version of the language adds, with that version (TS2550).
const LATER: &[(&str, &str, &str)] = &[
    ("Intl", "DurationFormat", "es2025"),
    ("MapConstructor", "getOrInsert", "esnext"),
    ("Math", "f16round", "es2025"),
    ("RegExpConstructor", "escape", "es2025"),
];

/// The methods that make an object iterable.
const ITERATION_METHODS: [&str; 2] = ["[Symbol.iterator]", "[Symbol.asyncIterator]"];

/// The version of the language that adds member `name` to the library type `owner`.
pub(crate) fn added_later(owner: &str, name: &str) -> Option<&'static str> {
    LATER.iter().find(|(o, n, _)| *o == owner && *n == name).map(|(_, _, version)| *version)
}

impl Checker {
    /// The type of the library value `name`, when the declarations model it.
    pub(crate) fn library_value(&mut self, name: &str) -> Option<TypeId> {
        let module = self.library_module()?;
        let symbol = self.modules[module].scope.as_ref()?.value(name)?;
        Some(self.symbols[symbol].ty)
    }

    /// The class of the error module `ident` reads: the module that reads it imports that one.
    pub(crate) fn error_class(&mut self, ident: &Ident) -> Option<TypeId> {
        let module = self.declared.errors.filter(|_| ERROR_CLASSES.contains(&&*ident.sym))?;
        let symbol = self.modules[module].scope.as_ref()?.value(&ident.sym)?;
        self.ir.reference(self.file, ident, symbol);
        let imports = &mut self.modules[self.file].imports;
        if !imports.contains(&module) {
            imports.push(module);
        }
        Some(self.symbols[symbol].ty)
    }

    /// The library type `name` and how it takes type arguments, when the declarations model it.
    pub(crate) fn library_type(&mut self, name: &str) -> Option<(TypeId, Option<Generic>)> {
        if !crate::builtins::lib_type(name) {
            return None;
        }
        let errors = self.declared.errors.filter(|_| ERROR_CLASSES.contains(&name));
        let module = errors.or_else(|| self.library_module())?;
        let scope = self.modules[module].scope.as_ref()?;
        Some((scope.ty(name)?, scope.generic(name)))
    }

    /// The module of the declarations, hoisted the first time; `None` while it is.
    fn library_module(&mut self) -> Option<usize> {
        if let Some(module) = self.declared.library {
            return self.modules[module].scope.is_some().then_some(module);
        }
        let index = self.modules.len();
        self.declared.library = Some(index);
        let name = "prelude.d.ts";
        self.modules.push(crate::modules::ModuleInfo { name: name.to_owned(), ..Default::default() });
        let ast = crate::parse(&crate::File { name, text: PRELUDE })?;
        self.hoist_library(index, &ast);
        Some(index)
    }

    /// Hoists the declarations in a scope of their own, whatever is being checked meanwhile.
    fn hoist_library(&mut self, index: usize, ast: &Module) {
        let scopes = std::mem::replace(&mut self.scopes, vec![crate::binder::Scope::default()]);
        let file = std::mem::replace(&mut self.file, index);
        let ambient = std::mem::replace(&mut self.ambient, true);
        let building = std::mem::replace(&mut self.building_types, false);
        let found = std::mem::take(&mut self.diagnostics);
        self.hoist_module(ast);
        self.type_library_values(ast);
        self.diagnostics = found;
        self.building_types = building;
        self.ambient = ambient;
        self.file = file;
        self.modules[index].scope = std::mem::replace(&mut self.scopes, scopes).into_iter().next();
    }

    /// Gives each `declare const` of the declarations its annotation.
    fn type_library_values(&mut self, ast: &Module) {
        use rtc_swc::ast::{Decl, ModuleItem, Pat, Stmt};
        for item in &ast.body {
            let ModuleItem::Stmt(Stmt::Decl(Decl::Var(var))) = item else { continue };
            for declarator in &var.decls {
                let Pat::Ident(binding) = &declarator.name else { continue };
                let Some(annotation) = &binding.type_ann else { continue };
                let ty = self.resolve(&annotation.type_ann);
                let Some(symbol) = self.lookup(&binding.id.sym) else { continue };
                self.symbols[symbol].ty = ty;
                self.symbols[symbol].reached = true;
                self.mark_assigned(symbol);
            }
        }
    }

    /// Whether class `id` is one of the library.
    pub(crate) fn is_library_class(&self, id: u32) -> bool {
        self.declared.errors == Some(self.classes[id as usize].file)
    }

    /// The class `name` of the library.
    pub(crate) fn library_class(&mut self, name: &str) -> Option<u32> {
        let (instance, _) = self.library_type(name)?;
        let ids = (0..self.classes.len()).filter_map(|id| u32::try_from(id).ok());
        ids.filter(|id| self.is_library_class(*id)).find(|id| self.classes[*id as usize].instance == instance)
    }

    /// The member that names class `id` in its instance type.
    pub(crate) fn class_tag(&mut self, id: u32) -> Property {
        let ty = self.types.intern(Type::NumberLiteral(f64::from(id).to_bits()));
        Property { optional: true, ..Property::new(CLASS, ty) }
    }

    /// The type the body of a method or a getter without a return type gives member `name` of an instance or of a
    /// class value, found in the class or in the ones it extends.
    pub(crate) fn inferred_member(&mut self, object: TypeId, name: &str) -> Option<TypeId> {
        let (mut class, is_static) = if let Type::Class(id) = self.types.get(object) {
            (*id, true)
        } else {
            let tag = self.own_property(object, CLASS)?;
            let id = (0..self.classes.len()).filter_map(|id| u32::try_from(id).ok()).find(
                |id| matches!(self.types.get(tag), Type::NumberLiteral(bits) if *bits == f64::from(*id).to_bits()),
            )?;
            (id, false)
        };
        // What the type arguments of the object give the type parameters of the class, and then of its base.
        let mut map = self.types.origin(object).map(<[_]>::to_vec).unwrap_or_default();
        for _ in 0..=self.classes.len() {
            self.type_late_member(class, is_static, name);
            if let Some(found) = self.declared.inferred_members.get(&(class, is_static, name.to_owned())) {
                let found = *found;
                let params = &self.classes[class as usize].construct.type_params;
                let inside = self.is_inside(class) && !self.types.has_several_origins(object);
                let own = is_static || inside || params.iter().all(|p| map.iter().any(|(q, _)| p == q));
                if !own {
                    return None;
                }
                let found = self.types.substitute(found, &map);
                let base = self.classes[class as usize].instance;
                return Some(if is_static { found } else { self.returning_receiver(found, base, object) });
            }
            let info = &self.classes[class as usize];
            class = info.base?;
            let given = info.base_arguments.clone();
            map = given.into_iter().map(|(p, ty)| (p, self.types.substitute(ty, &map))).collect();
        }
        None
    }

    /// Whether class `id`, whose type parameters stand for themselves there, is being checked.
    fn is_inside(&self, id: u32) -> bool {
        self.class_stack.last() == Some(&id)
    }

    /// A method of type `method` that returns `this` gives the type of what it is called on: `object`, an instance of
    /// a class that extends the one whose instances are `base`.
    pub(crate) fn returning_receiver(&mut self, method: TypeId, base: TypeId, object: TypeId) -> TypeId {
        let Type::Object { properties, mut calls } = self.types.get(method).clone() else { return method };
        if base == object || calls.iter().all(|call| call.ret != base) {
            return method;
        }
        for call in calls.iter_mut().filter(|call| call.ret == base) {
            call.ret = object;
        }
        self.types.intern(Type::Object { properties, calls })
    }

    /// An index signature as the member that holds its type, optional so an object without one still fits.
    pub(crate) fn index_member(&mut self, signature: &TsIndexSignature) -> Option<Property> {
        let [rtc_swc::ast::TsFnParam::Ident(key)] = signature.params.as_slice() else { return None };
        let key = self.resolve(&key.type_ann.as_ref()?.type_ann);
        let name = match key {
            well_known::NUMBER => NUMBER_INDEX,
            well_known::STRING => STRING_INDEX,
            _ => return None,
        };
        let ty = self.resolve(&signature.type_ann.as_ref()?.type_ann);
        Some(Property { optional: true, readonly: signature.readonly, ..Property::new(name, ty) })
    }

    /// The object an interface that extends `Array<T>` or `ReadonlyArray<T>` inherits: the array, in its member.
    pub(crate) fn array_base(&mut self, array: TypeId) -> TypeId {
        let base = Property { optional: true, ..Property::new(ARRAY_BASE, array) };
        self.types.intern(Type::Object { properties: vec![base], calls: Vec::new() })
    }

    /// What an interface inherits from `Iterator<T>`, `Iterable<T>` or `IterableIterator<T>`.
    pub(crate) fn iterator_base(&mut self, name: &str, element: TypeId) -> TypeId {
        let mut properties = Vec::new();
        if name != "Iterable" {
            properties.push(Property { optional: true, ..Property::new(ITERATED, element) });
            properties.push(Property::new("next", well_known::ERROR));
        }
        if name != "Iterator" {
            let iterator = self.library_instance("Iterator", vec![element, well_known::ERROR, well_known::ERROR]);
            let method = crate::builtins::function(&mut self.types, &[], iterator);
            properties.push(Property::new("[Symbol.iterator]", method));
        }
        properties.sort_by(|a, b| a.name.cmp(&b.name));
        self.types.intern(Type::Object { properties, calls: Vec::new() })
    }

    /// Whether an interface that is both an iterator and an iterable gives one element as the first and another as
    /// the second: no generator is both.
    pub(crate) fn iterates_two_ways(&mut self, ty: TypeId) -> bool {
        let (Some(own), Some(given)) = (self.hidden_member(ty, ITERATED), self.iterator_element(ty)) else {
            return false;
        };
        !self.assignable(own, given)
    }

    /// The array type the only array of `target` extends: `target` itself, or the one member of a union that takes an
    /// array.
    pub(crate) fn only_array_base(&mut self, target: TypeId) -> Option<TypeId> {
        let mut found = None;
        for member in self.types.members(target) {
            let expanded = self.types.expand(member);
            match self.types.get(expanded) {
                Type::Array { .. } | Type::Tuple { .. } | Type::Error | Type::Unknown | Type::Param(_) => return None,
                _ => {}
            }
            // One that asks for members no array literal has takes none.
            if let Type::Object { properties, .. } = self.types.get(expanded)
                && properties.iter().all(|p| p.optional)
                && let Some(base) = self.own_property(expanded, ARRAY_BASE)
                && found.replace(base).is_some()
            {
                return None;
            }
        }
        found
    }

    /// The hidden member `key` of an object type.
    pub(crate) fn hidden_member(&mut self, object: TypeId, key: &str) -> Option<TypeId> {
        let object = self.types.expand(object);
        self.own_property(object, key)
    }

    /// The type member `name` of an object type has through what the type does not write out: the array it extends,
    /// its string index, or no known one for a type with more members.
    pub(crate) fn unwritten_member(&mut self, properties: &[Property], name: &str) -> Option<TypeId> {
        let hidden = |key: &str| properties.iter().find(|p| p.name == key).map(|p| p.ty);
        if let Some(found) = hidden(ARRAY_BASE).and_then(|array| self.property(array, name)) {
            return Some(found);
        }
        if let Some(value) = hidden(STRING_INDEX) {
            return Some(self.types.union(&[value, well_known::UNDEFINED]));
        }
        hidden(OPEN).map(|_| well_known::ERROR)
    }

    /// The element `object[key]` reads through an index signature or the array the type extends, for a key that names
    /// none of its members; `None` when it has neither.
    pub(crate) fn index_element(&mut self, object: TypeId, key: TypeId) -> Option<TypeId> {
        let numeric = matches!(self.types.get(key), Type::Number | Type::NumberLiteral(_));
        let element = if numeric {
            match self.hidden_member(object, ARRAY_BASE) {
                Some(array) => Some(self.element_of(array)),
                None => self.hidden_member(object, NUMBER_INDEX),
            }
        } else {
            None
        };
        let element = element.or_else(|| self.hidden_member(object, STRING_INDEX));
        if let Some(element) = element {
            return Some(self.types.union(&[element, well_known::UNDEFINED]));
        }
        self.hidden_member(object, OPEN).map(|_| well_known::ERROR)
    }

    /// What `object[key] = …` writes through a number index: its element, without the `undefined` a read adds.
    pub(crate) fn element_written(&mut self, object: TypeId, key: TypeId) -> Option<TypeId> {
        if !matches!(self.types.get(key), Type::Number | Type::NumberLiteral(_)) {
            return None;
        }
        self.hidden_member(object, NUMBER_INDEX)
    }

    /// What iterating a value gives through its `[Symbol.iterator]()` or its `[Symbol.asyncIterator]()`: the element of the iterator it returns, or the
    /// `value` its `next()` returns; `None` for a type without that method.
    pub(crate) fn iterator_element(&mut self, ty: TypeId) -> Option<TypeId> {
        if let Some(array) = self.hidden_member(ty, ARRAY_BASE) {
            return Some(self.element_of(array));
        }
        let expanded = self.types.expand(ty);
        let method = ITERATION_METHODS.iter().find_map(|name| self.own_property(expanded, name))?;
        let Some(signature) = self.first_signature(method) else { return Some(well_known::ERROR) };
        // A method that returns `this` returns the object itself.
        let iterator = if signature.ret == well_known::ERROR { expanded } else { signature.ret };
        if let Some(element) = self.iterator_yields(iterator) {
            return Some(element);
        }
        let next = self.property(iterator, "next").and_then(|next| self.first_signature(next));
        // An asynchronous iterator gives a promise of each result.
        let result = next.map_or(well_known::ERROR, |next| self.awaited(next.ret));
        if self.types.get(result) == &Type::Error {
            return Some(well_known::ERROR);
        }
        Some(self.property(result, "value").unwrap_or(well_known::ERROR))
    }

    /// The type of `Object.freeze(value)`: a readonly array, a function as it is, or the object with its properties
    /// readonly, those written as literals keeping their literal types.
    pub(crate) fn frozen(&mut self, argument: &Expr, expected: Option<TypeId>) -> TypeId {
        // The elements of an array are read as the ones its context expects (`readonly [string, number][]`).
        let context = expected.filter(|ty| matches!(self.types.get(*ty), Type::Array { .. }));
        let ty = self.check_expr(argument, context);
        if let Type::Array { element, .. } = *self.types.get(ty) {
            return self.types.intern(Type::Array { element, readonly: true });
        }
        let Type::Object { properties, calls } = self.types.get(ty).clone() else { return ty };
        if !calls.is_empty() {
            return ty;
        }
        let literals = self.written_literals(argument);
        let properties = properties
            .into_iter()
            .map(|p| {
                let literal = literals.iter().find(|(name, _)| *name == p.name).map(|(_, ty)| *ty);
                Property { readonly: true, ty: literal.unwrap_or(p.ty), ..p }
            })
            .collect();
        self.types.intern(Type::Object { properties, calls })
    }

    /// The literal types of the values an object literal writes, by property.
    fn written_literals(&self, argument: &Expr) -> Vec<(String, TypeId)> {
        use rtc_swc::ast::{Prop, PropOrSpread};
        let Expr::Object(object) = crate::flow::unparenthesized(argument) else { return Vec::new() };
        let mut out = Vec::new();
        for prop in &object.props {
            if let PropOrSpread::Prop(prop) = prop
                && let Prop::KeyValue(kv) = prop.as_ref()
                && let (Some(name), Some(ty)) =
                    (crate::classes::prop_name(&kv.key), self.ir.type_of(self.file, &kv.value))
            {
                out.push((name, ty));
            }
        }
        out
    }
}
